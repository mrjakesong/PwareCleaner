//! The Swift library that keeps Sparkle and the App Store's private frameworks
//! (native/UpdaterBridge, in Contents/Frameworks): loaded when the Updates page first needs it.
//! Without it (a build made without Swift), Sparkle and App Store updates are unavailable,
//! the rest of the page works.
//!
//! Every function here blocks: call them from a blocking task, never on the main thread, where
//! Sparkle and the App Store observers run.

use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::OnceLock;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

type LogCallback = extern "C" fn(*const c_char);
type PrivilegedCallback = extern "C" fn(*const c_char) -> *mut c_char;
type ProgressCallback = extern "C" fn(*mut c_void, f64, *const c_char);

struct Bridge {
    free: extern "C" fn(*mut c_char),
    sparkle_check: extern "C" fn(*const c_char) -> *mut c_char,
    sparkle_install: extern "C" fn(*const c_char, ProgressCallback, *mut c_void) -> *mut c_char,
    appstore_available: extern "C" fn() -> bool,
    appstore_update: extern "C" fn(*const c_char, ProgressCallback, *mut c_void) -> *mut c_char,
    appstore_reset: extern "C" fn() -> *mut c_char,
}

const SOURCE: &str = "Updater";

extern "C" fn log_line(text: *const c_char) {
    if text.is_null() {
        return;
    }
    let text = unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned();
    pware_helper::log(&format!("Updater: {}", text.trim_end()));
    if crate::ui_updater::debug_logging() {
        crate::console::line(text.trim_end(), SOURCE);
        crate::ui_updater::record_bridge_line(text.trim_end());
    }
}

/// A root command of the Swift code (the App Store's cache, an iOS app's folder): through the
/// administrator prompt, as the Swift app's `runSUCommand`.
extern "C" fn privileged(command: *const c_char) -> *mut c_char {
    let command = if command.is_null() { String::new() } else { unsafe { CStr::from_ptr(command) }.to_string_lossy().into_owned() };
    let answer = match crate::removal::run_with_admin_prompt(&command) {
        Ok(output) => serde_json::json!({ "ok": true, "output": output }),
        Err(error) => serde_json::json!({ "ok": false, "output": error }),
    };
    // Freed by the Swift side with free().
    let text = CString::new(answer.to_string()).unwrap_or_default();
    unsafe { libc::strdup(text.as_ptr()) }
}

fn library_path() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.parent()?.join("Frameworks/libPwareUpdaterBridge.dylib"))
}

fn load() -> Option<Bridge> {
    let path = library_path()?;
    if !path.exists() {
        pware_helper::log("Updater: the Swift bridge is missing, Sparkle and App Store updates are unavailable");
        return None;
    }
    let c_path = CString::new(path.to_string_lossy().as_bytes()).ok()?;
    let handle = unsafe { libc::dlopen(c_path.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    if handle.is_null() {
        let error = unsafe { libc::dlerror() };
        let error = if error.is_null() { String::new() } else { unsafe { CStr::from_ptr(error) }.to_string_lossy().into_owned() };
        pware_helper::log(&format!("Updater: the Swift bridge could not be loaded: {error}"));
        return None;
    }
    let symbol = |name: &CStr| -> Option<*mut c_void> {
        let found = unsafe { libc::dlsym(handle, name.as_ptr()) };
        (!found.is_null()).then_some(found)
    };
    unsafe {
        let version: extern "C" fn() -> i32 = std::mem::transmute(symbol(c"pware_bridge_version")?);
        if version() != 1 {
            pware_helper::log("Updater: the Swift bridge has another version");
            return None;
        }
        let init: extern "C" fn(LogCallback, PrivilegedCallback) = std::mem::transmute(symbol(c"pware_bridge_init")?);
        init(log_line, privileged);
        Some(Bridge {
            free: std::mem::transmute::<*mut c_void, extern "C" fn(*mut c_char)>(symbol(c"pware_bridge_free")?),
            sparkle_check: std::mem::transmute::<*mut c_void, extern "C" fn(*const c_char) -> *mut c_char>(symbol(c"pware_sparkle_check")?),
            sparkle_install: std::mem::transmute::<*mut c_void, extern "C" fn(*const c_char, ProgressCallback, *mut c_void) -> *mut c_char>(
                symbol(c"pware_sparkle_install")?,
            ),
            appstore_available: std::mem::transmute::<*mut c_void, extern "C" fn() -> bool>(symbol(c"pware_appstore_available")?),
            appstore_update: std::mem::transmute::<*mut c_void, extern "C" fn(*const c_char, ProgressCallback, *mut c_void) -> *mut c_char>(
                symbol(c"pware_appstore_update")?,
            ),
            appstore_reset: std::mem::transmute::<*mut c_void, extern "C" fn() -> *mut c_char>(symbol(c"pware_appstore_reset")?),
        })
    }
}

fn bridge() -> Option<&'static Bridge> {
    static BRIDGE: OnceLock<Option<Bridge>> = OnceLock::new();
    BRIDGE.get_or_init(load).as_ref()
}

/// Whether Sparkle can be used (the bridge is there).
pub fn available() -> bool {
    bridge().is_some()
}

fn answer<T: DeserializeOwned>(bridge: &Bridge, text: *mut c_char) -> Option<T> {
    if text.is_null() {
        return None;
    }
    let json = unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned();
    (bridge.free)(text);
    serde_json::from_str(&json).ok()
}

fn request<T: Serialize>(value: &T) -> CString {
    CString::new(serde_json::to_string(value).unwrap_or_default()).unwrap_or_default()
}

#[derive(Serialize)]
pub struct SparkleApp<'a> {
    pub path: &'a str,
    pub name: &'a str,
    pub version: &'a str,
    pub build: Option<&'a str>,
}

