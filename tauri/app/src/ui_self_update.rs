//! The updates of PwareCleaner itself (port of AlinFoundation's Updater and UpdaterService):
//! the releases of GitHub, the check at launch by frequency, the update sheet, the download,
//! the checks of the new copy (`pware_core::self_update`) and the swap, the announcements.
//!
//! The state lives here and reaches every window by the "self-update-state" event; the main
//! window shows the sheet, the badge and the overlay, the settings window the Update tab.

use std::sync::Mutex;
use std::time::Duration;

use objc2_foundation::{NSFileManager, NSFileManagerItemReplacementOptions, NSSearchPathDirectory, NSSearchPathDomainMask, NSString, NSURL};
use pware_core::self_update::{self as rules, Announcement, Frequency, Release};
use serde::Serialize;
use serde_json::Value;
use tauri::{Emitter, Manager};

use crate::prefs;

/// A release as the window shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseView {
    id: u64,
    tag: String,
    name: String,
    body: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelfUpdateState {
    current: String,
    releases: Vec<ReleaseView>,
    update_available: bool,
    /// The update sheet is open in the main window.
    sheet: bool,
    /// "No Update" asked from the menu or the settings (the sheet says so).
    force: bool,
    /// "Force Update": the newest release offered even when it is not newer.
    force_update: bool,
    /// GitHub could not be reached for the check the sheet shows.
    unreachable: bool,
    progress_text: String,
    progress: f64,
    frequency: &'static str,
    /// Next check, in milliseconds since 1970 (none for "Never").
    next_check: Option<f64>,
    announcement: Option<AnnouncementView>,
    announcement_available: bool,
    /// The announcement sheet asked from the settings ("Announcement").
    announcement_sheet: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnnouncementView {
    version: String,
    features: Vec<String>,
    caveats: Vec<String>,
}

#[derive(Default)]
struct Inner {
    state: SelfUpdateState,
    releases: Vec<Release>,
    installing: bool,
}

static STATE: Mutex<Option<Inner>> = Mutex::new(None);

fn with_state<T>(change: impl FnOnce(&mut Inner) -> T) -> T {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let inner = guard.get_or_insert_with(|| {
        let mut inner = Inner::default();
        inner.state.current = current_version();
        inner
    });
    let result = change(inner);
    refresh_schedule(&mut inner.state);
    let snapshot = inner.state.clone();
    drop(guard);
    if let Some(app) = prefs::app_handle() {
        let _ = app.emit("self-update-state", snapshot);
    }
    result
}

fn log(text: &str) {
    pware_helper::log(&format!("Updater: {text}"));
}

fn current_version() -> String {
    prefs::app_handle().map(|app| app.package_info().version.to_string()).unwrap_or_default()
}

fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
        - rules::REFERENCE_DATE_OFFSET
}

fn frequency() -> Frequency {
    Frequency::from_raw(prefs::get(rules::KEY_UPDATE_FREQUENCY).as_ref().and_then(Value::as_str))
}

/// This app's own date only: the Swift app's says when the Swift app checks.
fn next_update_date() -> Option<f64> {
    prefs::get(rules::KEY_NEXT_UPDATE_DATE).as_ref().and_then(Value::as_f64)
}

fn plan_next_check() {
    let next = rules::next_update_date(frequency(), now());
    let _ = prefs::set(rules::KEY_NEXT_UPDATE_DATE, &Value::from(next));
}

fn refresh_schedule(state: &mut SelfUpdateState) {
    let frequency = frequency();
    state.frequency = frequency.raw();
    state.next_check = match frequency {
        Frequency::Never => None,
        _ => next_update_date().map(|d| (d + rules::REFERENCE_DATE_OFFSET) * 1000.0),
    };
}

fn view(release: &Release) -> ReleaseView {
    ReleaseView {
        id: release.id,
        tag: release.tag_name.clone(),
        name: release.name.clone().unwrap_or_default(),
        body: release.body.clone().unwrap_or_default(),
    }
}

