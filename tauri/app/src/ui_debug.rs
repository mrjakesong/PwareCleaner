//! The debug items of the Help menu and PwareCleaner › Uninstall PwareCleaner (port of
//! `exportDebugInfo`, `exportUpdaterDebugInfo`, `getSystemDebugString` and
//! `uninstallPwareCleaner` of Logic/Logic.swift and Logic/Utilities.swift, and of
//! AlinFoundation's `LogStorage`/`ConsoleView`).
//!
//! The Debug Console window shows the last 50 lines of the app's log (`pware_helper::log`,
//! the `printOS` of the Swift app).

use objc2_app_kit::{NSModalResponseOK, NSOpenPanel};
use objc2_foundation::{NSDate, NSDateFormatter, NSDateFormatterStyle, NSProcessInfo, NSString};
use pware_core::debug_info::{self, AppDebug, SystemInfo};
use pware_core::self_uninstall;
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

use crate::searches::{home, Settings};
use crate::services::{self, Which};
use crate::ui_apps::format_bytes;

/// The local time as the Swift app wrote it (`DateFormatter.localizedString`, medium time
/// style), with the medium date before it when asked.
pub fn local_time(with_date: bool) -> String {
    let formatter = NSDateFormatter::new();
    formatter.setDateStyle(if with_date { NSDateFormatterStyle::MediumStyle } else { NSDateFormatterStyle::NoStyle });
    formatter.setTimeStyle(NSDateFormatterStyle::MediumStyle);
    formatter.stringFromDate(&NSDate::now()).to_string()
}

// MARK: - Debug Console

/// A line of the log: seconds since 1970 and the text.
#[derive(Debug, Clone, serde::Serialize)]
pub struct LogLine {
    pub time: f64,
    pub text: String,
}

#[tauri::command]
pub fn debug_logs() -> Vec<LogLine> {
    pware_helper::recent_logs().into_iter().map(|(time, text)| LogLine { time, text }).collect()
}

#[tauri::command]
pub fn clear_debug_logs() {
    pware_helper::clear_recent_logs();
}

/// Help › Debug Console (⌘D): a window of 600 × 400, as `windowController.open` made it.
/// Async for the same reason as `open_settings`.
#[tauri::command]
pub async fn open_debug_console(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("console") {
        let _ = window.unminimize();
        return window.set_focus().map_err(|e| e.to_string());
    }
    WebviewWindowBuilder::new(&app, "console", WebviewUrl::App("index.html#console".into()))
        .title("")
        .inner_size(600.0, 400.0)
        .min_inner_size(400.0, 250.0)
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true)
        .traffic_light_position(crate::windows::TRAFFIC_LIGHTS)
        .build()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

// MARK: - System text

fn bundle_value(key: &str) -> Option<String> {
    objc2_foundation::NSBundle::mainBundle()
        .objectForInfoDictionaryKey(&NSString::from_str(key))
        .and_then(|v| v.downcast::<NSString>().ok())
        .map(|s| s.to_string())
}

/// What `mach_task_basic_info.resident_size` gave the Swift app.
fn resident_size() -> Option<i64> {
    let mut info: libc::proc_taskinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_taskinfo>() as libc::c_int;
    // SAFETY: the buffer is a proc_taskinfo of the size given.
    let read = unsafe { libc::proc_pidinfo(libc::getpid(), libc::PROC_PIDTASKINFO, 0, (&mut info as *mut libc::proc_taskinfo).cast(), size) };
    (read == size).then_some(info.pti_resident_size as i64)
}

fn now_seconds() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// `getSystemDebugString`. The Swift app said "Full Disk Access" when TCC.db could be read;
/// here the same test as the permissions sheet.
pub fn system_text(app: &tauri::AppHandle) -> String {
    let process = NSProcessInfo::processInfo();
    let os = process.operatingSystemVersion();
    let version = app.package_info().version.to_string();
    let info = SystemInfo {
        version: bundle_value("CFBundleShortVersionString").unwrap_or(version),
        build: crate::ui_settings::build().to_string(),
        bundle_identifier: bundle_value("CFBundleIdentifier").unwrap_or_else(|| "unknown".into()),
        arm: cfg!(target_arch = "aarch64"),
        memory_usage: resident_size().map_or_else(|| "unknown".to_string(), format_bytes),
        os_version: process.operatingSystemVersionString().to_string(),
        os_build: format!("{}.{}.{}", os.majorVersion, os.minorVersion, os.patchVersion),
        system_memory: format_bytes(process.physicalMemory() as i64),
        cores: process.processorCount(),
        active_cores: process.activeProcessorCount(),
        uptime_seconds: process.systemUptime().max(0.0) as u64,
        full_disk_access: crate::ui_files::has_full_disk_access(),
        now_seconds: now_seconds(),
    };
    debug_info::system_text(&info)
}

