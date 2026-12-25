//! The Settings window (port of Views/Settings/SettingsWindow.swift and of what its General
//! tab asks of the system: Sentinel, the Finder extension, the command line link, the
//! protected apps, the cached administrator password).

use objc2::MainThreadMarker;
use objc2_app_kit::{NSModalResponseOK, NSOpenPanel, NSWorkspace};
use objc2_foundation::{NSString, NSURL};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

use crate::services::{self, Which};

/// The Settings window, 800 × 710 as `openAppSettingsWindow` made it, on `tab` when given
/// (0 General … 5 About, `CurrentTabView`), else on the tab shown last. Async: a window made
/// by a synchronous command can deadlock (Tauri's documentation of WebviewWindowBuilder).
#[tauri::command]
pub async fn open_settings(app: tauri::AppHandle, tab: Option<u8>) -> Result<(), String> {
    if let Some(tab) = tab {
        crate::prefs::set("settings.general.selectedTab", &serde_json::Value::from(tab))?;
    }
    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.unminimize();
        return window.set_focus().map_err(|e| e.to_string());
    }
    WebviewWindowBuilder::new(&app, "settings", WebviewUrl::App("index.html#settings".into()))
        .title("")
        .inner_size(800.0, 710.0)
        .resizable(false)
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true)
        .traffic_light_position(crate::windows::TRAFFIC_LIGHTS)
        .build()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// What the General tab shows of the system.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSettings {
    pub sentinel: bool,
    pub helper: bool,
    pub finder_extension: bool,
    pub cli_link: bool,
}

/// The extension is enabled when pluginkit lists it with "+" (`FIFinderSyncController.isExtensionEnabled`).
fn finder_extension_enabled() -> bool {
    std::process::Command::new("/usr/bin/pluginkit")
        .args(["-m", "-i", services::FINDER_EXTENSION_ID])
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).lines().any(|l| l.trim_start().starts_with('+')))
}

/// The command line link points to this app (`checkCLISymlink`).
fn cli_link_to_this_app() -> bool {
    let own = std::env::current_exe().ok();
    std::fs::read_link(pware_helper::protocol::CLI_LINK).ok().is_some_and(|target| Some(target) == own)
}

#[tauri::command]
pub async fn system_settings() -> SystemSettings {
    tauri::async_runtime::spawn_blocking(|| {
        let status = services::services_status();
        SystemSettings {
            sentinel: status.sentinel_enabled(),
            helper: status.helper_enabled(),
            finder_extension: finder_extension_enabled(),
            cli_link: cli_link_to_this_app(),
        }
    })
    .await
    .unwrap_or(SystemSettings { sentinel: false, helper: false, finder_extension: false, cli_link: false })
}

/// Sentinel Monitor on or off (`launchctl(load:)`), its setting with it.
#[tauri::command]
pub fn set_sentinel(enable: bool) -> Result<(), String> {
    crate::prefs::set("settings.sentinel.enable", &serde_json::Value::from(enable))?;
    if enable { services::register_service(Which::Sentinel) } else { services::unregister_service(Which::Sentinel) }
}

/// The Finder extension on or off (`manageFinderPlugin`).
#[tauri::command]
pub async fn set_finder_extension(enable: bool) -> bool {
    tauri::async_runtime::spawn_blocking(move || {
        let _ = std::process::Command::new("/usr/bin/pluginkit")
            .args(["-e", if enable { "use" } else { "ignore" }, "-i", services::FINDER_EXTENSION_ID])
            .status();
        finder_extension_enabled()
    })
    .await
    .unwrap_or(false)
}

/// System Settings › Login Items & Extensions › Finder (`showExtensionManagementInterface`).
#[tauri::command]
pub fn open_extension_settings() {
    let _ = std::process::Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.ExtensionsPreferences?extensionPointIdentifier=com.apple.FinderSync")
        .status();
}

/// The command line link goes to the Trash.
fn trash_cli_link(app: &tauri::AppHandle) -> Result<(), String> {
    let settings = crate::searches::Settings::load(&crate::searches::home());
    let done = crate::removal::remove(&[pware_helper::protocol::CLI_LINK.to_string()], Some("CLI-Symlink"), &settings.app_folders, false);
    crate::ui_history::removed(app, &done);
    done.error.map_or(Ok(()), Err)
}

