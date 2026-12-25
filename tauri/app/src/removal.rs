//! Removals to the Trash and their undoing (port of PwareCleaner/Logic/UndoManager.swift and
//! of `moveFilesToTrashCLI` in Logic.swift). The layout is decided by `pware_core::trash`;
//! here the moves are made:
//!   1. through the helper when it is enabled (root, checked paths, one volume);
//!   2. otherwise, or when the helper refused, in this process when every item can be
//!      written by the user (always from the command line, as the Swift app did);
//!   3. last, for protected items without the helper or on another volume than the Trash:
//!      behind the administrator password, with every path quoted for the shell.

use std::time::SystemTime;

use pware_core::history::{FilePair, History};
use pware_core::trash::{plan_removal, removal_name, restored_bundle_folder};

/// What a removal did.
#[derive(Debug, serde::Serialize)]
pub struct Removal {
    pub bundle_folder: String,
    /// The items that reached the Trash, with where they went.
    pub moved: Vec<(String, String)>,
    /// Paths left out: missing, locked and not unlockable, or never moved (protected).
    pub skipped: Vec<String>,
    pub error: Option<String>,
}

/// The history of the removals of this app.
pub fn history_file(home: &str) -> String {
    format!("{home}/Library/Application Support/PwareCleaner/UndoHistory.json")
}

fn exists(path: &str) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

/// For the history: a Trash folder is gone only when macOS says so. Without Full Disk Access
/// the Trash cannot be read, and the history was emptied of removals still there (seen on the
/// Mac: a removal of 20:41 no longer listed while its folder was in the Trash).
pub fn may_exist(path: &str) -> bool {
    match std::fs::symlink_metadata(path) {
        Ok(_) => true,
        Err(error) => error.kind() != std::io::ErrorKind::NotFound,
    }
}

/// The items that can be removed: existing ones (a link whose target is gone too, which the
/// Swift app skipped), unlocked first when locked in the Finder.
fn valid_items(paths: &[String], skipped: &mut Vec<String>) -> Vec<String> {
    let mut valid = Vec::new();
    for path in paths {
        if !exists(path) {
            eprintln!("Skipping {path}: File or folder does not exist.");
            skipped.push(path.clone());
            continue;
        }
        if kept_by_macos_at(path) {
            eprintln!("Skipping {path}: protected by macOS (System Integrity Protection), which cleans it itself.");
            skipped.push(path.clone());
            continue;
        }
        if let Err(error) = unlock(path) {
            eprintln!("Skipping {path}: Failed to unlock file or folder ({error}).");
            skipped.push(path.clone());
            continue;
        }
        valid.push(path.clone());
    }
    valid
}

/// The item carries a flag of System Integrity Protection (see `trash::kept_by_macos`).
fn kept_by_macos_at(path: &str) -> bool {
    let Ok(c) = std::ffi::CString::new(path) else { return false };
    let mut info: libc::stat = unsafe { std::mem::zeroed() };
    let found = unsafe { libc::lstat(c.as_ptr(), &mut info) } == 0;
    found && pware_core::trash::kept_by_macos(info.st_flags)
}

