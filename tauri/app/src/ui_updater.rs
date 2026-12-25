//! What the Updates page asks for (port of Logic/AppsUpdater/UpdateManager.swift and of the
//! checkers of the same folder): the apps with a newer version from the App Store, Homebrew or
//! Sparkle, their update, the apps hidden or whose version is skipped, the release notes, the
//! App Store's reset and the adoption of an app by Homebrew.
//!
//! The state of the page lives here, as in the Swift `UpdateManager` (a scan of the background
//! at launch is there when the page opens); every change is sent whole to the window
//! ("updater-state").
//!
//! Differences with the Swift app (defects fixed):
//! - an app whose version was skipped is still checked: a newer version shows again (Swift
//!   left it out of every check until it was shown again by hand);
//! - "Update All" no longer updates an App Store app through Sparkle or Homebrew (which breaks
//!   its receipt and was only warned of when updated alone), nor an app that only the App
//!   Store app can update (iOS app, other region);
//! - an app hidden from a source but no longer installed is kept in the settings (a disk
//!   unplugged no longer forgets it).

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pware_core::app_list;
use pware_core::brew::BrewError;
use pware_core::updater::{self as rules, Adoptable, CaskInfo, Ignored, Source, SourcesSettings, Update, UpdaterApp, Visibility};
use pware_mac::MacSystem;
use serde_json::Value;
use tauri::Emitter;

use crate::console;
use crate::prefs;
use crate::searches::{home, Settings, OWN_NAME};
use crate::updater_bridge as bridge;

const SOURCE: &str = "Updater";
const SOURCES_KEY: &str = "settings.updater.sources";
const IGNORED_KEY: &str = "settings.updater.ignoredAppsData";
const HIDDEN_KEY: &str = "settings.updater.hiddenAppsData";
const DEBUG_KEY: &str = "settings.updater.debugLogging";

// MARK: - Settings

fn data_pref(key: &str) -> Vec<u8> {
    match prefs::get(key) {
        Some(Value::Array(bytes)) => bytes.iter().filter_map(|b| b.as_u64().map(|b| b as u8)).collect(),
        _ => Vec::new(),
    }
}

fn sources() -> SourcesSettings {
    SourcesSettings::decode(&data_pref(SOURCES_KEY))
}

/// `settings.updater.debugLogging` (on by default): the checks write each step to the console.
pub fn debug_logging() -> bool {
    !matches!(prefs::get(DEBUG_KEY), Some(Value::Bool(false)))
}

/// `ignoredApps`, with the older `hiddenAppsData` brought over once.
fn ignored() -> Ignored {
    let ignored = rules::decode_ignored(&data_pref(IGNORED_KEY));
    if let Some(migrated) = rules::migrate_hidden(&data_pref(HIDDEN_KEY), &ignored) {
        save_ignored(&migrated);
        return migrated;
    }
    ignored
}

fn save_ignored(ignored: &Ignored) {
    let bytes = serde_json::to_vec(ignored).unwrap_or_default();
    if let Err(error) = prefs::set_data(IGNORED_KEY, bytes) {
        pware_helper::log(&format!("Updater: {error}"));
    }
}

fn say(text: &str) {
    console::line(text, SOURCE);
}

/// A step of a source's check or update: in the console and in the updater's debug log.
fn say_for(source: Source, text: &str) {
    say(text);
    record(Some(source), text);
}

/// A detail of a check: only when debug logging is on.
fn debug(source: Source, text: &str) {
    if debug_logging() {
        say(text);
        record(Some(source), text);
    }
}

// MARK: - Debug log (Help › Export Updater Debug Log)

static DEBUG_LOG: Mutex<Option<pware_core::debug_info::UpdaterLogs>> = Mutex::new(None);

/// `UpdaterDebugLogger.log`: kept in memory while debug logging is on, with the local time.
pub fn record(source: Option<Source>, text: &str) {
    if !debug_logging() {
        return;
    }
    let line = format!("[{}] {}", crate::ui_debug::local_time(false), text.trim());
    let mut guard = DEBUG_LOG.lock().unwrap_or_else(|e| e.into_inner());
    let logs = guard.get_or_insert_with(Default::default);
    match source {
        Some(Source::AppStore) => logs.app_store.push(line),
        Some(Source::Sparkle) => logs.sparkle.push(line),
        Some(Source::Homebrew) => logs.homebrew.push(line),
        _ => logs.other.push(line),
    }
    let first = logs.app_store.len() + logs.sparkle.len() + logs.homebrew.len() + logs.other.len() == 1;
    drop(guard);
    if first {
        emit_debug_log_state();
    }
}

/// The lines of the Swift bridge: "[sparkle] …" and "[appStore] …" name their source.
pub fn record_bridge_line(text: &str) {
    let source = if text.starts_with("[sparkle]") {
        Some(Source::Sparkle)
    } else if text.starts_with("[appStore]") {
        Some(Source::AppStore)
    } else if text.starts_with("[homebrew]") {
        Some(Source::Homebrew)
    } else {
        None
    };
    record(source, text);
}

