//! The search of an app's files (port of PwareCleaner/Logic/AppPathsFetch.swift, without
//! the Spotlight query and the sizes and icons, which the macOS layer adds).
//!
//! The Swift class had two ends, one for the window and one for the command line, that
//! differed: the command line kept the folders the deletion refuses, did not add the files
//! the user tied to the app, and could keep a file inside a folder already found when a
//! name with a space sorted between them. Both use `finish` here.

use std::collections::{BTreeSet, HashSet};

use crate::app_protection;
use crate::matching::{self, match_format, Condition, SkipCondition};
use crate::paths;

/// Settings › General › Search sensitivity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sensitivity {
    #[default]
    Strict,
    Enhanced,
    Deep,
}

/// The app whose files are searched.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchedApp {
    pub path: String,
    pub bundle_identifier: String,
    pub app_name: String,
    pub entitlements: Vec<String>,
    /// Its app groups (`AppInfo::app_groups`), also among `entitlements`.
    pub app_groups: Vec<String>,
    pub team_identifier: Option<String>,
    pub web_app: bool,
    pub steam: bool,
}

/// "Bartender 6" → "Bartender", "Firefox 120.0" → "Firefox": a version after a space is
/// taken out, then spaces and tabs around the name (the regular expression
/// `\s+\d+(\.\d+)*\s*$` of the Swift app; digits are those of ASCII here).
pub fn stripping_trailing_digits(name: &str) -> String {
    let trimmed = name.trim_end();
    let stripped = match trimmed.rfind(char::is_whitespace) {
        Some(i) => {
            let token = &trimmed[i..].trim_start();
            let is_version = token.split('.').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
            if is_version { trimmed[..i].trim_end() } else { name }
        }
        None => name,
    };
    stripped.trim_matches(crate::text::is_horizontal_space).to_string()
}

/// The names of the app that the search compares to the names it finds.
struct Keys {
    bundle_id: String,
    last_two_components: String,
    app_name: String,
    app_name_stripped: Option<String>,
    app_name_letters: String,
    bundle_file_name: String,
    use_bundle_id: bool,
    company: Option<String>,
    /// Names from the entitlements and the app's own programs that name the app itself
    /// ("firefox-bin"): matched like the app name.
    entitlements: Vec<String>,
    /// The other ones ("pingsender"): only an item of exactly that name matches. The Swift
    /// app matched them anywhere in a name at Enhanced and Deep sensitivity, so Firefox's
    /// programs "updater" and "crashreporter" ticked com.apple.UserAccountUpdater.plist,
    /// ~/Library/Caches/com.google.GoogleUpdater or another app's build files.
    entitlements_exact: Vec<String>,
    /// Its app groups, never among the two others: other apps of the vendor may belong to them
    /// ("UBF8T346G9.Office" of Word is Excel's too), even when they hold the app's name
    /// ("2BUA8C4S2C.com.1password" of 1Password is 1Password for Safari's too).
    app_groups: Vec<String>,
    team: Option<String>,
    /// The bundle identifiers of the bundles inside the app (login items, helpers, XPC
    /// services, extensions): "2BUA8C4S2C.com.1password.browser-helper" is 1Password's too.
    nested_bundle_ids: Vec<String>,
    base_bundle_id: Option<String>,
    steam_game_id: Option<String>,
}

/// Last parts of bundle identifiers that name a helper of the app: its launch daemons and
/// agents often use the identifier without them.
const HELPER_SUFFIXES: &[&str] = &[
    "helper", "agent", "daemon", "service", "xpc", "launcher", "updater", "installer", "uninstaller", "login",
    "extension", "plugin",
];

/// Names of helper programs that many apps ship under the same name: never a key.
const GENERIC_PROGRAM_NAMES: &[&str] = &[
    "crashreporter", "crashpad", "crashpadhandler", "crashhandler", "update", "updates", "autoupdate", "softwareupdate",
    "install", "uninstall", "setup", "launch", "relaunch", "renderer", "utility", "plugincontainer", "pluginhost",
];

impl Keys {
    fn new(app: &SearchedApp) -> Self {
        let id = &app.bundle_identifier;
        let raw: Vec<&str> = id.split('.').collect();
        // The Swift code compared the two parts lowercased but not in `match_format`, so that
        // "com.objective-see.lulu" never matched; they are formatted here.
        let kept: Vec<String> = raw.iter().filter(|c| **c != "-").map(|c| normalized_or_empty(c)).collect();
        let last_two_components = kept[kept.len().saturating_sub(2)..].concat();
        let app_name = match_format(&app.app_name);
        let stripped = match_format(&stripping_trailing_digits(&app.app_name));
        let base_bundle_id = (raw.len() >= 4 && HELPER_SUFFIXES.contains(&raw[raw.len() - 1].to_lowercase().as_str()))
            .then(|| match_format(&raw[..raw.len() - 1].join(".")));
        // The Swift code compared the bundle's file name without formatting it, and took
        // ".app" out wherever it stood ("My.apps.app" gave "Mys").
        let file_name = paths::last_component(&app.path);
        let file_name = file_name.strip_suffix(".app").unwrap_or(file_name);
        let bundle_file_name = normalized_or_empty(file_name);
        let names_the_app = |key: &str| {
            [&app_name, &bundle_file_name].iter().any(|n| n.chars().count() >= 3 && key.contains(n.as_str()))
        };
        let (entitlements, entitlements_exact): (Vec<String>, Vec<String>) = app
            .entitlements
            .iter()
            .filter(|e| !app.app_groups.contains(e))
            .map(|e| match_format(e))
            .filter(|e| !e.is_empty() && !HELPER_SUFFIXES.contains(&e.as_str()) && !GENERIC_PROGRAM_NAMES.contains(&e.as_str()))
            .partition(|e| names_the_app(e));
        Keys {
            bundle_id: match_format(id),
            last_two_components,
            app_name_letters: app_name.chars().filter(|c| c.is_alphabetic()).collect(),
            app_name_stripped: (stripped != app_name && !stripped.is_empty()).then_some(stripped),
            app_name,
            bundle_file_name,
            use_bundle_id: raw.len() > 1 || id.chars().count() >= 5,
            // Apple is the publisher of macOS itself: its name is in thousands of system and
            // user files (Deep found 3,146 for Chess, and would tick them for GarageBand).
            company: (raw.len() == 3).then(|| match_format(raw[1])).filter(|c| c != "apple"),
            entitlements,
            entitlements_exact,
            app_groups: app.app_groups.iter().map(|g| match_format(g)).filter(|g| !g.is_empty()).collect(),
            team: app.team_identifier.as_deref().map(match_format),
            // Only those of the app's own publisher: an embedded framework's services
            // (org.sparkle-project.…) are in many apps.
            nested_bundle_ids: {
                let publisher = (raw.len() >= 3).then(|| match_format(raw[1])).filter(|p| p.chars().count() >= 4);
                let own_id = match_format(id);
                nested_bundle_ids(&app.path)
                    .iter()
                    .map(|nested| match_format(nested))
                    .filter(|nested| nested.chars().count() >= 6 && *nested != own_id)
                    .filter(|nested| nested.contains(own_id.as_str()) || publisher.as_deref().is_some_and(|p| nested.contains(p)))
                    .collect()
            },
            base_bundle_id,
            steam_game_id: if app.steam { steam_game_id(&app.path) } else { None },
        }
    }
}

