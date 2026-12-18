//! Settings › Folders (port of Views/Settings/Folders.swift and of FolderSettingsManager): the
//! folders searched for apps, and the paths or keywords left out of the orphaned files search
//! ("Orphans") and of the files of an app ("Apps").

use objc2::MainThreadMarker;
use objc2_app_kit::{NSModalResponseOK, NSOpenPanel};
use objc2_foundation::NSString;
use pware_core::paths;

use crate::searches::{home, Settings};

const APPS_KEY: &str = "settings.folders.apps";
const ORPHANS_KEY: &str = "settings.folders.zombie";
const APP_FILES_KEY: &str = "settings.folders.appsExclusion";

fn default_folders(home: &str) -> Vec<String> {
    vec!["/Applications".into(), format!("{home}/Applications")]
}

/// `URL(fileURLWithPath:).standardizedFileURL.path`, with a leading "~" read as the home
/// folder: the Swift app made "~/x" relative to its working folder ("/~/x").
fn standardized(path: &str, home: &str) -> String {
    let path = path.trim();
    match path.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => paths::standardized(&format!("{home}{rest}")),
        _ => paths::standardized(path),
    }
}

/// What the tab lists.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderSettings {
    pub app_folders: Vec<String>,
    pub default_folders: Vec<String>,
    pub orphan_exclusions: Vec<String>,
    pub app_exclusions: Vec<String>,
}

#[tauri::command]
pub fn folder_settings() -> FolderSettings {
    let home = home();
    let settings = Settings::load(&home);
    FolderSettings {
        app_folders: settings.app_folders,
        default_folders: default_folders(&home),
        orphan_exclusions: settings.orphan_exclusions,
        app_exclusions: settings.app_exclusions,
    }
}

fn save(key: &str, list: &[String]) -> Result<(), String> {
    crate::prefs::set(key, &serde_json::Value::from(list.to_vec()))
}

fn add_once(list: &mut Vec<String>, item: String) {
    if !item.is_empty() && !list.contains(&item) {
        list.push(item);
    }
}

/// Folders dropped on the list or chosen: only folders are kept (`addPath`).
fn add_app_folders(paths: &[String]) -> Result<FolderSettings, String> {
    let home = home();
    let mut list = Settings::load(&home).app_folders;
    for path in paths {
        let path = standardized(path, &home);
        if std::path::Path::new(&path).is_dir() {
            add_once(&mut list, path);
        } else {
            pware_helper::log(&format!("FSM: The URL is not a directory: {path}"));
        }
    }
    save(APPS_KEY, &list)?;
    Ok(folder_settings())
}

#[tauri::command]
pub fn drop_app_folders(paths: Vec<String>) -> Result<FolderSettings, String> {
    add_app_folders(&paths)
}

/// The minus button of a folder. With the default folders locked, they stay.
#[tauri::command]
pub fn remove_app_folder(path: String) -> Result<FolderSettings, String> {
    let home = home();
    let locked = crate::prefs::get("settings.folders.defaultPathsLocked").and_then(|v| v.as_bool()).unwrap_or(true);
    if locked && default_folders(&home).contains(&path) {
        return Ok(folder_settings());
    }
    let mut list = Settings::load(&home).app_folders;
    list.retain(|p| p != &path);
    save(APPS_KEY, &list)?;
    Ok(folder_settings())
}

/// The lock: locked again, the default folders come back (`toggleDefaultPathsLock`).
#[tauri::command]
pub fn set_default_folders_locked(locked: bool) -> Result<FolderSettings, String> {
    crate::prefs::set("settings.folders.defaultPathsLocked", &serde_json::Value::from(locked))?;
    if locked {
        let home = home();
        let mut list = Settings::load(&home).app_folders;
        for folder in default_folders(&home) {
            add_once(&mut list, folder);
        }
        save(APPS_KEY, &list)?;
    }
    Ok(folder_settings())
}

/// An open panel (`NSOpenPanel.runModal`) on the main thread; the paths chosen.
fn choose(app: &tauri::AppHandle, title: String, directories_only: bool) -> Result<Vec<String>, String> {
    let (sender, receiver) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let chosen = MainThreadMarker::new().map(|mtm| {
            let panel = NSOpenPanel::openPanel(mtm);
            panel.setMessage(Some(&NSString::from_str(&title)));
            panel.setCanChooseDirectories(true);
            panel.setCanChooseFiles(!directories_only);
            panel.setCanCreateDirectories(directories_only);
            panel.setShowsHiddenFiles(!directories_only);
            if panel.runModal() != NSModalResponseOK {
                return Vec::new();
            }
            panel.URLs().iter().filter_map(|url| url.path().map(|p| p.to_string())).collect::<Vec<String>>()
        });
        let _ = sender.send(chosen.unwrap_or_default());
    })
    .map_err(|e| e.to_string())?;
    Ok(receiver.recv().unwrap_or_default())
}

/// The plus button under the app folders ("Choose a folder").
#[tauri::command]
pub async fn choose_app_folder(app: tauri::AppHandle, title: String) -> Result<FolderSettings, String> {
    tauri::async_runtime::spawn_blocking(move || add_app_folders(&choose(&app, title, true)?))
        .await
        .map_err(|e| e.to_string())?
}

