//! The searches, with the settings that drive them, also run against the real disk from the
//! command line, without the window and without deleting anything:
//! `--test apps`, `--test orphans`, `--test files <app path>`.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use pware_core::app_files::{self, AppFileSearch, SearchedApp, Sensitivity};
use pware_core::app_list::{self, AppInfo};
use pware_core::{locations::Locations, matching, orphan_matching, orphans};
use pware_mac::MacSystem;

/// The list never shows the app itself (`isRestricted` of the Swift app).
pub const OWN_NAME: &str = "PwareCleaner";

/// What the settings say about the searches.
pub struct Settings {
    pub app_folders: Vec<String>,
    pub orphan_exclusions: Vec<String>,
    pub app_exclusions: Vec<String>,
    pub sensitivity: Sensitivity,
    pub search_text_content: bool,
    pub associations: HashMap<String, Vec<String>>,
    /// Bundle identifiers the user protected (Settings > General).
    pub protected_apps: Vec<String>,
    /// Running apps are not removed unless asked (true unless the user turned it off).
    pub protect_running_apps: bool,
}

impl Settings {
    /// The settings, read through `prefs`.
    pub fn load(home: &str) -> Settings {
        use serde_json::Value;
        let get = crate::prefs::get;
        let list = |key: &str| -> Vec<String> {
            get(key)
                .and_then(|v| v.as_array().cloned())
                .map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect())
                .unwrap_or_default()
        };
        // The default folders when none was ever saved. The Swift app also put them back when
        // fewer than two were left, so a folder removed in Settings › Folders came back.
        let app_folders = if get("settings.folders.apps").is_some_and(|v| v.is_array()) {
            list("settings.folders.apps")
        } else {
            vec!["/Applications".into(), format!("{home}/Applications")]
        };
        let sensitivity = match get("settings.general.searchSensitivity").and_then(|v| v.as_i64()) {
            Some(1) => Sensitivity::Enhanced,
            Some(2) => Sensitivity::Deep,
            _ => Sensitivity::Strict,
        };
        // Saved by the Swift app as Data holding JSON (read back as an array of bytes).
        let associations = get("settings.general.zombie.associations")
            .and_then(|v| v.as_array().map(|bytes| bytes.iter().filter_map(|b| b.as_u64().map(|b| b as u8)).collect::<Vec<u8>>()))
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default();
        Settings {
            app_folders,
            orphan_exclusions: list("settings.folders.zombie"),
            app_exclusions: list("settings.folders.appsExclusion"),
            sensitivity,
            search_text_content: get("settings.general.searchTextContent").and_then(|v| v.as_bool()).unwrap_or(false),
            associations,
            protected_apps: list("settings.protection.apps"),
            protect_running_apps: get("settings.protection.runningApps").and_then(|v| v.as_bool()).unwrap_or(true),
        }
    }
}

pub fn home() -> String {
    std::env::var("HOME").unwrap_or_default()
}

