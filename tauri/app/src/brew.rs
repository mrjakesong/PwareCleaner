//! Homebrew run by the app (port of `runBrewCommand` of Logic/Brew/HomebrewController.swift)
//! and the hidden `ask-password` command that hands sudo the administrator password (port of
//! `AskPassword` in Logic/CLI.swift and of Logic/AskPassCaller.swift).
//!
//! `brew` runs in the user's environment, with SUDO_ASKPASS pointing at
//! Contents/Resources/askpass.sh, which starts this program with `ask-password`. That command
//! answers sudo only: a cached password only to an operation this app started, the dialog
//! otherwise, saying who asks.

use std::collections::HashSet;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::Mutex;

use pware_core::brew::{is_authentication_failure, AskPassCaller, SUDO, UNKNOWN_PROCESS};
use tauri::Emitter;

/// Where Homebrew lives (Apple silicon or Intel).
pub fn prefix() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "/opt/homebrew"
    } else {
        "/usr/local"
    }
}

pub fn brew_path() -> String {
    format!("{}/bin/brew", prefix())
}

/// `isInstalled`.
pub fn installed() -> bool {
    std::path::Path::new(&brew_path()).exists()
}

/// The programs `brew` runs now (Stop ends them).
static RUNNING: Mutex<Option<HashSet<u32>>> = Mutex::new(None);

fn running() -> std::sync::MutexGuard<'static, Option<HashSet<u32>>> {
    RUNNING.lock().unwrap_or_else(|e| e.into_inner())
}

fn set_running(app: Option<&tauri::AppHandle>, pid: u32, on: bool) {
    let count = {
        let mut guard = running();
        let set = guard.get_or_insert_with(HashSet::new);
        if on {
            set.insert(pid);
        } else {
            set.remove(&pid);
        }
        set.len()
    };
    if let Some(app) = app {
        let _ = app.emit("brew-running", count > 0);
    }
}

/// Whether a `brew` operation is running (`isOperationRunning`).
pub fn is_running() -> bool {
    running().as_ref().is_some_and(|s| !s.is_empty())
}

/// `cancelOperation`: the operations running are ended (SIGTERM, as `Process.terminate`).
pub fn cancel() {
    if let Some(set) = running().as_ref() {
        for pid in set {
            unsafe { libc::kill(*pid as i32, libc::SIGTERM) };
        }
    }
}

pub fn askpass_path() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let contents = exe.parent()?.parent()?;
    Some(contents.join("Resources/askpass.sh").to_string_lossy().into_owned())
}

/// What `brew` printed.
#[derive(Debug, Clone, Default)]
pub struct BrewOutput {
    pub stdout: String,
    pub stderr: String,
}

const CONSOLE_SOURCE: &str = "Homebrew";

/// `runBrewCommand`: `brew <arguments>` in the user's environment; its output also goes to
/// the console as it comes (an error output once the command ended).
pub fn run(app: Option<&tauri::AppHandle>, arguments: &[&str]) -> Result<BrewOutput, String> {
    if !installed() {
        return Err("Homebrew not found. Please install Homebrew first.".to_string());
    }
    let mut command = Command::new(brew_path());
    command
        .args(arguments)
        .env_clear()
        .envs(crate::user_env::user_environment())
        .current_dir(crate::searches::home())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(askpass) = askpass_path() {
        command.env("SUDO_ASKPASS", askpass);
    }
    pware_helper::log(&format!("Homebrew: brew {}", arguments.join(" ")));
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let pid = child.id();
    set_running(app, pid, true);
    let mut out = child.stdout.take().ok_or("no stdout")?;
    let mut err = child.stderr.take().ok_or("no stderr")?;
    let sender = app.cloned();
    let out_reader = std::thread::spawn(move || {
        let mut all = Vec::new();
        let mut chunk = [0u8; 4096];
        while let Ok(read) = out.read(&mut chunk) {
            if read == 0 {
                break;
            }
            all.extend_from_slice(&chunk[..read]);
            if sender.is_some() {
                crate::console::append(&String::from_utf8_lossy(&chunk[..read]), CONSOLE_SOURCE);
            }
        }
        all
    });
    let err_reader = std::thread::spawn(move || {
        let mut all = Vec::new();
        let _ = err.read_to_end(&mut all);
        all
    });
    let status = child.wait();
    set_running(app, pid, false);
    if !status.as_ref().is_ok_and(|s| s.success()) {
        pware_helper::log(&format!("Homebrew: brew {} ended with {status:?}", arguments.first().unwrap_or(&"")));
    }
    let stdout = String::from_utf8_lossy(&out_reader.join().unwrap_or_default()).into_owned();
    let stderr = String::from_utf8_lossy(&err_reader.join().unwrap_or_default()).into_owned();
    if app.is_some() && !stderr.is_empty() {
        crate::console::append(&stderr, CONSOLE_SOURCE);
    }
    Ok(BrewOutput { stdout, stderr })
}

/// `runBrewCommandWithRetry`: once more with a fresh password when sudo refused the cached
/// one.
pub fn run_with_retry(app: Option<&tauri::AppHandle>, arguments: &[&str]) -> Result<BrewOutput, String> {
    let output = run(app, arguments)?;
    if is_authentication_failure(&format!("{}{}", output.stdout, output.stderr)) {
        pware_helper::log("Homebrew: authentication failed, asking for the password again");
        crate::keychain::delete();
        return run(app, arguments);
    }
    Ok(output)
}

