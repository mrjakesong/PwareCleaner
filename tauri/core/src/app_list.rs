//! The list of installed apps (port of `getSortedApps` in PwareCleaner/Logic/Logic.swift and
//! of PwareCleaner/Logic/AppInfoFetch.swift, the parts the searches need: names, identifiers,
//! versions, sizes, dates, signature). What only macOS can say (Spotlight metadata, the
//! signature, the Finder's name of a bundle) comes through `AppSystem`.
//!
//! Not ported here: icons, architectures, Homebrew casks, Sparkle and App Store detection
//! (they come with the window and the updates).

use std::collections::HashSet;
use std::time::SystemTime;

use crate::paths;

/// Spotlight's attributes of a bundle (`MDItemCopyAttribute`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Metadata {
    pub display_name: Option<String>,
    pub bundle_identifier: Option<String>,
    pub fs_name: Option<String>,
    pub logical_size: Option<i64>,
    pub creation_date: Option<SystemTime>,
    pub content_change_date: Option<SystemTime>,
    pub last_used_date: Option<SystemTime>,
    pub date_added: Option<SystemTime>,
}

/// The code signature of a bundle (`SecCodeCopySigningInformation`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Signing {
    pub team_identifier: Option<String>,
    pub entitlements: Option<plist::Dictionary>,
}

