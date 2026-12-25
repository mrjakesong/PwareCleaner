//! What the files view asks for (port of `showAppInFiles` and the post-processing of
//! AppPathFinder in Logic/AppPathsFetch.swift, and of the removal in Views/FilesView/FilesView.swift
//! and Views/Components/AppProtectionAlerts.swift).
//!
//! The search is `searches::find_files`, the same as the command line's; here each file found
//! gets what the list shows: its name in the Finder, its size, its badges, and whether it is
//! selected at first.

use std::collections::BTreeSet;

use objc2::MainThreadMarker;
use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSAlertStyle};
use objc2_foundation::NSString;
use pware_core::app_list::AppInfo;
use pware_core::app_protection::{self, app_protection, LooseSpotlightMatches, Protection};
use pware_core::app_files::Sensitivity;
use pware_core::file_details::{self, Arch, Category};
use tauri::Manager;

use crate::searches::{self, home, Settings};
use crate::ui_apps::format_bytes;

/// The loose Spotlight matches of the searches made so far (`LooseSpotlightMatches.shared`).
#[derive(Default)]
pub struct Loose(pub LooseSpotlightMatches);

/// The app, as the sidebar of the files view shows it.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppDetails {
    pub path: String,
    pub name: String,
    pub version: String,
    pub build_number: Option<String>,
    pub bundle_identifier: String,
    pub system: bool,
    pub web_app: bool,
    pub wrapped: bool,
    pub steam: bool,
    pub arch: Arch,
    pub sparkle: bool,
    pub app_store: bool,
    /// The Homebrew cask of the app (`AppInfo.cask`): the "brew" badge, the cleanup by Homebrew
    /// after a removal, no adoption offered.
    pub cask: Option<String>,
    /// Seconds since 1970.
    pub creation_date: Option<f64>,
    pub date_added: Option<f64>,
    pub content_change_date: Option<f64>,
    pub last_used_date: Option<f64>,
}

/// One file found, as a line of the list shows it (`FileDetailsItem`).
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileRow {
    pub path: String,
    /// The name the Finder shows (`showLocalized`).
    pub name: String,
    pub size: i64,
    pub size_text: String,
    pub category: Category,
    /// An app inside a folder of the Applications folder (`isNested`).
    pub nested: bool,
    /// "container", "script" or "plist" (`folderImages`).
    pub badge: Option<&'static str>,
    /// "personal", "loose" or "shared" (`UserContentWarningBadge`), and for the files of an app
    /// "copy" or "guess" (`AppFiles`): never selected at first.
    pub warning: Option<&'static str>,
    /// Tied to the app by the user from the orphaned files ("Unlink File").
    pub associated: bool,
    /// Only Spotlight found it, among files that are not the app's (`AppFiles::by_spotlight`):
    /// listed apart, and left out of the size of the app's files.
    pub by_spotlight: bool,
    /// In the Trash: cannot be ticked.
    pub in_trash: bool,
    /// The file whose icon is shown; None for a folder whose name ends in .app (`getSmartIcon`).
    pub icon_path: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesFound {
    pub app: AppDetails,
    pub files: Vec<FileRow>,
    /// Ticked at first (`automaticSelection`).
    pub selected: Vec<String>,
}

fn seconds(time: Option<std::time::SystemTime>) -> Option<f64> {
    time.and_then(|t| t.duration_since(std::time::SystemTime::UNIX_EPOCH).ok()).map(|d| d.as_secs_f64())
}

pub(crate) fn details(app: &AppInfo) -> AppDetails {
    let info = plist::Value::from_file(format!("{}/Contents/Info.plist", app.path)).ok().and_then(plist::Value::into_dictionary);
    let exists = |p: &str| std::path::Path::new(p).exists();
    // The app read from its bundle (as the command line reads it) has no dates: Spotlight
    // has them, as for the app list.
    let metadata = pware_mac::spotlight_metadata(&app.path);
    let date = |own: Option<std::time::SystemTime>, pick: fn(&pware_core::app_list::Metadata) -> Option<std::time::SystemTime>| {
        seconds(own.or_else(|| metadata.as_ref().and_then(pick)))
    };
    AppDetails {
        path: app.path.clone(),
        name: app.app_name.clone(),
        version: app.version.clone(),
        build_number: app.build_number.clone(),
        bundle_identifier: app.bundle_identifier.clone(),
        system: app.system,
        web_app: app.web_app,
        wrapped: app.wrapped,
        steam: app.steam,
        arch: file_details::app_architecture(&app.path),
        sparkle: info.as_ref().is_some_and(file_details::uses_sparkle),
        app_store: file_details::from_app_store(&app.path, app.wrapped, &exists),
        cask: crate::ui_updater::cask_of(&app.app_name, &app.path, &app.bundle_identifier).map(|c| c.0),
        creation_date: date(app.creation_date, |m| m.creation_date),
        date_added: date(app.date_added, |m| m.date_added),
        content_change_date: date(app.content_change_date, |m| m.content_change_date),
        last_used_date: date(app.last_used_date, |m| m.last_used_date),
    }
}

fn parent(path: &str) -> &str {
    path.trim_end_matches('/').rsplit_once('/').map_or("", |(p, _)| p)
}

/// The size the list shows (`spotlightSizeForURL`): a folder (an app bundle too) is measured
/// file by file; a file by Spotlight's logical size, else its own.
fn size(path: &str) -> i64 {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() => pware_core::app_list::logical_size(path),
        Ok(m) => pware_mac::spotlight_metadata(path).and_then(|md| md.logical_size).unwrap_or(m.len() as i64),
        Err(_) => 0,
    }
}

