//! The launchd services of the Services page (port of the listing of Views/DaemonView.swift):
//! property lists of the LaunchAgents and LaunchDaemons folders and of the apps, the state
//! that `launchctl list` gives, the services launchd runs without a property list, and the
//! orphans among them.
//!
//! Everything macOS answers (folders, `launchctl` texts, which apps exist) comes through
//! `Sources`, so that the rules can be tested without touching the system.

use std::collections::{HashMap, HashSet};

use crate::orphaned_services::{self, Reason};

/// The status of a service found in no `launchctl list`.
pub const NOT_LOADED: &str = "Not Loaded";
/// The path of a service launchd runs without a property list on the disk.
pub const RUNTIME_ONLY: &str = "Runtime Only";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Agent,
    Daemon,
    Service,
}

/// One service of the list.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchItem {
    pub label: String,
    /// The property list, or `RUNTIME_ONLY`.
    pub path: String,
    /// "user", "system" or "global" (as the Swift app named them).
    pub domain: String,
    /// The last exit status `launchctl list` gave, or `NOT_LOADED`.
    pub status: String,
    pub pid: Option<String>,
    pub kind: Kind,
    /// The app whose bundle holds the property list.
    pub bundle_path: Option<String>,
    /// The same label in property lists inside apps ("Also in:").
    pub embedded_plist_paths: Vec<String>,
    pub orphan_reason: Option<Reason>,
    /// Registered by an app through SMAppService.
    pub submitted_by_service_management: bool,
}

impl LaunchItem {
    pub fn is_loaded(&self) -> bool {
        self.status != NOT_LOADED
    }

    pub fn has_plist(&self) -> bool {
        !self.path.is_empty() && self.path != RUNTIME_ONLY
    }
}

/// Which listing a service was found in: `launchctl list` as the user (the user's GUI domain)
/// or as root (the system domain).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Context {
    User,
    System,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Runtime {
    pub pid: Option<String>,
    pub status: String,
    pub context: Context,
}

pub type RuntimeStatus = HashMap<String, Runtime>;

/// Reads the rows of `launchctl list` ("PID Status Label", "-" for no PID). A service listed
/// is loaded, whatever its status.
pub fn parse_list_output(output: &str, context: Context, into: &mut RuntimeStatus) {
    for line in output.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("PID") {
            continue;
        }
        let columns: Vec<&str> = line.split_whitespace().collect();
        if columns.len() < 3 {
            continue;
        }
        let pid = (columns[0] != "-").then(|| columns[0].to_string());
        into.insert(columns[2].to_string(), Runtime { pid, status: columns[1].to_string(), context });
    }
}

/// The services of `launchctl print system`, for when the helper cannot run `launchctl list`
/// as root. The Swift app then showed every system daemon as "Not Loaded", and offered to
/// start daemons that were running. Labels already known are kept.
pub fn add_domain_print(domain_print: &str, context: Context, into: &mut RuntimeStatus) {
    for service in orphaned_services::services_in_domain_print(domain_print) {
        into.entry(service.label).or_insert(Runtime { pid: service.pid, status: service.status, context });
    }
}

/// The domain of a property list of `folder`. Agents of /Library/LaunchAgents run in each
/// user's GUI domain, like those of ~/Library/LaunchAgents.
pub fn domain_from_path(folder: &str) -> &'static str {
    if folder.contains("/LaunchAgents") && !folder.starts_with("/System/") {
        "user"
    } else if folder.contains("/System/") {
        "system"
    } else if folder.contains("~/Library/") || folder.contains("/Users/") {
        "user"
    } else {
        "global"
    }
}

/// The kind of a service known only from `launchctl list`, guessed from its label.
pub fn runtime_only_kind(label: &str) -> Kind {
    if label.contains(".helper") || label.contains(".daemon") {
        Kind::Daemon
    } else if label.contains(".xpc") || label.contains("Service") {
        Kind::Service
    } else {
        Kind::Agent
    }
}

/// The folders inside an app bundle that may hold launchd property lists.
const BUNDLE_FOLDERS: [&str; 7] = [
    "Contents/Library/LaunchAgents",
    "Contents/Library/LaunchDaemons",
    "Contents/Resources/LaunchAgents",
    "Contents/Resources/LaunchDaemons",
    "Contents/XPCServices",
    "Contents/Helpers",
    "Contents/MacOS",
];