pub fn debug_log() -> pware_core::debug_info::UpdaterLogs {
    DEBUG_LOG.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

pub fn clear_debug_log() {
    *DEBUG_LOG.lock().unwrap_or_else(|e| e.into_inner()) = None;
    emit_debug_log_state();
}

fn emit_debug_log_state() {
    if let Some(app) = prefs::app_handle() {
        let _ = app.emit("updater-debug-log", !debug_log().is_empty());
    }
}

/// Whether Export Updater Debug Log has something to write.
#[tauri::command]
pub fn updater_has_debug_log() -> bool {
    !debug_log().is_empty()
}

// MARK: - The apps

/// `buildCaskLookupTable`: Caskroom/*/.metadata/*/*/Casks/*.json.
fn cask_table() -> HashMap<String, CaskInfo> {
    let mut table = HashMap::new();
    let room = Path::new(crate::brew::prefix()).join("Caskroom");
    let entries = |folder: &Path| -> Vec<std::path::PathBuf> {
        std::fs::read_dir(folder).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default()
    };
    for cask in entries(&room) {
        for version in entries(&cask.join(".metadata")) {
            for time in entries(&version) {
                for file in entries(&time.join("Casks")) {
                    if file.extension().is_some_and(|e| e == "json") {
                        if let Some(json) = std::fs::read(&file).ok().and_then(|d| serde_json::from_slice::<Value>(&d).ok()) {
                            rules::add_to_cask_table(&mut table, &json);
                        }
                    }
                }
            }
        }
    }
    table
}

/// The cask of an app and whether it updates itself (`AppInfo.cask`, `autoUpdates`), for
/// Export Debug Info.
pub fn cask_of(app_name: &str, path: &str, bundle_identifier: &str) -> Option<(String, Option<bool>)> {
    let casks = cask_table();
    rules::lookup_cask(&casks, app_name, path, bundle_identifier).map(|c| (c.name.clone(), c.auto_updates))
}

/// The Info.plist of an app; an iOS app's is in its inner bundle (Wrapper/<name>.app).
fn info_plist(path: &str, wrapped: bool) -> Option<plist::Dictionary> {
    let read = |file: &Path| plist::Value::from_file(file).ok().and_then(plist::Value::into_dictionary);
    if wrapped {
        let wrapper = Path::new(path).join("Wrapper");
        if wrapper.is_dir() {
            let inner = std::fs::read_dir(&wrapper).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "app"))?;
            return read(&inner.join("Info.plist"));
        }
        if let Some(info) = read(&Path::new(path).join("Info.plist")) {
            return Some(info);
        }
    }
    read(&Path::new(path).join("Contents/Info.plist"))
}

/// `upgradeToFullAppInfo`, for the update checks: Sparkle, App Store, cask.
fn updater_app(app: app_list::AppInfo, casks: &HashMap<String, CaskInfo>) -> UpdaterApp {
    let info = info_plist(&app.path, app.wrapped);
    let has_sparkle = info.as_ref().is_some_and(rules::has_sparkle);
    let is_app_store = rules::is_app_store(&app.path, app.wrapped, &|p| Path::new(p).exists());
    let cask = rules::lookup_cask(casks, &app.app_name, &app.path, &app.bundle_identifier);
    UpdaterApp {
        adam_id: if is_app_store { pware_mac::app_store_adam_id(&app.path) } else { None },
        cask: cask.map(|c| c.name.clone()),
        auto_updates: cask.and_then(|c| c.auto_updates),
        has_sparkle,
        is_app_store,
        path: app.path,
        bundle_identifier: app.bundle_identifier,
        app_name: app.app_name,
        version: app.version,
        build_number: app.build_number,
        web_app: app.web_app,
        wrapped: app.wrapped,
    }
}

/// The apps of Settings > Folders (`sortedApps`), read again when asked.
fn load_apps() -> Vec<UpdaterApp> {
    let home = home();
    let settings = Settings::load(&home);
    let casks = cask_table();
    app_list::sorted_apps(&settings.app_folders, false, OWN_NAME, &home, &MacSystem).into_iter().map(|a| updater_app(a, &casks)).collect()
}

// MARK: - State

/// Where an update is.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(tag = "kind", content = "message", rename_all = "camelCase")]
pub enum Status {
    Idle,
    Downloading,
    Extracting,
    Installing,
    Completed,
    Failed(String),
}

/// An app of the page (`UpdateableApp`).
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    /// Source and path: unique in the page.
    pub id: String,
    #[serde(flatten)]
    pub update: Update,
    pub status: Status,
    pub progress: f64,
    /// The notes read from `releaseNotesLink`.
    pub fetched_notes: Option<String>,
    /// The notes shown, as HTML (`processedReleaseNotes`), to be cleaned by the window.
    pub notes_html: Option<String>,
    /// `releaseDate` as seconds since 1970, when it could be read.
    pub release_time: Option<i64>,
}

