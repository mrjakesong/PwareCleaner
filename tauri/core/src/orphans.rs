//! The orphaned files search (port of PwareCleaner/Logic/ReversePathsFetch.swift): the
//! entries of the search folders that belong to no installed app.
//!
//! What the Swift class read from the system (app list, signatures, settings) is given here
//! by the caller, so that the rules can be tested without a Mac.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::matching::{self, match_format, Condition};
use crate::orphan_matching::{self, normalized};
use crate::paths;

/// An installed app, as the search sees it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InstalledApp {
    pub path: String,
    pub bundle_identifier: String,
    pub app_name: String,
    /// Values of the app's entitlements that are texts (see AppInfoFetch).
    pub entitlements: Vec<String>,
    /// Team of the app's signature (`kSecCodeInfoTeamIdentifier`).
    pub team_identifier: Option<String>,
    /// `com.apple.security.application-groups` of the app's signature.
    pub app_groups: Vec<String>,
    /// True for the apps of the app list and those linked into the app folders; false for
    /// the apps only LaunchServices knows (see `orphan_matching::launch_services_app_paths`).
    /// Those protect their own files, but not a publisher's folder nor their team's Group
    /// Containers: a vendor's updater would otherwise keep the files of every uninstalled
    /// app of the vendor.
    pub listed: bool,
}

struct AppKeys {
    bundle_identifier: String,
    app_name: String,
    entitlements: Vec<String>,
}

/// Names shorter than this never tie a file to an app ("test", "alin"…).
const MINIMUM_KEY_LENGTH: usize = 5;

/// The decision, for one entry of a search folder, whether it is an orphan.
pub struct OrphanFilter {
    exclusions: Vec<String>,
    apps: Vec<AppKeys>,
    publisher_keys: HashSet<String>,
    short_app_names: Vec<String>,
    groups: HashSet<String>,
    teams: HashSet<String>,
    conditions: Vec<Condition>,
}

impl OrphanFilter {
    /// `excluded_paths` are the paths the user keeps out of the search (Settings › Folders);
    /// `conditions` come from `matching::conditions`, with the forced paths that exist.
    /// Without any listed app nothing can be told apart (every file would be an orphan):
    /// there is no filter then, and no search.
    pub fn new<S: AsRef<str>>(apps: &[InstalledApp], excluded_paths: &[S], conditions: Vec<Condition>) -> Option<Self> {
        if !apps.iter().any(|a| a.listed) {
            return None;
        }
        let keys = apps
            .iter()
            .map(|app| AppKeys {
                bundle_identifier: match_format(&app.bundle_identifier),
                app_name: match_format(&app.app_name),
                entitlements: app.entitlements.iter().map(|e| match_format(e)).filter(|e| !e.is_empty()).collect(),
            })
            .collect();
        let listed_ids: Vec<&str> = apps.iter().filter(|a| a.listed).map(|a| a.bundle_identifier.as_str()).collect();
        let short_app_names = apps
            .iter()
            .map(|a| a.app_name.clone())
            .filter(|n| orphan_matching::SHORT_APP_NAME_LENGTHS.contains(&normalized(n).chars().count()))
            .collect();
        let mut groups = HashSet::new();
        let mut teams = HashSet::new();
        for app in apps {
            groups.extend(app.app_groups.iter().map(|g| g.to_lowercase()));
            groups.extend(app.entitlements.iter().map(|e| e.to_lowercase()));
            // A team protects every container of its developer: only for the listed apps.
            if app.listed {
                if let Some(team) = app.team_identifier.as_deref().filter(|t| !t.is_empty()) {
                    teams.insert(team.to_uppercase());
                }
            }
        }
        Some(OrphanFilter {
            // An empty exclusion would be contained in every path and hide the whole search.
            exclusions: excluded_paths.iter().map(|p| match_format(p.as_ref())).filter(|p| !p.is_empty()).collect(),
            apps: keys,
            publisher_keys: orphan_matching::publisher_keys_of_listed_apps(&listed_ids),
            short_app_names,
            groups,
            teams,
            conditions,
        })
    }