/// `match_format`, but empty for a text without letters or digits: an empty key matches
/// nothing (`matches` checks it).
fn normalized_or_empty(text: &str) -> String {
    crate::orphan_matching::normalized(text)
}

/// The Steam game number in the launcher a Steam game app is (`steam://run/<number>` in
/// Contents/MacOS/run.sh).
fn steam_game_id(app_path: &str) -> Option<String> {
    let script = std::fs::read_to_string(format!("{app_path}/Contents/MacOS/run.sh")).ok()?;
    steam_game_id_in(&script)
}

fn steam_game_id_in(script: &str) -> Option<String> {
    let after = &script[script.find("steam://run/")? + "steam://run/".len()..];
    let id: String = after.chars().take_while(char::is_ascii_digit).collect();
    (!id.is_empty()).then_some(id)
}

/// "appmanifest_1289310.acf" → "1289310".
fn manifest_game_id(file_name: &str) -> Option<&str> {
    file_name.split('_').nth(1)?.split('.').next()
}

/// The search of one app's files in the folders of `Locations::apps`.
pub struct AppFileSearch<'a> {
    pub home: &'a str,
    pub locations: &'a [String],
    pub sensitivity: Sensitivity,
    /// `matching::conditions`, with the forced paths that exist.
    pub conditions: &'a [Condition],
    pub skip_conditions: &'a [SkipCondition],
    /// Settings › Folders: paths never listed for an app.
    pub excluded_paths: &'a [String],
    /// Settings › Folders: the folders that hold apps (never listed: the deletion refuses them).
    pub app_folders: &'a [String],
    /// The Mac user's account name and full name. A publisher part of a bundle identifier
    /// that is one of them (com.janedoe.Echo, an app the user made) is not used: in
    /// Deep it matched every path holding the user's name (CVs, hsperfdata_<user>…).
    pub user_names: &'a [String],
    /// The other apps installed (`other_apps`): what names one of them is never listed.
    pub other_apps: &'a [OtherApp],
    /// The other installed copies of the app (`other_copies_at`). While there is one, what
    /// the app uses is not a leftover: it stays listed, and only the app itself is selected.
    pub other_copies: &'a [String],
}

/// Another installed app: its bundle, bundle identifier and names. An item named after it
/// (~/Library/Application Support/Echo Serveur, fr.echo.serveur.plist) is its own, never the
/// leftover of an app whose name it merely contains.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OtherApp {
    pub path: String,
    pub bundle_identifier: String,
    pub names: Vec<String>,
}

/// The apps of `folders` other than `app` (another copy of it, same bundle identifier, is not
/// another app), read from their Info.plist only.
pub fn other_apps<S: AsRef<str>>(folders: &[S], app: &SearchedApp) -> Vec<OtherApp> {
    other_apps_at(&crate::app_list::collect_app_paths(folders, true, ""), app)
}

/// The same for the bundles at `bundle_paths`: those of the app folders, and the apps installed
/// elsewhere (Discord in ~/Library/Application Support/discord, an app in /Users/Shared), whose
/// files an uninstallation took as leftovers when only the app folders were looked at.
pub fn other_apps_at<S: AsRef<str>>(bundle_paths: &[S], app: &SearchedApp) -> Vec<OtherApp> {
    let mut seen = HashSet::new();
    bundle_paths
        .iter()
        .map(|path| path.as_ref().to_string())
        .filter(|path| seen.insert(paths::standardized(path)))
        .filter(|path| paths::standardized(path) != paths::standardized(&app.path))
        .filter_map(|path| {
            let info = bundle_info(&path)?;
            let text = |key: &str| info.get(key).and_then(plist::Value::as_string).map(str::to_string);
            let bundle_identifier = text("CFBundleIdentifier").unwrap_or_default();
            if !bundle_identifier.is_empty() && bundle_identifier.eq_ignore_ascii_case(&app.bundle_identifier) {
                return None;
            }
            let stem = paths::deleting_extension(paths::last_component(&path)).to_string();
            let names = [text("CFBundleDisplayName"), text("CFBundleName"), Some(stem)].into_iter().flatten().collect();
            Some(OtherApp { path, bundle_identifier, names })
        })
        .collect()
}

/// The bundles at `bundle_paths` that are other copies of `app`: the same bundle identifier,
/// somewhere else (the copy in /Applications of an app opened from Downloads, a second
/// version beside the first). `bundle_paths` are installed apps only, as for `other_apps_at`.
pub fn other_copies_at<S: AsRef<str>>(bundle_paths: &[S], app: &SearchedApp) -> Vec<String> {
    if app.bundle_identifier.is_empty() {
        return Vec::new();
    }
    // The same bundle reached through a link is not another copy.
    let resolved = |path: &str| {
        std::fs::canonicalize(path).ok().and_then(|p| p.to_str().map(String::from)).unwrap_or_else(|| paths::standardized(path))
    };
    let own = resolved(&app.path);
    let mut seen = HashSet::new();
    bundle_paths
        .iter()
        .map(|path| path.as_ref().to_string())
        .filter(|path| {
            let path = resolved(path);
            // Not the app, nor a bundle inside it or around it (an iOS app in its wrapper).
            path != own && !path.starts_with(&format!("{own}/")) && !own.starts_with(&format!("{path}/")) && seen.insert(path)
        })
        .filter(|path| {
            bundle_info(path)
                .and_then(|info| info.get("CFBundleIdentifier").and_then(plist::Value::as_string).map(str::to_string))
                .is_some_and(|id| id.eq_ignore_ascii_case(&app.bundle_identifier))
        })
        .collect()
}

