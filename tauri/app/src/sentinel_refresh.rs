//! After an update or a move, Sentinel restarted from this copy of the app (port of
//! Logic/SentinelRefresh.swift and `refreshSentinelIfStale` of Logic/Logic.swift).
//!
//! Sentinel is a KeepAlive agent: launchd keeps an older copy running (in the Trash, a test
//! build…) until the agent is registered again. Processes are told apart by their executable
//! and their full name (`pbi_name`), never by `p_comm`, whose 16 characters are the app's own
//! name.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use pware_core::sentinel::{self, SentinelProcess};

use crate::services::{self, Which};

fn path_of(pid: i32) -> Option<String> {
    let mut buffer = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: the buffer has the size given.
    let length = unsafe { libc::proc_pidpath(pid, buffer.as_mut_ptr().cast(), buffer.len() as u32) };
    (length > 0).then(|| String::from_utf8_lossy(&buffer[..length as usize]).into_owned())
}

/// The Sentinel processes of this user.
fn running_sentinels() -> Vec<SentinelProcess> {
    let count = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
    if count <= 0 {
        return Vec::new();
    }
    // Some room in case processes start between the two calls.
    let mut pids = vec![0 as libc::pid_t; count as usize + 64];
    let size = (pids.len() * std::mem::size_of::<libc::pid_t>()) as libc::c_int;
    // SAFETY: the buffer holds `size` bytes of pids.
    let found = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), size) };
    let uid = unsafe { libc::getuid() };
    let mut result = Vec::new();
    for &pid in pids.iter().take(found.max(0) as usize) {
        if pid <= 0 {
            continue;
        }
        let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
        let wanted = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
        // SAFETY: the buffer is a proc_bsdinfo of the size given.
        if unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, (&mut info as *mut libc::proc_bsdinfo).cast(), wanted) } != wanted || info.pbi_uid != uid {
            continue;
        }
        let name: String = info.pbi_name.iter().take_while(|&&c| c != 0).map(|&c| c as u8 as char).collect();
        let path = path_of(pid);
        let named = path.as_deref().map_or(name == sentinel::EXECUTABLE_NAME, |p| p.rsplit('/').next() == Some(sentinel::EXECUTABLE_NAME));
        if !named {
            continue;
        }
        let start = info.pbi_start_tvsec as f64 + info.pbi_start_tvusec as f64 / 1_000_000.0;
        result.push(SentinelProcess { pid, path, start });
    }
    result
}

/// Registers Sentinel again: launchd stops the old process and starts this copy's.
fn register_again() {
    if let Err(error) = services::unregister_service(Which::Sentinel) {
        pware_helper::log(&format!("Sentinel refresh: unregister failed: {error}"));
    }
    // Leave launchd a moment to stop the old process before registering again.
    std::thread::sleep(Duration::from_millis(500));
    if let Err(error) = services::register_service(Which::Sentinel) {
        pware_helper::log(&format!("Sentinel refresh: register failed: {error}"));
    }
}

static WAITING_FOR_APPROVAL: AtomicBool = AtomicBool::new(false);

/// Sentinel registered while its approval in Login Items was awaited stays stopped once the
/// approval is given (seen on macOS 27.3: "enabled", no process, until switched off and on).
/// While the approval is awaited, the status is read every 2 seconds, for up to an hour; once
/// given, Sentinel is registered again so that it starts.
pub fn start_once_approved() {
    if WAITING_FOR_APPROVAL.swap(true, Ordering::SeqCst) {
        return;
    }
    for _ in 0..1800 {
        let status = services::services_status();
        if status.sentinel_awaits_approval() {
            std::thread::sleep(Duration::from_secs(2));
            continue;
        }
        if status.sentinel_enabled() && running_sentinels().is_empty() {
            pware_helper::log("Sentinel was approved in Login Items: registering it again so that it starts");
            register_again();
        }
        break;
    }
    WAITING_FOR_APPROVAL.store(false, Ordering::SeqCst);
}

/// At launch: Sentinel started when it is enabled but not running (approved while the app was
/// closed), waited for when its approval is awaited, and registered again when it runs from
/// another copy, or from an executable older than this one's.
pub fn refresh_if_stale() {
    let status = services::services_status();
    if status.sentinel_awaits_approval() {
        return start_once_approved();
    }
    if !status.sentinel_enabled() {
        return;
    }
    let running = running_sentinels();
    if running.is_empty() {
        pware_helper::log("Sentinel is enabled but not running: registering it again so that it starts");
        return register_again();
    }
    let Some(expected) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.join(sentinel::EXECUTABLE_NAME))) else { return };
    let expected_path = std::fs::canonicalize(&expected).unwrap_or(expected);
    let expected_time = std::fs::metadata(&expected_path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs_f64());
    let expected_path = expected_path.to_string_lossy().into_owned();
    let stale = sentinel::stale_processes(&running, &expected_path, expected_time);
    if stale.is_empty() {
        return;
    }
    for process in &stale {
        pware_helper::log(&format!(
            "Sentinel runs from an outdated copy ({}, pid {}), registering it again from {expected_path}",
            process.path.as_deref().unwrap_or("deleted executable"),
            process.pid
        ));
    }
    register_again();
}
