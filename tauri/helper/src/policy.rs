//! What the root helper accepts: paths and launchd arguments (port of
//! PwareCleanerHelper/HelperPolicy.swift). Decided on the text alone; the moves apply the
//! same rules again to the real paths of the items (see `mover`).

use std::os::unix::fs::MetadataExt;

use pware_core::protected_folders;

/// Exact paths that must never be moved, created or removed.
pub const CRITICAL_PATHS: &[&str] = &[
    "/", "/Applications", "/Library", "/System", "/Users", "/Volumes", "/usr", "/bin", "/sbin", "/etc", "/var",
    "/private", "/opt", "/cores", "/dev", "/tmp", "/private/etc", "/private/var", "/private/tmp",
];

/// Trees that must never be touched (SIP protects most of them anyway): each folder itself
/// and everything in it.
pub const FORBIDDEN_TREES: &[&str] =
    &["/System", "/bin", "/sbin", "/usr/bin", "/usr/sbin", "/usr/lib", "/usr/libexec", "/private/var/db", "/dev"];

/// The folder of the package receipts, as it is compared (lower case).
const FOLDED_RECEIPTS_FOLDER: &str = "/private/var/db/receipts";

/// True for an absolute path written without "//", "/./", "/../" or a trailing slash.
/// Decided on the text alone: the disk is not consulted.
pub fn is_normalized_absolute(path: &str) -> bool {
    if !path.starts_with('/') {
        return false;
    }
    if path == "/" {
        return true;
    }
    path[1..].split('/').all(|c| !c.is_empty() && c != "." && c != "..")
}

/// `None` if `path` is acceptable, otherwise the reason it is not.
///
/// The lists are compared without regard to case: the Mac's volume does not tell
/// "/private/ETC" from "/private/etc", and for the last part of a path the kernel reports
/// the name as it was given, not as it is stored.
pub fn basic_check(path: &str) -> Option<&'static str> {
    if !path.starts_with('/') {
        return Some("not an absolute path");
    }
    if path.split('/').any(|c| c == "..") {
        return Some("path contains ..");
    }
    if !is_normalized_absolute(path) {
        return Some("path is not normalized");
    }
    let folded = path.to_lowercase();
    if CRITICAL_PATHS.iter().any(|p| p.to_lowercase() == folded) {
        return Some("critical system path");
    }
    let in_forbidden_tree = FORBIDDEN_TREES.iter().map(|t| t.to_lowercase()).any(|t| folded == t || folded.starts_with(&format!("{t}/")));
    if in_forbidden_tree && !is_package_receipt(path) {
        return Some("inside a protected system folder");
    }
    // A user's home folder itself.
    let parts: Vec<&str> = folded.split('/').filter(|p| !p.is_empty()).collect();
    if parts.len() == 2 && parts[0] == "users" {
        return Some("a home folder");
    }
    // The list shared with the app: the folders that hold the files of every app and the
    // system's own configuration (/private/etc/sudoers, the keychains…).
    if protected_folders::is_protected(path, None) {
        return Some("a folder or a file of macOS that is never moved");
    }
    None
}

/// True for the receipt of an installed package: a `.bom` or `.plist` file directly in
/// /private/var/db/receipts, other than the receipts of Apple's own packages. The name says
/// nothing of what the item is: a move also checks that it is a plain file
/// (`MoveRules::must_be_plain_file`).
pub fn is_package_receipt(path: &str) -> bool {
    let folded = path.to_lowercase();
    let Some(name) = folded.strip_prefix(&format!("{FOLDED_RECEIPTS_FOLDER}/")) else { return false };
    if name.is_empty() || name.contains('/') || protected_folders::is_apple_receipt(path) {
        return false;
    }
    [".bom", ".plist"].iter().any(|ext| name.ends_with(ext) && name.len() > ext.len())
}

/// True if `path` is `/Users/<name>/.Trash/<something>`.
pub fn is_inside_user_trash(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    parts.len() >= 4 && parts[0] == "Users" && parts[2] == ".Trash"
}

/// The `<name>` of `/Users/<name>/.Trash/<something>`, `None` for a path outside a Trash.
pub fn trash_owner(path: &str) -> Option<&str> {
    is_inside_user_trash(path).then(|| path.split('/').filter(|p| !p.is_empty()).nth(1)).flatten()
}

/// An app bundle the helper may thin: an acceptable path whose name ends in ".app".
pub fn validate_app_bundle(path: &str) -> Option<String> {
    if let Some(error) = basic_check(path) {
        return Some(error.into());
    }
    (!path.ends_with(".app")).then(|| "not an app bundle".into())
}

/// A folder the helper may create or remove: inside a user's Trash.
pub fn validate_trash_path(path: &str) -> Option<String> {
    if let Some(error) = basic_check(path) {
        return Some(error.into());
    }
    (!is_inside_user_trash(path)).then(|| "not inside a user Trash folder".into())
}

/// A move out of a Trash, back to where the item came from.
///
/// The destination is not judged by the lists: the journal is. The helper only accepts such
/// a move for an item it moved to the Trash itself, back to the exact place it took it
/// from, if it is still the same file and if nothing has taken its place (the mover checks
/// all four on the real paths). So an item put in the Trash by a former version can go back
/// to a place that has become protected since, such as /Library/Logs/DiagnosticReports.
pub fn validate_restore(source: &str, destination: &str) -> Option<String> {
    if let Some(error) = basic_check(source) {
        return Some(format!("source: {error}"));
    }
    if !is_inside_user_trash(source) {
        return Some("source is not inside a user Trash folder".into());
    }
    if !is_normalized_absolute(destination) {
        return Some("destination: not a normalized absolute path".into());
    }
    is_inside_user_trash(destination).then(|| "destination is inside a user Trash folder".into())
}