/// The bundle identifiers of the bundles inside an app (.app, .appex, .xpc, .systemextension
/// in its Contents, a few levels down), read from their Info.plist.
fn nested_bundle_ids(app_path: &str) -> Vec<String> {
    fn walk(folder: &std::path::Path, depth: usize, found: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(folder) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(file_type) = entry.file_type() else { continue };
            if !file_type.is_dir() {
                continue;
            }
            let is_bundle = path.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e, "app" | "appex" | "xpc" | "systemextension"));
            if is_bundle {
                if let Some(id) = bundle_info(&path.to_string_lossy())
                    .and_then(|info| info.get("CFBundleIdentifier").and_then(plist::Value::as_string).map(str::to_string))
                {
                    found.push(id);
                }
            }
            // Frameworks and resources hold no helper of the app's own.
            let skipped = path.file_name().and_then(|n| n.to_str()).is_some_and(|n| matches!(n, "Frameworks" | "Resources" | "_CodeSignature"));
            if depth < 4 && !skipped {
                walk(&path, depth + 1, found);
            }
        }
    }
    let mut found = Vec::new();
    walk(&std::path::Path::new(app_path).join("Contents"), 0, &mut found);
    found.sort();
    found.dedup();
    found
}

fn bundle_info(app_path: &str) -> Option<plist::Dictionary> {
    plist::Value::from_file(format!("{app_path}/Contents/Info.plist")).ok()?.into_dictionary()
}

/// How sure the search is that an item is the app's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Found {
    /// Named exactly after the app, or holding its bundle identifier: selected automatically.
    Sure,
    /// Only holding a part of a name (Enhanced, Deep), the publisher or the team (Deep), or
    /// found by Spotlight only: listed, never selected automatically.
    Guess,
}

/// The other apps' keys, in `match_format`.
struct OtherKeys {
    /// Bundle identifiers of at least two parts.
    ids: Vec<String>,
    /// Every bundle identifier, whatever its length.
    all_ids: Vec<String>,
    names: HashSet<String>,
    bundles: HashSet<String>,
}

impl OtherKeys {
    fn new(others: &[OtherApp], keys: &Keys) -> Self {
        let own_names = [&keys.app_name, &keys.app_name_letters, &keys.bundle_file_name];
        OtherKeys {
            ids: others
                .iter()
                .filter(|o| o.bundle_identifier.split('.').filter(|p| !p.is_empty()).count() >= 2)
                .map(|o| match_format(&o.bundle_identifier))
                .filter(|id| id.chars().count() >= 6 && *id != keys.bundle_id)
                .collect(),
            all_ids: others
                .iter()
                .map(|o| match_format(&o.bundle_identifier))
                .filter(|id| !id.is_empty() && *id != keys.bundle_id)
                .collect(),
            names: others
                .iter()
                .flat_map(|o| o.names.iter().map(|n| match_format(n)))
                .filter(|n| n.chars().count() >= 3 && !own_names.contains(&n))
                .collect(),
            bundles: others.iter().map(|o| paths::standardized(&o.path)).collect(),
        }
    }

    /// The item is another app's: its bundle, named after it, or holding its bundle identifier
    /// (unless it holds the searched app's own, longer, identifier too).
    fn owns(&self, item_name: &str, path: &str, keys: &Keys) -> bool {
        if self.bundles.contains(&paths::standardized(path)) || self.names.contains(item_name) {
            return true;
        }
        let own = keys.use_bundle_id && !keys.bundle_id.is_empty() && item_name.contains(keys.bundle_id.as_str());
        self.ids.iter().any(|id| item_name.contains(id.as_str()) && !(own && keys.bundle_id.len() >= id.len()))
    }

    /// Another installed app has `word` in its bundle identifier or in a name: an item that
    /// only holds the word may be that app's ("google" of Chrome's rule with Google Drive
    /// installed).
    fn share_word(&self, word: &str) -> bool {
        self.all_ids.iter().any(|id| id.contains(word)) || self.names.iter().any(|name| name.contains(word))
    }

    /// Another installed app follows the rule `condition` too (another app of JetBrains).
    fn share_rule(&self, condition: &Condition, conditions: &[Condition]) -> bool {
        self.all_ids.iter().any(|id| applicable(conditions, id).iter().any(|c| c.bundle_id == condition.bundle_id))
    }
}

/// The rules of `conditions` for the app of bundle identifier `id` (in `match_format`): those
/// whose identifier is in it, without the ones whose identifier is in another's. VS Code
/// Insiders (com.microsoft.VSCodeInsiders) followed the rule of VS Code (com.microsoft.VSCode)
/// as well, which left out its own files ("insiders") and selected VS Code's folder.
fn applicable<'c>(conditions: &'c [Condition], id: &str) -> Vec<&'c Condition> {
    let fitting: Vec<&Condition> = conditions.iter().filter(|c| !c.bundle_id.is_empty() && id.contains(c.bundle_id.as_str())).collect();
    fitting
        .iter()
        .filter(|c| !fitting.iter().any(|longer| longer.bundle_id != c.bundle_id && longer.bundle_id.contains(c.bundle_id.as_str())))
        .copied()
        .collect()
}

/// What the rule `condition` says of an item (`item_name` in `match_format`, `own_name` as
/// written).
fn by_condition(condition: &Condition, conditions: &[Condition], item_name: &str, own_name: &str, keys: &Keys, others: &OtherKeys) -> Option<Found> {
    let held: Vec<&String> = condition
        .include
        .iter()
        .filter(|w| holds_word(item_name, own_name, w))
        .chain(condition.named.iter().filter(|w| *w == item_name))
        .collect();
    // A name of the vendor's ("googlekeystone") is another app's of the vendor too, unless it
    // is the app's own ("googlechrome").
    let own = |word: &str| [&keys.bundle_id, &keys.app_name, &keys.bundle_file_name].iter().any(|key| key.contains(word));
    let vendor_shared = |word: &str| !own(word) && condition.hints.iter().any(|h| word.contains(h.as_str()) && others.share_word(h));
    let shared = |word: &str| others.share_word(word) || vendor_shared(word);
    if !held.is_empty() && !others.share_rule(condition, conditions) && !held.iter().all(|w| shared(w)) {
        return Some(Found::Sure);
    }
    (!held.is_empty() || condition.hints.iter().any(|w| holds_word(item_name, own_name, w))).then_some(Found::Guess)
}