fn name(path: &str) -> String {
    let last = pware_core::paths::last_component(path).to_string();
    if !std::path::Path::new(path).exists() {
        return last;
    }
    pware_mac::localized_name(path).unwrap_or(last)
}

/// A file as a line of the list shows it.
pub fn file_row(file: &str, size: i64, home: &str, loose: &LooseSpotlightMatches, associated: bool) -> FileRow {
    let warning = if app_protection::is_user_content_path(file, home) {
        Some("personal")
    } else if loose.contains(file) {
        Some("loose")
    } else if app_protection::needs_explicit_selection(file, home, loose) {
        Some("shared")
    } else {
        None
    };
    let fake_bundle = pware_core::paths::extension(file) == Some("app") && !std::path::Path::new(&format!("{file}/Contents")).is_dir();
    FileRow {
        path: file.to_string(),
        name: name(file),
        size,
        size_text: format_bytes(size),
        category: file_details::category(file, home),
        nested: file_details::is_nested(file, home),
        badge: file_details::folder_badge(file),
        warning,
        associated,
        by_spotlight: false,
        in_trash: file.contains(".Trash"),
        icon_path: (!fake_bundle).then(|| file.to_string()),
    }
}

/// The files of the app at `path`, searched with the sensitivity chosen for it in the sidebar
/// (0 Strict, 1 Enhanced, 2 Deep), else the one of the settings.
#[tauri::command]
pub async fn app_files(app: tauri::AppHandle, path: String, sensitivity: Option<u8>) -> Result<FilesFound, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let home = home();
        let mut settings = Settings::load(&home);
        if let Some(level) = sensitivity {
            settings.sensitivity = match level {
                1 => Sensitivity::Enhanced,
                2 => Sensitivity::Deep,
                _ => Sensitivity::Strict,
            };
        }
        let started = std::time::Instant::now();
        let step = |what: &str| pware_helper::log(&format!("Files: {what} ({} ms) {path}", started.elapsed().as_millis()));
        step("search started");
        let (info, found) = searches::find_files(&path, &settings)?;
        step(&format!("{} found", found.paths.len()));
        let loose = &app.state::<Loose>().0;
        loose.record(&found.loose, &found.confirmed);
        let associated: BTreeSet<&String> = settings.associations.values().flatten().collect();
        let by_spotlight = found.by_spotlight();
        let container = info.wrapped.then(|| parent(parent(&info.path)).to_string());
        let sizes = sizes(&found.paths);
        step("sizes measured");
        let files = found
            .paths
            .iter()
            .zip(sizes)
            .map(|(file, size)| {
                let mut row = file_row(file, size, &home, loose, associated.contains(file));
                // The search knows more than "loose" about what it leaves unselected.
                if row.warning == Some("loose") {
                    if found.of_other_copy.contains(file) {
                        row.warning = Some("copy");
                    } else if found.guessed.contains(file) {
                        row.warning = Some("guess");
                    }
                }
                // A file the user tied to the app is one of its files, however it was found.
                row.by_spotlight = !row.associated && by_spotlight.contains(file.as_str());
                if container.as_deref() == Some(file.as_str()) {
                    row.icon_path = Some(info.path.clone());
                }
                row
            })
            .collect();
        step("names read");
        let selected = app_protection::automatic_selection(&found.paths, &info.path, &home, loose).into_iter().collect();
        let app = details(&info);
        step("answered");
        Ok(FilesFound { app, files, selected })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The sizes of the files, measured a few at a time.
fn sizes(paths: &[String]) -> Vec<i64> {
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8);
    let chunk = paths.len().div_ceil(workers).max(1);
    std::thread::scope(|scope| {
        let handles: Vec<_> =
            paths.chunks(chunk).map(|part| (part.len(), scope.spawn(move || part.iter().map(|p| size(p)).collect::<Vec<i64>>()))).collect();
        // A part that could not be measured counts for nothing, and keeps its place: without
        // its sizes, those of the next parts would go to the wrong files.
        handles.into_iter().flat_map(|(count, h)| h.join().unwrap_or_else(|_| vec![0; count])).collect()
    })
}

