//! The rules of the Packages page (port of Views/PackageView.swift and Logic/PKG/PKGManager.swift):
//! the files of a package's bill of materials (BOM) that can be shown and removed, the name of
//! a package, the app a package installed.
//!
//! What the disk holds comes through closures, so that the rules can be tested without it.

use std::collections::HashSet;

/// Folders a package's BOM lists but that hold the files of everything else: never listed
/// themselves (their children can be).
pub const SYSTEM_DIRECTORIES: &[&str] = &[
    "/Applications", "/Library", "/Library/Application Support", "/Library/Frameworks",
    "/Library/LaunchAgents", "/Library/LaunchDaemons", "/Library/PreferencePanes",
    "/Library/PrivilegedHelperTools", "/Library/QuickLook", "/Library/Receipts",
    "/Library/StartupItems", "/System", "/System/Library", "/root", "/",
    "/usr", "/usr/bin", "/usr/lib", "/usr/libexec", "/usr/local", "/usr/local/bin",
    "/usr/local/lib", "/usr/local/share", "/usr/sbin", "/usr/share", "/var",
    "/var/db", "/var/log", "/private", "/private/etc", "/private/tmp",
    "/private/var", "/etc", "/tmp", "/opt", "/opt/local", "/opt/local/bin", "/opt/local/lib",
    "/Library/Extensions",
    "/Library/Audio", "/Library/Audio/Plug-Ins", "/Library/Audio/Plug-Ins/HAL",
    "/Library/Audio/Plug-Ins/Components", "/Library/Audio/Plug-Ins/VST", "/Library/Audio/Plug-Ins/VST3",
    "/Library/Preferences",
    "/Library/Components",
];

/// Bundles whose insides are one item with them (`removeRedundantChildPaths`).
const BUNDLE_EXTENSIONS: &[&str] = &[
    ".app", ".appex", ".xpc", ".kext", ".driver", ".plugin", ".bundle", ".component", ".vst", ".vst3", ".au",
    ".framework", ".dylib", ".service", ".prefPane", ".menu", ".qlgenerator", ".saver", ".mdimporter", ".action",
    ".workflow", ".xcodeproj", ".xcworkspace", ".playground", ".xcframework", ".dSYM", ".pkg", ".lpkg", ".clr",
    ".slideSaver",
];

fn is_bundle(path: &str) -> bool {
    BUNDLE_EXTENSIONS.iter().any(|e| path.ends_with(e))
}

/// The name shown: the package file without ".pkg", else the identifier.
pub fn display_name(file_name: &str, identifier: &str) -> String {
    match file_name.strip_suffix(".pkg") {
        Some(name) if !name.is_empty() => name.to_string(),
        _ if !file_name.is_empty() => file_name.to_string(),
        _ => identifier.to_string(),
    }
}

/// The install location as a path: "/" added in front when PackageKit gives it without.
pub fn install_location_path(location: &str) -> String {
    if location.starts_with('/') { location.to_string() } else { format!("/{location}") }
}

/// The absolute paths of the BOM's entries (relative to the install location), resource
/// forks ("._") left out (`getPackageFiles`). The entry "." is the install location itself
/// (the Swift app made "/." of it, which exists and was not in its list of system folders).
pub fn absolute_files<S: AsRef<str>>(entries: &[S], install_location: &str) -> Vec<String> {
    let prefix = if install_location.ends_with('/') { install_location.to_string() } else { format!("{install_location}/") };
    entries
        .iter()
        .map(AsRef::as_ref)
        .map(|entry| {
            let entry = entry.strip_prefix("./").unwrap_or(entry);
            if entry == "." || entry.is_empty() {
                return install_location_path(install_location);
            }
            if entry.starts_with('/') { entry.to_string() } else { format!("{prefix}{entry}") }
        })
        .map(|p| if p.len() > 1 { p.trim_end_matches('/').to_string() } else { p })
        .filter(|p| !p.contains("._"))
        .collect()
}