/// Words of a rule shorter than this are compared to the start of the words of a name: "logi"
/// of Logi Options+ is in "Logitech" and "LogiOptionsPlus", not in "technologies".
const SHORT_WORD: usize = 5;

/// Whether an item's name holds the word of a rule (`item_name` in `match_format`, `own_name`
/// as written).
fn holds_word(item_name: &str, own_name: &str, word: &str) -> bool {
    if word.is_empty() || !item_name.contains(word) {
        return false;
    }
    word.chars().count() >= SHORT_WORD || words(own_name).iter().any(|w| w.starts_with(word))
}

/// The words of a name: split at what is not a letter or a digit and where the case changes
/// ("CorePersonalization" → core, personalization; "MSOffice" → ms, office).
fn words(name: &str) -> Vec<String> {
    let chars: Vec<char> = name.chars().collect();
    let mut result = Vec::new();
    let mut current = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if !c.is_alphanumeric() {
            if !current.is_empty() {
                result.push(std::mem::take(&mut current));
            }
            continue;
        }
        let previous = i.checked_sub(1).map(|j| chars[j]);
        let next = chars.get(i + 1).copied();
        let new_word = c.is_uppercase()
            && previous.is_some_and(|p| p.is_lowercase() || (p.is_uppercase() && next.is_some_and(char::is_lowercase)));
        if new_word && !current.is_empty() {
            result.push(std::mem::take(&mut current));
        }
        current.push(c);
    }
    if !current.is_empty() {
        result.push(current);
    }
    result.into_iter().map(|w| match_format(&w)).filter(|w| !w.is_empty()).collect()
}

/// True when whole words of `name`, one after the other, make `key`: "Personal" is in
/// "com.apple.PersonalAudio" but not in "CorePersonalization".
fn has_words(name: &str, key: &str) -> bool {
    let words = words(name);
    (0..words.len()).any(|start| {
        let mut joined = String::new();
        words[start..].iter().any(|w| {
            joined.push_str(w);
            joined == key
        })
    })
}

/// What the search found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppFiles {
    /// Sorted; no path lies inside another one.
    pub paths: Vec<String>,
    /// Found by Spotlight only and naming another app (see
    /// `app_protection::is_loose_spotlight_match`): listed, never selected automatically.
    pub loose: Vec<String>,
    /// The other paths, no longer held as loose (`LooseSpotlightMatches::record`).
    pub confirmed: Vec<String>,
    /// Those of `loose` the search itself found on a guess (a name that only holds a part of
    /// the app's, or a word another installed app uses too), told apart from what Spotlight
    /// alone found for the reason shown.
    pub guessed: Vec<String>,
    /// Those of `loose` that are another installed copy of the app, or the app's own files
    /// while such a copy is installed (`AppFileSearch::other_copies`).
    pub of_other_copy: Vec<String>,
}

impl AppFiles {
    /// Those of `loose` that only Spotlight found, by their content or details: other files
    /// than the app's, listed apart from its own.
    pub fn by_spotlight(&self) -> HashSet<&str> {
        let known: HashSet<&String> = self.guessed.iter().chain(&self.of_other_copy).collect();
        self.loose.iter().filter(|p| !known.contains(p)).map(String::as_str).collect()
    }
}