/// An alert of AppKit (`NSAlert`), run on the main thread; returns the index of the button
/// chosen (the last one when the alert could not be shown).
pub fn alert(app: &tauri::AppHandle, style: &str, title: &str, message: &str, buttons: &[String]) -> usize {
    let (sender, receiver) = std::sync::mpsc::channel();
    let (style, title, message, buttons) = (style.to_string(), title.to_string(), message.to_string(), buttons.to_vec());
    let last = buttons.len().saturating_sub(1);
    let shown = app.run_on_main_thread(move || {
        let Some(mtm) = MainThreadMarker::new() else { return };
        let alert = NSAlert::new(mtm);
        alert.setAlertStyle(match style.as_str() {
            "warning" => NSAlertStyle::Warning,
            "critical" => NSAlertStyle::Critical,
            _ => NSAlertStyle::Informational,
        });
        alert.setMessageText(&NSString::from_str(&title));
        alert.setInformativeText(&NSString::from_str(&message));
        for button in &buttons {
            alert.addButtonWithTitle(&NSString::from_str(button));
        }
        let response = alert.runModal();
        let _ = sender.send((response - NSAlertFirstButtonReturn).max(0) as usize);
    });
    if shown.is_err() {
        return last;
    }
    receiver.recv().unwrap_or(last)
}

/// An alert asked by the window (`showCustomAlert`): the index of the button chosen.
#[tauri::command]
pub async fn show_alert(app: tauri::AppHandle, style: String, title: String, message: String, buttons: Vec<String>) -> usize {
    tauri::async_runtime::spawn_blocking(move || alert(&app, &style, &title, &message, &buttons)).await.unwrap_or(usize::MAX)
}

/// The texts of the alerts before a removal, translated by the window.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemovalTexts {
    pub system_title: String,
    pub system_message: String,
    pub protected_title: String,
    pub protected_message: String,
    pub ok: String,
    pub open_title: String,
    pub open_message: String,
    pub remove_anyway: String,
    pub cancel: String,
}

/// Before the files of an app are removed (`refuseRemovalIfProtected`, then
/// `confirmRemovalOfRunningApp`): a protected app or an app of macOS is refused (unless it is
/// already in the Trash, put there by the user); an open app is removed only after
/// "Remove Anyway" when running apps are protected.
#[tauri::command]
pub async fn confirm_removal(app: tauri::AppHandle, path: String, bundle_identifier: String, texts: RemovalTexts) -> bool {
    tauri::async_runtime::spawn_blocking(move || {
        let settings = Settings::load(&home());
        if !path.contains(".Trash") {
            let resolved = app_protection::resolved_path(&path);
            let refusal = match app_protection(&resolved, &bundle_identifier, &settings.protected_apps) {
                Protection::None => None,
                Protection::MacOs => Some((&texts.system_title, &texts.system_message)),
                Protection::User => Some((&texts.protected_title, &texts.protected_message)),
            };
            if let Some((title, message)) = refusal {
                pware_helper::log(&format!("Removal refused, protected app: {path}"));
                alert(&app, "informational", title, message, std::slice::from_ref(&texts.ok));
                return false;
            }
        }
        if settings.protect_running_apps && crate::removal::is_running(&bundle_identifier) {
            let buttons = [texts.remove_anyway.clone(), texts.cancel.clone()];
            return alert(&app, "warning", &texts.open_title, &texts.open_message, &buttons) == 0;
        }
        true
    })
    .await
    .unwrap_or(false)
}

/// What a removal of the files view did.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Removed {
    /// Gone from where they were: moved to the Trash, or already missing.
    pub gone: Vec<String>,
    /// The app itself is gone (or was already in the Trash): the app leaves the list.
    pub app_removed: bool,
    pub error: Option<String>,
    /// macOS keeps this app out of the Trash and of app data folders (no Full Disk Access).
    pub no_full_disk_access: bool,
}