/// Paths dropped or chosen for the exclusions go to the orphans list (`addPathZ`).
fn add_orphan_exclusions(items: &[String]) -> Result<FolderSettings, String> {
    let home = home();
    let mut list = Settings::load(&home).orphan_exclusions;
    for item in items {
        add_once(&mut list, standardized(item, &home));
    }
    save(ORPHANS_KEY, &list)?;
    Ok(folder_settings())
}

#[tauri::command]
pub fn drop_exclusions(paths: Vec<String>) -> Result<FolderSettings, String> {
    add_orphan_exclusions(&paths)
}

/// The plus button under the exclusions ("Choose files or folders").
#[tauri::command]
pub async fn choose_exclusions(app: tauri::AppHandle, title: String) -> Result<FolderSettings, String> {
    tauri::async_runtime::spawn_blocking(move || add_orphan_exclusions(&choose(&app, title, false)?))
        .await
        .map_err(|e| e.to_string())?
}

/// The keyword field (`addKeywordZ`): kept as typed, without its outer spaces; an empty one is
/// not added (it would be contained in every path).
#[tauri::command]
pub fn add_exclusion_keyword(keyword: String) -> Result<FolderSettings, String> {
    let mut list = Settings::load(&home()).orphan_exclusions;
    add_once(&mut list, keyword.trim().to_string());
    save(ORPHANS_KEY, &list)?;
    Ok(folder_settings())
}

/// Leaving the orphans list also unties the path from the app it was linked to (as the minus
/// button of the Orphaned Files sidebar does), so that it is not listed both as an orphan and
/// with the app.
fn untie(settings: &mut Settings, path: &str) -> Result<(), String> {
    let before: usize = settings.associations.values().map(Vec::len).sum();
    for files in settings.associations.values_mut() {
        files.retain(|f| f != path);
    }
    settings.associations.retain(|_, files| !files.is_empty());
    if settings.associations.values().map(Vec::len).sum::<usize>() != before {
        let json = serde_json::to_vec(&settings.associations).map_err(|e| e.to_string())?;
        crate::prefs::set_data("settings.general.zombie.associations", json)?;
    }
    Ok(())
}

/// The two switches of a line: left out of the orphans search, of the files of apps.
#[tauri::command]
pub fn set_exclusion(path: String, orphans: bool, enabled: bool) -> Result<FolderSettings, String> {
    let home = home();
    let mut settings = Settings::load(&home);
    if orphans {
        if enabled {
            add_once(&mut settings.orphan_exclusions, standardized(&path, &home));
        } else {
            settings.orphan_exclusions.retain(|p| p != &path);
            untie(&mut settings, &path)?;
        }
        save(ORPHANS_KEY, &settings.orphan_exclusions)?;
    } else {
        if enabled {
            // `addPathApps`: a path is standardized, a keyword kept as it is.
            let item = if path.starts_with('/') || path.starts_with('~') { standardized(&path, &home) } else { path };
            add_once(&mut settings.app_exclusions, item);
        } else {
            settings.app_exclusions.retain(|p| p != &path);
        }
        save(APP_FILES_KEY, &settings.app_exclusions)?;
    }
    Ok(folder_settings())
}

/// The minus button of a line: out of both lists.
#[tauri::command]
pub fn remove_exclusion(path: String) -> Result<FolderSettings, String> {
    let mut settings = Settings::load(&home());
    settings.orphan_exclusions.retain(|p| p != &path);
    settings.app_exclusions.retain(|p| p != &path);
    untie(&mut settings, &path)?;
    save(ORPHANS_KEY, &settings.orphan_exclusions)?;
    save(APP_FILES_KEY, &settings.app_exclusions)?;
    Ok(folder_settings())
}

/// "Remove all files/folders": both lists emptied, the links to apps with them.
#[tauri::command]
pub fn remove_all_exclusions() -> Result<FolderSettings, String> {
    let mut settings = Settings::load(&home());
    for path in settings.orphan_exclusions.clone() {
        untie(&mut settings, &path)?;
    }
    save(ORPHANS_KEY, &[])?;
    save(APP_FILES_KEY, &[])?;
    Ok(folder_settings())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tilde_is_the_home_folder() {
        assert_eq!(standardized("~/Library/Caches/x", "/Users/me"), "/Users/me/Library/Caches/x");
        assert_eq!(standardized("~", "/Users/me"), "/Users/me");
        assert_eq!(standardized(" /Applications/../Library/ ", "/Users/me"), "/Library");
        // "~name" is not the home folder: kept as a relative name, as before.
        assert!(standardized("~other/x", "/Users/me").ends_with("/~other/x"));
    }

    #[test]
    fn an_item_is_added_once_and_never_empty() {
        let mut list = vec!["/a".to_string()];
        add_once(&mut list, "/a".into());
        add_once(&mut list, String::new());
        add_once(&mut list, "b".into());
        assert_eq!(list, ["/a", "b"]);
    }
}