impl AppFileSearch<'_> {
    /// Searches the files of `app`. `spotlight` are the paths the Spotlight query found
    /// (`spotlight_query` gives its terms); `associated` are the files the user tied to the
    /// app (they are listed when they still exist).
    pub fn search(&self, app: &SearchedApp, spotlight: &[String], associated: &[String]) -> AppFiles {
        let keys = Keys::new(app);
        let others = OtherKeys::new(self.other_apps, &keys);
        let mut found = BTreeSet::new();
        let mut guesses = HashSet::new();
        let mut gave_way = HashSet::new();
        if !app.path.contains(".Trash") {
            found.insert(bundle_to_list(&app.path));
        }
        if !app.web_app {
            let mut scan = Scan { app, keys: &keys, others: &others, found: &mut found, guesses: &mut guesses, gave_way: &mut gave_way };
            for location in self.locations {
                let library_root = *location == format!("{}/Library", self.home) || location == "/Library";
                self.search_folder(location, 0, if library_root { 2 } else { 1 }, library_root, &mut scan);
            }
        }
        // Spotlight finds by content, comment or path too: what it alone found is a guess,
        // unless its name is the app's; never another app's item, nor Apple's on a guess.
        let mut spotlight_kept = Vec::new();
        for path in spotlight {
            if found.contains(path) {
                continue;
            }
            let name = paths::last_component(path);
            let item_name = item_name_of(name, std::path::Path::new(path).is_dir());
            if others.owns(&item_name, path, &keys) || self.is_other_bundle(path, &keys) {
                continue;
            }
            let found_as = self.matches(&item_name, path, app, &keys, &others).unwrap_or(Found::Guess);
            if found_as == Found::Guess && is_apple_item(&item_name, &keys) {
                continue;
            }
            if found_as == Found::Guess {
                guesses.insert(paths::standardized(path));
            }
            spotlight_kept.push(path.clone());
        }
        let containers = containers_of(&app.bundle_identifier, self.home);
        self.finish(app, &keys, &others, found, containers, &spotlight_kept, associated, &guesses, &gave_way)
    }

    /// A bundle of another app (another bundle identifier): never listed, never searched into.
    /// A bundle without identifier (a Steam game's shortcut) or another copy of the app is.
    fn is_other_bundle(&self, path: &str, keys: &Keys) -> bool {
        paths::extension(path) == Some("app")
            && bundle_info(path)
                .and_then(|info| info.get("CFBundleIdentifier").and_then(plist::Value::as_string).map(match_format))
                .is_some_and(|id| id != keys.bundle_id)
    }

    fn search_folder(&self, folder: &str, depth: usize, max_depth: usize, library_root: bool, scan: &mut Scan) {
        let Ok(entries) = std::fs::read_dir(folder) else { return };
        let names: Vec<String> = entries.flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
        // Two levels into ~/Library or /Library, inside a folder that is not a standard one
        // (a vendor's folder, or a shared one such as ~/Library/Preferences/ByHost): what to
        // add is decided once every entry of the folder has been seen.
        let in_vendor_folder = library_root
            && depth == 2
            && !crate::protected_folders::LIBRARY_STANDARD_FOLDER_NAMES.contains(&paths::last_component(folder));
        let mut app_entries = BTreeSet::new();
        let mut guessed_entries = HashSet::new();
        let mut named_with_folder = false;
        let mut subfolders = Vec::new();
        for name in &names {
            let path = format!("{}/{name}", folder.trim_end_matches('/'));
            let Ok(metadata) = std::fs::metadata(&path) else { continue };
            let item_name = item_name_of(name, metadata.is_dir());
            // Another app's bundle or item is neither listed nor searched into.
            if self.is_other_bundle(&path, scan.keys) || scan.others.owns(&item_name, &path, scan.keys) {
                continue;
            }
            if in_vendor_folder {
                if !self.is_skipped(&item_name, &path) {
                    let with_folder = self.named_with_folder(folder, &item_name, scan);
                    named_with_folder |= with_folder.is_some();
                    let judged = self.judge(&item_name, &path, scan);
                    if let Some(found_as) = [judged, with_folder].into_iter().flatten().min_by_key(|f| *f != Found::Sure) {
                        app_entries.insert(name.clone());
                        if found_as == Found::Guess {
                            guessed_entries.insert(name.clone());
                        }
                    }
                }
            } else {
                // Already found from another folder of the list: its content is not needed, unless
                // it was a guess: what is the app's for sure may be inside.
                let found = scan.found.contains(&path);
                if found && !scan.guesses.contains(&paths::standardized(&path)) || self.is_skipped(&item_name, &path) {
                    continue;
                }
                if let Some(found_as) = (!found).then(|| self.judge(&item_name, &path, scan)).flatten() {
                    if found_as == Found::Guess {
                        scan.guesses.insert(paths::standardized(&path));
                    }
                    scan.found.insert(path.clone());
                }
            }
            if metadata.is_dir()
                && depth < max_depth
                && !(library_root && depth == 0 && matching::SKIP_DEEP_SEARCH.contains(&name.as_str()))
            {
                subfolders.push(path);
            }
        }
        if in_vendor_folder {
            // The vendor's folder (/Library/Objective-See instead of /Library/Objective-See/LuLu)
            // only when nothing else is in it.
            // The folder is a guess when one of its entries is; an entry listed alone keeps its own.
            let leftovers = app_protection::vendor_folder_leftovers(folder, &names, &app_entries);
            let whole_folder = leftovers.len() == 1 && leftovers[0] == paths::standardized(folder);
            if whole_folder && guessed_entries.is_empty() {
                // Everything in it is the app's for sure: so is the folder, whatever its name.
                scan.guesses.remove(&leftovers[0]);
            } else if !whole_folder && named_with_folder {
                scan.gave_way.insert(paths::standardized(folder));
            }
            for path in leftovers {
                let guess = if whole_folder { !guessed_entries.is_empty() } else { guessed_entries.contains(paths::last_component(&path)) };
                if guess {
                    scan.guesses.insert(paths::standardized(&path));
                }
                scan.found.insert(path);
            }
        }
        for subfolder in subfolders {
            self.search_folder(&subfolder, depth + 1, max_depth, library_root, scan);
        }
    }

    /// The entry of a vendor's folder whose name follows the folder's to name the app: "Chrome"
    /// in "Google" for Google Chrome, "Alpha Pro" in "Acme" for Acme Alpha Pro. The entry only
    /// holds a part of the name: listed, not selected, unless the app's rule gives that name.
    fn named_with_folder(&self, folder: &str, item_name: &str, scan: &Scan) -> Option<Found> {
        let vendor = normalized_or_empty(paths::last_component(folder.trim_end_matches('/')));
        let keys = scan.keys;
        if vendor.is_empty() || item_name.is_empty() || scan.app.web_app {
            return None;
        }
        let full = format!("{vendor}{item_name}");
        if keys.use_bundle_id {
            for condition in applicable(self.conditions, &keys.bundle_id) {
                if condition.excludes(item_name, item_name) {
                    return None;
                }
                let named = condition.include.iter().chain(&condition.named).any(|w| *w == full);
                if named && by_condition(condition, self.conditions, &full, &full, keys, scan.others) == Some(Found::Sure) {
                    return Some(Found::Sure);
                }
            }
        }
        let named = [Some(&keys.app_name), Some(&keys.bundle_file_name), keys.app_name_stripped.as_ref(), Some(&keys.last_two_components)]
            .into_iter()
            .flatten()
            .any(|key| *key == full);
        (named && !scan.others.names.contains(&full)).then_some(Found::Guess)
    }

    /// `matches`, but an item of Apple's (com.apple.…) is never taken on a guess for an app
    /// that is not Apple's: "personal" of dev.personal.Echo took com.apple.PersonalAudio.plist.
    fn judge(&self, item_name: &str, path: &str, scan: &Scan) -> Option<Found> {
        let found_as = self.matches(item_name, path, scan.app, scan.keys, scan.others)?;
        (found_as == Found::Sure || !is_apple_item(item_name, scan.keys)).then_some(found_as)
    }

    /// The items the search never takes (`skip_conditions`).
    fn is_skipped(&self, item_name: &str, path: &str) -> bool {
        self.skip_conditions.iter().any(|skip| {
            skip.skip_paths.iter().any(|p| path.starts_with(p.as_str()))
                || (skip.skip_prefix.iter().any(|p| item_name.starts_with(p.as_str()))
                    && !skip.allow_prefixes.iter().any(|p| item_name.starts_with(p.as_str())))
        })
    }

    /// Whether the item named `item_name` (in `match_format`, without its extension for a
    /// file) belongs to the app, and how sure that is.
    fn matches(&self, item_name: &str, path: &str, app: &SearchedApp, keys: &Keys, others: &OtherKeys) -> Option<Found> {
        let strict = self.sensitivity == Sensitivity::Strict;
        let deep = self.sensitivity == Sensitivity::Deep;
        let name = paths::last_component(path);
        let same_as_app_name = |n: &str| n == keys.app_name || n == keys.app_name_letters;

        // Steam games: shortcut on the Desktop, game folder, manifest.
        let sure = |yes: bool| yes.then_some(Found::Sure);
        if path.contains("/Desktop/") && paths::extension(path) == Some("app") && same_as_app_name(&match_format(paths::deleting_extension(name))) {
            return Some(Found::Sure);
        }
        if app.steam && path.contains("/Library/Application Support/Steam/steamapps/common/") && same_as_app_name(&match_format(name)) {
            return Some(Found::Sure);
        }
        if app.steam
            && path.contains("/Library/Application Support/Steam/steamapps/")
            && name.starts_with("appmanifest_")
            && paths::extension(name) == Some("acf")
        {
            if let (Some(in_file), Some(in_launcher)) = (manifest_game_id(name), keys.steam_game_id.as_deref()) {
                return sure(in_file == in_launcher);
            }
        }

        let equals = |key: &str| !key.is_empty() && item_name == key;
        let contains = |key: &str| !key.is_empty() && item_name.contains(key);
        // Strict: the name itself. Enhanced and Deep also take a name holding it, as a guess.
        let has = |key: &str| {
            if equals(key) {
                Some(Found::Sure)
            } else if !strict && contains(key) {
                Some(Found::Guess)
            } else {
                None
            }
        };

        // An item named after an app group (~/Library/Application Scripts/UBF8T346G9.Office) may
        // be other apps' too: listed without being selected, as the group's folder in
        // ~/Library/Group Containers, unless something below says it is the app's.
        let by_group = keys.app_groups.iter().any(|g| item_name == *g).then_some(Found::Guess);
        if keys.entitlements_exact.iter().any(|e| item_name == *e) {
            return Some(Found::Sure);
        }
        // A program's name only held by the item is a guess: the bundle identifier, checked
        // below, can still make it sure (com.hnc.Discord.plist holds "discord" and the identifier).
        let by_program = keys.entitlements.iter().filter_map(|e| has(e)).min_by_key(|f| *f != Found::Sure);
        if by_program == Some(Found::Sure) {
            return by_program;
        }
        // The item's own name, as written: the words of a rule and the publisher's name are
        // compared to its words ("personal" of dev.personal.Echo is not in "CorePersonalization").
        let own_name = if paths::extension(name).is_some() && !std::path::Path::new(path).is_dir() { paths::deleting_extension(name) } else { name };
        // A name of the app's rule makes the item the app's, unless another installed app has
        // it in its identifier or name, or follows the same rule: the item is then listed
        // without being selected, when nothing below says it is the app's. So is an item that
        // only holds a word other programs use too (`Condition::hints`).
        let mut by_rule = None;
        if keys.use_bundle_id {
            for condition in applicable(self.conditions, &keys.bundle_id) {
                if by_program.is_none() && by_group.is_none() && condition.excludes(item_name, own_name) {
                    return None;
                }
                match by_condition(condition, self.conditions, item_name, own_name, keys, others) {
                    Some(Found::Sure) => return Some(Found::Sure),
                    Some(Found::Guess) => by_rule = Some(Found::Guess),
                    None => {}
                }
            }
        }
        if app.web_app {
            return sure(contains(&keys.bundle_id)).or(by_program).or(by_group);
        }
        if (keys.use_bundle_id && contains(&keys.bundle_id))
            || keys.base_bundle_id.as_deref().is_some_and(contains)
            || keys.nested_bundle_ids.iter().any(|id| contains(id))
        {
            return Some(Found::Sure);
        }
        if by_program.is_some() {
            return by_program;
        }
        let by_name = [Some(&keys.app_name), Some(&keys.bundle_file_name), Some(&keys.app_name_letters), keys.app_name_stripped.as_ref()]
            .into_iter()
            .flatten()
            .filter_map(|key| has(key))
            .min_by_key(|f| *f != Found::Sure);
        if by_name == Some(Found::Sure) || by_rule.is_none() && by_name.is_some() {
            return by_name;
        }
        if by_rule.is_some() || by_group.is_some() {
            return by_rule.or(by_group);
        }
        let guessed = (!strict && contains(&keys.last_two_components))
            || (deep && keys.company.as_deref().is_some_and(|c| !self.is_user_name(c) && has_words(own_name, c)))
            || (deep && keys.team.as_deref().is_some_and(contains));
        guessed.then_some(Found::Guess)
    }

    fn is_user_name(&self, formatted: &str) -> bool {
        self.user_names.iter().any(|n| {
            let n = crate::orphan_matching::normalized(n);
            !n.is_empty() && n == formatted
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn finish(
        &self,
        app: &SearchedApp,
        keys: &Keys,
        others: &OtherKeys,
        found: BTreeSet<String>,
        containers: Vec<String>,
        spotlight: &[String],
        associated: &[String],
        guesses: &HashSet<String>,
        gave_way: &HashSet<String>,
    ) -> AppFiles {
        // The folders of the app's rule. While another installed app follows the same rule
        // (another app of JetBrains), such a folder is theirs too: only what is named after
        // the app in it is taken.
        let rules = applicable(self.conditions, &match_format(&app.bundle_identifier));
        let mut included: Vec<String> = Vec::new();
        for rule in &rules {
            if others.share_rule(rule, self.conditions) {
                included.extend(rule.include_force.iter().flat_map(|folder| entries_named_after(folder, keys, others)));
            } else {
                included.extend(rule.include_force.iter().cloned());
            }
        }
        let excluded: HashSet<String> = rules.iter().flat_map(|c| &c.exclude_force).map(|p| paths::standardized(p)).collect();
        let spotlight_only: Vec<&String> = spotlight.iter().filter(|p| !found.contains(*p)).collect();
        let exclusions: Vec<String> =
            self.excluded_paths.iter().map(|p| match_format(p)).filter(|p| !p.is_empty()).collect();

        let mut all: Vec<String> = found
            .iter()
            .chain(&containers)
            .chain(&included)
            .chain(spotlight_only.iter().copied())
            .map(|p| paths::standardized(p))
            .filter(|p| !excluded.contains(p))
            .filter(|p| {
                let normalized = match_format(p);
                !exclusions.iter().any(|e| normalized.contains(e.as_str()))
            })
            // Paths the deletion would refuse (shared folders, Apple's package receipts…).
            .filter(|p| !app_protection::is_protected_folder(p, self.home, self.app_folders))
            .collect();
        all.sort();
        all.dedup();
        let also_found: HashSet<String> = containers.iter().chain(&included).map(|p| paths::standardized(p)).collect();
        let loose: HashSet<String> = spotlight_only
            .iter()
            .map(|p| paths::standardized(p))
            .filter(|p| {
                !also_found.contains(p)
                    && app_protection::is_loose_spotlight_match(p, &app.app_name, &app.bundle_identifier, self.home)
            })
            .chain(guesses.iter().filter(|p| !also_found.contains(*p)).cloned())
            .collect();

        // A folder found on a guess does not stand for what is the app's for sure inside it:
        // the folder leaves the list, its sure content stays (and stays selected). It stands for
        // the rest, never selected either: the 490 files that Spotlight found in the folder of
        // the app's sources made as many lines. A vendor's folder that holds other things too
        // leaves the list for the entry named after the app.
        let is_guess = |p: &String| guesses.contains(p) && !also_found.contains(p);
        let bundle = paths::standardized(&bundle_to_list(&app.path));
        let is_selected = |p: &String| *p == bundle || !loose.contains(p) && !app_protection::is_user_content_path(p, self.home);
        let guessed_over_sure: HashSet<String> = all
            .iter()
            .filter(|p| is_guess(p))
            .filter(|p| {
                let inside = format!("{p}/");
                all.iter().any(|q| q.starts_with(&inside) && (gave_way.contains(*p) || is_selected(q)))
            })
            .cloned()
            .collect();
        all.retain(|p| !guessed_over_sure.contains(p));
        let mut paths = outermost(all);

        for file in associated {
            if !paths.contains(file) && std::path::Path::new(file).exists() {
                paths.push(file.clone());
            }
        }
        if paths.len() == 1 && paths[0].contains(".Trash") {
            paths.clear();
        }
        let scanned: HashSet<String> = found.iter().map(|p| paths::standardized(p)).collect();
        let guessed: Vec<String> = paths.iter().filter(|p| loose.contains(*p) && guesses.contains(*p) && scanned.contains(*p)).cloned().collect();
        // Another copy of the app is installed: what the app uses is still in use. Everything
        // stays listed, but only the app asked for is selected (never the other copy, whatever
        // its file name). What was already loose for another reason keeps that reason.
        let mut loose = loose;
        let mut of_other_copy = Vec::new();
        if !self.other_copies.is_empty() {
            let own = [paths::standardized(&app.path), paths::standardized(&bundle_to_list(&app.path))];
            let copies: Vec<String> = self.other_copies.iter().map(|p| paths::standardized(p)).collect();
            for path in &paths {
                if !own.contains(path) && (loose.insert(path.clone()) || copies.contains(path)) {
                    of_other_copy.push(path.clone());
                }
            }
        }
        let (loose, confirmed): (Vec<String>, Vec<String>) = paths.iter().cloned().partition(|p| loose.contains(p));
        AppFiles { paths, loose, confirmed, guessed, of_other_copy }
    }
}

/// What the search walks through, for one app.
struct Scan<'s> {
    app: &'s SearchedApp,
    keys: &'s Keys,
    others: &'s OtherKeys,
    found: &'s mut BTreeSet<String>,
    /// Standardized paths found on a guess only.
    guesses: &'s mut HashSet<String>,
    /// Vendors' folders that hold an entry named after the app among other things: when found
    /// on a guess, that entry is listed in their place.
    gave_way: &'s mut HashSet<String>,
}

/// The entries of `folder` named after the app, a version aside ("PyCharm2024.1" for PyCharm),
/// and that are not another installed app's.
fn entries_named_after(folder: &str, keys: &Keys, others: &OtherKeys) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let names = [Some(&keys.app_name), Some(&keys.bundle_file_name), keys.app_name_stripped.as_ref()];
    let mut found: Vec<String> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let path = format!("{}/{name}", folder.trim_end_matches('/'));
            let item_name = item_name_of(&name, entry.file_type().is_ok_and(|t| t.is_dir()));
            let named = names.iter().flatten().any(|key| {
                key.chars().count() >= 3 && item_name.strip_prefix(key.as_str()).is_some_and(|rest| rest.chars().all(|c| c.is_ascii_digit()))
            });
            (named && !others.owns(&item_name, &path, keys)).then_some(path)
        })
        .collect();
    found.sort();
    found
}