    /// True when the entry `name` of the search folder `folder` is an orphan.
    /// `is_supported_file_type` is checked last but one, as it reads the disk.
    pub fn is_orphan(&self, folder: &str, name: &str, is_supported_file_type: &dyn Fn(&str) -> bool) -> bool {
        let path = format!("{}/{name}", folder.trim_end_matches('/'));
        let normalized_path = match_format(&paths::standardized(&path));
        if normalized_path.contains("dsstore")
            || normalized_path.contains("daemonnameoridentifierhere")
            || self.exclusions.iter().any(|e| normalized_path.contains(e.as_str()))
        {
            return false;
        }
        let normalized_name = match_format(name);
        let in_group_containers = paths::last_component(folder.trim_end_matches('/')) == "Group Containers";
        let skipped = matching::SKIP_REVERSE.iter().any(|word| {
            normalized_name.contains(word)
                && !(in_group_containers && matching::VENDOR_WORDS_ALLOWED_IN_GROUP_CONTAINERS.contains(word))
        });
        !(matching::is_uuid_formatted(&normalized_name)
            || skipped
            || self.is_related_to_installed_app(name, &normalized_path)
            || (in_group_containers && self.is_group_container_of_installed_app(name))
            || self.is_excluded_by_conditions(&normalized_path)
            || !is_supported_file_type(&path))
    }

    fn is_related_to_installed_app(&self, name: &str, normalized_path: &str) -> bool {
        if orphan_matching::is_named_after_publisher(name, &self.publisher_keys)
            || self.short_app_names.iter().any(|app| orphan_matching::starts_with_short_app_name(name, app))
        {
            return true;
        }
        let contains_key = |key: &str| key.chars().count() >= MINIMUM_KEY_LENGTH && normalized_path.contains(key);
        // The Swift class also looked up the app of a container named by a UUID; such
        // entries are already left out above (`is_uuid_formatted`), so that never ran.
        self.apps.iter().any(|app| {
            contains_key(&app.bundle_identifier)
                || contains_key(&app.app_name)
                || app.entitlements.iter().any(|e| contains_key(e))
        })
    }

    /// A folder of ~/Library/Group Containers still belongs to an installed app when its
    /// name is one of their app groups, or starts with one of their teams
    /// (`<TEAMID>.<id>` or `group.<TEAMID>.<id>`).
    fn is_group_container_of_installed_app(&self, name: &str) -> bool {
        if self.groups.contains(&name.to_lowercase()) {
            return true;
        }
        name.split('.')
            .filter(|part| !part.is_empty())
            .take(2)
            .any(|part| part.chars().count() == 10 && self.teams.contains(&part.to_uppercase()))
    }

    fn is_excluded_by_conditions(&self, normalized_path: &str) -> bool {
        self.conditions.iter().any(|condition| {
            let installed = self.apps.iter().any(|a| a.bundle_identifier.contains(condition.bundle_id.as_str()));
            installed
                && (condition.include.iter().any(|word| normalized_path.contains(word.as_str()))
                    || condition.include_force.iter().any(|p| normalized_path.contains(match_format(p).as_str())))
        })
    }
}

/// The orphans of the search folders, in folder order. Folders that do not exist or cannot
/// be read are skipped (`on_unreadable` hears of the latter). The search ends early when
/// `stop` becomes true; `on_found` hears of each orphan as it is found.
pub fn search<S: AsRef<str>>(
    folders: &[S],
    filter: &OrphanFilter,
    stop: &AtomicBool,
    on_found: &mut dyn FnMut(&str),
    on_unreadable: &mut dyn FnMut(&str, &std::io::Error),
) -> Vec<String> {
    let mut found = Vec::new();
    for folder in folders.iter().map(AsRef::as_ref) {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let entries = match std::fs::read_dir(folder) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                on_unreadable(folder, &e);
                continue;
            }
        };
        for entry in entries.flatten() {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            // Names on APFS and HFS+ are always UTF-8.
            let Ok(name) = entry.file_name().into_string() else { continue };
            if filter.is_orphan(folder, &name, &is_supported_file_type) {
                let path = format!("{}/{name}", folder.trim_end_matches('/'));
                on_found(&path);
                found.push(path);
            }
        }
    }
    found
}

/// Regular files, folders and symbolic links (not followed); not sockets, pipes or devices.
pub fn is_supported_file_type(path: &str) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| {
        let t = m.file_type();
        t.is_file() || t.is_dir() || t.is_symlink()
    })
}

#[cfg(test)]
#[path = "orphans_tests.rs"]
mod tests;