impl Row {
    fn new(update: Update) -> Row {
        let mut row = Row {
            id: format!("{}|{}", update.source.raw(), update.app.path),
            update,
            status: Status::Idle,
            progress: 0.0,
            fetched_notes: None,
            notes_html: None,
            release_time: None,
        };
        row.refresh_notes();
        row.release_time = row.update.release_date.as_deref().and_then(rules::parse_release_date);
        row
    }

    fn refresh_notes(&mut self) {
        let notes = self.fetched_notes.as_deref().or(self.update.release_description.as_deref());
        self.notes_html = rules::release_notes_html(notes, self.update.source == Source::AppStore);
    }
}

/// An app hidden from a source, or whose version is skipped.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HiddenRow {
    pub bundle_identifier: String,
    pub source: Source,
    pub app_name: String,
    pub path: String,
    pub version: String,
    pub skipped: Option<String>,
}

#[derive(Debug, Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdaterState {
    /// Source ("App Store", "Homebrew"…) → its apps, by name. A source checked with nothing
    /// found has an empty list; one not checked has none.
    pub by_source: BTreeMap<String, Vec<Row>>,
    pub hidden: Vec<HiddenRow>,
    pub scanning: bool,
    pub scanning_sources: Vec<Source>,
    /// When the last scan ended (seconds since 1970).
    pub last_scan: Option<f64>,
    pub updating_all: bool,
    pub total_to_update: usize,
    pub completed_updates: usize,
    /// The region of the Mac's App Store (`Locale.autoupdatingCurrent.region`).
    pub region: String,
}

static STATE: Mutex<Option<UpdaterState>> = Mutex::new(None);
static APPS: Mutex<Option<Vec<UpdaterApp>>> = Mutex::new(None);
/// The scan running; the results of a scan stopped are dropped.
static GENERATION: AtomicU64 = AtomicU64::new(0);
static UPDATING: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn with_state<T>(change: impl FnOnce(&mut UpdaterState) -> T) -> T {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(|| UpdaterState { region: region(), ..UpdaterState::default() });
    let result = change(state);
    let snapshot = state.clone();
    drop(guard);
    if let Some(app) = prefs::app_handle() {
        let _ = app.emit("updater-state", snapshot);
    }
    result
}

fn snapshot() -> UpdaterState {
    with_state(|state| state.clone())
}

fn apps(reload: bool) -> Vec<UpdaterApp> {
    let mut guard = APPS.lock().unwrap_or_else(|e| e.into_inner());
    if reload || guard.is_none() {
        *guard = Some(load_apps());
    }
    guard.clone().unwrap_or_default()
}

/// The apps changed on disk (an update, an adoption): read again at the next scan.
fn apps_changed() {
    *APPS.lock().unwrap_or_else(|e| e.into_inner()) = None;
    if let Some(app) = prefs::app_handle() {
        let _ = app.emit("updater-apps-changed", ());
    }
}

fn region() -> String {
    use objc2_foundation::NSLocale;
    let locale = NSLocale::autoupdatingCurrentLocale();
    locale.regionCode().map(|c| c.to_string()).filter(|c| !c.is_empty()).unwrap_or_else(|| "US".to_string())
}

fn sort_rows(rows: &mut [Row]) {
    rows.sort_by_cached_key(|r| app_list::sort_key(&r.update.app.app_name));
}

/// `processSourceResults`: the visible apps of a source, and its hidden or skipped ones added
/// to the hidden list.
fn store_results(state: &mut UpdaterState, source: Source, updates: Vec<Update>, ignored: &Ignored) {
    let mut visible = Vec::new();
    for update in updates {
        match rules::visibility(ignored, &update.app.bundle_identifier, source, update.available_version.as_deref()) {
            Visibility::Visible => visible.push(Row::new(update)),
            Visibility::Hidden | Visibility::Skipped(_) => {}
        }
    }
    sort_rows(&mut visible);
    state.by_source.insert(source.raw().to_string(), visible);
    state.scanning_sources.retain(|s| *s != source);
}

/// The hidden list, from the settings: every app hidden or skipped that is still installed.
fn hidden_rows(apps: &[UpdaterApp], ignored: &Ignored) -> Vec<HiddenRow> {
    let mut rows = Vec::new();
    for (bundle_identifier, sources) in ignored {
        let Some(app) = apps.iter().find(|a| &a.bundle_identifier == bundle_identifier) else { continue };
        for (source, skipped) in sources {
            let Some(source) = Source::from_raw(source) else { continue };
            rows.push(HiddenRow {
                bundle_identifier: bundle_identifier.clone(),
                source,
                app_name: app.app_name.clone(),
                path: app.path.clone(),
                version: app.version.clone(),
                skipped: skipped.clone(),
            });
        }
    }
    rows.sort_by_cached_key(|r| app_list::sort_key(&r.app_name));
    rows
}

// MARK: - Checks

fn curl_json(url: &str, seconds: u64) -> Option<Value> {
    let mut command = std::process::Command::new("/usr/bin/curl");
    command.args(["-fsSL", "--max-time", &seconds.to_string(), "--max-filesize", "4000000", url]);
    let output = crate::user_env::run(command, Duration::from_secs(seconds + 5)).ok()?;
    serde_json::from_str(&output.stdout).ok()
}

