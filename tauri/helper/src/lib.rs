//! The root helper's operations, without XPC: what it accepts and how it acts on the disk.
//! Testable without privileges (the tests play the user's Trash with a scratch folder), on
//! macOS and on Linux.

pub mod connections;
pub mod dirs;
pub mod journal;
pub mod mover;
pub mod operations;
pub mod policy;
pub mod protocol;
pub mod thinner;

#[cfg(test)]
mod test_support;

/// The last lines written, with their time (seconds since 1970), for Help › Debug Console
/// (`LogStorage`, which kept the last 50).
static RECENT: std::sync::Mutex<std::collections::VecDeque<(f64, String)>> = std::sync::Mutex::new(std::collections::VecDeque::new());
const RECENT_LINES: usize = 50;

/// Writes a line to the system log (Console.app on macOS), and keeps it among the recent ones.
pub fn log(text: &str) {
    let clean = text.replace('\0', "");
    let line = std::ffi::CString::new(clean.as_str()).unwrap_or_default();
    unsafe { libc::syslog(libc::LOG_NOTICE, c"%s".as_ptr(), line.as_ptr()) };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    let mut recent = RECENT.lock().unwrap_or_else(|e| e.into_inner());
    recent.push_back((now, clean));
    while recent.len() > RECENT_LINES {
        recent.pop_front();
    }
}

/// The recent lines, oldest first.
pub fn recent_logs() -> Vec<(f64, String)> {
    RECENT.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect()
}

pub fn clear_recent_logs() {
    RECENT.lock().unwrap_or_else(|e| e.into_inner()).clear();
}