/// What the listing reads from macOS.
pub struct Sources<'a> {
    pub home: &'a str,
    /// Names in a folder (empty when it cannot be read).
    pub list_dir: &'a dyn Fn(&str) -> Vec<String>,
    /// The `Label` of a property list, if it has one.
    pub read_label: &'a dyn Fn(&str) -> Option<String>,
    /// A property list, for the orphan rules (None when unreadable).
    pub read_plist: &'a dyn Fn(&str) -> Option<plist::Dictionary>,
    pub file_exists: &'a dyn Fn(&str) -> bool,
    /// Paths LaunchServices knows for a bundle identifier.
    pub apps_with_identifier: &'a dyn Fn(&str) -> Vec<String>,
    /// The text of `launchctl print <target>`, None when it fails.
    pub launchctl_print: &'a dyn Fn(&str) -> Option<String>,
    /// "gui/<uid>".
    pub user_domain: &'a str,
}

impl Sources<'_> {
    fn plists(&self, folder: &str) -> Vec<(String, String)> {
        let mut names = (self.list_dir)(folder);
        names.retain(|n| n.ends_with(".plist"));
        names.sort();
        names
            .into_iter()
            .map(|name| {
                let path = format!("{folder}/{name}");
                let label = (self.read_label)(&path).unwrap_or_else(|| name.trim_end_matches(".plist").to_string());
                (label, path)
            })
            .collect()
    }

    fn app_bundles(&self) -> Vec<String> {
        let folders = ["/Applications".to_string(), "/System/Applications".into(), "/System/Applications/Utilities".into(), format!("{}/Applications", self.home)];
        let mut apps = Vec::new();
        for folder in folders {
            let mut names = (self.list_dir)(&folder);
            names.sort();
            apps.extend(names.into_iter().filter(|n| n.ends_with(".app")).map(|n| format!("{folder}/{n}")));
        }
        apps
    }
}

/// Every service, sorted by label. `known_bundle_identifiers` are the apps of the app list,
/// a second source next to LaunchServices for the orphan rules.
pub fn list(sources: &Sources, runtime: &RuntimeStatus, known_bundle_identifiers: &HashSet<String>) -> Vec<LaunchItem> {
    let apps = sources.app_bundles();

    // Property lists inside the apps, by label ("Also in:").
    let mut embedded: HashMap<String, Vec<String>> = HashMap::new();
    for app in &apps {
        for folder in BUNDLE_FOLDERS {
            for (label, path) in sources.plists(&format!("{app}/{folder}")) {
                embedded.entry(label).or_default().push(path);
            }
        }
    }

    let mut items = Vec::new();
    let home = sources.home;
    let agents = [format!("{home}/Library/LaunchAgents"), "/Library/LaunchAgents".into(), "/System/Library/LaunchAgents".into()];
    let daemons = ["/Library/LaunchDaemons".to_string(), "/System/Library/LaunchDaemons".into()];
    for (folders, kind) in [(&agents[..], Kind::Agent), (&daemons[..], Kind::Daemon)] {
        for folder in folders {
            for (label, path) in sources.plists(folder) {
                let found = runtime.get(&label);
                items.push(LaunchItem {
                    status: found.map_or(NOT_LOADED.to_string(), |r| r.status.clone()),
                    pid: found.and_then(|r| r.pid.clone()),
                    domain: domain_from_path(folder).to_string(),
                    embedded_plist_paths: embedded.get(&label).cloned().unwrap_or_default(),
                    label,
                    path,
                    kind,
                    bundle_path: None,
                    orphan_reason: None,
                    submitted_by_service_management: false,
                });
            }
        }
    }

    // Property lists of the apps whose label is not installed elsewhere.
    let installed: HashSet<String> = items.iter().map(|i| i.label.clone()).collect();
    for app in &apps {
        for folder in BUNDLE_FOLDERS {
            for (label, path) in sources.plists(&format!("{app}/{folder}")) {
                if installed.contains(&label) {
                    continue;
                }
                let kind = if folder.contains("LaunchAgents") {
                    Kind::Agent
                } else if folder.contains("LaunchDaemons") {
                    Kind::Daemon
                } else {
                    Kind::Service
                };
                let found = runtime.get(&label);
                items.push(LaunchItem {
                    status: found.map_or(NOT_LOADED.to_string(), |r| r.status.clone()),
                    pid: found.and_then(|r| r.pid.clone()),
                    domain: if kind == Kind::Daemon { "global" } else { "user" }.to_string(),
                    label,
                    path,
                    kind,
                    bundle_path: Some(app.clone()),
                    embedded_plist_paths: Vec::new(),
                    orphan_reason: None,
                    submitted_by_service_management: false,
                });
            }
        }
    }

    // Services launchd runs without a property list (Apple's and the temporary
    // "application." ones are left out).
    let known: HashSet<String> = items.iter().map(|i| i.label.clone()).collect();
    let mut runtime_only: Vec<(&String, &Runtime)> = runtime
        .iter()
        .filter(|(label, _)| !known.contains(*label) && !label.starts_with("com.apple.") && !label.starts_with("application."))
        .collect();
    runtime_only.sort_by(|a, b| a.0.cmp(b.0));
    for (label, found) in runtime_only {
        let kind = runtime_only_kind(label);
        let domain = match found.context {
            Context::User => "user",
            Context::System if label.starts_with("~/Library/") || label.starts_with("/Users/") => "user",
            Context::System => "global",
        };
        items.push(LaunchItem {
            label: label.clone(),
            path: RUNTIME_ONLY.into(),
            domain: domain.into(),
            status: found.status.clone(),
            pid: found.pid.clone(),
            kind,
            bundle_path: None,
            embedded_plist_paths: Vec::new(),
            orphan_reason: None,
            submitted_by_service_management: false,
        });
    }

    let mut items = mark_orphans(items, sources, known_bundle_identifiers);
    items.sort_by_cached_key(|i| i.label.to_lowercase());
    items
}