fn store_lookup(app: &UpdaterApp, region: &str) -> Option<(rules::StoreInfo, String)> {
    let fetch = |key: &str, value: &str, region: &str| curl_json(&rules::lookup_url(key, value, region, app.wrapped), 30).as_ref().and_then(rules::parse_lookup);
    if let Some(adam_id) = app.adam_id {
        if let Some(info) = fetch("id", &adam_id.to_string(), region) {
            return Some((info, region.to_string()));
        }
        debug(Source::AppStore, &format!("  {}: adamID lookup failed, trying the bundle identifier", app.app_name));
    }
    let regions = std::iter::once(region).chain(rules::FALLBACK_REGIONS.iter().copied().filter(|r| *r != region));
    for candidate in regions {
        if let Some(info) = fetch("bundleId", &app.bundle_identifier, candidate) {
            return Some((info, candidate.to_string()));
        }
    }
    None
}

/// `AppStoreUpdateChecker`: the iTunes lookup of each App Store app, 8 at a time.
fn check_app_store(apps: &[UpdaterApp], region: &str, generation: u64) -> Vec<Update> {
    let candidates: Vec<UpdaterApp> = apps.iter().filter(|a| a.is_app_store).cloned().collect();
    if candidates.is_empty() {
        return Vec::new();
    }
    say_for(Source::AppStore, &format!("Checking for App Store updates ({} apps)...", candidates.len()));
    let queue = Arc::new(Mutex::new(candidates));
    let found = Arc::new(Mutex::new(Vec::new()));
    let workers: Vec<_> = (0..8)
        .map(|_| {
            let queue = Arc::clone(&queue);
            let found = Arc::clone(&found);
            let region = region.to_string();
            std::thread::spawn(move || loop {
                if GENERATION.load(Ordering::SeqCst) != generation {
                    return;
                }
                let Some(app) = queue.lock().unwrap_or_else(|e| e.into_inner()).pop() else { return };
                match store_lookup(&app, &region) {
                    Some((info, found_region)) => {
                        debug(Source::AppStore, &format!("  {}: App Store version {} ({found_region})", app.app_name, info.version));
                        if let Some(update) = rules::app_store_update(&app, &info, &found_region) {
                            found.lock().unwrap_or_else(|e| e.into_inner()).push(update);
                        }
                    }
                    None => debug(Source::AppStore, &format!("  {}: not found in the App Store", app.app_name)),
                }
            })
        })
        .collect();
    for worker in workers {
        let _ = worker.join();
    }
    let found = std::mem::take(&mut *found.lock().unwrap_or_else(|e| e.into_inner()));
    say_for(Source::AppStore, &format!("Found {} App Store update(s)", found.len()));
    found
}

/// `HomebrewUpdateChecker`: the installed casks brew finds outdated.
fn check_homebrew(apps: &[UpdaterApp], show_auto_updates: bool) -> Vec<Update> {
    say_for(Source::Homebrew, "Checking for Homebrew updates...");
    if !crate::brew::installed() {
        say_for(Source::Homebrew, "Homebrew not found");
        return Vec::new();
    }
    let prefix = crate::brew::prefix();
    let casks: Vec<crate::ui_brew_browse::OutdatedQuery> = pware_core::brew::installed_names(prefix, true)
        .iter()
        .filter_map(|name| pware_core::brew::installed_cask(prefix, name))
        .map(|c| crate::ui_brew_browse::OutdatedQuery { name: c.name, is_cask: true, version: c.version, tap: c.tap, tap_rb_path: c.tap_rb_path })
        .collect();
    say_for(Source::Homebrew, &format!("Checking outdated packages (scanning {} casks)...", casks.len()));
    let outdated: HashMap<String, String> =
        crate::ui_brew_browse::outdated(&casks).into_iter().filter(|o| o.is_cask).map(|o| (o.name, o.available)).collect();
    let found = rules::homebrew_updates(apps, &outdated, show_auto_updates);
    if outdated.is_empty() {
        say_for(Source::Homebrew, "All Homebrew packages are up to date");
    } else {
        say_for(Source::Homebrew, &format!("Found {} outdated package(s)", outdated.len()));
    }
    found
}

