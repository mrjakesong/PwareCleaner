//! What is never moved to the Trash, whatever asks for it (port of Shared/ProtectedFolders.swift):
//! the folders of macOS and of a home folder that hold the files of every app, and the files
//! of the system's own configuration.
//!
//! One list for the app (`app_protection::is_protected_folder`, applied before a deletion) and
//! for the root helper (applied to every move it is asked for). The helper refuses a whole
//! request for one path it does not accept: with a single list, such a path is left out by
//! the app before the request is sent.

use std::collections::HashSet;
use std::sync::OnceLock;

/// The roots of the system, and the folders where apps add their files beside those of
/// macOS and of other apps.
pub const SYSTEM_FOLDERS: &[&str] = &[
    "/", "/Applications", "/Applications/Utilities", "/Library", "/System", "/Users", "/Users/Shared",
    "/Volumes", "/Network", "/cores", "/dev", "/bin", "/sbin",
    "/usr", "/usr/local", "/usr/local/bin", "/usr/local/etc", "/usr/local/include", "/usr/local/lib",
    "/usr/local/opt", "/usr/local/sbin", "/usr/local/share", "/usr/local/var",
    "/opt", "/opt/homebrew",
    "/private", "/private/etc", "/private/tmp", "/private/var",
    "/private/etc/sudoers.d", "/private/etc/paths.d", "/private/etc/manpaths.d", "/private/etc/newsyslog.d",
    "/private/etc/pf.anchors",
    "/private/var/db", "/private/var/db/receipts", "/private/var/folders", "/private/var/log", "/private/var/tmp",
];

/// Folders of a home folder that hold the user's own files.
pub const PERSONAL_FOLDER_NAMES: &[&str] = &["Documents", "Desktop", "Downloads", "Movies", "Music", "Pictures", "Public"];

/// Standard folders of ~/Library and /Library: they hold the files of every app.
/// Kept sorted: `library_folders` lists them in this order, as the Swift code did.
pub const LIBRARY_STANDARD_FOLDER_NAMES: &[&str] = &[
    "Application Scripts", "Application Support", "Caches", "Containers", "Extensions", "Frameworks",
    "Group Containers", "HTTPStorages", "Internet Plug-Ins", "LaunchAgents", "LaunchDaemons", "Logs",
    "PreferencePanes", "Preferences", "PrivilegedHelperTools", "Saved Application State", "Services", "WebKit",
];

/// Folders of ~/Library and /Library, one level further, shared by every app or by macOS.
pub const SHARED_LIBRARY_SUBFOLDERS: &[&str] = &[
    "Preferences/ByHost", "Logs/DiagnosticReports", "Application Support/CrashReporter",
    "Preferences/SystemConfiguration", "Mobile Documents", "CloudStorage", "Keychains", "Fonts",
    "Audio", "Audio/Plug-Ins", "Cookies", "Developer", "Mail", "Messages", "Safari",
];

/// Folders protected with everything in them: keychains, the rules of authentication and
/// of remote login, the home folder of root.
pub const SYSTEM_ONLY_TREES: &[&str] =
    &["/Library/Keychains", "/private/etc/pam.d", "/private/etc/ssh", "/private/etc/security", "/private/var/root"];

/// Folder of a Library protected with everything in it, in every home folder as well.
pub const LIBRARY_ONLY_TREE_NAME: &str = "Keychains";

/// Files of the system's configuration: accounts, administrator rights, host names, shells.
pub const SYSTEM_ONLY_FILES: &[&str] = &[
    "/private/etc/sudoers", "/private/etc/master.passwd", "/private/etc/passwd", "/private/etc/group",
    "/private/etc/hosts", "/private/etc/shells", "/private/etc/paths", "/private/etc/profile",
    "/private/etc/bashrc", "/private/etc/zshrc", "/private/etc/zshenv", "/private/etc/zprofile",
    "/private/etc/fstab", "/private/etc/synthetic.conf", "/private/etc/auto_master", "/private/etc/pf.conf",
];