/// Marks the services whose app, program or file is gone, and adds the services registered
/// through SMAppService that launchd keeps after their app was deleted.
fn mark_orphans(mut items: Vec<LaunchItem>, sources: &Sources, known_bundle_identifiers: &HashSet<String>) -> Vec<LaunchItem> {
    let presence = std::cell::RefCell::new(HashMap::<String, bool>::new());
    let app_exists = |identifier: &str| -> bool {
        if let Some(known) = presence.borrow().get(identifier) {
            return *known;
        }
        let present = known_bundle_identifiers.contains(identifier)
            || !orphaned_services::present_app_paths(&(sources.apps_with_identifier)(identifier), sources.file_exists).is_empty();
        presence.borrow_mut().insert(identifier.to_string(), present);
        present
    };

    for item in items.iter_mut() {
        // Property lists of the LaunchAgents/LaunchDaemons folders (not /System, not in an app).
        if item.bundle_path.is_some() || !item.path.starts_with('/') || item.path.starts_with("/System/") {
            continue;
        }
        let Some(plist) = (sources.read_plist)(&item.path) else { continue };
        item.orphan_reason = orphaned_services::orphan_reason_for_plist(&plist, sources.file_exists, &app_exists)
            .or_else(|| orphaned_services::unused_updater_reason(&item.label, known_bundle_identifiers));
    }

    for (domain, target) in [("global", "system"), ("user", sources.user_domain)] {
        let Some(listing) = (sources.launchctl_print)(target) else { continue };
        for service in orphaned_services::services_in_domain_print(&listing) {
            if service.label.starts_with("com.apple.") || service.label.starts_with("application.") {
                continue;
            }
            let existing = items.iter().position(|i| i.label == service.label);
            // A service whose property list sits inside an installed app has its app.
            if existing.is_some_and(|i| items[i].bundle_path.is_some()) {
                continue;
            }
            let Some(job) = (sources.launchctl_print)(&format!("{target}/{}", service.label)).and_then(|t| orphaned_services::job_info(&t)) else {
                continue;
            };
            if !job.is_submitted_by_service_management {
                continue;
            }
            let reason = orphaned_services::orphan_reason_for_job(&job, &app_exists);
            if let Some(index) = existing {
                let item = &mut items[index];
                item.submitted_by_service_management = true;
                if item.orphan_reason.is_none() {
                    item.orphan_reason = reason;
                }
            } else {
                items.push(LaunchItem {
                    label: service.label.clone(),
                    path: RUNTIME_ONLY.into(),
                    domain: domain.into(),
                    status: job.last_exit_code.clone().unwrap_or(service.status.clone()),
                    pid: job.pid.clone().or(service.pid.clone()),
                    kind: if domain == "global" { Kind::Daemon } else { Kind::Agent },
                    bundle_path: None,
                    embedded_plist_paths: Vec::new(),
                    orphan_reason: reason,
                    submitted_by_service_management: true,
                });
            }
        }
    }
    items
}

// MARK: Status

/// How the page shows a status: a text to translate (`key`, with `arg` in it), and its colour.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusInfo {
    pub key: &'static str,
    pub arg: Option<String>,
    pub is_running: bool,
    pub is_error: bool,
}

/// Stops that are not failures: HUP, INT, KILL, TERM.
const NORMAL_STOP_SIGNALS: [i64; 4] = [1, 2, 9, 15];