/// `SparkleUpdateChecker`: each app's appcast, through the Swift bridge.
fn check_sparkle(apps: &[UpdaterApp], include_pre_releases: bool) -> Vec<Update> {
    let candidates: Vec<&UpdaterApp> = apps.iter().filter(|a| a.has_sparkle).collect();
    if candidates.is_empty() {
        return Vec::new();
    }
    say_for(Source::Sparkle, &format!("Checking for Sparkle updates ({} apps)...", candidates.len()));
    if !bridge::available() {
        say_for(Source::Sparkle, "Sparkle is unavailable in this build");
        return Vec::new();
    }
    let request: Vec<bridge::SparkleApp> = candidates
        .iter()
        .map(|a| bridge::SparkleApp { path: &a.path, name: &a.app_name, version: &a.version, build: a.build_number.as_deref() })
        .collect();
    let found: Vec<Update> = bridge::sparkle_check(&request, include_pre_releases)
        .into_iter()
        .filter_map(|f| {
            let app = candidates.iter().find(|a| a.path == f.path)?;
            let mut update = Update::plain((*app).clone(), Source::Sparkle, Some(f.version));
            update.available_build = (!f.build.is_empty()).then_some(f.build);
            update.release_title = f.title;
            update.release_description = f.description;
            update.release_notes_link = f.notes_link;
            update.release_date = f.date;
            update.is_pre_release = f.is_pre_release;
            update.sparkle_token = Some(f.token);
            update.selected = true;
            Some(update)
        })
        .collect();
    say_for(Source::Sparkle, &format!("Found {} Sparkle update(s)", found.len()));
    found
}

fn check_source(source: Source, apps: &[UpdaterApp], settings: &SourcesSettings, region: &str, generation: u64) -> Vec<Update> {
    match source {
        Source::Homebrew => check_homebrew(apps, settings.homebrew.show_auto_updates),
        Source::AppStore => check_app_store(apps, region, generation),
        Source::Sparkle => check_sparkle(apps, settings.sparkle.include_pre_releases),
        Source::Unsupported | Source::Current => Vec::new(),
    }
}

/// The apps without an update ("Current") and those no source can check ("Unsupported"),
/// from what the sources found.
fn store_passive(state: &mut UpdaterState, apps: &[UpdaterApp], ignored: &Ignored) {
    let found: Vec<String> = state
        .by_source
        .iter()
        .filter(|(source, _)| ![Source::Unsupported.raw(), Source::Current.raw()].contains(&source.as_str()))
        .flat_map(|(_, rows)| rows.iter().map(|r| r.update.app.path.clone()))
        .collect();
    let found: Vec<&str> = found.iter().map(String::as_str).collect();
    store_results(state, Source::Unsupported, rules::unsupported(apps), ignored);
    store_results(state, Source::Current, rules::current(apps, &found), ignored);
}

/// `scanForUpdates`: the sources asked (all those turned on without), each shown as soon as
/// it is done; then the apps without update and the hidden ones.
fn scan(sources_asked: Option<Vec<Source>>, force_reload: bool) {
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let settings = sources();
    let full = sources_asked.is_none();
    let to_scan: Vec<Source> = sources_asked.unwrap_or_else(|| {
        let mut all = Vec::new();
        if settings.app_store.enabled {
            all.push(Source::AppStore);
        }
        if settings.homebrew.enabled {
            all.push(Source::Homebrew);
        }
        if settings.sparkle.enabled {
            all.push(Source::Sparkle);
        }
        all
    });
    let region = with_state(|state| {
        state.scanning = true;
        state.scanning_sources = to_scan.clone();
        if full {
            state.by_source.clear();
        } else {
            for source in &to_scan {
                state.by_source.remove(source.raw());
            }
        }
        state.region.clone()
    });
    let apps = apps(force_reload || debug_logging());
    let ignored = ignored();

    let threads: Vec<_> = to_scan
        .iter()
        .map(|&source| {
            let apps = apps.clone();
            let region = region.clone();
            let ignored = ignored.clone();
            std::thread::spawn(move || {
                let found = check_source(source, &apps, &settings, &region, generation);
                if GENERATION.load(Ordering::SeqCst) == generation {
                    with_state(|state| store_results(state, source, found, &ignored));
                }
            })
        })
        .collect();
    for thread in threads {
        let _ = thread.join();
    }
    if GENERATION.load(Ordering::SeqCst) != generation {
        return;
    }
    with_state(|state| {
        // Apps updating themselves that Sparkle lists are left out of Homebrew.
        if settings.homebrew.show_auto_updates {
            let sparkle: Vec<String> = state.by_source.get(Source::Sparkle.raw()).map(|rows| rows.iter().map(|r| r.update.app.path.clone()).collect()).unwrap_or_default();
            if let Some(rows) = state.by_source.get_mut(Source::Homebrew.raw()) {
                rows.retain(|r| r.update.app.auto_updates != Some(true) || !sparkle.contains(&r.update.app.path));
            }
        }
        store_passive(state, &apps, &ignored);
        state.hidden = hidden_rows(&apps, &ignored);
        state.scanning = false;
        state.scanning_sources.clear();
        state.last_scan = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs_f64());
    });
    say("✓ Completed update scan");
}

/// The state of the page, as it is.
#[tauri::command]
pub fn updater_state() -> UpdaterState {
    snapshot()
}

/// `scanIfNeeded`: a scan of the sources asked (all turned on without), unless one runs; with
/// neither `force` nor sources, only when no scan was made yet.
#[tauri::command]
pub async fn updater_scan(sources: Option<Vec<Source>>, force: bool) -> UpdaterState {
    let state = snapshot();
    if state.scanning || (!force && sources.is_none() && state.last_scan.is_some()) {
        return state;
    }
    let _ = tauri::async_runtime::spawn_blocking(move || scan(sources, force)).await;
    snapshot()
}

