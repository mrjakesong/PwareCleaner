//! Settings › Helper (port of Views/Settings/Helper.swift and of HelperToolManager's
//! `manageHelperTool`, `updateStatusMessages` and `nuclearResetHelper`): the helper on or off,
//! its state in words, whoami, the Background Task Management reset.

use objc2_service_management::{
    kSMErrorAlreadyRegistered, kSMErrorInvalidSignature, kSMErrorLaunchDeniedByUser, SMAppServiceStatus,
};

use crate::services::{self, mac, Which};

/// A text of the string catalog and what fills its `%@`/`%lld`: translated by the window.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Text {
    key: &'static str,
    args: Vec<serde_json::Value>,
}

fn text(key: &'static str) -> Text {
    Text { key, args: Vec::new() }
}

fn text_with(key: &'static str, arg: impl Into<serde_json::Value>) -> Text {
    Text { key, args: vec![arg.into()] }
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HelperState {
    pub installed: bool,
    pub message: Text,
}

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    None,
    Install,
    Uninstall,
}

/// The name of this app's bundle, for "Settings > Login Items > %@.app".
fn bundle_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|exe| {
            exe.ancestors()
                .find(|p| p.extension().is_some_and(|e| e == "app"))
                .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        })
        .unwrap_or_else(|| "PwareCleaner".into())
}

fn status() -> SMAppServiceStatus {
    unsafe { mac::service(Which::Helper).status() }
}

/// `register()` and `unregister()` with the error code, on a thread of their own (see
/// services::mac::register).
fn call(register: bool) -> Result<(), (isize, String)> {
    std::thread::spawn(move || {
        let service = mac::service(Which::Helper);
        let result = unsafe { if register { service.registerAndReturnError() } else { service.unregisterAndReturnError() } };
        result.map_err(|e| (e.code(), e.localizedDescription().to_string()))
    })
    .join()
    .unwrap_or_else(|_| Err((0, "the service request failed".into())))
}

fn answers_as_root() -> bool {
    mac::whoami().is_ok_and(|w| w.is_root())
}

/// The helper unregistered, then registered again after half a second (`.reinstall`).
fn reinstall() -> Option<(isize, String)> {
    if let Err((_, error)) = call(false) {
        pware_helper::log(&format!("Reinstall: Failed to unregister: {error}"));
    }
    std::thread::sleep(std::time::Duration::from_millis(500));
    match call(true) {
        Ok(()) => {
            if status() == SMAppServiceStatus::RequiresApproval {
                mac::open_login_items();
            }
            None
        }
        Err(error) => {
            pware_helper::log(&format!("Reinstall: Failed to register: {}", error.1));
            Some(error)
        }
    }
}

/// `updateStatusMessages`. An enabled helper that does not answer as root is reinstalled
/// once. The Swift app reinstalled it again after each failed check, without end.
fn status_message(error: Option<(isize, String)>, recovered: bool) -> Text {
    if let Some((code, description)) = error {
        return match u32::try_from(code).unwrap_or(0) {
            c if c == kSMErrorAlreadyRegistered => text("Service is already registered and enabled."),
            c if c == kSMErrorLaunchDeniedByUser => text("User denied permission. Enable in System Settings > Login Items."),
            c if c == kSMErrorInvalidSignature => {
                text("Invalid signature, ensure proper signing on the application and helper tool.")
            }
            1 => text_with("Authorization required in Settings > Login Items > %@.app.", bundle_name()),
            _ => text_with("Operation failed: %@", description),
        };
    }
    match status() {
        SMAppServiceStatus::NotRegistered => text("Service hasn't been registered. You may register it now."),
        SMAppServiceStatus::Enabled => {
            if answers_as_root() {
                text("Service successfully registered and eligible to run.")
            } else if !recovered {
                pware_helper::log("Helper desync detected, attempting auto-recovery...");
                let error = reinstall();
                status_message(error, true)
            } else {
                match mac::whoami() {
                    Ok(_) => text("Service desynced, attempting recovery..."),
                    Err(error) => text_with("Operation failed: %@", error),
                }
            }
        }
        SMAppServiceStatus::RequiresApproval => {
            text_with("Service registered but requires user approval in Settings > Login Items > %@.app.", bundle_name())
        }
        SMAppServiceStatus::NotFound => text("Service is not installed."),
        other => text_with("Unknown service status (%lld).", other.0),
    }
}

fn manage(action: Action) -> HelperState {
    let mut error = None;
    match action {
        Action::Install => match status() {
            SMAppServiceStatus::RequiresApproval => mac::open_login_items(),
            SMAppServiceStatus::Enabled => {
                if !answers_as_root() {
                    pware_helper::log("Helper desync detected during install attempt, attempting auto-recovery...");
                    error = reinstall();
                }
            }
            _ => match call(true) {
                Ok(()) => {
                    if status() == SMAppServiceStatus::RequiresApproval {
                        mac::open_login_items();
                    }
                }
                Err((code, description)) => {
                    if code == 1 {
                        mac::open_login_items();
                    } else {
                        pware_helper::log(&format!("Failed to register helper: {description}"));
                    }
                    error = Some((code, description));
                }
            },
        },
        Action::Uninstall => {
            if let Err((code, description)) = call(false) {
                pware_helper::log(&format!("Failed to unregister helper: {description}"));
                error = Some((code, description));
            }
        }
        Action::None => {}
    }
    // As in Swift, the message ends as the state of the service (or the error) after the action.
    let message = status_message(error, false);
    HelperState { installed: status() == SMAppServiceStatus::Enabled, message }
}

/// The state of the helper, after `action` when given (`manageHelperTool`).
#[tauri::command]
pub async fn helper_state(action: Action) -> Result<HelperState, String> {
    tauri::async_runtime::spawn_blocking(move || manage(action)).await.map_err(|e| e.to_string())
}

/// The playground: who the helper runs as ("root" when it works).
#[tauri::command]
pub async fn helper_whoami_text() -> String {
    tauri::async_runtime::spawn_blocking(|| match mac::whoami() {
        Ok(who) => who.name().to_string(),
        Err(error) => format!("Error: {error}"),
    })
    .await
    .unwrap_or_default()
}

/// The logs of what was done with administrator rights, those that exist: by the helper, then
/// behind the administrator password (`pware_helper::operations`).
#[tauri::command]
pub fn administrator_logs() -> Vec<String> {
    use pware_helper::operations::{user_file, SYSTEM_FILE};
    let home = std::env::var("HOME").unwrap_or_default();
    [SYSTEM_FILE.to_string(), user_file(&home)].into_iter().filter(|p| std::path::Path::new(p).is_file()).collect()
}

/// "Nuclear Reset": `sfltool resetbtm` behind the administrator password. It clears every
/// "Open at Login" and "Allow in the Background" entry; the window asks first.
#[tauri::command]
pub async fn reset_background_tasks() -> Result<HelperState, String> {
    tauri::async_runtime::spawn_blocking(|| {
        pware_helper::log("Starting nuclear reset of helper tool...");
        let message = match crate::removal::run_with_admin_prompt("/usr/bin/sfltool resetbtm") {
            Ok(_) => {
                pware_helper::log("BTM reset succeeded");
                text("BTM reset complete. Please reinstall helper.")
            }
            Err(output) => {
                pware_helper::log(&format!("BTM reset failed: {output}"));
                text_with("BTM reset failed: %@", output)
            }
        };
        HelperState { installed: services::services_status().helper_enabled(), message }
    })
    .await
    .map_err(|e| e.to_string())
}