/// What the list asks macOS.
pub trait AppSystem {
    fn metadata(&self, path: &str) -> Option<Metadata>;
    fn signing(&self, path: &str) -> Signing;
    /// The name the Finder shows (`URLResourceKey.localizedNameKey`).
    fn localized_name(&self, path: &str) -> Option<String>;
    /// Size of a bundle when Spotlight has none.
    fn size_on_disk(&self, path: &str) -> i64;
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AppInfo {
    pub path: String,
    pub bundle_identifier: String,
    pub app_name: String,
    pub version: String,
    pub build_number: Option<String>,
    pub web_app: bool,
    /// An iOS app: `path` is the outer bundle (…/Foo.app holding Wrapper/Foo.app) when the
    /// app came from Spotlight, the inner one otherwise, as in the Swift app.
    pub wrapped: bool,
    /// Outside the user's home folder.
    pub system: bool,
    /// A Steam game: `path` is the launcher, the game lies in Steam's folder.
    pub steam: bool,
    pub bundle_size: i64,
    pub creation_date: Option<SystemTime>,
    pub content_change_date: Option<SystemTime>,
    pub last_used_date: Option<SystemTime>,
    pub date_added: Option<SystemTime>,
    /// App groups, iCloud containers and the names of the app's programs and inner apps
    /// (see `entitlement_names`); `None` when the signature has no entitlements.
    pub entitlements: Option<Vec<String>>,
    pub team_identifier: Option<String>,
    /// `com.apple.security.application-groups` of the signature.
    pub app_groups: Vec<String>,
}

/// The apps of the list never show PwareCleaner itself nor Safari (`isRestricted`), by the
/// name of the bundle. The Swift app looked for the words anywhere in the path, so any app in
/// a folder named "PwareCleaner…" was hidden and refused, and so was Safari Technology Preview.
pub fn is_restricted(path: &str, own_name: &str) -> bool {
    let name = paths::last_component(path.trim_end_matches('/'));
    name == "Safari.app" || (!own_name.is_empty() && name.starts_with(own_name))
}

/// The ".app" bundles in `folders` and their subfolders. Bundles are not opened, links are
/// not followed (see `apps_linked_into`).
pub fn collect_app_paths<S: AsRef<str>>(folders: &[S], include_restricted: bool, own_name: &str) -> Vec<String> {
    fn scan(folder: &str, include_restricted: bool, own_name: &str, found: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(folder) else { return };
        let mut names: Vec<String> = entries.flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
        names.sort();
        for name in names {
            let path = format!("{}/{name}", folder.trim_end_matches('/'));
            let Ok(metadata) = std::fs::symlink_metadata(&path) else { continue };
            if metadata.file_type().is_symlink() {
                continue;
            }
            if paths::extension(&name) == Some("app") {
                // A bundle is never opened, a restricted one neither: the apps it carries
                // (Sparkle's Updater.app in the Swift app) are not apps of the user.
                if include_restricted || !is_restricted(&path, own_name) {
                    found.push(path);
                }
            } else if metadata.is_dir() {
                scan(&path, include_restricted, own_name, found);
            }
        }
    }
    let mut found = Vec::new();
    for folder in folders.iter().map(AsRef::as_ref) {
        scan(folder, include_restricted, own_name, &mut found);
    }
    found
}

/// The apps only present as symbolic links in the app folders ("/Applications/Client
/// Riot.app" → "/Users/Shared/Riot Games/Riot Client.app"): the targets, once each.
pub fn apps_linked_into<S: AsRef<str>>(folders: &[S]) -> Vec<String> {
    fn scan(folder: &str, seen: &mut HashSet<String>, found: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(folder) else { return };
        let mut names: Vec<String> = entries.flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
        names.sort();
        for name in names {
            let path = format!("{}/{name}", folder.trim_end_matches('/'));
            let Ok(metadata) = std::fs::symlink_metadata(&path) else { continue };
            if metadata.file_type().is_symlink() {
                if paths::extension(&name) != Some("app") {
                    continue;
                }
                let Ok(target) = std::fs::canonicalize(&path) else { continue };
                let Some(target) = target.to_str().map(String::from) else { continue };
                if paths::extension(&target) == Some("app") && seen.insert(target.clone()) {
                    found.push(target);
                }
            } else if metadata.is_dir() && paths::extension(&name) != Some("app") {
                scan(&path, seen, found);
            }
        }
    }
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for folder in folders.iter().map(AsRef::as_ref) {
        scan(folder, &mut seen, &mut found);
    }
    found
}

/// The app list: every app of `folders` (see `collect_app_paths`), sorted by name.
pub fn sorted_apps<S: AsRef<str>>(folders: &[S], include_restricted: bool, own_name: &str, home: &str, system: &dyn AppSystem) -> Vec<AppInfo> {
    let mut apps: Vec<AppInfo> = collect_app_paths(folders, include_restricted, own_name)
        .iter()
        .filter_map(|path| app_info(path, home, system))
        .collect();
    apps.sort_by_key(|a| sort_key(&a.app_name));
    apps
}

/// The size of the apps of the list that have none, measured: those Spotlight does not know
/// (an app just put back from the Trash, a folder it does not index) are read from their
/// bundle, and the window showed them without a size until Spotlight had read them. A Steam
/// game keeps none: its launcher is not the game.
pub fn measure_missing_sizes(apps: &mut [AppInfo], system: &dyn AppSystem) {
    for app in apps.iter_mut().filter(|a| a.bundle_size == 0 && !a.steam) {
        // An iOS app read from its bundle is listed under its inner one: the whole app counts.
        let outer = app.path.rsplitn(3, '/').nth(2).filter(|outer| app.wrapped && is_wrapped(outer));
        app.bundle_size = system.size_on_disk(outer.unwrap_or(&app.path));
    }
}

/// Names compare without regard to case. (The Swift app also wrote Chinese names in pinyin
/// for the order; not done here yet.)
pub fn sort_key(name: &str) -> String {
    name.to_lowercase()
}

/// The sum of the sizes of the files in the folder (or of the file), links not followed,
/// as `totalSizeOnDisk` counted them.
pub fn logical_size(path: &str) -> i64 {
    fn walk(path: &std::path::Path) -> i64 {
        let Ok(metadata) = std::fs::symlink_metadata(path) else { return 0 };
        if metadata.is_dir() {
            std::fs::read_dir(path).map(|d| d.flatten().map(|e| walk(&e.path())).sum()).unwrap_or(0)
        } else if metadata.is_file() {
            metadata.len() as i64
        } else {
            0
        }
    }
    walk(std::path::Path::new(path))
}

fn info_plist(app_path: &str) -> Option<plist::Dictionary> {
    plist::Value::from_file(format!("{app_path}/Contents/Info.plist")).ok()?.into_dictionary()
}

fn text<'a>(info: &'a plist::Dictionary, key: &str) -> Option<&'a str> {
    info.get(key).and_then(plist::Value::as_string)
}

/// One app, as the full list loads it: from Spotlight when it knows the name, the
/// identifier and a version is found; from the bundle itself otherwise.
pub fn app_info(path: &str, home: &str, system: &dyn AppSystem) -> Option<AppInfo> {
    if let Some(md) = system.metadata(path) {
        if let Some(app) = from_metadata(path, &md, home, system) {
            return Some(app);
        }
    }
    from_bundle(path, false, home, system)
}

fn is_wrapped(path: &str) -> bool {
    std::path::Path::new(&format!("{path}/Wrapper")).exists()
}

fn is_web_app(info: Option<&plist::Dictionary>) -> bool {
    info.is_some_and(|info| {
        info.get("LSTemplateApplication").and_then(plist::Value::as_boolean).unwrap_or(false)
            || text(info, "CFBundleExecutable") == Some("app_mode_loader")
    })
}