pub(crate) fn locations(home: &str) -> Locations {
    let (cache, temp) = pware_mac::darwin_user_folders();
    let support = format!("{home}/Library/Application Support");
    let folders: Vec<String> = std::fs::read_dir(&support)
        .map(|d| {
            d.flatten()
                .filter(|e| e.path().is_dir())
                .filter_map(|e| e.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default();
    Locations::new(home, &cache, &temp, &folders)
}

fn existing_conditions(home: &str) -> Vec<matching::Condition> {
    matching::conditions(home)
        .iter()
        .map(|c| c.existing_force_paths(&|p: &str| std::path::Path::new(p).exists()))
        .collect()
}

/// `--test apps`: the app list.
pub fn apps() -> serde_json::Value {
    let home = home();
    let settings = Settings::load(&home);
    let list = app_list::sorted_apps(&settings.app_folders, false, OWN_NAME, &home, &MacSystem);
    serde_json::Value::Array(list.iter().map(describe).collect())
}

/// The installed apps by name and path, in the order of the list (for a link that names an
/// app).
pub fn app_names_and_paths() -> Vec<(String, String)> {
    let home = home();
    let settings = Settings::load(&home);
    let list = app_list::sorted_apps(&settings.app_folders, false, OWN_NAME, &home, &MacSystem);
    list.into_iter().map(|app| (app.app_name, app.path)).collect()
}

fn describe(app: &AppInfo) -> serde_json::Value {
    serde_json::json!({
        "path": app.path,
        "bundleIdentifier": app.bundle_identifier,
        "name": app.app_name,
        "version": app.version,
        "team": app.team_identifier,
        "appGroups": app.app_groups.len(),
        "entitlementNames": app.entitlements.as_ref().map_or(0, Vec::len),
        "webApp": app.web_app,
        "wrapped": app.wrapped,
        "steam": app.steam,
        "size": app.bundle_size,
    })
}

/// `--test orphans`: the orphaned files, as the Swift command `list-orphaned` finds them.
pub fn orphans() -> Result<Vec<String>, String> {
    orphans_with(&Settings::load(&home()))
}

/// The orphaned files, searched against the complete list of installed apps.
pub fn orphans_with(settings: &Settings) -> Result<Vec<String>, String> {
    let (filter, folders) = orphan_filter(settings)?;
    let stop = AtomicBool::new(false);
    Ok(orphans::search(&folders, &filter, &stop, &mut |_| {}, &mut |folder, error| {
        eprintln!("cannot read {folder}: {error}")
    }))
}

/// What the orphaned files search needs: the filter, made from the complete list of installed
/// apps (`reversePathsSearch` loads its own: the list of the window may be partial), and the
/// folders to search.
pub fn orphan_filter(settings: &Settings) -> Result<(orphans::OrphanFilter, Vec<String>), String> {
    let home = home();
    let listed = app_list::sorted_apps(&settings.app_folders, false, OWN_NAME, &home, &MacSystem);
    if listed.is_empty() {
        return Err(format!("no installed application found in {}", settings.app_folders.join(", ")));
    }
    let linked: Vec<AppInfo> = app_list::apps_linked_into(&settings.app_folders)
        .iter()
        .filter_map(|p| app_list::app_info_from_bundle(p, &home, &MacSystem))
        .collect();
    let resolve = |p: &str| std::fs::canonicalize(p).ok().and_then(|p| p.to_str().map(String::from)).unwrap_or_else(|| p.to_string());
    let known: HashSet<String> = listed.iter().chain(&linked).map(|a| resolve(&a.path)).collect();
    let mount_points: Vec<String> = pware_mac::mounted_disk_images().into_iter().flat_map(|i| i.mount_points).collect();
    let exists = |p: &str| std::path::Path::new(p).exists();
    let launch_services: Vec<AppInfo> =
        orphan_matching::launch_services_app_paths(&pware_mac::launch_services_app_paths(), &known, &mount_points, &home, &exists)
            .iter()
            .filter_map(|p| app_list::app_info_from_bundle(p, &home, &MacSystem))
            .collect();
    let installed = app_list::installed_apps_for_orphans(&listed, &linked, &launch_services);
    let filter = orphans::OrphanFilter::new(&installed, &settings.orphan_exclusions, existing_conditions(&home))
        .ok_or("no installed application to compare with")?;
    Ok((filter, locations(&home).reverse))
}

/// The files of the app at `path`, as the Swift app finds them, with the app itself.
pub fn find_files(path: &str, settings: &Settings) -> Result<(AppInfo, app_files::AppFiles), String> {
    let home = home();
    let app = app_list::app_info_from_bundle(path, &home, &MacSystem).ok_or(format!("not an application: {path}"))?;
    let searched = SearchedApp {
        path: app.path.clone(),
        bundle_identifier: app.bundle_identifier.clone(),
        app_name: app.app_name.clone(),
        entitlements: app.entitlements.clone().unwrap_or_default(),
        app_groups: app.app_groups.clone(),
        team_identifier: app.team_identifier.clone(),
        web_app: app.web_app,
        steam: app.steam,
    };
    let query = app_files::spotlight_query(&searched, settings.sensitivity, settings.search_text_content);
    let spotlight = app_files::spotlight_results(
        pware_mac::spotlight_search(&query.text(), Duration::from_secs(5)),
        &searched,
        settings.sensitivity,
    );
    let user_names = pware_mac::user_names();
    let conditions = existing_conditions(&home);
    let skips = matching::skip_conditions(&home);
    let locations = locations(&home);
    // The other apps: those of the folders of the settings, and those LaunchServices knows
    // elsewhere (the orphan search counts them as installed too).
    let mut bundles = app_list::collect_app_paths(&settings.app_folders, true, "");
    let resolve = |p: &str| std::fs::canonicalize(p).ok().and_then(|p| p.to_str().map(String::from)).unwrap_or_else(|| p.to_string());
    let known: HashSet<String> = bundles.iter().map(|p| resolve(p)).collect();
    let mount_points: Vec<String> = pware_mac::mounted_disk_images().into_iter().flat_map(|i| i.mount_points).collect();
    let exists = |p: &str| std::path::Path::new(p).exists();
    bundles.extend(orphan_matching::launch_services_app_paths(&pware_mac::launch_services_app_paths(), &known, &mount_points, &home, &exists));
    let other_apps = app_files::other_apps_at(&bundles, &searched);
    let other_copies = app_files::other_copies_at(&bundles, &searched);
    let search = AppFileSearch {
        home: &home,
        locations: &locations.apps,
        sensitivity: settings.sensitivity,
        conditions: &conditions,
        skip_conditions: &skips,
        excluded_paths: &settings.app_exclusions,
        app_folders: &settings.app_folders,
        user_names: &user_names,
        other_apps: &other_apps,
        other_copies: &other_copies,
    };
    let associated = settings.associations.get(&app.path).cloned().unwrap_or_default();
    let found = search.search(&searched, &spotlight, &associated);
    Ok((app, found))
}

/// `--test files <app path>`: the files of an app, as the Swift command `list` finds them.
pub fn files(path: &str) -> Result<serde_json::Value, String> {
    let settings = Settings::load(&home());
    let (app, found) = find_files(path, &settings)?;
    Ok(serde_json::json!({
        "app": describe(&app),
        "sensitivity": format!("{:?}", settings.sensitivity),
        "paths": found.paths,
        "loose": found.loose,
        "guessed": found.guessed,
        "ofOtherCopy": found.of_other_copy,
    }))
}
