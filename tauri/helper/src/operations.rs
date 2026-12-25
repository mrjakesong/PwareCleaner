//! The log of what was done with administrator rights: one entry per operation, with its
//! date, who asked for it, the items and how it ended (done, or not done and why: refused by the
//! rules of the helper, or failed).
//!
//! What runs as root (the helper, a command under sudo) writes to `SYSTEM_FILE`, a file of
//! root that administrators can read. What the app has done behind the administrator password
//! goes to a file of the user (`user_file`): the app itself cannot write to the first one.
//!
//! Requests that change nothing (whoami, the list of the services) are not noted, nor are the
//! programs turned away before they could ask for anything: both could fill the log.

use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

pub const SYSTEM_FILE: &str = "/Library/Logs/PwareCleaner.log";

/// The log of the user whose home folder is `home`.
pub fn user_file(home: &str) -> String {
    format!("{}/Library/Logs/PwareCleaner/administrator.log", home.trim_end_matches('/'))
}

/// Past this size, the oldest entries go until `KEPT_SIZE` is left.
const MAX_SIZE: u64 = 1024 * 1024;
const KEPT_SIZE: u64 = 512 * 1024;
/// The group of administrators on macOS: they can read the log of root.
const ADMIN_GROUP: u32 = 80;

static STOPPED: AtomicBool = AtomicBool::new(false);
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Nothing is written from now on: the app is being uninstalled, and its logs with it.
pub fn stop() {
    STOPPED.store(true, Ordering::Relaxed);
}

/// Notes an operation. `details` are its items, one per line; `user` is who asked for it.
/// A log that cannot be written never stops the operation: the system log says why.
pub fn note(operation: &str, details: &[String], user: Option<u32>, outcome: Result<&str, &str>) {
    if STOPPED.load(Ordering::Relaxed) {
        return;
    }
    let root = unsafe { libc::geteuid() } == 0;
    let file = if root { SYSTEM_FILE.to_string() } else { user_file(&std::env::var("HOME").unwrap_or_default()) };
    if !file.starts_with('/') {
        return;
    }
    let text = entry(&now(), operation, details, user, outcome);
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let written = if root { Ok(()) } else { parent_of(&file).map_or(Ok(()), std::fs::create_dir_all) }.and_then(|()| append(&file, &text));
    if let Err(error) = written {
        crate::log(&format!("{file}: not written: {error}"));
    }
}

/// `source -> destination` for each move, as `details`.
pub fn moves(sources: &[String], destinations: &[String]) -> Vec<String> {
    sources.iter().zip(destinations).map(|(from, to)| format!("{from} -> {to}")).collect()
}

/// True when one of `paths` is the log of root or a folder that holds it: it was moved to the
/// Trash (the app was uninstalled), and is not made again to say so.
pub fn took_the_log(paths: &[String]) -> bool {
    paths.iter().any(|p| p == SYSTEM_FILE || SYSTEM_FILE.starts_with(&format!("{p}/")))
}

/// One entry: a line that starts with the date, then its items and why it was not done,
/// each indented. Characters that would break the line or change how it reads are escaped, so
/// that no file name can pass for an entry.
fn entry(date: &str, operation: &str, details: &[String], user: Option<u32>, outcome: Result<&str, &str>) -> String {
    let by = user.map_or(String::new(), |uid| format!("  [user {uid}]"));
    let (state, reason) = match outcome {
        Ok("") => ("done".to_string(), ""),
        Ok(result) => (format!("done, {}", plain(result)), ""),
        Err(reason) => ("NOT DONE".to_string(), reason),
    };
    let mut text = format!("{date}{by}  {}: {state}\n", plain(operation));
    for detail in details {
        text.push_str(&format!("    {}\n", plain(detail)));
    }
    for line in reason.lines().filter(|l| !l.trim().is_empty()) {
        text.push_str(&format!("    ! {}\n", plain(line)));
    }
    text
}

/// Control characters, and the invisible ones that reorder or hide the text around them, are
/// written as their code.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let hides = matches!(c, '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}');
        if c.is_control() || hides {
            out.extend(c.escape_default());
        } else {
            out.push(c);
        }
    }
    out
}

/// The local date and time, with the offset from UTC: "2026-12-25 21:40:11 +0100".
fn now() -> String {
    local_time(std::time::SystemTime::now(), c"%Y-%m-%d %H:%M:%S %z")
}

/// A time in the time zone of this Mac, as `strftime` writes it.
pub fn local_time(time: std::time::SystemTime, format: &std::ffi::CStr) -> String {
    let seconds = time.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as libc::time_t;
    let mut buffer = [0u8; 64];
    let length = unsafe {
        let mut parts: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&seconds, &mut parts).is_null() {
            0
        } else {
            libc::strftime(buffer.as_mut_ptr().cast(), buffer.len(), format.as_ptr(), &parts)
        }
    };
    String::from_utf8_lossy(&buffer[..length]).into_owned()
}

fn parent_of(file: &str) -> Option<&str> {
    file.rsplit_once('/').map(|(folder, _)| folder).filter(|folder| !folder.is_empty())
}

fn options() -> std::fs::OpenOptions {
    let mut options = std::fs::OpenOptions::new();
    // Never through a link, and never waiting for the other end of a pipe left in its place.
    options.read(true).append(true).mode(0o640).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    options
}

/// Adds `text` at the end of `file`. Others than root may be able to write in /Library/Logs: what is there
/// under this name is used only when it is a plain file of ours that nobody else can write and
/// that has no other name; anything else (a link, the file of someone) is taken away first,
/// never followed.
fn append(file: &str, text: &str) -> io::Result<()> {
    let ours = |found: &std::fs::File| {
        found.metadata().is_ok_and(|m| m.is_file() && m.uid() == unsafe { libc::geteuid() } && m.nlink() == 1 && m.mode() & 0o022 == 0)
    };
    let mut log = match options().open(file) {
        Ok(found) if ours(&found) => found,
        Err(error) if error.kind() == io::ErrorKind::NotFound => create(file)?,
        _ => {
            std::fs::remove_file(file)?;
            create(file)?
        }
    };
    log.write_all(text.as_bytes())?;
    if log.metadata()?.len() > MAX_SIZE {
        shorten(&mut log, file)?;
    }
    Ok(())
}

fn create(file: &str) -> io::Result<std::fs::File> {
    let log = options().create_new(true).open(file)?;
    if cfg!(target_os = "macos") && unsafe { libc::geteuid() } == 0 {
        std::os::unix::fs::fchown(&log, None, Some(ADMIN_GROUP))?;
    }
    Ok(log)
}

/// Keeps the last entries, whole, in a new file renamed over the old one.
fn shorten(log: &mut std::fs::File, file: &str) -> io::Result<()> {
    let length = log.metadata()?.len();
    log.seek(SeekFrom::Start(length.saturating_sub(KEPT_SIZE)))?;
    let mut end = Vec::new();
    log.read_to_end(&mut end)?;
    // An entry starts on the line that is not indented; the first one read is cut.
    let start = end.windows(2).position(|pair| pair[0] == b'\n' && pair[1] != b' ').map_or(end.len(), |i| i + 1);
    let shorter = format!("{file}.new");
    match std::fs::remove_file(&shorter) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    create(&shorter)?.write_all(&end[start..])?;
    std::fs::rename(&shorter, file)
}

#[cfg(test)]
#[path = "operations_tests.rs"]
mod tests;
