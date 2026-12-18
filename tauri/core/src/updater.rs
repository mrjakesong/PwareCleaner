//! The updates of the apps (port of the rules of Logic/AppsUpdater: Models.swift,
//! UpdaterSettings.swift, UpdateManager.swift, HomebrewUpdateChecker.swift,
//! AppStoreUpdateChecker.swift, HomebrewAdoption.swift, of `AppCategoryDetector` and
//! `getCaskInfo` in AppInfoFetch.swift and Logic.swift, and of the text rules of
//! Views/AppsUpdaterView/UpdateDetailView.swift). Sparkle and the App Store downloads stay in
//! Swift (tauri/native/UpdaterBridge); everything that decides what is shown is here.
//!
//! Differences with the Swift app:
//! - an app whose version was skipped is still checked: the Swift app left every ignored app
//!   out of the check, so a skipped version hid the app for good, newer versions included;
//! - "Update All" selects only the apps that can be updated (the Swift test let the
//!   unsupported and current apps through);
//! - the release notes are rebuilt from an allow-list of tags before they are shown (they come
//!   from the apps' servers).

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::matching::match_format;
use crate::version::Version;

/// `UpdateSource`, with the raw values the Swift app saves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub enum Source {
    #[serde(rename = "App Store")]
    AppStore,
    Homebrew,
    Sparkle,
    Unsupported,
    Current,
}

impl Source {
    pub fn raw(self) -> &'static str {
        match self {
            Source::Homebrew => "Homebrew",
            Source::AppStore => "App Store",
            Source::Sparkle => "Sparkle",
            Source::Unsupported => "Unsupported",
            Source::Current => "Current",
        }
    }

    pub fn from_raw(raw: &str) -> Option<Source> {
        [Source::Homebrew, Source::AppStore, Source::Sparkle, Source::Unsupported, Source::Current].into_iter().find(|s| s.raw() == raw)
    }

    /// Whether the page can update an app of this source.
    pub fn is_updatable(self) -> bool {
        matches!(self, Source::Homebrew | Source::AppStore | Source::Sparkle)
    }
}

// MARK: - Settings

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomebrewSettings {
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default = "yes")]
    pub show_auto_updates: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SparkleSettings {
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default = "yes")]
    pub include_pre_releases: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppStoreSettings {
    #[serde(default = "yes")]
    pub enabled: bool,
}

/// `UpdaterSourcesSettings` (settings.updater.sources, Data holding JSON).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourcesSettings {
    #[serde(default = "HomebrewSettings::new")]
    pub homebrew: HomebrewSettings,
    #[serde(default = "SparkleSettings::new")]
    pub sparkle: SparkleSettings,
    #[serde(default = "AppStoreSettings::new")]
    pub app_store: AppStoreSettings,
}

impl HomebrewSettings {
    fn new() -> Self {
        HomebrewSettings { enabled: true, show_auto_updates: true }
    }
}
impl SparkleSettings {
    fn new() -> Self {
        SparkleSettings { enabled: true, include_pre_releases: true }
    }
}
impl AppStoreSettings {
    fn new() -> Self {
        AppStoreSettings { enabled: true }
    }
}

impl Default for SourcesSettings {
    fn default() -> Self {
        SourcesSettings { homebrew: HomebrewSettings::new(), sparkle: SparkleSettings::new(), app_store: AppStoreSettings::new() }
    }
}

impl SourcesSettings {
    /// `decode(from:)`: the defaults when the data cannot be read, as in Swift.
    pub fn decode(json: &[u8]) -> Self {
        serde_json::from_slice(json).unwrap_or_default()
    }
}

/// `UpdaterDisplaySettings` (settings.updater.display).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplaySettings {
    #[serde(default = "yes")]
    pub show_unsupported: bool,
    #[serde(default = "yes")]
    pub show_current: bool,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        DisplaySettings { show_unsupported: true, show_current: true }
    }
}

impl DisplaySettings {
    pub fn decode(json: &[u8]) -> Self {
        serde_json::from_slice(json).unwrap_or_default()
    }
}

// MARK: - Hidden and skipped apps