/// A move to or from a user's Trash.
pub fn validate_move(source: &str, destination: &str) -> Option<String> {
    if let Some(error) = basic_check(source) {
        return Some(format!("source: {error}"));
    }
    if let Some(error) = basic_check(destination) {
        return Some(format!("destination: {error}"));
    }
    let (from_trash, to_trash) = (is_inside_user_trash(source), is_inside_user_trash(destination));
    if !from_trash && !to_trash {
        return Some("neither source nor destination is inside a user Trash folder".into());
    }
    // A move from a Trash to a Trash is not checked against the journal (an app already in
    // the Trash is regrouped there with its files). It stays inside one user's Trash:
    // otherwise the files a user threw away could be taken into the Trash of another.
    if from_trash && to_trash && trash_owner(source) != trash_owner(destination) {
        return Some("source and destination are in the Trash folders of two users".into());
    }
    None
}

// MARK: launchd

/// launchd labels, bundle identifiers and package identifiers: ASCII letters, digits, . _ -
/// starting with a letter or a digit.
pub fn is_valid_identifier(value: &str) -> bool {
    let Some(first) = value.chars().next() else { return false };
    value.len() <= 255
        && first.is_ascii_alphanumeric()
        && value.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// "system", "gui/<uid>" or "user/<uid>".
pub fn is_valid_domain(domain: &str) -> bool {
    if domain == "system" {
        return true;
    }
    ["gui/", "user/"].iter().any(|prefix| {
        domain.strip_prefix(prefix).is_some_and(|uid| !uid.is_empty() && uid.len() <= 10 && uid.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// A plist directly inside /Library or /System/Library LaunchDaemons/LaunchAgents, a regular
/// file (not a symbolic link), owned by root and not writable by group or others.
pub fn validate_launchd_plist(path: &str) -> Option<&'static str> {
    const ALLOWED: &[&str] =
        &["/Library/LaunchDaemons", "/Library/LaunchAgents", "/System/Library/LaunchDaemons", "/System/Library/LaunchAgents"];
    let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
    if !ALLOWED.contains(&dir) {
        return Some("not in a system LaunchDaemons/LaunchAgents folder");
    }
    if !name.ends_with(".plist") || name.starts_with('.') || !is_normalized_absolute(path) {
        return Some("invalid plist name");
    }
    validate_root_owned_file(path)
}

/// The checks of `validate_launchd_plist` on the item itself, wherever it is.
pub fn validate_root_owned_file(path: &str) -> Option<&'static str> {
    let Ok(metadata) = std::fs::symlink_metadata(path) else { return Some("does not exist") };
    if !metadata.file_type().is_file() {
        return Some("not a regular file");
    }
    if metadata.uid() != 0 {
        return Some("not owned by root");
    }
    (metadata.mode() & 0o022 != 0).then_some("writable by group or others")
}

/// The arguments of /bin/launchctl for a fixed action. `plist` is only used (and required)
/// by `load` and `unload`; it must pass `validate_launchd_plist`.
pub fn launchctl_arguments(action: &str, domain: &str, label: &str, plist: Option<&str>) -> Result<Vec<String>, String> {
    if !is_valid_identifier(label) {
        return Err("launchctl: invalid label".into());
    }
    if !is_valid_domain(domain) {
        return Err("launchctl: invalid domain".into());
    }
    let target = format!("{domain}/{label}");
    Ok(match action {
        "bootout" | "enable" | "disable" => vec![action.into(), target],
        "kickstart" => vec!["kickstart".into(), "-k".into(), target],
        "remove" => vec!["remove".into(), label.into()],
        "load" | "unload" => {
            let Some(path) = plist else { return Err(format!("launchctl: {action} needs a plist path")) };
            if let Some(error) = validate_launchd_plist(path) {
                return Err(format!("launchctl: {path}: {error}"));
            }
            vec![action.into(), path.into()]
        }
        _ => return Err("launchctl: action not allowed".into()),
    })
}

/// The bundle of an app executable: `<Something>.app` for `<Something>.app/Contents/MacOS/<exe>`.
pub fn bundle_of_app_executable(path: &str) -> Result<String, &'static str> {
    if !is_normalized_absolute(path) {
        return Err("not a normalized absolute path");
    }
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let n = parts.len();
    if n < 4 || parts[n - 2] != "MacOS" || parts[n - 3] != "Contents" || !parts[n - 4].ends_with(".app") {
        return Err("not an app executable");
    }
    Ok(format!("/{}", parts[..n - 3].join("/")))
}

/// Runs an absolute executable with an argument array: no shell, no PATH lookup, a fixed
/// environment, from "/". Standard output and error come back together.
pub fn run_tool(executable: &str, arguments: &[String]) -> (bool, String) {
    let output = std::process::Command::new(executable)
        .args(arguments)
        .env_clear()
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
        .current_dir("/")
        .stdin(std::process::Stdio::null())
        .output();
    match output {
        Err(error) => (false, format!("Failed to run {executable}: {error}")),
        Ok(output) => {
            let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
            text.push_str(&String::from_utf8_lossy(&output.stderr));
            let text = text.trim();
            (output.status.success(), if text.is_empty() { "No output".into() } else { text.into() })
        }
    }
}

#[cfg(test)]
#[path = "policy_tests.rs"]
mod tests;