/// The link made by the helper, else behind the administrator password.
fn make_cli_link(app: &tauri::AppHandle) -> Result<(), String> {
    use pware_helper::protocol::{CLI_LINK, INSTALL_CLI_LINK, OP};
    if let Ok(found) = std::fs::symlink_metadata(CLI_LINK) {
        if !found.file_type().is_symlink() {
            return Err(format!("{CLI_LINK} already exists and is not a link: it is left as it is."));
        }
        // The link of a copy of the app that was moved or deleted is replaced: it was left
        // there, so the switch went back to off each time and the link could not be made.
        pware_helper::log(&format!("The link at {CLI_LINK} leads elsewhere: replaced."));
        trash_cli_link(app)?;
    }
    let target = std::env::current_exe().map_err(|e| e.to_string())?.to_string_lossy().into_owned();
    if services::services_status().helper_enabled() {
        let made = services::mac::helper_request(|r| {
            r.set_string(OP, INSTALL_CLI_LINK);
            r.set_string("target", &target);
        });
        match made {
            Ok(_) => return Ok(()),
            Err(error) => pware_helper::log(&format!("Symlink creation via helper failed: {error}")),
        }
    }
    use crate::removal::shq;
    let command = format!("/bin/mkdir -p /usr/local/bin && /bin/ln -s {} {}", shq(&target), shq(CLI_LINK));
    crate::removal::run_with_admin_prompt(&command).map(|_| ())
}

/// The command line link on or off (`manageSymlink`); taken away to the Trash. Answers whether
/// it leads to this app; the window shows an error (it was only written to the log).
#[tauri::command]
pub async fn set_cli_link(app: tauri::AppHandle, install: bool) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let done = if install {
            if cli_link_to_this_app() { Ok(()) } else { make_cli_link(&app) }
        } else if std::fs::symlink_metadata(pware_helper::protocol::CLI_LINK).is_ok() {
            trash_cli_link(&app)
        } else {
            Ok(())
        };
        match done {
            Err(error) if !crate::removal::cancelled(&error) => {
                pware_helper::log(&format!("Command line link: {error}"));
                Err(error)
            }
            _ => Ok(cli_link_to_this_app()),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// A protected app: its bundle identifier, and where macOS knows it is.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProtectedApp {
    pub identifier: String,
    pub path: Option<String>,
}

fn app_path_of(identifier: &str) -> Option<String> {
    let workspace = NSWorkspace::sharedWorkspace();
    let url = workspace.URLForApplicationWithBundleIdentifier(&NSString::from_str(identifier))?;
    url.path().map(|p| p.to_string())
}

fn protected_list() -> Vec<String> {
    crate::searches::Settings::load(&crate::searches::home()).protected_apps
}

fn save_protected(list: &[String]) -> Result<(), String> {
    crate::prefs::set("settings.protection.apps", &serde_json::Value::from(list.to_vec()))
}

#[tauri::command]
pub fn protected_apps() -> Vec<ProtectedApp> {
    protected_list().into_iter().map(|identifier| ProtectedApp { path: app_path_of(&identifier), identifier }).collect()
}

/// "Add…": apps chosen in /Applications are protected by their bundle identifier, so that
/// they stay protected when moved or updated.
#[tauri::command]
pub async fn add_protected_apps(app: tauri::AppHandle, message: String, prompt: String) -> Result<Vec<ProtectedApp>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (sender, receiver) = std::sync::mpsc::channel();
        app.run_on_main_thread(move || {
            let chosen = MainThreadMarker::new().map(|mtm| {
                let panel = NSOpenPanel::openPanel(mtm);
                panel.setMessage(Some(&NSString::from_str(&message)));
                panel.setPrompt(Some(&NSString::from_str(&prompt)));
                panel.setAllowsMultipleSelection(true);
                panel.setCanChooseDirectories(false);
                panel.setTreatsFilePackagesAsDirectories(false);
                panel.setDirectoryURL(Some(&NSURL::fileURLWithPath(&NSString::from_str("/Applications"))));
                if panel.runModal() != NSModalResponseOK {
                    return Vec::new();
                }
                panel.URLs().iter().filter_map(|url| url.path().map(|p| p.to_string())).collect::<Vec<String>>()
            });
            let _ = sender.send(chosen.unwrap_or_default());
        })
        .map_err(|e| e.to_string())?;
        let chosen = receiver.recv().unwrap_or_default();
        let mut list = protected_list();
        for path in chosen.iter().filter(|p| p.ends_with(".app")) {
            let info = plist::Value::from_file(format!("{path}/Contents/Info.plist")).ok().and_then(plist::Value::into_dictionary);
            match info.as_ref().and_then(|i| i.get("CFBundleIdentifier")).and_then(plist::Value::as_string) {
                Some(identifier) => list = pware_core::app_protection::protect_app(&list, identifier),
                None => pware_helper::log(&format!("Protection: no bundle identifier in {path}")),
            }
        }
        save_protected(&list)?;
        Ok(protected_apps())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn remove_protected_app(identifier: String) -> Result<Vec<ProtectedApp>, String> {
    save_protected(&pware_core::app_protection::unprotect_app(&protected_list(), &identifier))?;
    Ok(protected_apps())
}