fn curl(args: &[&str], seconds: u64) -> Result<String, String> {
    let mut command = std::process::Command::new("/usr/bin/curl");
    command.args(["-fsSL", "--max-time", &seconds.to_string(), "-H", "X-GitHub-Api-Version: 2022-11-28"]).args(args);
    let output = crate::user_env::run(command, Duration::from_secs(seconds + 5)).map_err(|e| e.to_string())?;
    if output.success {
        Ok(output.stdout)
    } else {
        Err(output.stderr.trim().to_string())
    }
}

/// `fetchReleases`: this app's 3 newest releases, or None when GitHub could not be read.
fn fetch_releases() -> Option<Vec<Release>> {
    let answer = curl(&["--max-filesize", "8000000", "-H", "Accept: application/vnd.github+json", &rules::releases_url()], 30);
    match answer.as_deref().map(rules::parse_releases) {
        Ok(Some(releases)) => Some(rules::own_releases(releases, crate::ui_lipo::machine_is_arm())),
        Ok(None) => {
            log("unexpected answer from GitHub");
            None
        }
        Err(error) => {
            log(&format!("cannot read the releases: {error}"));
            None
        }
    }
}

fn store_releases(inner: &mut Inner, releases: Vec<Release>) {
    inner.state.releases = releases.iter().map(view).collect();
    inner.releases = releases;
}

/// `loadGithubReleases` then `checkForUpdate`.
fn check(sheet: bool, force: bool, force_update: bool) {
    let fetched = fetch_releases();
    let current = current_version();
    with_state(|inner| {
        inner.state.unreachable = fetched.is_none();
        if let Some(releases) = fetched {
            store_releases(inner, releases);
        }
        inner.state.update_available = inner.releases.first().is_some_and(|r| rules::is_newer(&r.tag_name, &current));
        if sheet {
            inner.state.sheet = true;
            inner.state.force = force && !inner.state.update_available;
            inner.state.force_update = force_update;
        } else {
            inner.state.sheet = false;
            inner.state.force = false;
            inner.state.force_update = false;
        }
    });
    if sheet {
        show_main_window();
    }
}

fn show_main_window() {
    let Some(app) = prefs::app_handle() else { return };
    let shown = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(window) = shown.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
    });
}

/// At launch (`checkAndUpdateIfNeeded`, then `checkForAnnouncement`).
pub fn launch_check() {
    let frequency = frequency();
    if frequency == Frequency::Never {
        with_state(|_| ());
        return;
    }
    if rules::check_due(frequency, now(), next_update_date()) {
        log("performing update check");
        check(false, false, false);
        plan_next_check();
        with_state(|_| ());
    } else {
        // `checkReleaseNotes`: the notes of the Update tab.
        let fetched = fetch_releases();
        with_state(|inner| {
            if let Some(releases) = fetched {
                store_releases(inner, releases);
            }
            let current = current_version();
            inner.state.update_available = inner.releases.first().is_some_and(|r| rules::is_newer(&r.tag_name, &current));
        });
    }
    check_announcement(false);
}

#[tauri::command]
pub fn self_update_state() -> SelfUpdateState {
    with_state(|inner| inner.state.clone())
}

/// `checkForUpdates(sheet:force:forceUpdate:)`.
#[tauri::command]
pub async fn self_update_check(sheet: bool, force: bool, force_update: bool) {
    if frequency() == Frequency::Never && !force && !force_update {
        return;
    }
    let _ = tauri::async_runtime::spawn_blocking(move || check(sheet, force, force_update)).await;
}

#[tauri::command]
pub fn self_update_close_sheet() {
    with_state(|inner| {
        inner.state.sheet = false;
        inner.state.force = false;
        inner.state.force_update = false;
    });
}

/// The frequency picker: saved, next check planned, then a check without the sheet.
#[tauri::command]
pub async fn self_update_set_frequency(frequency: String) -> Result<(), String> {
    let frequency = Frequency::from_raw(Some(&frequency));
    prefs::set(rules::KEY_UPDATE_FREQUENCY, &Value::from(frequency.raw()))?;
    plan_next_check();
    with_state(|_| ());
    if frequency != Frequency::Never {
        let _ = tauri::async_runtime::spawn_blocking(|| check(false, false, false)).await;
    }
    Ok(())
}

/// Where the app is, for the "move it to Applications" alert asked before an update.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Placement {
    in_applications: bool,
    app_name: String,
}