/// `ignoredApps` (settings.updater.ignoredAppsData): bundle identifier → source → skipped
/// version, or null when the app is hidden whatever its version.
pub type Ignored = BTreeMap<String, BTreeMap<String, Option<String>>>;

pub fn decode_ignored(json: &[u8]) -> Ignored {
    serde_json::from_slice(json).unwrap_or_default()
}

/// `migrateHiddenAppsIfNeeded`: the older `hiddenAppsData` (bundle identifier → source)
/// becomes apps hidden for good, when nothing is ignored yet.
pub fn migrate_hidden(hidden_json: &[u8], ignored: &Ignored) -> Option<Ignored> {
    if hidden_json.is_empty() || !ignored.is_empty() {
        return None;
    }
    let hidden: BTreeMap<String, String> = serde_json::from_slice(hidden_json).ok()?;
    Some(hidden.into_iter().filter(|(_, s)| Source::from_raw(s).is_some()).map(|(id, s)| (id, BTreeMap::from([(s, None)]))).collect())
}

/// How an app found by a check is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Visibility {
    Visible,
    /// Hidden for good.
    Hidden,
    /// This version was skipped.
    Skipped(String),
}

/// `processSourceResults`: hidden for good, this version skipped, or shown (a newer version
/// than the skipped one is shown).
pub fn visibility(ignored: &Ignored, bundle_identifier: &str, source: Source, available: Option<&str>) -> Visibility {
    match ignored.get(bundle_identifier).and_then(|sources| sources.get(source.raw())) {
        None => Visibility::Visible,
        Some(None) => Visibility::Hidden,
        Some(Some(version)) if Some(version.as_str()) == available => Visibility::Skipped(version.clone()),
        Some(Some(_)) => Visibility::Visible,
    }
}

/// `hideApp`: hidden for good (`skip` None) or this version skipped.
pub fn hide(ignored: &mut Ignored, bundle_identifier: &str, source: Source, skip: Option<String>) {
    ignored.entry(bundle_identifier.to_string()).or_default().insert(source.raw().to_string(), skip);
}

/// `unhideApp`.
pub fn unhide(ignored: &mut Ignored, bundle_identifier: &str, source: Source) {
    if let Some(sources) = ignored.get_mut(bundle_identifier) {
        sources.remove(source.raw());
        if sources.is_empty() {
            ignored.remove(bundle_identifier);
        }
    }
}

/// The source an app hidden from the "Hidden" menu is filed under (`UpdaterHiddenAppsSection`).
pub fn manual_hide_source(has_sparkle: bool, cask: bool, app_store: bool) -> Source {
    if has_sparkle {
        Source::Sparkle
    } else if cask {
        Source::Homebrew
    } else if app_store {
        Source::AppStore
    } else {
        Source::Unsupported
    }
}

// MARK: - What an app is

/// `AppCategoryDetector.checkForSparkle`: a Sparkle key in Info.plist, SetApp's apps aside
/// (they use Sparkle but SetApp updates them).
pub fn has_sparkle(info: &plist::Dictionary) -> bool {
    let keys = ["SUFeedURL", "SUFeedUrl", "SUPublicEDKey", "SUPublicDSAKeyFile", "SUEnableAutomaticChecks"];
    let found = keys.iter().any(|k| info.contains_key(k));
    let setapp = info.get("CFBundleIdentifier").and_then(|v| v.as_string()).is_some_and(|id| id.ends_with("-setapp"));
    found && !setapp
}

/// `SparkleUpdateChecker.feedURL`: SUFeedURL (quotes around it taken away), else DevMate's
/// address for an app with DevMateKit.
pub fn feed_url(info: &plist::Dictionary, frameworks: &[String]) -> Option<String> {
    if let Some(url) = info.get("SUFeedURL").and_then(|v| v.as_string()) {
        let url = url.trim_matches(|c| c == '\'' || c == '"');
        if !url.is_empty() {
            return Some(url.to_string());
        }
    }
    let identifier = info.get("CFBundleIdentifier").and_then(|v| v.as_string())?;
    frameworks.iter().any(|f| f.contains("DevMateKit")).then(|| format!("https://updates.devmate.com/{identifier}.xml"))
}