/// The keychain item of the administrator password kept for Homebrew (`KeychainPasswordManager`).
pub const PASSWORD_SERVICE: &str = "com.mrjakesong.PwareCleaner.SudoPassword";

/// "Clear cached credentials immediately" (`invalidateCache`).
#[tauri::command]
pub fn clear_password_cache() {
    let account = std::env::var("USER").unwrap_or_default();
    let _ = std::process::Command::new("/usr/bin/security")
        .args(["delete-generic-password", "-s", PASSWORD_SERVICE, "-a", &account])
        .output();
}

/// Settings › About › "Reset" (`resetUserDefaults`).
#[tauri::command]
pub fn reset_settings() -> Result<(), String> {
    crate::prefs::reset_settings()
}

fn downloads() -> objc2::rc::Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(&format!("{}/Downloads", crate::searches::home())))
}

/// "Export": the settings as PwareCleanerSettings.json, where the user chooses (Downloads first).
#[tauri::command]
pub async fn export_settings(app: tauri::AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let json = crate::prefs::export_settings()?;
        let destination = crate::ui_tools::on_main(&app, |mtm| {
            let panel = objc2_app_kit::NSSavePanel::savePanel(mtm);
            panel.setDirectoryURL(Some(&downloads()));
            panel.setNameFieldStringValue(&NSString::from_str("PwareCleanerSettings.json"));
            if panel.runModal() != NSModalResponseOK {
                return None;
            }
            panel.URL().and_then(|url| url.path()).map(|p| p.to_string())
        });
        match destination {
            Some(path) => std::fs::write(&path, json).map_err(|e| format!("{path}: {e}")),
            None => Ok(()),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// "Import": the settings of a file made by "Export"; the number of settings read.
#[tauri::command]
pub async fn import_settings(app: tauri::AppHandle) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let source = crate::ui_tools::on_main(&app, |mtm| {
            let panel = NSOpenPanel::openPanel(mtm);
            panel.setDirectoryURL(Some(&downloads()));
            panel.setCanChooseDirectories(false);
            if panel.runModal() != NSModalResponseOK {
                return None;
            }
            panel.URL().and_then(|url| url.path()).map(|p| p.to_string())
        });
        let Some(path) = source else { return Ok(0) };
        let json = std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
        crate::prefs::import_settings(&json)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// What Settings › About shows of this app: its name, version, build and where it is.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AboutInfo {
    pub name: String,
    pub version: String,
    pub build: String,
    pub bundle_path: String,
}

/// Which sources this app was built from: the commit and its date, "+" when files were changed
/// since (see build.rs). Two builds of one version could not be told apart: the version was
/// shown twice.
pub fn build() -> &'static str {
    match env!("PWARE_BUILD") {
        "" => env!("CARGO_PKG_VERSION"),
        build => build,
    }
}

#[tauri::command]
pub fn about_info(app: tauri::AppHandle) -> AboutInfo {
    let bundle = objc2_foundation::NSBundle::mainBundle();
    let value = |key: &str| {
        bundle
            .objectForInfoDictionaryKey(&NSString::from_str(key))
            .and_then(|v| v.downcast::<NSString>().ok())
            .map(|s| s.to_string())
    };
    let version = app.package_info().version.to_string();
    AboutInfo {
        name: value("CFBundleName").unwrap_or_else(|| app.package_info().name.clone()),
        build: build().to_string(),
        version: value("CFBundleShortVersionString").unwrap_or(version),
        bundle_path: bundle.bundlePath().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use crate::removal::cancelled;

    #[test]
    fn a_cancelled_password_is_not_a_failure() {
        assert!(cancelled("0:98: execution error: User canceled. (-128)"));
        assert!(!cancelled("0:98: execution error: ln: /usr/local/bin/pwarecleaner: File exists (1)"));
    }
}