// MARK: - Export

/// "Select Folder": the folder chosen, on the main thread.
fn choose_folder(app: &tauri::AppHandle, prompt: String) -> Option<String> {
    crate::ui_tools::on_main(app, move |mtm| {
        let panel = NSOpenPanel::openPanel(mtm);
        panel.setCanChooseFiles(false);
        panel.setCanChooseDirectories(true);
        panel.setAllowsMultipleSelection(false);
        panel.setPrompt(Some(&NSString::from_str(&prompt)));
        if panel.runModal() != NSModalResponseOK {
            return None;
        }
        panel.URL().and_then(|url| url.path()).map(|p| p.to_string())
    })
}

fn write_and_reveal(file: String, text: &str, what: &str) -> Result<(), String> {
    match std::fs::write(&file, text) {
        Ok(()) => {
            pware_helper::log(&format!("{what} saved successfully at {file}"));
            crate::ui_files::reveal_in_finder(file);
            Ok(())
        }
        Err(error) => {
            pware_helper::log(&format!("Error saving {}: {error}", what.to_lowercase()));
            Err(error.to_string())
        }
    }
}

fn date_text(seconds: Option<f64>) -> Option<String> {
    seconds.map(|s| debug_info::date_description(s.floor() as i64))
}

/// `AppInfo.getDebugString` for the app shown in the files view.
fn app_text(path: &str, files: &[(String, i64)]) -> Option<String> {
    let info = pware_core::app_list::app_info_from_bundle(path, &home(), &pware_mac::MacSystem)?;
    let details = crate::ui_files::details(&info);
    let cask = crate::ui_updater::cask_of(&info.app_name, &info.path, &info.bundle_identifier);
    let arch = serde_json::to_value(details.arch).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    let mut sorted: Vec<&(String, i64)> = files.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let app = AppDebug {
        app_name: info.app_name.clone(),
        bundle_identifier: info.bundle_identifier.clone(),
        path: info.path.clone(),
        version: info.version.clone(),
        build_number: info.build_number.clone(),
        arch,
        web_app: info.web_app,
        wrapped: info.wrapped,
        system: info.system,
        steam: info.steam,
        auto_updates: cask.as_ref().and_then(|c| c.1),
        cask: cask.map(|c| c.0),
        bundle_size: format_bytes(info.bundle_size),
        total_size: format_bytes(files.iter().map(|f| f.1).sum()),
        creation_date: date_text(details.creation_date),
        content_change_date: date_text(details.content_change_date),
        last_used_date: date_text(details.last_used_date),
        date_added: date_text(details.date_added),
        entitlements: info.entitlements.clone(),
        team_identifier: info.team_identifier.clone(),
        is_app_store: details.app_store,
        has_sparkle: details.sparkle,
        files: sorted.into_iter().map(|(p, s)| (p.clone(), format_bytes(*s))).collect(),
    };
    Some(debug_info::app_text(&app))
}