/// What Sparkle found for an app.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SparkleFound {
    pub path: String,
    pub token: String,
    pub version: String,
    pub build: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub notes_link: Option<String>,
    pub date: Option<String>,
    pub is_pre_release: bool,
}

/// `SparkleUpdateChecker.checkForUpdates`: the apps with a newer version in their appcast.
pub fn sparkle_check(apps: &[SparkleApp], include_pre_releases: bool) -> Vec<SparkleFound> {
    let Some(bridge) = bridge() else { return Vec::new() };
    let text = request(&serde_json::json!({ "apps": apps, "includePreReleases": include_pre_releases }));
    answer(bridge, (bridge.sparkle_check)(text.as_ptr())).unwrap_or_default()
}

#[derive(Deserialize)]
struct Outcome {
    ok: bool,
    error: Option<String>,
}

fn outcome(bridge: &Bridge, text: *mut c_char) -> Result<(), String> {
    match answer::<Outcome>(bridge, text) {
        Some(Outcome { ok: true, .. }) => Ok(()),
        Some(Outcome { error, .. }) => Err(error.unwrap_or_else(|| "Unknown error".to_string())),
        None => Err("Unknown error".to_string()),
    }
}

/// The progress of an installation: a fraction from 0 to 1 and a status.
type Progress<'a> = &'a mut dyn FnMut(f64, &str);

extern "C" fn on_progress(context: *mut c_void, fraction: f64, status: *const c_char) {
    if context.is_null() {
        return;
    }
    let report = unsafe { &mut *(context as *mut Progress<'_>) };
    let status = if status.is_null() { String::new() } else { unsafe { CStr::from_ptr(status) }.to_string_lossy().into_owned() };
    report(fraction, &status);
}

fn missing() -> String {
    "PwareCleaner's Sparkle and App Store library is missing".to_string()
}

/// Installs the update a check found (`SparkleUpdateOperation`).
pub fn sparkle_install(path: &str, token: &str, include_pre_releases: bool, mut progress: impl FnMut(f64, &str)) -> Result<(), String> {
    let bridge = bridge().ok_or_else(missing)?;
    let text = request(&serde_json::json!({ "path": path, "token": token, "includePreReleases": include_pre_releases }));
    let mut report: Progress<'_> = &mut progress;
    let context = &mut report as *mut Progress<'_> as *mut c_void;
    outcome(bridge, (bridge.sparkle_install)(text.as_ptr(), on_progress, context))
}

/// Whether the App Store's private frameworks can download (`PrivateFrameworks`).
pub fn app_store_available() -> bool {
    bridge().is_some_and(|b| (b.appstore_available)())
}

/// `AppStoreUpdater.updateApp`.
pub fn app_store_update(adam_id: u64, path: &str, ios: bool, mut progress: impl FnMut(f64, &str)) -> Result<(), String> {
    let bridge = bridge().ok_or_else(missing)?;
    let text = request(&serde_json::json!({ "adamID": adam_id, "path": path, "ios": ios }));
    let mut report: Progress<'_> = &mut progress;
    let context = &mut report as *mut Progress<'_> as *mut c_void;
    outcome(bridge, (bridge.appstore_update)(text.as_ptr(), on_progress, context))
}

/// `AppStoreReset.reset()`.
pub fn app_store_reset() -> Result<(), String> {
    let bridge = bridge().ok_or_else(missing)?;
    outcome(bridge, (bridge.appstore_reset)())
}