#[tauri::command]
pub fn self_update_placement() -> Placement {
    let bundle = installed_bundle();
    let folder = bundle.rsplit_once('/').map(|(folder, _)| folder.to_string()).unwrap_or_default();
    let app_name = bundle.rsplit('/').next().unwrap_or_default().trim_end_matches(".app").to_string();
    Placement { in_applications: rules::in_applications_folder(&folder, &crate::searches::home()), app_name }
}

fn installed_bundle() -> String {
    objc2_foundation::NSBundle::mainBundle().bundlePath().to_string()
}

fn progress(value: f64, text: Option<&str>) {
    with_state(|inner| {
        if let Some(text) = text {
            inner.state.progress_text = text.to_string();
        }
        inner.state.progress = value;
    });
}

/// `downloadUpdate` then `unzipAndReplace`. The texts are catalog keys.
#[tauri::command]
pub async fn self_update_install() {
    let started = with_state(|inner| !std::mem::replace(&mut inner.installing, true));
    if !started {
        return;
    }
    let _ = tauri::async_runtime::spawn_blocking(|| {
        match install() {
            Ok(()) => {
                with_state(|inner| {
                    inner.state.progress_text = "Update completed".into();
                    inner.state.progress = 1.0;
                });
                plan_next_check();
            }
            Err((text, detail)) => {
                log(&detail);
                progress(0.0, Some(text));
            }
        }
        with_state(|inner| inner.installing = false);
    })
    .await;
}

