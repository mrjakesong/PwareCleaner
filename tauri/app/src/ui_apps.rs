//! What the Apps page of the window asks for (port of the loading of AppState.sortedApps and
//! macOSApps).

use std::time::SystemTime;

use pware_core::app_list::{self, AppInfo};
use pware_core::app_protection::{app_protection, Protection, MACOS_APP_FOLDERS};
use pware_mac::MacSystem;

use crate::searches::{home, Settings, OWN_NAME};

/// One app of the list, as the window shows it.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppRow {
    pub path: String,
    pub name: String,
    pub version: String,
    pub bundle_identifier: String,
    pub size: i64,
    /// `formatByte(size:).human` of the Swift app.
    pub size_text: String,
    /// The order of the list by name (`sortKey` of the name without its dots).
    pub sort_key: String,
    pub system: bool,
    pub web_app: bool,
    pub wrapped: bool,
    pub steam: bool,
    /// "none", "macOS" or "user".
    pub protection: &'static str,
    /// Seconds since 1970, for sorting.
    pub creation_date: Option<f64>,
    pub date_added: Option<f64>,
    pub content_change_date: Option<f64>,
    pub last_used_date: Option<f64>,
}

fn seconds(time: Option<SystemTime>) -> Option<f64> {
    time.and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map(|d| d.as_secs_f64())
}

fn row(app: AppInfo, protected_apps: &[String]) -> AppRow {
    let protection = match app_protection(&app.path, &app.bundle_identifier, protected_apps) {
        Protection::None => "none",
        Protection::MacOs => "macOS",
        Protection::User => "user",
    };
    AppRow {
        protection,
        creation_date: seconds(app.creation_date),
        date_added: seconds(app.date_added),
        content_change_date: seconds(app.content_change_date),
        last_used_date: seconds(app.last_used_date),
        size_text: format_bytes(app.bundle_size),
        sort_key: app_list::sort_key(&app.app_name.replace('.', "")),
        path: app.path,
        name: app.app_name,
        version: app.version,
        bundle_identifier: app.bundle_identifier,
        size: app.bundle_size,
        system: app.system,
        web_app: app.web_app,
        wrapped: app.wrapped,
        steam: app.steam,
    }
}

/// The apps of the folders of Settings > Folders; with `include_macos`, the apps of macOS
/// too (shown, locked, when Settings asks to show protected apps).
#[tauri::command]
pub async fn list_apps(include_macos: bool) -> Vec<AppRow> {
    let home = home();
    let settings = Settings::load(&home);
    let mut apps = app_list::sorted_apps(&settings.app_folders, false, OWN_NAME, &home, &MacSystem);
    if include_macos {
        let folders: Vec<&str> = MACOS_APP_FOLDERS.iter().copied().filter(|f| std::path::Path::new(f).exists()).collect();
        let listed: std::collections::HashSet<String> = apps.iter().map(|a| a.path.clone()).collect();
        apps.extend(app_list::sorted_apps(&folders, true, OWN_NAME, &home, &MacSystem).into_iter().filter(|a| !listed.contains(&a.path)));
    }
    app_list::measure_missing_sizes(&mut apps, &MacSystem);
    pware_helper::log(&format!("Apps: {} listed from {}", apps.len(), settings.app_folders.join(", ")));
    apps.into_iter().map(|app| row(app, &settings.protected_apps)).collect()
}

/// The user's languages, in order (System Settings, or the app's own language there).
#[tauri::command]
pub fn preferred_languages() -> Vec<String> {
    use core_foundation::array::CFArray;
    use core_foundation::base::TCFType;
    use core_foundation::string::CFString;
    let languages: CFArray<CFString> = unsafe { CFArray::wrap_under_create_rule(core_foundation_sys::locale::CFLocaleCopyPreferredLanguages()) };
    languages.iter().map(|l| l.to_string()).collect()
}

/// A size as the Finder writes it (ByteCountFormatter, file style, in the user's language).
pub fn format_bytes(size: i64) -> String {
    use objc2_foundation::{NSByteCountFormatter, NSByteCountFormatterCountStyle};
    NSByteCountFormatter::stringFromByteCount_countStyle(size, NSByteCountFormatterCountStyle::File).to_string()
}

#[tauri::command]
pub fn format_sizes(sizes: Vec<i64>) -> Vec<String> {
    sizes.into_iter().map(format_bytes).collect()
}