/// `cancelScan`.
#[tauri::command]
pub fn updater_cancel_scan() {
    GENERATION.fetch_add(1, Ordering::SeqCst);
    if crate::brew::is_running() {
        crate::brew::cancel();
    }
    with_state(|state| {
        state.scanning = false;
        state.scanning_sources.clear();
    });
}

/// A source turned off: its apps leave the page.
#[tauri::command]
pub fn updater_clear_source(source: Source) {
    with_state(|state| {
        state.by_source.remove(source.raw());
    });
}

/// `removePreReleaseApps`: pre-releases turned off.
#[tauri::command]
pub fn updater_remove_pre_releases() {
    with_state(|state| {
        if let Some(rows) = state.by_source.get_mut(Source::Sparkle.raw()) {
            rows.retain(|r| !r.update.is_pre_release);
        }
    });
}

// MARK: - Hide, skip

fn find_row(state: &UpdaterState, id: &str) -> Option<Row> {
    state.by_source.values().flatten().find(|r| r.id == id).cloned()
}

/// `hideApp`: hidden for good, or this version skipped.
#[tauri::command]
pub fn updater_hide(id: String, skip_version: Option<String>) {
    let Some(row) = find_row(&snapshot(), &id) else { return };
    let mut ignored = ignored();
    rules::hide(&mut ignored, &row.update.app.bundle_identifier, row.update.source, skip_version);
    save_ignored(&ignored);
    let apps = apps(false);
    with_state(|state| {
        if let Some(rows) = state.by_source.get_mut(row.update.source.raw()) {
            rows.retain(|r| r.update.app.bundle_identifier != row.update.app.bundle_identifier);
        }
        state.hidden = hidden_rows(&apps, &ignored);
    });
}

/// The Hidden list's menu: an app hidden by hand, under the source it would be checked by.
#[tauri::command]
pub fn updater_hide_app(path: String) {
    let apps = apps(false);
    let Some(app) = apps.iter().find(|a| a.path == path) else { return };
    let source = rules::manual_hide_source(app.has_sparkle, app.cask.is_some(), app.is_app_store);
    let mut ignored = ignored();
    rules::hide(&mut ignored, &app.bundle_identifier, source, None);
    save_ignored(&ignored);
    with_state(|state| {
        for rows in state.by_source.values_mut() {
            rows.retain(|r| !(r.update.source == source && r.update.app.bundle_identifier == app.bundle_identifier));
        }
        state.hidden = hidden_rows(&apps, &ignored);
    });
}

/// `unhideApp`: shown again, checked again at once for its source.
#[tauri::command]
pub async fn updater_unhide(bundle_identifier: String, source: Source) {
    let _ = tauri::async_runtime::spawn_blocking(move || {
        let mut ignored = ignored();
        rules::unhide(&mut ignored, &bundle_identifier, source);
        save_ignored(&ignored);
        let apps = apps(false);
        with_state(|state| state.hidden = hidden_rows(&apps, &ignored));
        let Some(app) = apps.iter().find(|a| a.bundle_identifier == bundle_identifier) else { return };
        let settings = sources();
        let region = snapshot().region;
        let generation = GENERATION.load(Ordering::SeqCst);
        let found = check_source(source, std::slice::from_ref(app), &settings, &region, generation);
        let has_scanned = snapshot().last_scan.is_some();
        with_state(|state| {
            if let Some(update) = found.into_iter().next() {
                let rows = state.by_source.entry(source.raw().to_string()).or_default();
                rows.retain(|r| r.update.app.path != update.app.path);
                rows.push(Row::new(update));
                sort_rows(rows);
            }
            // An app shown again without an update goes back to Current (or Unsupported)
            // at once: the count stayed one short until Refresh (seen on the Mac).
            if has_scanned {
                store_passive(state, &apps, &ignored);
            }
        });
    })
    .await;
}

// MARK: - Release notes

/// The notes of `releaseNotesLink`, read once (3 seconds at most, as in Swift).
#[tauri::command]
pub async fn updater_fetch_notes(id: String) {
    let Some(row) = find_row(&snapshot(), &id) else { return };
    if row.fetched_notes.is_some() {
        return;
    }
    let Some(link) = row.update.release_notes_link.clone().filter(|l| l.starts_with("https://") || l.starts_with("http://")) else { return };
    let text = tauri::async_runtime::spawn_blocking(move || {
        let mut command = std::process::Command::new("/usr/bin/curl");
        command.args(["-fsSL", "--max-time", "3", "--max-filesize", "2000000", &link]);
        crate::user_env::run(command, Duration::from_secs(6)).ok().filter(|o| o.success).map(|o| o.stdout)
    })
    .await
    .ok()
    .flatten();
    let Some(text) = text.filter(|t| !t.trim().is_empty()) else { return };
    with_state(|state| {
        if let Some(row) = state.by_source.values_mut().flatten().find(|r| r.id == id) {
            row.fetched_notes = Some(text);
            row.refresh_notes();
        }
    });
}

