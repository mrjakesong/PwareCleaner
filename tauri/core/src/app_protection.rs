//! Apps PwareCleaner refuses to remove, and what is never selected automatically
//! (port of PwareCleaner/Logic/AppProtection.swift).
//!
//! - the apps macOS ships (on the read-only system volume, Safari in its cryptex): their
//!   related files can be viewed, but nothing is removed;
//! - the apps the user adds to the list of protected apps in Settings > General;
//! - personal folders and Group Containers are listed but never selected automatically;
//! - folders that hold the files of every app are never moved to the Trash whole.
//!
//! The settings (the user's list, "protect running apps") are read by the caller and passed in.

use std::collections::{BTreeSet, HashSet};
use std::sync::Mutex;

use crate::paths;
use crate::protected_folders::{self, LIBRARY_STANDARD_FOLDER_NAMES, PERSONAL_FOLDER_NAMES, SHARED_LIBRARY_SUBFOLDERS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Protection {
    /// Can be removed.
    None,
    /// Shipped with macOS: protected by macOS itself, never removed.
    MacOs,
    /// In the user's list of protected apps.
    User,
}

/// Folders where macOS keeps the apps it ships, listed when protected apps are shown.
/// Safari lives in the App cryptex; /Applications/Safari.app only points to it.
pub const MACOS_APP_FOLDERS: &[&str] = &["/System/Applications", "/System/Cryptexes/App/System/Applications"];

/// Apps of macOS that can be found outside /System through a link (Safari).
pub const MACOS_BUNDLE_IDENTIFIERS_OUTSIDE_SYSTEM: &[&str] = &["com.apple.safari"];

/// True for a path, with its links already resolved, on the system volume.
pub fn is_shipped_with_macos(resolved_path: &str) -> bool {
    resolved_path == "/System" || resolved_path.starts_with("/System/")
}

/// The protection of an app, from its resolved path, its bundle identifier and the user's list.
/// Bundle identifiers are compared without regard to case, as macOS does.
pub fn app_protection<S: AsRef<str>>(resolved_path: &str, bundle_identifier: &str, protected_bundle_identifiers: &[S]) -> Protection {
    let identifier = bundle_identifier.to_lowercase();
    if is_shipped_with_macos(resolved_path) || MACOS_BUNDLE_IDENTIFIERS_OUTSIDE_SYSTEM.contains(&identifier.as_str()) {
        return Protection::MacOs;
    }
    if !identifier.is_empty() && protected_bundle_identifiers.iter().any(|p| p.as_ref().to_lowercase() == identifier) {
        return Protection::User;
    }
    Protection::None
}

/// The path with every symbolic link resolved (the path itself when it does not exist).
pub fn resolved_path(path: &str) -> String {
    std::fs::canonicalize(path).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| path.to_string())
}

/// Adds a bundle identifier to the user's list (once); returns the new list.
pub fn protect_app(list: &[String], bundle_identifier: &str) -> Vec<String> {
    let identifier = bundle_identifier.trim();
    let mut list = list.to_vec();
    if !identifier.is_empty() && !list.iter().any(|p| p.to_lowercase() == identifier.to_lowercase()) {
        list.push(identifier.to_string());
    }
    list
}

/// Removes a bundle identifier from the user's list; returns the new list.
pub fn unprotect_app(list: &[String], bundle_identifier: &str) -> Vec<String> {
    let identifier = bundle_identifier.to_lowercase();
    list.iter().filter(|p| p.to_lowercase() != identifier).cloned().collect()
}

/// Whether an app shows in the app list: protected apps only when the setting asks for them.
pub fn is_listed(protection: Protection, show_protected: bool) -> bool {
    protection == Protection::None || show_protected
}

// MARK: User content
//
// Leftover search also scans folders where people keep their own work (e.g. ~/Documents).
// A folder there that merely shares an app's name (e.g. ~/Documents/OpenSCAD) used to be
// pre-selected and deleted with the app (upstream issue #587). Such paths are still listed,
// but never selected automatically: the user has to tick them explicitly.

