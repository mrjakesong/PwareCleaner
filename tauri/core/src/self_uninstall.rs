//! What PwareCleaner › Uninstall PwareCleaner takes away (port of `uninstallPwareCleaner` of
//! Logic/Logic.swift): the files the search finds for the app itself, ticked as for any app,
//! and the files of this app the search cannot find by name.
//!
//! Differences with the Swift app:
//! - only the files whose name names the app, in the folders where apps keep their data
//!   (Library folders, the temporary and cache folders of macOS, the command line link): a
//!   clone of the app's sources or a document that cites it is never taken;
//! - the files only this app writes (its history, its logs, its Homebrew agent, the helper's
//!   journal and its log, the command line link when it leads to this copy) go too, so
//!   nothing is left.

/// The bundle identifier of this app.
pub const OWN_IDENTIFIER: &str = "com.mrjakesong.PwareCleaner";

/// A name (or a part of a path) names this app: its letters hold "pwarecleaner" (the bundle,
/// the identifier, its folders and the command line link).
pub fn names_this_app(path: &str) -> bool {
    path.split('/').any(|part| {
        let letters: String = part.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
        letters.contains("pwarecleaner")
    })
}

/// The folders where apps keep their data: the user's and the system's Library, the
/// temporary and cache folders of macOS, the folder of the command line link.
fn in_app_data_folders(path: &str, home: &str) -> bool {
    let home = home.trim_end_matches('/');
    [format!("{home}/Library/"), "/Library/".into(), "/private/var/folders/".into(), "/var/folders/".into(), "/usr/local/bin/".into()]
        .iter()
        .any(|folder| path.starts_with(folder.as_str()))
}

/// The files of this app that the search does not find by its name or identifier.
pub fn known_files(home: &str) -> Vec<String> {
    let home = home.trim_end_matches('/');
    vec![
        format!("{home}/Library/Application Support/PwareCleaner"),
        format!("{home}/Library/Logs/PwareCleaner"),
        format!("{home}/Library/Preferences/{OWN_IDENTIFIER}.plist"),
        format!("{home}/Library/LaunchAgents/{OWN_IDENTIFIER}.homebrew-autoupdate.plist"),
        format!("{home}/Library/Caches/{OWN_IDENTIFIER}"),
        format!("{home}/Library/WebKit/{OWN_IDENTIFIER}"),
        format!("{home}/Library/HTTPStorages/{OWN_IDENTIFIER}"),
        format!("{home}/Library/Saved Application State/{OWN_IDENTIFIER}.savedState"),
        "/Library/Application Support/PwareCleanerHelper".to_string(),
        "/Library/Logs/PwareCleaner.log".to_string(),
    ]
}

/// What goes to the Trash: the files ticked by the search, the bundle itself, the known files
/// that exist and the command line link when it leads into the bundle; never a file whose path
/// does not name this app or lies outside the folders of app data (Spotlight also finds files
/// of macOS or of other apps that only mention it, such as the usage records of macOS, and the
/// sources of the app), nothing already in the Trash, nothing twice, nothing inside a folder
/// already taken.
pub fn files_to_remove(
    ticked: &[String],
    bundle: &str,
    home: &str,
    cli_link: Option<(&str, &str)>,
    exists: &dyn Fn(&str) -> bool,
) -> Vec<String> {
    let bundle = bundle.trim_end_matches('/');
    let inside = |path: &str, folder: &str| path == folder || path.starts_with(&format!("{folder}/"));
    let mut candidates: Vec<String> = vec![bundle.to_string()];
    candidates.extend(ticked.iter().filter(|p| inside(p, bundle) || (names_this_app(p) && in_app_data_folders(p, home))).cloned());
    candidates.extend(known_files(home).into_iter().filter(|p| exists(p)));
    if let Some((link, target)) = cli_link {
        if inside(target, bundle) {
            candidates.push(link.to_string());
        }
    }
    candidates.retain(|p| !p.is_empty() && p != "/" && !p.contains("/.Trash"));
    candidates.sort();
    candidates.dedup();
    let mut kept: Vec<String> = Vec::new();
    for path in candidates {
        if !kept.iter().any(|folder| inside(&path, folder)) {
            kept.push(path);
        }
    }
    kept
}

#[cfg(test)]
#[path = "self_uninstall_tests.rs"]
mod tests;
