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
    team: Option<String>,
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
            team: app.team_identifier.as_deref().map(match_format),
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
}

impl AppFileSearch<'_> {
    /// Searches the files of `app`. `spotlight` are the paths the Spotlight query found
    /// (`spotlight_query` gives its terms); `associated` are the files the user tied to the
    /// app (they are listed when they still exist).
    pub fn search(&self, app: &SearchedApp, spotlight: &[String], associated: &[String]) -> AppFiles {
        let keys = Keys::new(app);
        let mut found = BTreeSet::new();
        if !app.path.contains(".Trash") {
            found.insert(bundle_to_list(&app.path));
        }
        if !app.web_app {
            for location in self.locations {
                let library_root = *location == format!("{}/Library", self.home) || location == "/Library";
                self.search_folder(location, 0, if library_root { 2 } else { 1 }, library_root, app, &keys, &mut found);
            }
        }
        let containers = containers_of(&app.bundle_identifier, self.home);
        self.finish(app, found, containers, spotlight, associated)
    }

    #[allow(clippy::too_many_arguments)]
    fn search_folder(
        &self,
        folder: &str,
        depth: usize,
        max_depth: usize,
        library_root: bool,
        app: &SearchedApp,
        keys: &Keys,
        found: &mut BTreeSet<String>,
    ) {
        let Ok(entries) = std::fs::read_dir(folder) else { return };
        let names: Vec<String> = entries.flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
        // Two levels into ~/Library or /Library, inside a folder that is not a standard one
        // (a vendor's folder, or a shared one such as ~/Library/Preferences/ByHost): what to
        // add is decided once every entry of the folder has been seen.
        let in_vendor_folder = library_root
            && depth == 2
            && !crate::protected_folders::LIBRARY_STANDARD_FOLDER_NAMES.contains(&paths::last_component(folder));
        let mut app_entries = BTreeSet::new();
        let mut subfolders = Vec::new();
        for name in &names {
            let path = format!("{}/{name}", folder.trim_end_matches('/'));
            let Ok(metadata) = std::fs::metadata(&path) else { continue };
            let item_name = if metadata.is_dir() || paths::extension(name).is_none() {
                match_format(name)
            } else {
                match_format(paths::deleting_extension(name))
            };
            if in_vendor_folder {
                if !self.is_skipped(&item_name, &path) && self.matches(&item_name, &path, app, keys) {
                    app_entries.insert(name.clone());
                }
            } else {
                // Already found from another folder of the list: its content is not needed.
                if found.contains(&path) || self.is_skipped(&item_name, &path) {
                    continue;
                }
                if self.matches(&item_name, &path, app, keys) {
                    found.insert(path.clone());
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
            found.extend(app_protection::vendor_folder_leftovers(folder, &names, &app_entries));
        }
        for subfolder in subfolders {
            self.search_folder(&subfolder, depth + 1, max_depth, library_root, app, keys, found);
        }
    }

    /// The items the search never takes (`skip_conditions`).
    fn is_skipped(&self, item_name: &str, path: &str) -> bool {
        self.skip_conditions.iter().any(|skip| {
            skip.skip_paths.iter().any(|p| path.starts_with(p.as_str()))
                || (skip.skip_prefix.iter().any(|p| item_name.starts_with(p.as_str()))
                    && !skip.allow_prefixes.iter().any(|p| item_name.starts_with(p.as_str())))
        })
    }

    /// True when the item named `item_name` (in `match_format`, without its extension for a
    /// file) belongs to the app.
    fn matches(&self, item_name: &str, path: &str, app: &SearchedApp, keys: &Keys) -> bool {
        let strict = self.sensitivity == Sensitivity::Strict;
        let deep = self.sensitivity == Sensitivity::Deep;
        let name = paths::last_component(path);
        let same_as_app_name = |n: &str| n == keys.app_name || n == keys.app_name_letters;

        // Steam games: shortcut on the Desktop, game folder, manifest.
        if path.contains("/Desktop/") && paths::extension(path) == Some("app") && same_as_app_name(&match_format(paths::deleting_extension(name))) {
            return true;
        }
        if app.steam && path.contains("/Library/Application Support/Steam/steamapps/common/") && same_as_app_name(&match_format(name)) {
            return true;
        }
        if app.steam
            && path.contains("/Library/Application Support/Steam/steamapps/")
            && name.starts_with("appmanifest_")
            && paths::extension(name) == Some("acf")
        {
            if let (Some(in_file), Some(in_launcher)) = (manifest_game_id(name), keys.steam_game_id.as_deref()) {
                return in_file == in_launcher;
            }
        }

        let has = |key: &str| !key.is_empty() && if strict { item_name == key } else { item_name.contains(key) };
        let contains = |key: &str| !key.is_empty() && item_name.contains(key);

        if keys.entitlements.iter().any(|e| has(e)) || keys.entitlements_exact.iter().any(|e| item_name == *e) {
            return true;
        }
        for condition in self.conditions {
            if keys.use_bundle_id && keys.bundle_id.contains(condition.bundle_id.as_str()) {
                if condition.exclude.iter().any(|w| item_name.contains(w.as_str())) {
                    return false;
                }
                if condition.include.iter().any(|w| item_name.contains(w.as_str())) {
                    return true;
                }
            }
        }
        if app.web_app {
            return contains(&keys.bundle_id);
        }
        (keys.use_bundle_id && contains(&keys.bundle_id))
            || has(&keys.app_name)
            || has(&keys.bundle_file_name)
            || has(&keys.app_name_letters)
            || (!strict && contains(&keys.last_two_components))
            || (deep && keys.company.as_deref().is_some_and(|c| !self.is_user_name(c) && contains(c)))
            || (deep && keys.team.as_deref().is_some_and(contains))
            || keys.base_bundle_id.as_deref().is_some_and(contains)
            || (!strict && keys.app_name_stripped.as_deref().is_some_and(contains))
    }

    fn is_user_name(&self, formatted: &str) -> bool {
        self.user_names.iter().any(|n| {
            let n = crate::orphan_matching::normalized(n);
            !n.is_empty() && n == formatted
        })
    }

    fn finish(
        &self,
        app: &SearchedApp,
        found: BTreeSet<String>,
        containers: Vec<String>,
        spotlight: &[String],
        associated: &[String],
    ) -> AppFiles {
        let forced = |include: bool| -> Vec<String> {
            let id = match_format(&app.bundle_identifier);
            self.conditions
                .iter()
                .filter(|c| id.contains(c.bundle_id.as_str()))
                .flat_map(|c| if include { c.include_force.clone() } else { c.exclude_force.clone() })
                .collect()
        };
        let included = forced(true);
        let excluded: HashSet<String> = forced(false).iter().map(|p| paths::standardized(p)).collect();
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
        let mut paths = outermost(all);

        let also_found: HashSet<String> = containers.iter().chain(&included).map(|p| paths::standardized(p)).collect();
        let loose: HashSet<String> = spotlight_only
            .iter()
            .map(|p| paths::standardized(p))
            .filter(|p| {
                !also_found.contains(p)
                    && app_protection::is_loose_spotlight_match(p, &app.app_name, &app.bundle_identifier, self.home)
            })
            .collect();

        for file in associated {
            if !paths.contains(file) && std::path::Path::new(file).exists() {
                paths.push(file.clone());
            }
        }
        if paths.len() == 1 && paths[0].contains(".Trash") {
            paths.clear();
        }
        let (loose, confirmed): (Vec<String>, Vec<String>) = paths.iter().cloned().partition(|p| loose.contains(p));
        AppFiles { paths, loose, confirmed }
    }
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
/// identifier (in `match_format`); at most `SPOTLIGHT_RESULT_LIMIT`.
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
    results.truncate(SPOTLIGHT_RESULT_LIMIT);
    results
}

#[cfg(test)]
#[path = "app_files_tests.rs"]
mod tests;