/// The protected folders of a Library folder (`/Library` or `<home>/Library`).
pub fn library_folders(library: &str) -> Vec<String> {
    LIBRARY_STANDARD_FOLDER_NAMES
        .iter()
        .chain(SHARED_LIBRARY_SUBFOLDERS)
        .map(|name| format!("{library}/{name}"))
        .collect()
}

/// The protected folders of a home folder: itself, the personal folders, ~/Applications,
/// ~/Library and the folders of ~/Library.
pub fn home_folders(home: &str) -> Vec<String> {
    let mut folders = vec![home.to_string()];
    folders.extend(PERSONAL_FOLDER_NAMES.iter().chain(&["Applications", "Library"]).map(|n| format!("{home}/{n}")));
    folders.extend(library_folders(&format!("{home}/Library")));
    folders
}

/// `path` as it is compared: without regard to case (the Mac's volume does not tell
/// "/private/ETC" from "/private/etc", and the kernel reports the last part of a path as
/// it was given), and with /etc, /var and /tmp written as the folders of /private they are.
pub fn folded(path: &str) -> String {
    let mut folded = path.to_lowercase();
    while folded.chars().count() > 1 && folded.ends_with('/') {
        folded.pop();
    }
    for alias in ["/etc", "/var", "/tmp"] {
        if folded == alias || folded.starts_with(&format!("{alias}/")) {
            return format!("/private{folded}");
        }
    }
    folded
}

fn folded_system_items() -> &'static HashSet<String> {
    static ITEMS: OnceLock<HashSet<String>> = OnceLock::new();
    ITEMS.get_or_init(|| {
        SYSTEM_FOLDERS
            .iter()
            .chain(SYSTEM_ONLY_FILES)
            .map(|p| folded(p))
            .chain(library_folders("/Library").iter().map(|p| folded(p)))
            .collect()
    })
}

/// True for the receipt of one of Apple's own packages (a component of macOS, one of
/// Apple's apps): `/private/var/db/receipts/com.apple.pkg.…`. The receipts of other
/// packages go to the Trash with the app they belong to; these stay.
pub fn is_apple_receipt(path: &str) -> bool {
    folded(path).starts_with("/private/var/db/receipts/com.apple.pkg.")
}

/// True when the absolute, normalized `path` is never moved to the Trash.
///
/// `home` is the home folder of the current user, when it is known and may be outside
/// /Users. The folders of any `/Users/<name>` are protected in any case: the helper works
/// for every account.
pub fn is_protected(path: &str, home: Option<&str>) -> bool {
    let folded_path = folded(path);
    if folded_system_items().contains(&folded_path) {
        return true;
    }
    if SYSTEM_ONLY_TREES.iter().map(|t| folded(t)).any(|t| folded_path == t || folded_path.starts_with(&format!("{t}/"))) {
        return true;
    }
    if is_apple_receipt(&folded_path) {
        return true;
    }

    // A home folder (/Users/<name>) and the root of a volume (/Volumes/<name>).
    let parts: Vec<&str> = folded_path.split('/').filter(|p| !p.is_empty()).collect();
    if parts.len() == 2 && (parts[0] == "users" || parts[0] == "volumes") {
        return true;
    }

    let mut homes = Vec::new();
    if let Some(home) = home {
        homes.push(folded(home));
    }
    if parts.len() >= 3 && parts[0] == "users" {
        homes.push(format!("/users/{}", parts[1]));
    }
    let keychains = format!("/library/{}/", LIBRARY_ONLY_TREE_NAME.to_lowercase());
    homes.iter().any(|home| {
        home_folders(home).iter().any(|f| folded(f) == folded_path) || folded_path.starts_with(&format!("{home}{keychains}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_folder_names_stay_sorted() {
        // Swift sorted the set; the Rust list must stay in that order.
        let mut sorted = LIBRARY_STANDARD_FOLDER_NAMES.to_vec();
        sorted.sort();
        assert_eq!(sorted, LIBRARY_STANDARD_FOLDER_NAMES);
    }

    #[test]
    fn folding() {
        assert_eq!(folded("/ETC/Sudoers/"), "/private/etc/sudoers");
        assert_eq!(folded("/var"), "/private/var");
        assert_eq!(folded("/variable"), "/variable");
        assert_eq!(folded("/"), "/");
    }
}