/// `checkForAppStore`: an iOS app with its iTunesMetadata.plist, or a Mac app with its App
/// Store receipt. `path` is the app's bundle (for an iOS app, the outer one or the inner one).
pub fn is_app_store(path: &str, wrapped: bool, exists: &dyn Fn(&str) -> bool) -> bool {
    if wrapped {
        let outer = if exists(&format!("{path}/Wrapper")) {
            path.to_string()
        } else {
            let parent = |p: &str| p.rsplit_once('/').map_or(String::new(), |(f, _)| f.to_string());
            parent(&parent(path))
        };
        if exists(&format!("{outer}/Wrapper/iTunesMetadata.plist")) {
            return true;
        }
    }
    exists(&format!("{path}/Contents/_MASReceipt/receipt"))
}

/// A cask of the Caskroom (`CaskMetadata`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaskInfo {
    pub name: String,
    pub auto_updates: Option<bool>,
}

/// `buildCaskLookupTable`: from the JSON files of the installed casks
/// (Caskroom/*/.metadata/*/*/Casks/*.json), their apps' names and their own names, lowercased.
pub fn add_to_cask_table(table: &mut HashMap<String, CaskInfo>, json: &Value) {
    let Some(name) = json["full_token"].as_str() else { return };
    let info = CaskInfo { name: name.to_string(), auto_updates: json["auto_updates"].as_bool() };
    let Some(artifacts) = json["artifacts"].as_array() else { return };
    for artifact in artifacts {
        for app in artifact["app"].as_array().into_iter().flatten() {
            let target = app.as_str().or_else(|| app["target"].as_str());
            if let Some(target) = target {
                let file = target.rsplit('/').next().unwrap_or(target);
                table.insert(file.replace(".app", "").to_lowercase(), info.clone());
            }
        }
    }
    for display in json["name"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        table.insert(display.to_lowercase(), info.clone());
    }
}

/// `getCaskInfo`: by the app's name, then the name of its bundle, then its bundle identifier.
pub fn lookup_cask<'a>(table: &'a HashMap<String, CaskInfo>, app_name: &str, path: &str, bundle_identifier: &str) -> Option<&'a CaskInfo> {
    let file = path.rsplit('/').next().unwrap_or(path).replace(".app", "").to_lowercase();
    table
        .get(&app_name.to_lowercase())
        .or_else(|| table.get(&file))
        .or_else(|| (!bundle_identifier.is_empty()).then(|| table.get(&bundle_identifier.to_lowercase())).flatten())
}

// MARK: - Checks

/// What the page knows of an app for the checks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdaterApp {
    pub path: String,
    pub bundle_identifier: String,
    pub app_name: String,
    pub version: String,
    pub build_number: Option<String>,
    pub web_app: bool,
    pub wrapped: bool,
    pub cask: Option<String>,
    pub auto_updates: Option<bool>,
    pub has_sparkle: bool,
    pub is_app_store: bool,
    pub adam_id: Option<u64>,
}

/// An app found by a check (`UpdateableApp`, without what the window keeps).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    pub app: UpdaterApp,
    pub source: Source,
    pub available_version: Option<String>,
    pub available_build: Option<String>,
    pub adam_id: Option<u64>,
    pub app_store_url: Option<String>,
    pub release_title: Option<String>,
    pub release_description: Option<String>,
    pub release_notes_link: Option<String>,
    pub release_date: Option<String>,
    pub is_pre_release: bool,
    pub is_ios_app: bool,
    pub found_in_region: Option<String>,
    /// Sparkle: the update found, kept by the Swift side for the installation.
    pub sparkle_token: Option<String>,
    /// Selected for "Update All" (`isSelectedForUpdate`).
    pub selected: bool,
}

impl Update {
    pub fn plain(app: UpdaterApp, source: Source, available_version: Option<String>) -> Update {
        Update {
            app,
            source,
            available_version,
            available_build: None,
            adam_id: None,
            app_store_url: None,
            release_title: None,
            release_description: None,
            release_notes_link: None,
            release_date: None,
            is_pre_release: false,
            is_ios_app: false,
            found_in_region: None,
            sparkle_token: None,
            selected: false,
        }
    }
}