fn from_metadata(path: &str, md: &Metadata, home: &str, system: &dyn AppSystem) -> Option<AppInfo> {
    let display = md.display_name.as_deref().unwrap_or("").replace(".app", "");
    let fs_name = md.fs_name.clone().unwrap_or_else(|| paths::last_component(path).to_string());
    let app_name = if display.is_empty() { fs_name } else { display };
    let bundle_identifier = md.bundle_identifier.clone().unwrap_or_default();
    let info = info_plist(path);
    let short = info.as_ref().and_then(|i| text(i, "CFBundleShortVersionString")).unwrap_or("");
    let build = info.as_ref().and_then(|i| text(i, "CFBundleVersion")).unwrap_or("");
    let version = if short.is_empty() { build } else { short }.to_string();
    if app_name.is_empty() || bundle_identifier.is_empty() || version.is_empty() {
        return None;
    }
    let signing = system.signing(path);
    Some(AppInfo {
        path: path.to_string(),
        bundle_identifier,
        app_name,
        version,
        build_number: info.as_ref().map(|_| build.to_string()).filter(|_| !short.is_empty()),
        web_app: is_web_app(info.as_ref()),
        wrapped: is_wrapped(path),
        system: !path.contains(home),
        steam: false,
        bundle_size: md.logical_size.filter(|s| *s > 0).unwrap_or_else(|| system.size_on_disk(path)),
        creation_date: md.creation_date,
        content_change_date: md.content_change_date,
        last_used_date: md.last_used_date,
        date_added: md.date_added,
        entitlements: entitlement_names(path, signing.entitlements.as_ref()),
        app_groups: app_groups(signing.entitlements.as_ref()),
        team_identifier: signing.team_identifier,
    })
}

/// One app read from its bundle only (`AppInfoFetcher.getAppInfo`), as the Swift app reads
/// the apps linked into the app folders and those only LaunchServices knows.
pub fn app_info_from_bundle(path: &str, home: &str, system: &dyn AppSystem) -> Option<AppInfo> {
    from_bundle(path, false, home, system)
}

/// `AppInfoFetcher.getAppInfo`: an iOS app is read from its inner bundle; a bundle without
/// identifier may be the launcher of a Steam game.
fn from_bundle(path: &str, wrapped: bool, home: &str, system: &dyn AppSystem) -> Option<AppInfo> {
    if is_wrapped(path) {
        let wrapper = format!("{path}/Wrapper");
        let mut names: Vec<String> =
            std::fs::read_dir(&wrapper).ok()?.flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
        names.sort();
        let inner = names.into_iter().find(|n| paths::extension(n) == Some("app"))?;
        return from_bundle(&format!("{wrapper}/{inner}"), true, home, system);
    }
    let info = info_plist(path);
    let Some(bundle_identifier) = info.as_ref().and_then(|i| text(i, "CFBundleIdentifier")).map(String::from) else {
        return steam_game(path, home, system);
    };
    let info = info.as_ref();
    let app_name = if wrapped {
        let outer = path.rsplitn(3, '/').nth(2).unwrap_or(path);
        paths::deleting_extension(paths::last_component(outer)).to_string()
    } else {
        system
            .localized_name(path)
            .unwrap_or_else(|| paths::last_component(path).to_string())
            .replace(".app", "")
    };
    let signing = system.signing(path);
    Some(AppInfo {
        path: path.to_string(),
        bundle_identifier,
        app_name,
        version: info.and_then(|i| text(i, "CFBundleShortVersionString")).unwrap_or("").to_string(),
        build_number: info.and_then(|i| text(i, "CFBundleVersion")).map(String::from),
        web_app: is_web_app(info),
        wrapped,
        system: !path.contains(home),
        steam: false,
        bundle_size: 0,
        entitlements: entitlement_names(path, signing.entitlements.as_ref()),
        app_groups: app_groups(signing.entitlements.as_ref()),
        team_identifier: signing.team_identifier,
        ..Default::default()
    })
}

/// A launcher in ~/Applications whose game lies in ~/Library/Application Support/Steam/
/// steamapps/common/<name>: listed under the launcher's path, with the game's identifier.
fn steam_game(launcher: &str, home: &str, system: &dyn AppSystem) -> Option<AppInfo> {
    let name = paths::deleting_extension(paths::last_component(launcher)).to_string();
    let folder = format!("{home}/Library/Application Support/Steam/steamapps/common/{name}");
    let mut entries: Vec<String> =
        std::fs::read_dir(&folder).ok()?.flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
    entries.sort();
    let game = entries
        .into_iter()
        .filter(|e| e.ends_with(".app"))
        .map(|e| format!("{folder}/{e}"))
        .find(|p| std::path::Path::new(&format!("{p}/Contents/Info.plist")).exists())?;
    let info = info_plist(&game)?;
    let bundle_identifier = text(&info, "CFBundleIdentifier").filter(|i| !i.is_empty()).unwrap_or("com.no.bundleid");
    let mut chars = name.chars();
    let app_name = chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default();
    let signing = system.signing(&game);
    Some(AppInfo {
        path: launcher.to_string(),
        bundle_identifier: bundle_identifier.to_string(),
        app_name,
        version: text(&info, "CFBundleShortVersionString").unwrap_or("").to_string(),
        build_number: text(&info, "CFBundleVersion").map(String::from),
        steam: true,
        entitlements: entitlement_names(&game, signing.entitlements.as_ref()),
        app_groups: app_groups(signing.entitlements.as_ref()),
        team_identifier: signing.team_identifier,
        ..Default::default()
    })
}