fn signal_name(signal: i64) -> String {
    let name = match signal {
        1 => "SIGHUP",
        2 => "SIGINT",
        3 => "SIGQUIT",
        4 => "SIGILL",
        5 => "SIGTRAP",
        6 => "SIGABRT",
        9 => "SIGKILL",
        10 => "SIGBUS",
        11 => "SIGSEGV",
        15 => "SIGTERM",
        _ => return format!("signal {signal}"),
    };
    name.to_string()
}

/// Interprets the status of a row: positive = exit code, negative = ended by that signal.
/// A service restarted by `kickstart -k` (old instance ended by SIGTERM) is not an error.
pub fn status_info(status: &str, pid: Option<&str>) -> StatusInfo {
    let info = |key, arg: Option<String>, is_running, is_error| StatusInfo { key, arg, is_running, is_error };
    if status == NOT_LOADED {
        return info("Not Loaded", None, false, false);
    }
    if pid.is_some_and(|p| !p.is_empty() && p != "-") {
        return info("Running", None, true, false);
    }
    // `launchctl print` writes "-" for a service that never exited, where `launchctl list`
    // writes 0 (seen on the Mac for sshd, cron and cupsd of the system domain).
    if status == "-" {
        return info("Loaded", None, false, false);
    }
    let Ok(code) = status.parse::<i64>() else {
        // `capitalized`: the first letter of each word in capitals.
        let text = status
            .split(' ')
            .map(|w| {
                let mut chars = w.chars();
                chars.next().map(|c| c.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase()).unwrap_or_default()
            })
            .collect::<Vec<_>>()
            .join(" ");
        return info("%@", Some(text), false, false);
    };
    match code {
        0 => info("Loaded", None, false, false),
        c if c > 0 => info("Error (Exit %lld)", Some(c.to_string()), false, true),
        c => {
            let signal = -c;
            if NORMAL_STOP_SIGNALS.contains(&signal) {
                info("Loaded (stopped by %@)", Some(signal_name(signal)), false, false)
            } else {
                info("Crashed (%@)", Some(signal_name(signal)), false, true)
            }
        }
    }
}

// MARK: Actions

/// Whether an action needs root: daemons, system folders, Apple's services, services of the
/// system domain.
pub fn needs_root(item: &LaunchItem) -> bool {
    item.kind == Kind::Daemon
        || item.path.contains("/LaunchDaemons/")
        || item.path.contains("/System/")
        || item.label.starts_with("com.apple.")
        || item.domain == "system"
        || item.domain == "global"
}

/// The launchd domain of the buttons: "gui/<uid>" for user services, "system" otherwise.
pub fn action_domain(item: &LaunchItem, user_domain: &str) -> String {
    if item.domain == "user" { user_domain.to_string() } else { "system".to_string() }
}

/// The launchd domain a service is loaded in, for its removal.
pub fn removal_domain(item: &LaunchItem, user_domain: &str) -> String {
    if item.path.contains("/LaunchDaemons/") {
        "system".into()
    } else if item.path.contains("/LaunchAgents/") {
        user_domain.into()
    } else {
        action_domain(item, user_domain)
    }
}

/// The launchctl operation of a button ("load", "unload", "kickstart", "remove") and the
/// property list it uses. Without a property list, Start enables the service and Stop takes
/// it out of launchd (`bootout`): the Swift app took "Runtime Only" for a path and ran
/// `launchctl unload "Runtime Only"`, which always failed.
pub fn launchctl_operation(item: &LaunchItem, action: &str) -> Option<(&'static str, Option<String>)> {
    let plist = item.has_plist().then(|| item.path.clone());
    Some(match action {
        "load" if plist.is_some() => ("load", plist),
        "load" => ("enable", None),
        "unload" if plist.is_some() => ("unload", plist),
        "unload" => ("bootout", None),
        "kickstart" => ("kickstart", None),
        "remove" => ("remove", None),
        _ => return None,
    })
}

/// The arguments of /bin/launchctl for an operation (as the helper builds them).
pub fn launchctl_arguments(operation: &str, domain: &str, label: &str, plist: Option<&str>) -> Vec<String> {
    let target = format!("{domain}/{label}");
    match operation {
        "load" | "unload" => vec![operation.into(), plist.unwrap_or_default().into()],
        "kickstart" => vec!["kickstart".into(), "-k".into(), target],
        "remove" => vec!["remove".into(), label.into()],
        _ => vec![operation.into(), target],
    }
}

#[cfg(test)]
#[path = "launch_services_tests.rs"]
mod tests;