/// `HomebrewUpdateChecker`: the casks that brew finds outdated, whose app's own version is
/// older than the available one (`outdated`: cask → available version). Apps updating
/// themselves are left out unless asked.
pub fn homebrew_updates(apps: &[UpdaterApp], outdated: &HashMap<String, String>, show_auto_updates: bool) -> Vec<Update> {
    apps.iter()
        .filter(|app| app.cask.as_deref().is_some_and(|c| !c.is_empty()))
        .filter(|app| show_auto_updates || app.auto_updates != Some(true))
        .filter_map(|app| {
            let available = outdated.get(app.cask.as_deref()?)?;
            let installed = Version::of(&crate::brew::strip_revision(&app.version));
            let newer = Version::of(&crate::brew::strip_revision(available));
            (!installed.is_empty() && !newer.is_empty() && newer.is_newer_than(&installed)).then(|| {
                let mut update = Update::plain(app.clone(), Source::Homebrew, Some(available.clone()));
                update.selected = true;
                update
            })
        })
        .collect()
}

/// What the App Store says of an app (iTunes lookup).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreInfo {
    pub adam_id: u64,
    pub version: String,
    pub url: String,
    pub release_notes: Option<String>,
    pub release_date: Option<String>,
}

/// The lookup address: by `id` (adamID) or `bundleId`, in a region, for Mac apps
/// ("desktopSoftware") or iOS apps on the Mac ("macSoftware").
pub fn lookup_url(key: &str, value: &str, region: &str, ios: bool) -> String {
    let encode = |text: &str| {
        text.bytes()
            .map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
            .collect::<String>()
    };
    let entity = if ios { "macSoftware" } else { "desktopSoftware" };
    format!("https://itunes.apple.com/lookup?{key}={}&country={}&limit=1&entity={entity}", encode(value), encode(region))
}

/// The first result of a lookup (`fetchAppStoreInfo`).
pub fn parse_lookup(json: &Value) -> Option<StoreInfo> {
    if json["resultCount"].as_u64().unwrap_or(0) == 0 {
        return None;
    }
    let first = json["results"].as_array()?.first()?;
    Some(StoreInfo {
        adam_id: first["trackId"].as_u64()?,
        version: first["version"].as_str()?.to_string(),
        url: first["trackViewUrl"].as_str()?.to_string(),
        release_notes: first["releaseNotes"].as_str().map(str::to_string),
        release_date: first["currentVersionReleaseDate"].as_str().map(str::to_string),
    })
}

/// The regions tried after the Mac's own (`fallbackRegions`).
pub const FALLBACK_REGIONS: [&str; 6] = ["CN", "US", "HK", "JP", "KR", "SG"];

/// `checkSingleApp` of the App Store: an update when the Store's version is newer.
pub fn app_store_update(app: &UpdaterApp, info: &StoreInfo, region: &str) -> Option<Update> {
    let installed = Version::of(&app.version);
    let available = Version::of(&info.version);
    if installed.is_empty() || available.is_empty() || !available.is_newer_than(&installed) {
        return None;
    }
    let mut update = Update::plain(app.clone(), Source::AppStore, Some(info.version.clone()));
    update.adam_id = Some(info.adam_id);
    update.app_store_url = Some(info.url.clone());
    update.release_description = info.release_notes.clone();
    update.release_date = info.release_date.clone();
    update.is_ios_app = app.wrapped;
    update.found_in_region = Some(region.to_string());
    update.selected = true;
    Some(update)
}

/// After the checks (`scanForUpdates`): Homebrew apps that update themselves and that Sparkle
/// already lists are left out of Homebrew.
pub fn deduplicate_homebrew(homebrew: Vec<Update>, sparkle_paths: &[&str]) -> Vec<Update> {
    homebrew.into_iter().filter(|u| u.app.auto_updates != Some(true) || !sparkle_paths.contains(&u.app.path.as_str())).collect()
}

/// The apps without a way to be updated (`unsupportedApps`).
pub fn unsupported(apps: &[UpdaterApp]) -> Vec<Update> {
    apps.iter()
        .filter(|a| !a.web_app && !a.is_app_store && a.cask.is_none() && !a.has_sparkle)
        .map(|a| Update::plain(a.clone(), Source::Unsupported, None))
        .collect()
}