// MARK: - Updates

fn set_status(id: &str, status: Status, progress: f64) {
    with_state(|state| {
        if let Some(row) = state.by_source.values_mut().flatten().find(|r| r.id == id) {
            row.status = status;
            row.progress = progress;
        }
    });
}

fn updated(row: &Row) {
    with_state(|state| {
        if let Some(rows) = state.by_source.get_mut(row.update.source.raw()) {
            rows.retain(|r| r.id != row.id);
        }
        if state.updating_all {
            state.completed_updates += 1;
        }
    });
    apps_changed();
}

fn failed(row: &Row, message: String) {
    with_state(|state| {
        if let Some(found) = state.by_source.values_mut().flatten().find(|r| r.id == row.id) {
            found.status = Status::Failed(message);
            found.progress = 0.0;
        }
        if state.updating_all {
            state.completed_updates += 1;
        }
    });
}

/// `updateApp`: one app, by its source.
fn update_one(app: &tauri::AppHandle, row: Row) {
    let name = row.update.app.app_name.clone();
    {
        let mut running = UPDATING.lock().unwrap_or_else(|e| e.into_inner());
        if running.contains(&row.id) {
            say(&format!("⚠ Update already queued for {name}"));
            return;
        }
        running.push(row.id.clone());
    }
    let result = match row.update.source {
        Source::Homebrew => match row.update.app.cask.clone() {
            Some(cask) => {
                say_for(Source::Homebrew, &format!("Starting Homebrew update for {name} ({cask})..."));
                set_status(&row.id, Status::Downloading, 0.0);
                crate::ui_brew::upgrade(app, Some(cask), true).map_err(|e| brew_error_text(&e))
            }
            None => Err("No cask".to_string()),
        },
        Source::AppStore => match row.update.adam_id {
            Some(_) if !bridge::app_store_available() => Err("The App Store's download service is unavailable".to_string()),
            Some(adam_id) => {
                say_for(Source::AppStore, &format!("Starting App Store update for {name} (adamID: {adam_id})..."));
                set_status(&row.id, Status::Downloading, 0.0);
                let id = row.id.clone();
                bridge::app_store_update(adam_id, &row.update.app.path, row.update.is_ios_app, |fraction, status| {
                    let state = if status.contains("Installing") { Status::Installing } else { Status::Downloading };
                    set_status(&id, state, fraction);
                })
            }
            None => Err("No App Store identifier".to_string()),
        },
        Source::Sparkle => match row.update.sparkle_token.clone() {
            Some(token) => {
                say_for(Source::Sparkle, &format!("Starting Sparkle update for {name} (target version: {})...", row.update.available_version.as_deref().unwrap_or("unknown")));
                set_status(&row.id, Status::Downloading, 0.0);
                let id = row.id.clone();
                let include = sources().sparkle.include_pre_releases;
                bridge::sparkle_install(&row.update.app.path, &token, include, |fraction, status| {
                    let state = match status {
                        "extracting" => Status::Extracting,
                        "installing" => Status::Installing,
                        "completed" => Status::Completed,
                        _ => Status::Downloading,
                    };
                    set_status(&id, state, fraction);
                })
            }
            None => Err("The update is no longer known: check again".to_string()),
        },
        Source::Unsupported | Source::Current => Ok(()),
    };
    UPDATING.lock().unwrap_or_else(|e| e.into_inner()).retain(|id| id != &row.id);
    match result {
        Ok(()) => {
            say_for(row.update.source, &format!("✓ Successfully updated {name}"));
            updated(&row);
        }
        Err(message) => {
            say_for(row.update.source, &format!("✗ Failed to update {name}: {message}"));
            failed(&row, message);
        }
    }
}

/// Whether "Update All" may update the app in place (see the module's note).
fn updatable_in_place(row: &Row, region: &str) -> bool {
    let update = &row.update;
    // An update that failed is tried again; one that runs is left alone.
    if !update.source.is_updatable() || !matches!(row.status, Status::Idle | Status::Failed(_)) {
        return false;
    }
    if update.app.is_app_store && update.source != Source::AppStore {
        return false;
    }
    !(update.source == Source::AppStore && (update.is_ios_app || update.found_in_region.as_deref().is_some_and(|r| r != region)))
}

/// Runs the updates: the apps of a source one after the other (Sparkle: 3 at a time, as its
/// `UpdateQueue`), the sources side by side.
fn run_updates(app: &tauri::AppHandle, rows: Vec<Row>) {
    let mut by_source: BTreeMap<Source, Vec<Row>> = BTreeMap::new();
    for row in rows {
        by_source.entry(row.update.source).or_default().push(row);
    }
    let mut threads = Vec::new();
    for (source, rows) in by_source {
        let workers = if source == Source::Sparkle { 3 } else { 1 };
        let queue = Arc::new(Mutex::new(rows.into_iter().rev().collect::<Vec<_>>()));
        for _ in 0..workers {
            let queue = Arc::clone(&queue);
            let app = app.clone();
            threads.push(std::thread::spawn(move || loop {
                let Some(row) = queue.lock().unwrap_or_else(|e| e.into_inner()).pop() else { return };
                update_one(&app, row);
            }));
        }
    }
    for thread in threads {
        let _ = thread.join();
    }
}