/// Folders of ~/Library that hold the user's own files: iCloud Drive and the cloud drives of
/// File Provider apps (Dropbox, OneDrive, Google Drive, Box…).
const USER_CONTENT_LIBRARY_FOLDER_NAMES: &[&str] = &["Mobile Documents", "CloudStorage"];

/// True when `path` is user content that must not be selected for deletion automatically:
/// anything inside ~/Documents, ~/Desktop, ~/Downloads, ~/Movies, ~/Music, ~/Pictures, ~/Public,
/// iCloud Drive (~/Library/Mobile Documents), the cloud drives (~/Library/CloudStorage), or
/// inside any other folder of the home folder that is not hidden (~/Projects…). Hidden folders
/// (~/.config) and ~/Library hold app data; ~/Applications holds apps.
pub fn is_user_content_path(path: &str, home: &str) -> bool {
    let path = paths::standardized(path);
    let Some(relative) = path.strip_prefix(&format!("{home}/")) else { return false };
    let components: Vec<&str> = relative.split('/').filter(|c| !c.is_empty()).collect();
    let Some(&first) = components.first() else { return false };

    if PERSONAL_FOLDER_NAMES.contains(&first) {
        return true;
    }
    if first == "Library" {
        return components.len() >= 2 && USER_CONTENT_LIBRARY_FOLDER_NAMES.contains(&components[1]);
    }
    // Hidden items of the home folder (~/.config) are app data.
    if first.starts_with('.') {
        return false;
    }
    // The apps of ~/Applications are not personal content; the folder itself is.
    if first == "Applications" {
        return components.len() == 1;
    }
    // Anything else of the home folder that is not hidden, and everything inside it: Spotlight
    // finds files there (~/Projects/Rectangle/settings.json for Rectangle).
    true
}

/// The loose matches of the last searches of app files (see `is_loose_spotlight_match`), kept
/// for the automatic selection (the list of found files, "Select All", the command line).
#[derive(Default)]
pub struct LooseSpotlightMatches(Mutex<HashSet<String>>);

impl LooseSpotlightMatches {
    /// After a search: `loose` are never selected automatically, `confirmed` (found by the
    /// search itself) are no longer held as loose, even if an earlier search of another app did.
    pub fn record<S: AsRef<str>>(&self, loose: &[S], confirmed: &[S]) {
        let mut set = self.0.lock().unwrap_or_else(|e| e.into_inner());
        for path in confirmed {
            set.remove(&paths::standardized(path.as_ref()));
        }
        for path in loose {
            set.insert(paths::standardized(path.as_ref()));
        }
    }

    pub fn contains(&self, path: &str) -> bool {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).contains(&paths::standardized(path))
    }
}

/// Shared app-group data (~/Library/Group Containers) can belong to several apps of a vendor:
/// like personal folders, it is listed but never selected automatically. So are the loose
/// matches of the Spotlight search.
pub fn needs_explicit_selection(path: &str, home: &str, loose: &LooseSpotlightMatches) -> bool {
    is_user_content_path(path, home) || path.contains("/Library/Group Containers/") || loose.contains(path)
}

/// Removes user content paths from an automatic selection (the command line).
pub fn excluding_user_content<S: AsRef<str>>(paths_found: &[S], home: &str, loose: &LooseSpotlightMatches) -> BTreeSet<String> {
    paths_found
        .iter()
        .map(AsRef::as_ref)
        .filter(|p| !needs_explicit_selection(p, home, loose))
        .map(str::to_string)
        .collect()
}

/// What is selected automatically among the files found for an app: everything but user content
/// and shared app-group data, plus the app bundle itself, wherever it is (the user asked to
/// remove that app, even from the Desktop or Downloads). Another copy of the app (a bundle of
/// the same name elsewhere, such as the installed copy of an app opened from a disk image)
/// stays listed but is never selected automatically.
pub fn automatic_selection<S: AsRef<str>>(
    paths_found: &[S],
    app_bundle: &str,
    home: &str,
    loose: &LooseSpotlightMatches,
) -> BTreeSet<String> {
    let bundle = paths::standardized(app_bundle);
    paths_found
        .iter()
        .map(AsRef::as_ref)
        .filter(|p| {
            let path = paths::standardized(p);
            path == bundle
                || (paths::last_component(&path) != paths::last_component(&bundle) && !needs_explicit_selection(p, home, loose))
        })
        .map(str::to_string)
        .collect()
}