/// The apps that could be updated and have no update (`currentApps`).
pub fn current(apps: &[UpdaterApp], found_paths: &[&str]) -> Vec<Update> {
    apps.iter()
        .filter(|a| !a.web_app && (a.is_app_store || a.cask.is_some() || a.has_sparkle) && !found_paths.contains(&a.path.as_str()))
        .map(|a| Update::plain(a.clone(), Source::Current, Some(a.version.clone())))
        .collect()
}

// MARK: - Release notes

/// `preprocessChangelogText`: lines indented under an item are joined to it.
pub fn preprocess_changelog_text(text: &str) -> String {
    let mut processed: Vec<String> = Vec::new();
    let mut current = String::new();
    for line in text.lines() {
        let trimmed = line.trim_matches(|c: char| c == ' ' || c == '\t');
        if trimmed.is_empty() {
            if !current.is_empty() {
                processed.push(std::mem::take(&mut current));
            }
            processed.push(String::new());
            continue;
        }
        let continuation = line.starts_with("  ") || line.starts_with('\t');
        let new_item = ["-", "•", "*"].iter().any(|p| trimmed.starts_with(p))
            || trimmed.chars().next().is_some_and(|c| c.is_numeric())
            || trimmed.ends_with(':');
        if continuation && !new_item {
            if !current.is_empty() && !current.ends_with(' ') {
                current.push(' ');
            }
            current.push_str(trimmed);
        } else {
            if !current.is_empty() {
                processed.push(std::mem::take(&mut current));
            }
            current = trimmed.to_string();
        }
    }
    if !current.is_empty() {
        processed.push(current);
    }
    processed.join("\n")
}

/// `preprocessHTML`: empty lists and runs of line breaks taken away.
pub fn preprocess_html(html: &str) -> String {
    let rules: [(&str, &str); 15] = [
        (r"<li>(\s|<br\s*/?>)*</li>", ""),
        (r"<ul>(\s|<br\s*/?>)*</ul>", ""),
        (r"<ol>(\s|<br\s*/?>)*</ol>", ""),
        (r"</ul>\s*(<h[1-6]>)", "</ul>\n$1"),
        (r"(</h[1-6]>)\s*<ul>", "$1\n<ul>"),
        (r"</ol>\s*(<h[1-6]>)", "</ol>\n$1"),
        (r"(</h[1-6]>)\s*<ol>", "$1\n<ol>"),
        (r"<ul>(\s|<br\s*/?>)*</ul>", ""),
        (r"<ol>(\s|<br\s*/?>)*</ol>", ""),
        (r"(<br\s*/?>){3,}", "<br><br>"),
        (r"\n\s*\n\s*\n+", "\n\n"),
        (r"\s*<ul>\s*", "<ul>"),
        (r"\s*</ul>\s*", "</ul>"),
        (r"\s*<ol>\s*", "<ol>"),
        (r"\s*</ol>\s*", "</ol>"),
    ];
    let mut cleaned = html.trim().to_string();
    for (pattern, replacement) in rules {
        if let Ok(re) = regex::Regex::new(pattern) {
            cleaned = re.replace_all(&cleaned, replacement).into_owned();
        }
    }
    cleaned
}

/// `processedReleaseNotes`: the notes as HTML (plain text gets its line breaks), None when
/// there are none. The App Store's notes are plain text with line breaks.
pub fn release_notes_html(notes: Option<&str>, app_store: bool) -> Option<String> {
    let description = notes?.trim();
    if description.is_empty() {
        return None;
    }
    let html = if app_store { description.replace('\n', "<br>") } else { description.to_string() };
    if html.contains('<') && html.contains('>') {
        Some(preprocess_html(&html))
    } else {
        Some(preprocess_changelog_text(&html).replace('\n', "<br>"))
    }
}