fn strings(entitlements: &plist::Dictionary, key: &str) -> Vec<String> {
    entitlements
        .get(key)
        .and_then(plist::Value::as_array)
        .map(|a| a.iter().filter_map(plist::Value::as_string).map(String::from).collect())
        .unwrap_or_default()
}

/// `com.apple.security.application-groups`.
pub fn app_groups(entitlements: Option<&plist::Dictionary>) -> Vec<String> {
    entitlements.map(|e| strings(e, "com.apple.security.application-groups")).unwrap_or_default()
}

/// Names an app leaves on files and folders: its app groups and iCloud containers, the
/// programs of Contents/MacOS, and the apps one level inside Contents (with their programs),
/// those of 5 characters or more and not generic ("Electron", "crashhandler"). Paths of the
/// entitlements are left out: "Desktop" or "Documents" would match everything. `None` when
/// the signature has no entitlements, as in the Swift app.
pub fn entitlement_names(app_path: &str, entitlements: Option<&plist::Dictionary>) -> Option<Vec<String>> {
    const EXCLUDED: &[&str] = &["crashhandler", "crash handler", "electron"];
    let entitlements = entitlements?;
    let mut results = strings(entitlements, "com.apple.security.application-groups");
    results.extend(strings(entitlements, "com.apple.developer.icloud-container-identifiers"));
    let add = |name: String, results: &mut Vec<String>| {
        if !results.contains(&name) && name.chars().count() >= 5 && !EXCLUDED.contains(&name.to_lowercase().as_str()) {
            results.push(name);
        }
    };
    let listing = |folder: &str| -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .map(|d| d.flatten().filter_map(|e| e.file_name().into_string().ok()).collect())
            .unwrap_or_default();
        names.sort();
        names
    };
    for program in listing(&format!("{app_path}/Contents/MacOS")).into_iter().filter(|n| !n.starts_with('.')) {
        add(program, &mut results);
    }
    let contents = format!("{app_path}/Contents");
    for sub in listing(&contents) {
        let sub = format!("{contents}/{sub}");
        if !std::path::Path::new(&sub).is_dir() {
            continue;
        }
        for bundle in listing(&sub).into_iter().filter(|n| paths::extension(n) == Some("app")) {
            add(paths::deleting_extension(&bundle).to_string(), &mut results);
            for program in listing(&format!("{sub}/{bundle}/Contents/MacOS")).into_iter().filter(|n| !n.starts_with('.')) {
                add(program, &mut results);
            }
        }
    }
    if results.is_empty() { None } else { Some(results) }
}

/// The installed apps as the orphaned files search sees them: the list and the apps linked
/// into the app folders (`listed`), then those only LaunchServices knows.
pub fn installed_apps_for_orphans(listed: &[AppInfo], linked: &[AppInfo], launch_services: &[AppInfo]) -> Vec<crate::orphans::InstalledApp> {
    let known: HashSet<String> = listed.iter().map(|a| resolved(&a.path)).collect();
    let as_installed = |app: &AppInfo, listed: bool| crate::orphans::InstalledApp {
        path: app.path.clone(),
        bundle_identifier: app.bundle_identifier.clone(),
        app_name: app.app_name.clone(),
        entitlements: app.entitlements.clone().unwrap_or_default(),
        team_identifier: app.team_identifier.clone(),
        app_groups: app.app_groups.clone(),
        listed,
    };
    listed
        .iter()
        .map(|a| as_installed(a, true))
        .chain(linked.iter().filter(|a| !known.contains(&resolved(&a.path))).map(|a| as_installed(a, true)))
        .chain(launch_services.iter().map(|a| as_installed(a, false)))
        .collect()
}

fn resolved(path: &str) -> String {
    std::fs::canonicalize(path).ok().and_then(|p| p.to_str().map(String::from)).unwrap_or_else(|| path.to_string())
}

#[cfg(test)]
#[path = "app_list_tests.rs"]
mod tests;
