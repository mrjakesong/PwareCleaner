//! The plug-ins of the Plugins page (port of the listing of Views/PluginsView.swift): the items
//! of the plug-in folders of `Locations` that have the kind of each category, and the files
//! related to an audio plug-in (its name or bundle identifier in the folders of an app's files).
//!
//! What the disk holds comes through closures, so that the rules can be tested without it.

use std::collections::{BTreeMap, HashSet};

/// One item of a plug-in folder.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub is_directory: bool,
    /// Seconds since 1970.
    pub modified: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plugin {
    pub name: String,
    pub path: String,
    pub category: String,
    pub is_directory: bool,
    pub date_modified: Option<f64>,
}

/// Whether an item of a folder of `category` is one of its plug-ins (`shouldIncludeFile`).
pub fn should_include(name: &str, is_directory: bool, category: &str) -> bool {
    let name = name.to_lowercase();
    let ends = |suffixes: &[&str]| suffixes.iter().any(|s| name.ends_with(s));
    match category {
        "Audio" => true,
        "PreferencePanes" => ends(&[".prefpane"]),
        "QuickLook" => ends(&[".qlgenerator"]),
        "Screen Savers" => ends(&[".saver"]),
        "Internet Plug-Ins" => ends(&[".plugin", ".webplugin"]),
        "Core Image" => ends(&[".plugin"]),
        "ColorPickers" => ends(&[".colorpicker"]),
        "Fonts" => ends(&[".ttf", ".otf", ".dfont", ".ttc"]),
        "Dictionaries" => ends(&[".dictionary"]),
        "Automator" => ends(&[".action", ".workflow"]),
        "Safari Extensions" => ends(&[".safariextz", ".appex"]),
        "Motion Templates" => is_directory || name.contains("template") || ends(&[".motn"]),
        "Spotlight" => ends(&[".mdimporter"]),
        "Services" => ends(&[".service"]),
        "Address Book" => is_directory || ends(&[".plugin"]),
        "Contextual Menu" => is_directory || ends(&[".plugin", ".bundle"]),
        "Input Methods" => is_directory || ends(&[".app", ".bundle"]),
        "Widgets" => ends(&[".wdgt", ".appex"]),
        _ => true,
    }
}

/// The plug-ins of every category, folder by folder. Hidden items and names starting with
/// "~" are left out. A folder listed under two categories gives its items to both, as in
/// Swift ("/Library/Internet Plug-Ins" and "Core Image" do not share folders).
pub fn list(folders: &BTreeMap<&str, Vec<String>>, list_dir: &dyn Fn(&str) -> Option<Vec<Entry>>) -> Vec<Plugin> {
    let mut plugins = Vec::new();
    let mut seen = HashSet::new();
    for (category, paths) in folders {
        for folder in paths {
            let Some(mut entries) = list_dir(folder) else { continue };
            entries.sort_by(|a, b| a.name.cmp(&b.name));
            for entry in entries {
                if entry.name.starts_with('.') || entry.name.starts_with('~') || !should_include(&entry.name, entry.is_directory, category) {
                    continue;
                }
                let path = format!("{}/{}", folder.trim_end_matches('/'), entry.name);
                // The same folder listed twice in a category (a user folder equal to a
                // system one when the home is "/") would give the plug-in twice.
                if !seen.insert((category.to_string(), path.clone())) {
                    continue;
                }
                plugins.push(Plugin {
                    name: entry.name,
                    path,
                    category: category.to_string(),
                    is_directory: entry.is_directory,
                    date_modified: entry.modified,
                });
            }
        }
    }
    plugins
}

/// The first folder names under the search root that the search of related files skips
/// (`systemFoldersToExclude` of the file search).
const SYSTEM_FOLDERS: [&str; 8] = ["System", "private", "usr", "bin", "sbin", "cores", "dev", "etc"];

/// A file whose name holds the plug-in's name or bundle identifier.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Related {
    pub name: String,
    pub path: String,
    pub is_directory: bool,
}

/// The name searched for: the plug-in's name without its extension.
pub fn search_name(plugin_name: &str) -> &str {
    crate::paths::deleting_extension(plugin_name)
}

/// The files related to a plug-in (`searchForRelatedFiles`): the items of `roots` (one level,
/// hidden ones left out) whose name contains, whatever the case, the plug-in's name without
/// extension or its bundle identifier. Each item comes once (the Swift app ran two searches
/// and could list a file twice) and the plug-in itself is never listed.
pub fn related_files(
    plugin_path: &str,
    plugin_name: &str,
    bundle_identifier: Option<&str>,
    roots: &[String],
    list_dir: &dyn Fn(&str) -> Option<Vec<Entry>>,
) -> Vec<Related> {
    let mut needles = vec![search_name(plugin_name).to_lowercase()];
    if let Some(id) = bundle_identifier.filter(|id| !id.is_empty()) {
        needles.push(id.to_lowercase());
    }
    needles.retain(|n| !n.is_empty());
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    for needle in &needles {
        for root in roots {
            let Some(mut entries) = list_dir(root) else { continue };
            entries.sort_by(|a, b| a.name.cmp(&b.name));
            for entry in entries {
                if entry.name.starts_with('.') || SYSTEM_FOLDERS.contains(&entry.name.as_str()) || !entry.name.to_lowercase().contains(needle.as_str()) {
                    continue;
                }
                let path = format!("{}/{}", root.trim_end_matches('/'), entry.name);
                if path == plugin_path || !seen.insert(path.clone()) {
                    continue;
                }
                found.push(Related { name: entry.name, path, is_directory: entry.is_directory });
            }
        }
    }
    found
}

/// The bundle identifier of an audio driver (`<name>.driver/Contents/Info.plist`), the only
/// plug-ins whose identifier the page searches for.
pub fn driver_bundle_identifier(path: &str, is_directory: bool, read_plist: &dyn Fn(&str) -> Option<plist::Dictionary>) -> Option<String> {
    if !is_directory || !path.to_lowercase().ends_with(".driver") {
        return None;
    }
    read_plist(&format!("{path}/Contents/Info.plist"))?.get("CFBundleIdentifier")?.as_string().map(str::to_string)
}

/// The name of the Trash folder of a removal (`bundleName`).
pub fn removal_name(plugins: &[(&str, &str)], related: usize) -> String {
    match plugins {
        [(category, name)] if related > 0 => format!("{category} Plugin - {name} (+{related})"),
        [(category, name)] => format!("{category} Plugin - {name}"),
        _ => {
            let categories: HashSet<&str> = plugins.iter().map(|(c, _)| *c).collect();
            match categories.iter().next() {
                Some(category) if categories.len() == 1 => format!("{category} Plugins ({} items)", plugins.len()),
                _ => format!("Mixed Plugins ({} items)", plugins.len()),
            }
        }
    }
}

#[cfg(test)]
#[path = "plugins_tests.rs"]
mod tests;