/// Removes the ticked files of an app (`handleUninstallAction`): the app is asked to quit,
/// Sentinel is paused, the files go to one folder of the Trash, ready to be put back.
///
/// Only the files that really left their place leave the list: the Swift app took every
/// ticked file off the list, even those that could not be moved, so they looked removed.
#[tauri::command]
pub async fn remove_app_files(
    app: tauri::AppHandle,
    path: String,
    bundle_identifier: String,
    name: String,
    wrapped: bool,
    files: Vec<String>,
) -> Result<Removed, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let settings = Settings::load(&home());
        // Checked here too, whatever the window asked before (`confirm_removal`): nothing of a
        // protected app or of an app of macOS is removed.
        if !path.contains(".Trash")
            && !matches!(app_protection(&app_protection::resolved_path(&path), &bundle_identifier, &settings.protected_apps), Protection::None)
        {
            pware_helper::log(&format!("Removal refused, protected app: {path}"));
            return Removed { gone: Vec::new(), app_removed: false, error: Some(format!("{name} is protected and cannot be removed.")), no_full_disk_access: false };
        }
        crate::removal::quit_running_app(&bundle_identifier);
        let done = crate::removal::remove(&files, Some(&name), &settings.app_folders, false);
        crate::ui_history::removed(&app, &done);
        if let Some(error) = &done.error {
            pware_helper::log(&format!("Trash Error: {error}"));
        }
        let gone: Vec<String> = files.iter().filter(|f| std::fs::symlink_metadata(f).is_err()).cloned().collect();
        // Gone with a folder that held it, too (the list can show that folder instead of the app).
        let container = wrapped.then(|| parent(parent(&path)).to_string());
        let app_removed = path.contains(".Trash")
            || std::fs::symlink_metadata(&path).is_err()
            || container.is_some_and(|c| std::fs::symlink_metadata(c).is_err());
        Removed { gone, app_removed, no_full_disk_access: done.error.is_some() && crate::removal::trash_closed_to_this_app(), error: done.error }
    })
    .await
    .map_err(|e| e.to_string())
}

/// Unties a file from the app ("Unlink File", `removeSingleZombieAssociation`): it is no
/// longer listed with the app, and no longer an exception of the orphaned files search.
#[tauri::command]
pub fn unlink_file(app_path: String, file: String) -> Result<(), String> {
    let mut settings = Settings::load(&home());
    if let Some(files) = settings.associations.get_mut(&app_path) {
        files.retain(|f| f != &file);
        if files.is_empty() {
            settings.associations.remove(&app_path);
        }
    }
    let json = serde_json::to_vec(&settings.associations).map_err(|e| e.to_string())?;
    crate::prefs::set_data("settings.general.zombie.associations", json)?;
    let exceptions: Vec<serde_json::Value> =
        settings.orphan_exclusions.iter().filter(|p| **p != file).map(|p| serde_json::Value::from(p.as_str())).collect();
    if exceptions.len() != settings.orphan_exclusions.len() {
        crate::prefs::set("settings.folders.zombie", &serde_json::Value::Array(exceptions))?;
    }
    Ok(())
}

/// Shows a file in the Finder (`NSWorkspace.selectFile`).
#[tauri::command]
pub fn reveal_in_finder(path: String) {
    let _ = std::process::Command::new("/usr/bin/open").arg("-R").arg(&path).status();
}

/// Opens a file or an app (`NSWorkspace.open`).
#[tauri::command]
pub fn open_path(path: String) {
    let _ = std::process::Command::new("/usr/bin/open").arg(&path).status();
}

/// Copies a path to the clipboard (`copyToClipboard`).
#[tauri::command]
pub fn copy_text(text: String) {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
    let pasteboard = NSPasteboard::generalPasteboard();
    pasteboard.clearContents();
    pasteboard.setString_forType(&NSString::from_str(&text), unsafe { NSPasteboardTypeString });
}

/// Quits the app (one-shot mode: after the removal of an app opened from outside).
#[tauri::command]
pub fn quit_app(app: tauri::AppHandle) {
    app.exit(0);
}

/// The app has Full Disk Access (`attemptFDACheck` of PermissionsSheetView.swift): one of the
/// folders macOS keeps from other apps can be read. Without it macOS may also stop a search
/// in the middle to ask for a folder (seen for the Media Library), so the window says so.
#[tauri::command]
pub async fn full_disk_access() -> bool {
    tauri::async_runtime::spawn_blocking(has_full_disk_access).await.unwrap_or(false)
}

/// What `full_disk_access` answers, for the Rust side.
pub fn has_full_disk_access() -> bool {
    let home = home();
    let folders = ["Library/Containers/com.apple.stocks", "Library/Safari", "Library/Mail"];
    for attempt in 0..2 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        for folder in folders {
            let path = format!("{home}/{folder}");
            let readable = std::ffi::CString::new(path.as_str()).is_ok_and(|c| unsafe { libc::access(c.as_ptr(), libc::R_OK) } == 0);
            if readable || std::fs::read_dir(&path).is_ok() {
                return true;
            }
        }
    }
    false
}

/// System Settings > Privacy & Security > Full Disk Access.
#[tauri::command]
pub fn open_full_disk_access_settings() {
    let _ = std::process::Command::new("/usr/bin/open").arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles").status();
}