/// Files inside an app of the list leave it: the app stands for them (`filterAppBundleInternals`).
pub fn without_app_insides(files: &[String]) -> Vec<String> {
    let apps: Vec<&String> = files.iter().filter(|f| f.ends_with(".app")).collect();
    files.iter().filter(|f| !apps.iter().any(|app| f.starts_with(&format!("{app}/")))).cloned().collect()
}

/// What the disk says about a path of the list.
pub struct Disk<'a> {
    pub exists: &'a dyn Fn(&str) -> bool,
    /// The names in a folder that is not a bundle, None for a file (or when unreadable).
    pub folder_names: &'a dyn Fn(&str) -> Option<Vec<String>>,
}

/// The items of a package that are still on the disk and can be removed
/// (`getBomFilesByExistence`), sorted.
///
/// A folder that is not a bundle is listed only when everything in it is the package's: the
/// Swift page listed (and ticked) any folder of the BOM outside its list of system folders,
/// such as /usr/local/include or /Library/Application Support/<vendor>, which other packages
/// and Homebrew share. A folder listed stands for what it holds; so does a bundle.
pub fn removable_items(bom_files: &[String], install_location: &str, disk: &Disk) -> Vec<String> {
    let mut candidates: Vec<String> = bom_files.to_vec();
    if !install_location.is_empty() && install_location != "/" {
        let location = install_location_path(install_location);
        if !SYSTEM_DIRECTORIES.contains(&location.as_str()) && !candidates.contains(&location) {
            candidates.push(location);
        }
    }
    let package: HashSet<&str> = candidates.iter().map(String::as_str).collect();
    let owned = |path: &str| -> bool {
        if is_bundle(path) {
            return true;
        }
        match (disk.folder_names)(path) {
            None => true, // a file
            // The Finder's .DS_Store does not make a folder shared.
            Some(names) => names.iter().filter(|n| *n != ".DS_Store").all(|name| package.contains(format!("{path}/{name}").as_str())),
        }
    };
    let mut existing: Vec<String> = candidates
        .iter()
        .filter(|f| !SYSTEM_DIRECTORIES.contains(&f.as_str()) && (disk.exists)(f))
        .cloned()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    existing.sort();
    // Folders first decide for what they hold: a folder kept takes its insides with it.
    let mut result: Vec<String> = Vec::new();
    let mut kept_folders: Vec<String> = Vec::new();
    for path in existing {
        if kept_folders.iter().any(|folder| path.starts_with(&format!("{folder}/"))) {
            continue;
        }
        let is_folder = is_bundle(&path) || (disk.folder_names)(&path).is_some();
        if is_folder {
            if !owned(&path) {
                continue;
            }
            kept_folders.push(path.clone());
        }
        result.push(path);
    }
    result
}

/// The app a package installed: name and path of the first "<name>.app" in its files. The
/// Swift app looked only at paths with ".app/" in them, but the list it looked at had the app
/// insides taken off already, so it never found the app and Forget was never refused.
pub fn app_bundle(bom_files: &[String]) -> Option<(String, String)> {
    bom_files.iter().find_map(|file| {
        let mut path = String::new();
        for component in file.split('/').filter(|c| !c.is_empty()) {
            path.push('/');
            path.push_str(component);
            if component.ends_with(".app") {
                return Some((component.to_string(), path));
            }
        }
        None
    })
}

/// Badge text of a package group: Apple's prefixes taken off.
pub fn group_name(group: &str) -> String {
    group.replace("com.apple.group.", "").replace("com.apple.", "")
}

/// Receipt paths as the helper checks them: /var is /private/var.
pub fn receipt_path(path: &str) -> String {
    match path.strip_prefix("/var/") {
        Some(rest) => format!("/private/var/{rest}"),
        None => path.to_string(),
    }
}

#[cfg(test)]
#[path = "packages_tests.rs"]
mod tests;