/// Spotlight (Enhanced and Deep sensitivity, and the text content when it is searched) also
/// finds files whose content or metadata mention the app, inside other apps' folders: for
/// Claude, ~/Library/Application Support/GitKrakenCLI/gk_cli.log or ~/.nvm/CLAUDE.md. They stay
/// listed, but are never selected automatically when only Spotlight found them and either
/// their own name names neither the app nor its bundle identifier, or they lie inside the
/// folder of another app.
pub fn is_loose_spotlight_match(path: &str, app_name: &str, bundle_identifier: &str, home: &str) -> bool {
    use crate::orphan_matching::normalized;
    let keys: Vec<String> = [normalized(app_name), normalized(bundle_identifier)].into_iter().filter(|k| !k.is_empty()).collect();
    if keys.is_empty() {
        return false;
    }
    let names_the_app = |name: &str| {
        let name = normalized(name);
        keys.iter().any(|k| name.contains(k.as_str()))
    };

    let path = paths::standardized(path);
    let name_is_loose = !names_the_app(paths::last_component(&path));

    // The folder of an app: ~/.<name>, ~/Library/<standard folder>/<name>, ~/Library/<name>,
    // and the same under /Library. Below it, the file belongs to that app: loose when that
    // app is another one, the app's own when the folder is named after it.
    let in_home = path.starts_with(&format!("{home}/"));
    let relative_text = if in_home { &path[home.len() + 1..] } else { path.as_str() };
    let relative: Vec<&str> = relative_text.split('/').filter(|c| !c.is_empty()).collect();
    let Some(&first) = relative.first() else { return name_is_loose };
    let owner_index = if first.starts_with('.') && in_home {
        0
    } else if first == "Library" && relative.len() > 1 {
        if LIBRARY_STANDARD_FOLDER_NAMES.contains(&relative[1]) { 2 } else { 1 }
    } else {
        return name_is_loose;
    };
    if relative.len() <= owner_index + 1 {
        return name_is_loose;
    }
    !names_the_app(relative[owner_index])
}

// MARK: Folders that several apps share

/// The search of an app's files looks two levels into ~/Library and /Library, where a match
/// such as /Library/Application Support/Objective-See/LuLu stands for the vendor's folder.
/// The folder is taken only when all its entries (hidden files aside) belong to the app and it
/// is not one of the folders macOS shares between apps; otherwise only the app's entries are.
pub fn vendor_folder_leftovers<S: AsRef<str>>(folder: &str, entry_names: &[S], app_entry_names: &BTreeSet<String>) -> Vec<String> {
    if app_entry_names.is_empty() {
        return Vec::new();
    }
    let others = entry_names
        .iter()
        .map(AsRef::as_ref)
        .any(|name| !name.starts_with('.') && !app_entry_names.contains(name));
    let folder = paths::standardized(folder);
    let lower = folder.to_lowercase();
    let is_shared = SHARED_LIBRARY_SUBFOLDERS.iter().any(|s| lower.ends_with(&format!("/library/{}", s.to_lowercase())));
    if !others && !is_shared {
        return vec![folder];
    }
    app_entry_names.iter().map(|name| format!("{folder}/{name}")).collect()
}

/// What is never moved to the Trash, whatever asked for it (see `protected_folders`), plus the
/// app folders of the settings. Compared without regard to case, as the Mac's volume does.
pub fn is_protected_folder<S: AsRef<str>>(path: &str, home: &str, app_folders: &[S]) -> bool {
    let candidate = paths::standardized(path);
    if protected_folders::is_protected(&candidate, Some(&paths::standardized(home))) {
        return true;
    }
    let folded = protected_folders::folded(&candidate);
    app_folders.iter().any(|f| protected_folders::folded(&paths::standardized(f.as_ref())) == folded)
}

#[cfg(test)]
#[path = "app_protection_tests.rs"]
mod tests;