/// Help › Export Debug Info... (⇧⌘I): the system, and the app shown in the files view with
/// its files when there is one, in a text file of the folder chosen, shown in the Finder.
#[tauri::command]
pub async fn export_debug_info(app: tauri::AppHandle, prompt: String, app_path: Option<String>, files: Vec<(String, i64)>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(folder) = choose_folder(&app, prompt) else {
            pware_helper::log("Folder selection was canceled.");
            return Ok(());
        };
        let shown = app_path.as_deref().and_then(|path| {
            let text = app_text(path, &files)?;
            let info = pware_core::app_list::app_info_from_bundle(path, &home(), &pware_mac::MacSystem)?;
            Some((text, info.app_name, info.version))
        });
        let stamp = pware_core::trash::timestamp(std::time::SystemTime::now());
        let (name, text) = match &shown {
            Some((text, name, version)) => (debug_info::debug_file_name(Some((name, version)), &stamp), format!("{text}\n{}", system_text(&app))),
            None => (debug_info::debug_file_name(None, &stamp), system_text(&app)),
        };
        write_and_reveal(format!("{folder}/{name}"), &text, "Debug info")
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Help › Export Updater Debug Log... (⇧⌘U, Updates page): the system and the updater's
/// debug log; the log is cleared once written.
#[tauri::command]
pub async fn export_updater_debug_log(app: tauri::AppHandle, prompt: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(folder) = choose_folder(&app, prompt) else {
            pware_helper::log("Folder selection was canceled.");
            return Ok(());
        };
        let stamp = pware_core::trash::timestamp(std::time::SystemTime::now());
        let report = debug_info::updater_report(&crate::ui_updater::debug_log(), &local_time(true));
        let text = format!("{}\n\n{report}", system_text(&app));
        write_and_reveal(format!("{folder}/UpdaterDebugLog-{stamp}.txt"), &text, "Updater debug log")?;
        crate::ui_updater::clear_debug_log();
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

// MARK: - Uninstall PwareCleaner

/// The entries of the user's temporary and cache folders of macOS (`/var/folders/…/T` and
/// `…/C`) whose names name this app.
fn darwin_user_entries() -> Vec<String> {
    let folder = |name: libc::c_int| -> Option<String> {
        let mut buffer = vec![0u8; 1024];
        // SAFETY: the buffer is writable for its length.
        let length = unsafe { libc::confstr(name, buffer.as_mut_ptr().cast(), buffer.len()) };
        if length == 0 || length > buffer.len() {
            return None;
        }
        buffer.truncate(length - 1);
        String::from_utf8(buffer).ok().map(|p| p.trim_end_matches('/').to_string())
    };
    [libc::_CS_DARWIN_USER_TEMP_DIR, libc::_CS_DARWIN_USER_CACHE_DIR]
        .into_iter()
        .filter_map(folder)
        .flat_map(|dir| {
            std::fs::read_dir(&dir)
                .map(|entries| entries.flatten().map(|e| format!("{dir}/{}", e.file_name().to_string_lossy())).collect::<Vec<_>>())
                .unwrap_or_default()
        })
        .filter(|path| self_uninstall::names_this_app(path.rsplit('/').next().unwrap_or_default()))
        .collect()
}

/// PwareCleaner › Uninstall PwareCleaner, once confirmed by the window: Sentinel, the
/// Homebrew agent and the helper unregistered, the app and its files moved to the Trash
/// (`self_uninstall::files_to_remove`), then the app quits.
///
/// The helper is unregistered before the move: once the bundle is in the Trash macOS may no
/// longer find the service to remove. The files only root may move (the helper's journal,
/// the command line link) are then moved behind the administrator password.
#[tauri::command]
pub async fn uninstall_self(app: tauri::AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bundle = objc2_foundation::NSBundle::mainBundle().bundlePath().to_string();
        let home = home();
        let mut settings = Settings::load(&home);
        // This app's own files only: the search by name (Strict), never by content. At Deep
        // with the text content, Spotlight also found files that only cite the app (a usage
        // record of macOS, the sources of this app in a clone of its repository).
        settings.sensitivity = pware_core::app_files::Sensitivity::Strict;
        settings.search_text_content = false;
        settings.associations.clear();
        let ticked: Vec<String> = match crate::searches::find_files(&bundle, &settings) {
            Ok((info, found)) => {
                // As the files view: what only Spotlight found, by content, is never ticked.
                let loose = &app.state::<crate::ui_files::Loose>().0;
                loose.record(&found.loose, &found.confirmed);
                pware_core::app_protection::automatic_selection(&found.paths, &info.path, &home, loose).into_iter().collect()
            }
            Err(error) => {
                pware_helper::log(&format!("Uninstall: search failed: {error}"));
                Vec::new()
            }
        };
        // The folders macOS makes for the app in its temporary and cache folders (WebKit's,
        // "-1", "-2"…): the search found only one of two of the same name. Those System
        // Integrity Protection keeps (WebKit's in the temporary folder) are skipped by the
        // removal; macOS empties that folder itself.
        let mut ticked = ticked;
        ticked.extend(darwin_user_entries());
        let link_target = std::fs::read_link(pware_helper::protocol::CLI_LINK).ok().map(|t| t.to_string_lossy().into_owned());
        let cli_link = link_target.as_deref().map(|target| (pware_helper::protocol::CLI_LINK, target));
        let exists = |p: &str| std::fs::symlink_metadata(p).is_ok();
        let paths = self_uninstall::files_to_remove(&ticked, &bundle, &home, cli_link, &exists);

        for (which, name) in [(Which::Sentinel, "Sentinel"), (Which::Helper, "the helper")] {
            if let Err(error) = services::unregister_service(which) {
                pware_helper::log(&format!("Error unregistering {name}: {error}"));
            }
        }
        if let Err(error) = crate::ui_brew_autoupdate::unregister() {
            pware_helper::log(&format!("Error unregistering the Homebrew agent: {error:?}"));
        }

        // The logs go to the Trash too: nothing is written to them any more.
        pware_helper::operations::stop();
        let done = crate::removal::remove_unrecorded(&paths, Some("PwareCleaner"), &settings.app_folders);
        if done.moved.is_empty() {
            return Err(done.error.unwrap_or_else(|| "Nothing was moved to the Trash".to_string()));
        }
        if let Some(error) = &done.error {
            pware_helper::log(&format!("Uninstall: {error}"));
        }
        crate::sound::play_trash_sound(false);
        // Leave the sound the time to play before the app quits.
        std::thread::sleep(std::time::Duration::from_millis(600));
        app.exit(0);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}