// MARK: - ask-password

fn executable_path(pid: i32) -> Option<String> {
    let mut buffer = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    let length = unsafe { libc::proc_pidpath(pid, buffer.as_mut_ptr().cast(), buffer.len() as u32) };
    if length <= 0 {
        return None;
    }
    buffer.truncate(length as usize);
    String::from_utf8(buffer).ok()
}

fn parent_of(pid: i32) -> Option<i32> {
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as i32;
    let read = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, (&mut info as *mut libc::proc_bsdinfo).cast(), size) };
    (read == size).then_some(info.pbi_ppid as i32)
}

/// `AskPassCaller.current`: the programs above this one, up to launchd.
fn caller() -> AskPassCaller {
    let mut ancestors = Vec::new();
    let mut seen = HashSet::new();
    let mut pid = unsafe { libc::getppid() };
    while pid > 1 && ancestors.len() < 64 && seen.insert(pid) {
        ancestors.push(executable_path(pid).unwrap_or_else(|| UNKNOWN_PROCESS.to_string()));
        match parent_of(pid) {
            Some(parent) => pid = parent,
            None => break,
        }
    }
    AskPassCaller { ancestors }
}

/// The texts of the dialog, in the user's language (taken from the string catalog at build).
fn texts() -> serde_json::Value {
    let all: serde_json::Value = serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/askpass_texts.json"))).unwrap_or_default();
    let available: Vec<String> = all.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
    let language = crate::ui_apps::preferred_languages()
        .iter()
        .find_map(|tag| {
            let parts: Vec<&str> = tag.split(['-', '_']).collect();
            (1..=parts.len()).rev().map(|n| parts[..n].join("-").to_lowercase()).find_map(|wanted| available.iter().find(|l| l.to_lowercase() == wanted).cloned())
        })
        .unwrap_or_else(|| "en".to_string());
    all[&language].clone()
}

fn text(table: &serde_json::Value, key: &str) -> String {
    table[key].as_str().unwrap_or(key).to_string()
}

/// The password dialog of this short-lived process (no Dock icon).
fn password_dialog(started_by_app: bool, requester: &str) -> Option<String> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSAlertStyle, NSApplication, NSApplicationActivationPolicy, NSSecureTextField};
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

    let mtm = MainThreadMarker::new()?;
    let table = texts();
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str("PwareCleaner"));
    if started_by_app {
        alert.setInformativeText(&NSString::from_str(&text(&table, "Homebrew is requesting your password to perform a privileged action")));
        alert.setAlertStyle(NSAlertStyle::Informational);
    } else {
        let warning = text(
            &table,
            "A program started outside PwareCleaner is requesting your administrator password. Enter it only if you expect this request, for example for a scheduled Homebrew update.",
        );
        let by = text(&table, "Requested by: %@").replace("%@", requester);
        alert.setInformativeText(&NSString::from_str(&format!("{warning}\n\n{by}")));
        alert.setAlertStyle(NSAlertStyle::Warning);
    }
    alert.addButtonWithTitle(&NSString::from_str(&text(&table, "OK")));
    alert.addButtonWithTitle(&NSString::from_str(&text(&table, "Cancel")));
    let field = NSSecureTextField::initWithFrame(mtm.alloc(), NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(300.0, 24.0)));
    field.setPlaceholderString(Some(&NSString::from_str(&text(&table, "Password"))));
    alert.setAccessoryView(Some(&field));
    alert.window().setInitialFirstResponder(Some(&field));
    #[allow(deprecated)]
    app.activateIgnoringOtherApps(true);
    if alert.runModal() != NSAlertFirstButtonReturn {
        return None;
    }
    let password = field.stringValue().to_string();
    (!password.is_empty()).then_some(password)
}

/// `pwarecleaner ask-password`, started by sudo through askpass.sh: prints the password
/// for sudo, or nothing and exit 1.
pub fn ask_password() -> i32 {
    let caller = caller();
    // sudo starts its askpass program as a direct child; nothing else has a reason to call
    // this, and whatever calls it reads the password on standard output.
    if !caller.is_sudo() {
        eprintln!("ask-password only answers to {SUDO}.");
        return 1;
    }
    // The cached password serves only the operations this app started; otherwise any program
    // could point SUDO_ASKPASS here and get root without a prompt while the cache lasts.
    let own = executable_path(std::process::id() as i32).unwrap_or_else(|| UNKNOWN_PROCESS.to_string());
    let started_by_app = caller.is_started_by(&own);
    let note = || pware_helper::operations::note("administrator password given to sudo", &[format!("asked by {}", caller.description())], None, Ok(""));
    if started_by_app {
        if let Some(cached) = crate::keychain::retrieve() {
            note();
            println!("{cached}");
            return 0;
        }
    }
    let Some(password) = password_dialog(started_by_app, &caller.description()) else { return 1 };
    if started_by_app {
        crate::keychain::save(&password);
    }
    note();
    println!("{password}");
    0
}