/// The Update button of an app (`updateApp`).
#[tauri::command]
pub async fn updater_update(app: tauri::AppHandle, id: String) {
    let Some(row) = find_row(&snapshot(), &id) else { return };
    let _ = tauri::async_runtime::spawn_blocking(move || run_updates(&app, vec![row])).await;
}

/// "Update All" (`updateSelectedApps`).
#[tauri::command]
pub async fn updater_update_all(app: tauri::AppHandle) {
    let state = snapshot();
    if state.updating_all {
        return;
    }
    let rows: Vec<Row> = state.by_source.values().flatten().filter(|r| updatable_in_place(r, &state.region)).cloned().collect();
    with_state(|state| {
        state.updating_all = true;
        state.total_to_update = rows.len();
        state.completed_updates = 0;
    });
    say(&format!("Starting updates for {} selected app(s) across all sources...", rows.len()));
    let _ = tauri::async_runtime::spawn_blocking(move || run_updates(&app, rows)).await;
    with_state(|state| {
        state.updating_all = false;
        state.total_to_update = 0;
        state.completed_updates = 0;
    });
    say("All selected updates completed");
}

// MARK: - App Store

/// The App Store's page of an app, in the App Store app (`openInAppStore`).
#[tauri::command]
pub fn updater_open_in_app_store(url: String) -> Result<(), String> {
    let Some(rest) = url.strip_prefix("https://") else { return Err("Not an App Store address".to_string()) };
    if !rest.starts_with("apps.apple.com/") {
        return Err("Not an App Store address".to_string());
    }
    let status = std::process::Command::new("/usr/bin/open").arg(format!("macappstore://{rest}")).status().map_err(|e| e.to_string())?;
    status.success().then_some(()).ok_or_else(|| "The App Store could not be opened".to_string())
}

/// `AppStoreReset.reset()`.
#[tauri::command]
pub async fn updater_app_store_reset() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(bridge::app_store_reset).await.map_err(|e| e.to_string())?
}

// MARK: - Adoption

fn cask_candidates() -> Result<Vec<rules::CaskCandidate>, String> {
    static CASKS: Mutex<Option<Vec<rules::CaskCandidate>>> = Mutex::new(None);
    let mut guard = CASKS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(casks) = guard.as_ref() {
        return Ok(casks.clone());
    }
    let not_found = || "JWS file not found: cask.jws.json. Run 'brew update' first.".to_string();
    let file = crate::ui_brew_browse::jws_file(true).ok_or_else(not_found)?;
    let content = std::fs::read_to_string(&file).map_err(|_| not_found())?;
    let casks = rules::cask_candidates(&content, &crate::ui_brew_browse::codename(), crate::ui_brew_browse::ARM)
        .ok_or_else(|| format!("Failed to parse {}", file.display()))?;
    *guard = Some(casks.clone());
    Ok(casks)
}

fn app_for_adoption(path: &str) -> Result<UpdaterApp, String> {
    apps(false).into_iter().find(|a| a.path == path).ok_or_else(|| "App not found".to_string())
}

/// `findMatchingCasks`: the casks of Homebrew's catalogue that could be this app.
#[tauri::command]
pub async fn updater_matching_casks(path: String) -> Result<Vec<Adoptable>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let app = app_for_adoption(&path)?;
        let casks = cask_candidates()?;
        Ok(rules::matching_casks(&app.app_name, &app.bundle_identifier, &app.version, &casks))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// `validateManualCaskEntry`.
#[tauri::command]
pub async fn updater_manual_cask(path: String, token: String) -> Result<Option<Adoptable>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let app = app_for_adoption(&path)?;
        let casks = cask_candidates()?;
        Ok(rules::manual_cask(&token, &app.version, &casks))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// `adoptCask`; the window checks Homebrew again after.
#[tauri::command]
pub async fn updater_adopt(app: tauri::AppHandle, token: String) -> Result<(), BrewError> {
    say(&format!("Adopting {token} with Homebrew..."));
    tauri::async_runtime::spawn_blocking(move || crate::ui_brew::adopt(&app, &token))
        .await
        .map_err(|e| BrewError::Failed { message: e.to_string() })??;
    apps_changed();
    Ok(())
}

/// The console's and the row's text of a Homebrew error (`HomebrewError.errorDescription`).
fn brew_error_text(error: &BrewError) -> String {
    match error {
        BrewError::DependencyConflict { package, dependents } => format!("Cannot uninstall {package} because it is required by: {}", dependents.join(", ")),
        BrewError::AppAlreadyExists { package, path } => format!("Cannot install {package} because an app already exists at: {path}"),
        BrewError::FormulaConflict { package, conflicts } => format!("Cannot install {package} because of conflicts with: {conflicts}"),
        BrewError::Failed { message } => message.clone(),
    }
}