type Failure = (&'static str, String);

fn install() -> Result<(), Failure> {
    progress(0.1, Some("Update in progress"));
    let release = with_state(|inner| inner.releases.first().cloned()).ok_or(("No releases available", "no release".to_string()))?;
    let arm = crate::ui_lipo::machine_is_arm();
    let asset = rules::select_asset(&release.assets, arm).cloned().ok_or(("No downloadable update found", "no asset for this Mac".to_string()))?;
    if !asset.url.starts_with("https://api.github.com/") {
        return Err(("Invalid download URL", asset.url));
    }
    // What the new copy must be, known before anything is downloaded.
    let signature = pware_xpc::own_signature()
        .ok_or(("Update rejected: signature check failed", "running app has no Team ID; refusing to self-update".to_string()))?;
    let requirement = rules::update_requirement(&signature.identifier, &signature.team_id);
    progress(0.2, None);

    let folder = format!("{}/Library/Application Support/PwareCleaner", crate::searches::home());
    std::fs::create_dir_all(&folder).map_err(|e| ("Failed to save update", e.to_string()))?;
    let archive = format!("{folder}/{}", asset.name);
    let _ = std::fs::remove_file(&archive);
    let downloaded = curl(&["--max-filesize", "600000000", "-H", "Accept: application/octet-stream", "-o", &archive, &asset.url], 900);
    let result = downloaded
        .map_err(|e| ("Download failed", e))
        .and_then(|_| {
            progress(0.4, None);
            replace_from(&archive, &requirement)
        });
    let _ = std::fs::remove_file(&archive);
    result
}

/// Extracts into a private staging folder, checks the copy, then swaps it in.
fn replace_from(archive: &str, requirement: &str) -> Result<(), Failure> {
    let rejected = |detail: String| ("Update rejected: signature check failed", detail);
    let installed = installed_bundle();
    progress(0.5, None);
    let staging = staging_folder(&installed).map_err(rejected)?;
    let result = (|| {
        let status = std::process::Command::new("/usr/bin/ditto").args(["-xk", archive, &staging]).status().map_err(|e| rejected(e.to_string()))?;
        if !status.success() {
            return Err(rejected(format!("ditto failed with status {status}")));
        }
        progress(0.6, None);
        let entries: Vec<(String, bool)> = std::fs::read_dir(&staging)
            .map_err(|e| rejected(e.to_string()))?
            .flatten()
            .map(|e| (e.file_name().to_string_lossy().to_string(), e.file_type().is_ok_and(|t| t.is_symlink())))
            .collect();
        let expected = installed.rsplit('/').next().unwrap_or_default();
        let name = rules::locate_single_app(&entries, expected).map_err(rejected)?;
        let new_app = format!("{staging}/{name}");
        pware_xpc::check_bundle_code(&new_app, requirement).map_err(rejected)?;
        let new_version = plist::Value::from_file(format!("{new_app}/Contents/Info.plist"))
            .ok()
            .and_then(|v| v.as_dictionary().and_then(|d| d.get("CFBundleShortVersionString")).and_then(|v| v.as_string().map(str::to_string)));
        rules::check_not_older(new_version.as_deref(), &current_version()).map_err(rejected)?;
        log("downloaded app signature verified");
        progress(0.8, None);
        if let Err(error) = replace_item(&installed, &new_app) {
            log(&format!("replace without privileges failed ({error}), asking for admin rights"));
            let command = rules::admin_install_command(&new_app, &installed, requirement, "0:0", rules::ROOT_WORK_TEMPLATE);
            crate::removal::run_with_admin_prompt(&command).map_err(|e| ("Update failed - check permissions", e))?;
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&staging);
    result
}

/// A folder of this user on the volume of the app (`.itemReplacementDirectory`).
fn staging_folder(installed: &str) -> Result<String, String> {
    let manager = NSFileManager::defaultManager();
    let url = NSURL::fileURLWithPath(&NSString::from_str(installed));
    manager
        .URLForDirectory_inDomain_appropriateForURL_create_error(NSSearchPathDirectory::ItemReplacementDirectory, NSSearchPathDomainMask::UserDomainMask, Some(&url), true)
        .ok()
        .and_then(|url| url.path())
        .map(|p| p.to_string())
        .ok_or_else(|| "cannot make a staging folder".to_string())
}

fn replace_item(installed: &str, new_app: &str) -> Result<(), String> {
    let manager = NSFileManager::defaultManager();
    let original = NSURL::fileURLWithPath(&NSString::from_str(installed));
    let replacement = NSURL::fileURLWithPath(&NSString::from_str(new_app));
    manager
        .replaceItemAtURL_withItemAtURL_backupItemName_options_resultingItemURL_error(&original, &replacement, None, NSFileManagerItemReplacementOptions(0), None)
        .map_err(|e| e.localizedDescription().to_string())
}

/// "Restart": the app reopens itself a second later, then quits.
#[tauri::command]
pub fn self_update_relaunch(app: tauri::AppHandle) {
    let arguments = rules::relaunch_arguments(&installed_bundle(), 1.0);
    if std::process::Command::new("/bin/sh").args(&arguments).spawn().is_ok() {
        app.exit(0);
    }
}

// MARK: - Announcements

fn announcement_view(entry: &Announcement, version: &str) -> AnnouncementView {
    AnnouncementView { version: version.to_string(), features: entry.features.clone(), caveats: entry.caveats.clone().unwrap_or_default() }
}

/// `checkForAnnouncement(force:)`.
fn check_announcement(force: bool) {
    if frequency() == Frequency::Never && !force {
        return;
    }
    let answer = curl(&["--max-filesize", "2000000", "-H", "Accept: application/vnd.github.raw", &rules::announcements_url()], 30);
    let current = current_version();
    let last_viewed = prefs::get(rules::KEY_LAST_VIEWED_VERSION).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    match answer {
        Ok(json) => with_state(|inner| {
            let (entry, available) = rules::parse_announcement(&json, &current)
                .unwrap_or_else(|| (Announcement { features: vec![rules::NO_ANNOUNCEMENT.into()], caveats: None }, false));
            inner.state.announcement = Some(announcement_view(&entry, &current));
            inner.state.announcement_available = force || (last_viewed != current && available);
            if force {
                inner.state.announcement_sheet = true;
            }
        }),
        Err(error) => log(&format!("error fetching announcement JSON from GitHub: {error}")),
    }
}

/// "Announcement" of the Update tab (`resetAnnouncementAlert`).
#[tauri::command]
pub async fn self_update_announcement() {
    let _ = tauri::async_runtime::spawn_blocking(|| check_announcement(true)).await;
}

/// "Close" of the announcement (`markAnnouncementAsViewed`).
#[tauri::command]
pub fn self_update_announcement_viewed() {
    let current = current_version();
    if !current.is_empty() {
        let _ = prefs::set(rules::KEY_LAST_VIEWED_VERSION, &Value::from(current));
    }
    with_state(|inner| {
        inner.state.announcement_available = false;
        inner.state.announcement_sheet = false;
    });
}