/// `formatDate`: the release date of an appcast or of the App Store, as seconds since 1970
/// (shown by the window in the medium date style). None when no format fits.
pub fn parse_release_date(text: &str) -> Option<i64> {
    let text = text.trim();
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let month = |word: &str| MONTHS.iter().position(|m| word.to_lowercase().starts_with(m)).map(|i| i as u32 + 1);
    let zone = |word: &str| -> Option<i64> {
        match word {
            "GMT" | "UT" | "UTC" | "Z" => Some(0),
            _ => {
                let sign = match word.chars().next()? {
                    '+' => 1,
                    '-' => -1,
                    _ => return None,
                };
                let digits: String = word[1..].chars().filter(|c| c.is_ascii_digit()).collect();
                if digits.len() != 4 {
                    return None;
                }
                let h: i64 = digits[..2].parse().ok()?;
                let m: i64 = digits[2..].parse().ok()?;
                Some(sign * (h * 3600 + m * 60))
            }
        }
    };
    let clock = |word: &str| -> Option<(u32, u32, u32)> {
        let mut parts = word.split(':');
        let h = parts.next()?.parse().ok()?;
        let m = parts.next()?.parse().ok()?;
        let s = parts.next().map_or(Some(0), |s| s.split('.').next()?.parse().ok())?;
        Some((h, m, s))
    };
    // "EEE, dd MMM yyyy HH:mm:ss Z" and "dd MMMM yyyy HH:mm:ss Z"
    let words: Vec<&str> = text.split([' ', ',']).filter(|w| !w.is_empty()).collect();
    let start = usize::from(words.first().is_some_and(|w| w.parse::<u32>().is_err()));
    if words.len() >= start + 5 {
        if let (Ok(day), Some(mon), Ok(year), Some((h, mi, s)), Some(offset)) = (
            words[start].parse::<u32>(),
            month(words[start + 1]),
            words[start + 2].parse::<i32>(),
            clock(words[start + 3]),
            zone(words[start + 4]),
        ) {
            return seconds(year, mon, day, h, mi, s).map(|t| t - offset);
        }
    }
    // "yyyy-MM-dd", "yyyy-MM-dd HH:mm:ss" (taken as UTC), ISO 8601 with "T" and a zone.
    let (date, rest) = text.split_at(text.len().min(10));
    let mut fields = date.split('-');
    let year: i32 = fields.next()?.parse().ok()?;
    let mon: u32 = fields.next()?.parse().ok()?;
    let day: u32 = fields.next()?.parse().ok()?;
    if rest.is_empty() {
        return seconds(year, mon, day, 0, 0, 0);
    }
    let rest = rest.strip_prefix(' ').or_else(|| rest.strip_prefix('T'))?;
    let (time, offset) = if let Some(time) = rest.strip_suffix('Z') {
        (time, 0)
    } else if let Some(index) = rest.rfind(['+', '-']) {
        (&rest[..index], zone(&rest[index..])?)
    } else {
        (rest, 0)
    };
    let (h, mi, s) = clock(time)?;
    seconds(year, mon, day, h, mi, s).map(|t| t - offset)
}

/// Seconds since 1970 of a UTC date and time (None when it is not a real date).
fn seconds(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> Option<i64> {
    if !(1..=12).contains(&month) || day == 0 || day > 31 || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    // Days from civil (Howard Hinnant's algorithm).
    let y = i64::from(year) - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(month);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + i64::from(hour) * 3600 + i64::from(minute) * 60 + i64::from(second))
}

/// A version shown in a row: the Homebrew revision ("_1") taken away.
pub fn shown_version(version: &str, source: Source) -> String {
    if source == Source::Homebrew {
        crate::brew::strip_revision(version)
    } else {
        version.to_string()
    }
}

// MARK: - Homebrew adoption

/// A cask of Homebrew's catalogue, for the adoption.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaskCandidate {
    pub token: String,
    pub names: Vec<String>,
    pub description: Option<String>,
    pub version: Option<String>,
    pub auto_updates: bool,
    pub homepage: Option<String>,
    pub deprecated: bool,
    pub disabled: bool,
    /// The names of its apps ("Firefox.app").
    pub artifacts: Vec<String>,
}