/// Takes off the "Locked" flag of the Finder (uchg), as the Swift app did before a removal.
fn unlock(path: &str) -> Result<(), String> {
    let c = std::ffi::CString::new(path).map_err(|e| e.to_string())?;
    let mut info: libc::stat = unsafe { std::mem::zeroed() };
    if unsafe { libc::lstat(c.as_ptr(), &mut info) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    if info.st_flags & libc::UF_IMMUTABLE == 0 {
        return Ok(());
    }
    if unsafe { libc::lchflags(c.as_ptr(), info.st_flags & !libc::UF_IMMUTABLE) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    eprintln!("Unlocked {path}.");
    Ok(())
}

fn writable(path: &str) -> bool {
    let Ok(c) = std::ffi::CString::new(path) else { return false };
    unsafe { libc::access(c.as_ptr(), libc::W_OK) == 0 }
}

/// Sentinel shows any application that reaches the Trash. Around its own removals the app
/// pauses it, as FilesView.swift did around the removals of the window; here the command line
/// pauses it too (the Swift command line did not, so `uninstall` showed the removed app).
/// Sentinel starts again when the guard is dropped, whatever the outcome.
///
/// It starts again only after `RESUME_DELAY`: FSEvents can hand a watcher created "since now"
/// a change made just before, still on its way. Seen on the Mac: both Sentinels started 0.3 s
/// after a removal, and the Swift one then opened its app on the removed one.
pub struct SentinelsPaused {
    /// This pause among all: a later one keeps the Sentinels paused (`PAUSES`).
    number: u64,
    /// The window resumes them from another thread, so that its answer does not wait; the
    /// command line waits, as the process ends right after.
    resume_in_background: bool,
}

pub const RESUME_DELAY: std::time::Duration = std::time::Duration::from_secs(2);

/// Pauses started so far: a resume that comes after a newer pause began is skipped, so that a
/// second removal within the delay is not watched; the newer pause resumes them itself.
static PAUSES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

impl SentinelsPaused {
    pub fn new(resume_in_background: bool) -> SentinelsPaused {
        crate::services::mac::post_notification(pware_core::sentinel::STOP_NOTIFICATION);
        // Distributed notifications are delivered asynchronously: leave Sentinel the time to
        // stop before anything moves.
        let number = PAUSES.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        std::thread::sleep(std::time::Duration::from_millis(300));
        SentinelsPaused { number, resume_in_background }
    }
}

fn resume_sentinels(number: u64) {
    std::thread::sleep(RESUME_DELAY);
    if PAUSES.load(std::sync::atomic::Ordering::SeqCst) != number {
        return;
    }
    crate::services::mac::post_notification(pware_core::sentinel::START_NOTIFICATION);
}

impl Drop for SentinelsPaused {
    fn drop(&mut self) {
        let number = self.number;
        if self.resume_in_background {
            std::thread::spawn(move || resume_sentinels(number));
        } else {
            resume_sentinels(number);
        }
    }
}

/// Moves `paths` to one new folder of the Trash and records the removal.
pub fn remove(paths: &[String], app_name: Option<&str>, app_folders: &[String], from_command_line: bool) -> Removal {
    remove_with(paths, app_name, app_folders, from_command_line, true)
}

/// As `remove`, without a line in the history: PwareCleaner's own removal, whose history
/// goes to the Trash with it.
pub fn remove_unrecorded(paths: &[String], app_name: Option<&str>, app_folders: &[String]) -> Removal {
    remove_with(paths, app_name, app_folders, false, false)
}

fn remove_with(paths: &[String], app_name: Option<&str>, app_folders: &[String], from_command_line: bool, record: bool) -> Removal {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut skipped = Vec::new();
    let valid = valid_items(paths, &mut skipped);
    let name = removal_name(app_name, &valid);
    let plan = plan_removal(&valid, &name, &format!("{home}/.Trash"), SystemTime::now(), &home, app_folders, &exists);
    for path in &plan.blocked {
        eprintln!("Blocked deletion: Protected path '{path}'");
    }
    skipped.extend(plan.blocked.iter().cloned());
    if plan.pairs.is_empty() {
        let error = Some("No valid files to move to Trash.".to_string());
        return Removal { bundle_folder: plan.bundle_folder, moved: Vec::new(), skipped, error };
    }

    let has_protected = plan.pairs.iter().any(|p| !writable(&p.original));
    let moves: Vec<(String, String)> = plan.pairs.iter().map(|p| (p.original.clone(), p.trashed.clone())).collect();
    let paused = SentinelsPaused::new(!from_command_line);
    let result = execute_moves(&moves, Some(&plan.bundle_folder), None, from_command_line, has_protected, false);
    drop(paused);

    // Moves are made one by one, so a failure can be partial: every item that reached the
    // Trash keeps its way back. An item copied in part to the Trash of another volume, its
    // original still in place, did not reach it.
    let moved: Vec<FilePair> =
        if result.is_ok() { plan.pairs.clone() } else { plan.pairs.iter().filter(|p| exists(&p.trashed) && !exists(&p.original)).cloned().collect() };
    if moved.is_empty() {
        // Nothing reached the Trash: no empty "<name>_<date>" folder is left there.
        let _ = std::fs::remove_dir(&plan.bundle_folder);
    } else if record {
        let mut history = History::load(history_file(&home), &may_exist);
        if let Err(error) = history.add(&plan.name, &plan.bundle_folder, moved.clone(), SystemTime::now()) {
            eprintln!("History not saved: {error}");
        }
    }
    Removal {
        bundle_folder: plan.bundle_folder,
        moved: moved.into_iter().map(|p| (p.original, p.trashed)).collect(),
        skipped,
        error: result.err(),
    }
}

/// Puts the items of a removal back where they were, and forgets it in the history.
pub fn restore(pairs: &[FilePair], from_command_line: bool) -> Result<(), String> {
    let has_protected = pairs.iter().any(|p| {
        let parent = p.original.rsplit_once('/').map_or("/", |(parent, _)| if parent.is_empty() { "/" } else { parent });
        !writable(parent)
    });
    let folder = restored_bundle_folder(pairs);
    let moves: Vec<(String, String)> = pairs.iter().map(|p| (p.trashed.clone(), p.original.clone())).collect();
    let result = execute_moves(&moves, None, folder.as_deref(), from_command_line, has_protected, true);
    if let Some(folder) = folder {
        let home = std::env::var("HOME").unwrap_or_default();
        let mut history = History::load(history_file(&home), &may_exist);
        // Put back in part: the removal keeps what is still in the Trash.
        let saved = if result.is_ok() { history.remove_bundle_folder(&folder) } else { history.keep_still_trashed(&folder, &may_exist) };
        saved.map_err(|e| e.to_string())?;
    }
    result
}

pub(crate) fn helper_enabled() -> bool {
    crate::services::services_status().helper_enabled()
}

fn execute_moves(
    moves: &[(String, String)],
    create: Option<&str>,
    remove_empty: Option<&str>,
    from_command_line: bool,
    has_protected: bool,
    is_restore: bool,
) -> Result<(), String> {
    let prefix = if is_restore { "Restore Error" } else { "Trash Error" };
    let sources: Vec<String> = moves.iter().map(|m| m.0.clone()).collect();
    let destinations: Vec<String> = moves.iter().map(|m| m.1.clone()).collect();
    let helper = helper_enabled();
    let mut refused_other_volume = false;
    if helper {
        match crate::services::mac::move_items(&sources, &destinations, create, remove_empty) {
            Ok(()) => return Ok(()),
            Err(message) => {
                // The helper refuses a whole request for one path it does not accept; its
                // message names that path and the reason.
                eprintln!("{prefix}: the privileged helper refused the request and moved nothing. {message}");
                refused_other_volume = message.starts_with("moveItems:") && message.contains("on different volumes");
            }
        }
    }
    if is_restore && trash_closed_to_this_app() {
        return Err(format!("{prefix}: {TRASH_CLOSED} Nothing was moved."));
    }
    if from_command_line || !has_protected {
        let moved = move_in_process(moves, create, remove_empty);
        // The command line under sudo: this process has the rights itself.
        if unsafe { libc::geteuid() } == 0 && !pware_helper::operations::took_the_log(&sources) {
            let outcome = moved.as_ref().map(|()| "").map_err(String::as_str);
            pware_helper::operations::note("move, command line", &pware_helper::operations::moves(&sources, &destinations), None, outcome);
        }
        return moved.map_err(|e| format!("{prefix}: {e}"));
    }
    if !helper || refused_other_volume {
        let items = pware_helper::operations::moves(&sources, &destinations);
        return as_administrator("move", &items, &pware_core::trash::admin_move_script(moves, create, remove_empty)).map(|_| ()).map_err(|e| {
            let hint = if is_restore && e.contains("Operation not permitted") { format!("\n{TRASH_CLOSED}") } else { String::new() };
            format!("{prefix}: {e}{hint}")
        });
    }
    Err(format!("{prefix}: the items are protected and the privileged helper refused them"))
}

/// Why an undo failed when macOS keeps the Trash closed to the app.
pub const TRASH_CLOSED: &str = "macOS lets an app take items out of the Trash only when it has Full Disk Access. \
Enable the privileged helper, or give PwareCleaner Full Disk Access in System Settings > Privacy & Security > \
Full Disk Access, then undo again.";

/// True when macOS refuses this process the Trash (no Full Disk Access). Moving items into
/// the Trash works without it, taking them out does not: the kernel refuses the unlink, so
/// an undo without the helper would fail on every item. Checked before anything moves.
pub fn trash_closed_to_this_app() -> bool {
    let home = std::env::var("HOME").unwrap_or_default();
    matches!(std::fs::read_dir(format!("{home}/.Trash")), Err(e) if e.raw_os_error() == Some(libc::EPERM))
}

/// True for a refusal of macOS to take an item out of the Trash.
fn refused_by_trash(source: &str, error: &std::io::Error) -> bool {
    let home = std::env::var("HOME").unwrap_or_default();
    error.raw_os_error() == Some(libc::EPERM) && source.starts_with(&format!("{home}/.Trash/"))
}

/// Single quotes for the shell, with any quote inside closed, escaped and reopened.
pub fn shq(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

/// Runs a shell command as root behind the administrator password (osascript, the dialog of
/// macOS). Every interpolated value must go through `shq`. Fails when the command fails,
/// not only when the password is refused: the Swift app joined its commands with ";" and
/// reported the status of the last one, so a move that failed before a successful `rmdir`
/// counted as done.
pub fn run_with_admin_prompt(command: &str) -> Result<String, String> {
    as_administrator("command", &[command.to_string()], command)
}

/// The same, noted in the log of what is done with administrator rights as `operation` on
/// these items (`pware_helper::operations`). A dialog that was cancelled ran nothing.
fn as_administrator(operation: &str, details: &[String], command: &str) -> Result<String, String> {
    let done = behind_the_password(command);
    if !matches!(&done, Err(error) if cancelled(error)) {
        let outcome = done.as_ref().map(|_| "").map_err(String::as_str);
        pware_helper::operations::note(&format!("{operation}, administrator password"), details, None, outcome);
    }
    done
}

/// Cancel in the password dialog of macOS (`userCanceledErr`): an answer, not a failure.
pub fn cancelled(error: &str) -> bool {
    error.contains("(-128)")
}

fn behind_the_password(command: &str) -> Result<String, String> {
    let shell = format!("PATH=/usr/bin:/bin:/usr/sbin:/sbin; export PATH; {{ {command} ; }} 2>&1");
    let script = format!("do shell script {} with administrator privileges", applescript_string(&shell));
    let output = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .output()
        .map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if output.status.success() {
        Ok(text)
    } else {
        Err(format!("{}{}", text, String::from_utf8_lossy(&output.stderr).trim()))
    }
}

/// An AppleScript string literal.
fn applescript_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

fn move_in_process(moves: &[(String, String)], create: Option<&str>, remove_empty: Option<&str>) -> Result<(), String> {
    if let Some(dir) = create {
        std::fs::create_dir_all(dir).map_err(|e| format!("could not create {dir}: {e}"))?;
    }
    let mut failures = Vec::new();
    let mut trash_closed = false;
    for (source, destination) in moves {
        if exists(destination) {
            failures.push(format!("{source}: {destination} already exists"));
            continue;
        }
        match std::fs::rename(source, destination) {
            Ok(()) => {}
            // Another volume than the Trash: mv copies, then removes the original.
            Err(e) if e.raw_os_error() == Some(libc::EXDEV) => {
                let done = std::process::Command::new("/bin/mv").args(["-n", "--", source, destination]).status();
                if !matches!(done, Ok(s) if s.success()) || !exists(destination) {
                    failures.push(format!("{source}: could not be moved to another volume"));
                }
            }
            Err(e) => {
                trash_closed |= refused_by_trash(source, &e);
                failures.push(format!("{source}: {e}"));
            }
        }
    }
    if trash_closed {
        failures.push(TRASH_CLOSED.to_string());
    }
    if let Some(dir) = remove_empty {
        if let Err(e) = std::fs::remove_dir(dir) {
            if e.kind() != std::io::ErrorKind::NotFound {
                failures.push(format!("{dir}: could not remove folder ({e})"));
            }
        }
    }
    if failures.is_empty() { Ok(()) } else { Err(failures.join("\n")) }
}

/// Asks every running instance of an app to quit (never this app) and waits up to 10 s, as
/// the Swift app did before a removal.
pub fn quit_running_app(bundle_identifier: &str) {
    use objc2_app_kit::NSRunningApplication;
    use objc2_foundation::NSString;
    if bundle_identifier.is_empty() || bundle_identifier == crate::services::OWN_IDENTIFIER {
        return;
    }
    let instances = NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(bundle_identifier));
    let pids: Vec<libc::pid_t> = instances.iter().map(|app| {
        app.terminate();
        app.processIdentifier()
    }).collect();
    let alive = |pid: &libc::pid_t| unsafe { libc::kill(*pid, 0) == 0 || *libc::__error() == libc::EPERM };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while pids.iter().any(alive) && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    if pids.iter().any(alive) {
        eprintln!("{bundle_identifier} did not quit within 10 seconds, going on anyway");
    }
}

/// True when an app of this identifier is running.
pub fn is_running(bundle_identifier: &str) -> bool {
    use objc2_app_kit::NSRunningApplication;
    use objc2_foundation::NSString;
    !bundle_identifier.is_empty()
        && NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(bundle_identifier)).count() > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_quoting() {
        assert_eq!(shq("/a b/c"), "'/a b/c'");
        assert_eq!(shq("it's $(x)"), "'it'\\''s $(x)'");
    }

    #[test]
    fn applescript_strings() {
        assert_eq!(applescript_string(r#"say "a" \ b"#), r#""say \"a\" \\ b""#);
    }
}