/// An item's name as the keys are compared to it: in `match_format`, without the extension of
/// a file.
fn item_name_of(name: &str, is_dir: bool) -> String {
    if is_dir || paths::extension(name).is_none() {
        match_format(name)
    } else {
        match_format(paths::deleting_extension(name))
    }
}

/// An item of Apple's (com.apple.…), for an app that is not Apple's.
fn is_apple_item(item_name: &str, keys: &Keys) -> bool {
    item_name.starts_with("comapple") && !keys.bundle_id.starts_with("comapple")
}

/// The path of an app to list: for an iOS app on a Mac (…/Container.app/Wrapper/App.app),
/// the outer bundle. (The Swift code went up two folders whenever "Wrapper" stood anywhere in
/// the path, "/Applications/WrapperTool.app" included.)
fn bundle_to_list(app_path: &str) -> String {
    let parent = app_path.trim_end_matches('/').rsplit_once('/').map_or("", |(p, _)| p);
    if paths::last_component(parent) == "Wrapper" {
        parent.rsplit_once('/').map_or_else(|| app_path.to_string(), |(outer, _)| outer.to_string())
    } else {
        app_path.to_string()
    }
}

/// Sorted paths without those that lie inside another one of the list.
fn outermost(sorted: Vec<String>) -> Vec<String> {
    let mut kept: HashSet<String> = HashSet::new();
    let mut result = Vec::new();
    for path in sorted {
        let inside_kept = path.match_indices('/').skip(1).any(|(i, _)| kept.contains(&path[..i]))
            || (path != "/" && kept.contains("/"));
        if !inside_kept {
            kept.insert(path.clone());
            result.push(path);
        }
    }
    result
}