/// The casks of cask.jws.json, with what the adoption compares.
pub fn cask_candidates(jws: &str, codename: &str, arm: bool) -> Option<Vec<CaskCandidate>> {
    let flag = |cask: &Value, key: &str, args: &str| cask[key].as_bool().unwrap_or(false) || !cask[args].is_null();
    Some(
        crate::brew_browse::jws_packages(jws, true)?
            .into_iter()
            .map(|(token, cask)| CaskCandidate {
                token,
                names: crate::brew_browse::cask_names(&cask),
                description: cask["desc"].as_str().map(str::to_string),
                version: crate::brew_browse::variation_version(&cask, codename, arm),
                auto_updates: cask["auto_updates"].as_bool().unwrap_or(false),
                homepage: cask["homepage"].as_str().map(str::to_string),
                deprecated: flag(&cask, "deprecated", "deprecate_args"),
                disabled: flag(&cask, "disabled", "disable_args"),
                artifacts: crate::brew_browse::cask_app_names(&cask),
            })
            .collect(),
    )
}

/// A cask the app could be adopted into (`AdoptableCask`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Adoptable {
    pub token: String,
    pub display_name: String,
    pub description: Option<String>,
    pub version: String,
    pub auto_updates: bool,
    pub homepage: Option<String>,
    /// Same version as the app (or a cask that updates itself): the adoption keeps the app.
    pub version_compatible: bool,
    pub score: u32,
}

fn adoptable(cask: &CaskCandidate, app_version: &str, score: u32) -> Adoptable {
    let version = cask.version.clone().unwrap_or_else(|| "unknown".to_string());
    Adoptable {
        token: cask.token.clone(),
        display_name: cask.names.first().cloned().unwrap_or_else(|| cask.token.clone()),
        description: cask.description.clone(),
        version_compatible: cask.auto_updates || match_format(app_version) == match_format(&version),
        version,
        auto_updates: cask.auto_updates,
        homepage: cask.homepage.clone(),
        score,
    }
}

/// `findMatchingCasks`: the casks scored on the app's name and bundle identifier, best first.
pub fn matching_casks(app_name: &str, bundle_identifier: &str, app_version: &str, casks: &[CaskCandidate]) -> Vec<Adoptable> {
    let name = match_format(app_name);
    let bundle = match_format(bundle_identifier);
    let close = |a: &str, b: &str| a.chars().count() > 2 && b.chars().count() > 2 && (a.contains(b) || b.contains(a));
    let mut found: Vec<(u32, &CaskCandidate)> = casks
        .iter()
        .filter(|c| !c.deprecated && !c.disabled)
        .filter_map(|cask| {
            let mut score = 0;
            for artifact in &cask.artifacts {
                let artifact = match_format(artifact);
                if artifact == format!("{name}app") {
                    score += 100;
                    break;
                }
                if artifact == name {
                    score += 90;
                    break;
                }
                if artifact.contains(&name) || name.contains(&artifact) {
                    score += 50;
                }
            }
            for cask_name in &cask.names {
                let normalized = match_format(cask_name);
                if normalized == name {
                    score += 80;
                    break;
                }
                if close(&normalized, &name) {
                    score += 40;
                }
            }
            // The first name stands for Swift's display name.
            if let Some(display) = cask.names.first().map(|n| match_format(n)) {
                if display == name {
                    score += 70;
                }
                if close(&display, &name) {
                    score += 35;
                }
            }
            let token = match_format(&cask.token);
            if token == name {
                score += 60;
            }
            if close(&token, &name) {
                score += 30;
            }
            if !bundle.is_empty() && cask.description.as_deref().is_some_and(|d| match_format(d).contains(&bundle)) {
                score += 25;
            }
            (score > 0).then_some((score, cask))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.token.cmp(&b.1.token)));
    found.into_iter().map(|(score, cask)| adoptable(cask, app_version, score)).collect()
}

/// `validateManualCaskEntry`: a token typed by hand, when Homebrew has it.
pub fn manual_cask(token: &str, app_version: &str, casks: &[CaskCandidate]) -> Option<Adoptable> {
    let wanted = match_format(token);
    let cask = casks.iter().find(|c| match_format(&c.token) == wanted)?;
    (!cask.deprecated && !cask.disabled).then(|| adoptable(cask, app_version, 999))
}

#[cfg(test)]
#[path = "updater_tests.rs"]
mod tests;