/// The app's containers: its Group Container named after its bundle identifier, and the
/// folders of ~/Library/Containers named by a UUID whose metadata names the app. The paths
/// are only looked at, never created.
pub fn containers_of(bundle_identifier: &str, home: &str) -> Vec<String> {
    let mut found = Vec::new();
    if bundle_identifier.is_empty() {
        return found;
    }
    let group = format!("{home}/Library/Group Containers/{bundle_identifier}");
    if std::path::Path::new(&group).exists() {
        found.push(group);
    }
    let folder = format!("{home}/Library/Containers");
    let Ok(entries) = std::fs::read_dir(&folder) else { return found };
    for entry in entries.flatten() {
        let Ok(name) = entry.file_name().into_string() else { continue };
        if name.starts_with('.') || !is_dashed_uuid(&name) {
            continue;
        }
        let metadata = format!("{folder}/{name}/.com.apple.containermanagerd.metadata.plist");
        let owner = plist::Value::from_file(&metadata).ok().and_then(|v| {
            v.as_dictionary()?.get("MCMMetadataIdentifier")?.as_string().map(str::to_string)
        });
        if owner.as_deref() == Some(bundle_identifier) {
            found.push(format!("{folder}/{name}"));
        }
    }
    found
}

/// 8-4-4-4-12 hexadecimal digits.
fn is_dashed_uuid(name: &str) -> bool {
    let parts: Vec<&str> = name.split('-').collect();
    parts.len() == 5
        && parts.iter().zip([8, 4, 4, 4, 12]).all(|(p, n)| p.len() == n && p.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// What the Spotlight query asks, for each sensitivity (the predicates of the Swift app).
/// Strict: the display name is the app's name or bundle identifier. Enhanced: the display
/// name contains the name, or the path the bundle identifier. Deep: the name or bundle identifier in
/// the name, path, comment or copyright or as the creator, the name in the encoding apps, the text
/// content when it is searched, and every word of the name in the name or path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpotlightQuery {
    Strict { app_name: String, bundle_identifier: String },
    Enhanced { app_name: String, bundle_identifier: String },
    Deep { app_name: String, bundle_identifier: String, text_content: bool, name_parts: Vec<String> },
}

pub fn spotlight_query(app: &SearchedApp, sensitivity: Sensitivity, search_text_content: bool) -> SpotlightQuery {
    let app_name = app.app_name.clone();
    let bundle_identifier = app.bundle_identifier.clone();
    match sensitivity {
        Sensitivity::Strict => SpotlightQuery::Strict { app_name, bundle_identifier },
        Sensitivity::Enhanced => SpotlightQuery::Enhanced { app_name, bundle_identifier },
        Sensitivity::Deep => SpotlightQuery::Deep {
            name_parts: app_name.split(' ').filter(|p| !p.is_empty()).map(String::from).collect(),
            app_name,
            bundle_identifier,
            text_content: search_text_content,
        },
    }
}

impl SpotlightQuery {
    /// The query in the syntax of `MDQueryCreate`, case and accents ignored (`cd`), the same
    /// conditions as the Swift app's predicates.
    pub fn text(&self) -> String {
        let equals = |attribute: &str, value: &str| format!("{attribute} == \"{}\"cd", escape(value));
        let contains = |attribute: &str, value: &str| format!("{attribute} == \"*{}*\"cd", escape(value));
        let either = |a: String, b: String| format!("({a} || {b})");
        match self {
            SpotlightQuery::Strict { app_name, bundle_identifier } => {
                format!("{} || {}", equals("kMDItemDisplayName", app_name), equals("kMDItemDisplayName", bundle_identifier))
            }
            SpotlightQuery::Enhanced { app_name, bundle_identifier } => {
                format!("{} || {}", contains("kMDItemDisplayName", app_name), contains("kMDItemPath", bundle_identifier))
            }
            SpotlightQuery::Deep { app_name, bundle_identifier, text_content, name_parts } => {
                let both = |attribute: &str| either(contains(attribute, app_name), contains(attribute, bundle_identifier));
                let mut parts = vec![
                    both("kMDItemDisplayName"),
                    both("kMDItemPath"),
                    both("kMDItemComment"),
                    either(equals("kMDItemCreator", app_name), equals("kMDItemCreator", bundle_identifier)),
                    both("kMDItemCopyright"),
                    contains("kMDItemEncodingApplications", app_name),
                ];
                if *text_content {
                    parts.push(both("kMDItemTextContent"));
                }
                if name_parts.len() > 1 {
                    let all: Vec<String> = name_parts
                        .iter()
                        .map(|p| either(contains("kMDItemDisplayName", p), contains("kMDItemPath", p)))
                        .collect();
                    parts.push(format!("({})", all.join(" && ")));
                } else {
                    parts.push(contains("kMDItemDisplayName", app_name));
                }
                parts.join(" || ")
            }
        }
    }
}

/// A value of a Spotlight query: `\`, `"` and the wildcard `*` are taken as they are.
fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        if matches!(c, '\\' | '"' | '*') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// At most this many Spotlight results are kept.
pub const SPOTLIGHT_RESULT_LIMIT: usize = 500;

/// The Spotlight results kept: in Strict, those whose own name is the app's name or bundle
/// identifier (in `match_format`); at most `SPOTLIGHT_RESULT_LIMIT`, the least deep first: the
/// order of Spotlight changes from one search to the next, and with it the files kept. A folder
/// comes before what is in it, which it then stands for in the list.
pub fn spotlight_results(results: Vec<String>, app: &SearchedApp, sensitivity: Sensitivity) -> Vec<String> {
    let mut results = results;
    if sensitivity == Sensitivity::Strict {
        let name = match_format(&app.app_name);
        let id = match_format(&app.bundle_identifier);
        results.retain(|p| {
            let own = match_format(paths::last_component(p));
            own == name || own == id
        });
    }
    results.sort_by_cached_key(|p| (p.matches('/').count(), p.clone()));
    results.truncate(SPOTLIGHT_RESULT_LIMIT);
    results
}

#[cfg(test)]
#[path = "app_files_tests.rs"]
mod tests;
