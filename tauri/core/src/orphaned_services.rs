//! Background services whose owner is gone (port of PwareCleaner/Logic/OrphanedServices.swift).
//!
//! Kinds of services can outlive the app that installed them:
//! - a launchd property list left in ~/Library/LaunchAgents, /Library/LaunchAgents or
//!   /Library/LaunchDaemons, whose program was deleted with its app;
//! - a service that an app registered with SMAppService. launchd keeps it loaded
//!   ("submitted by smd") after the app is deleted, under the app's bundle identifier
//!   ("parent bundle identifier");
//! - a vendor's updater (GoogleUpdater, Microsoft AutoUpdate…) left after the last app it
//!   updates was deleted: its program still exists, but nothing needs it any more.
//!
//! This module only reads texts and property lists: what exists on the disk is asked through
//! the closures, so that the rules can be tested without touching the system.

use std::collections::{HashMap, HashSet};

use crate::paths;

/// Why a service is an orphan.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "camelCase")]
pub enum Reason {
    /// The property list defines no label and no program (an empty `<dict/>`, for instance).
    EmptyDefinition,
    /// The program, script or app that the service starts no longer exists.
    MissingProgram(String),
    /// No app with this bundle identifier is left on the disk.
    MissingApp(String),
    /// A vendor's updater (Google, Microsoft…) that no installed app of the vendor needs.
    UnusedUpdater(String),
}

// MARK: launchctl print <domain>

/// One line of the "services" section of `launchctl print system` or `gui/<uid>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainService {
    pub label: String,
    /// None when the service is not running.
    pub pid: Option<String>,
    /// Last exit status as launchctl prints it ("-" when it never ran).
    pub status: String,
}

fn depth(line: &str) -> usize {
    line.chars().take_while(|c| *c == '\t').count()
}

fn trimmed(line: &str) -> &str {
    line.trim_matches(crate::text::is_horizontal_space)
}

/// Lines of the "services = {" section, at the first level of the domain. On macOS 27 a
/// line is two tabs, the PID (0 when not running), the last exit status, a tab, the label.
pub fn services_in_domain_print(text: &str) -> Vec<DomainService> {
    let mut result = Vec::new();
    let mut in_section = false;
    for line in text.split('\n') {
        let depth = depth(line);
        let content = trimmed(line);
        if !in_section {
            if depth == 1 && content == "services = {" {
                in_section = true;
            }
            continue;
        }
        if depth <= 1 && content == "}" {
            break;
        }
        if depth != 2 {
            continue;
        }
        let is_separator = |c: char| c == ' ' || c == '\t';
        let after_indent = &line[2..];
        let (label, columns): (String, Vec<&str>) = match after_indent.rfind('\t') {
            Some(i) => {
                let tab = i + 2;
                (trimmed(&line[tab + 1..]).to_string(), line[..tab].split(is_separator).filter(|s| !s.is_empty()).collect())
            }
            None => {
                let parts: Vec<&str> = content.split(is_separator).filter(|s| !s.is_empty()).collect();
                if parts.len() < 3 {
                    continue;
                }
                (parts[parts.len() - 1].to_string(), parts[..parts.len() - 1].to_vec())
            }
        };
        if label.is_empty() || columns.len() < 2 {
            continue;
        }
        let pid = columns[0];
        result.push(DomainService {
            label,
            pid: (pid != "0" && pid != "-").then(|| pid.to_string()),
            status: columns[1].to_string(),
        });
    }
    result
}

// MARK: launchctl print <domain>/<label>

/// What `launchctl print <domain>/<label>` says about a service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobInfo {
    /// Registered by an app through SMAppService (Service Management).
    pub is_submitted_by_service_management: bool,
    /// Bundle identifier of the app that registered it.
    pub parent_bundle_identifier: Option<String>,
    /// Program path inside the app bundle (mode 2) or identifier of a login item (mode 1).
    pub program_identifier: Option<String>,
    pub is_running: bool,
    pub pid: Option<String>,
    pub last_exit_code: Option<String>,
}

/// Reads the first-level "key = value" lines of one service's description. None when the
/// text is not a service description (launchctl prints "Could not find service" then).
pub fn job_info(job_print: &str) -> Option<JobInfo> {
    let mut values: HashMap<&str, &str> = HashMap::new();
    let mut saw_header = false;
    for line in job_print.split('\n') {
        let depth = depth(line);
        let content = trimmed(line);
        if depth == 0 && content.ends_with("= {") {
            saw_header = true;
            continue;
        }
        if !saw_header || depth != 1 {
            continue;
        }
        if let Some((key, value)) = content.split_once(" = ") {
            values.entry(key).or_insert(value);
        }
    }
    if !saw_header {
        return None;
    }
    let managed_by = values.get("managed_by").copied().unwrap_or("");
    let path = values.get("path").copied().unwrap_or("");
    let program = values
        .get("program identifier")
        .map(|id| id.split_once(" (mode: ").map_or(*id, |(program, _)| program).to_string());
    let pid = values.get("pid").filter(|p| !p.is_empty() && **p != "0").map(|p| p.to_string());
    Some(JobInfo {
        is_submitted_by_service_management: managed_by == "com.apple.xpc.ServiceManagement" || path.starts_with("(submitted by smd"),
        parent_bundle_identifier: values.get("parent bundle identifier").filter(|v| !v.is_empty()).map(|v| v.to_string()),
        program_identifier: program,
        is_running: values.get("state") == Some(&"running") || pid.is_some(),
        pid,
        last_exit_code: values.get("last exit code").map(|v| v.to_string()),
    })
}

/// A service registered through SMAppService is an orphan when it is not running and
/// no app with its parent bundle identifier is left.
pub fn orphan_reason_for_job(job: &JobInfo, app_exists: &dyn Fn(&str) -> bool) -> Option<Reason> {
    if !job.is_submitted_by_service_management || job.is_running {
        return None;
    }
    let parent = job.parent_bundle_identifier.as_ref()?;
    (!app_exists(parent)).then(|| Reason::MissingApp(parent.clone()))
}

// MARK: launchd property lists

/// What a property list starts: a file (program, script or app) or an app by bundle identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Path(String),
    BundleIdentifier(String),
}

/// Programs that run the file named by their first argument that is not an option.
pub const INTERPRETERS: &[&str] = &[
    "/bin/sh", "/bin/bash", "/bin/zsh", "/bin/dash", "/bin/ksh", "/bin/csh", "/bin/tcsh",
    "/usr/bin/perl", "/usr/bin/python3", "/usr/bin/ruby", "/usr/bin/osascript",
];

/// The files and apps that a launchd job needs, from its `Program` and `ProgramArguments`.
/// Only what can be checked is returned: a relative path, a program looked up in PATH or
/// an inline shell command (`sh -c "…"`) gives nothing to check beyond the interpreter.
pub fn targets(program: Option<&str>, arguments: &[String]) -> Vec<Target> {
    let Some(executable) = program.or(arguments.first().map(String::as_str)).filter(|e| !e.is_empty()) else {
        return Vec::new();
    };
    // With or without `Program`, ProgramArguments[0] is the program's own name (argv[0]).
    let rest = arguments.get(1..).unwrap_or(&[]);
    let mut result = Vec::new();
    if executable.starts_with('/') {
        result.push(Target::Path(executable.to_string()));
    }

    if INTERPRETERS.contains(&executable) {
        for argument in rest {
            if let Some(options) = argument.strip_prefix('-') {
                // `-c` (alone or grouped, as in `-lc`) runs the next argument as code.
                if !options.starts_with('-') && options.contains('c') {
                    return result;
                }
                if argument == "-e" {
                    return result; // perl, ruby, osascript inline code
                }
                continue;
            }
            if argument.starts_with('/') {
                result.push(Target::Path(argument.clone()));
            }
            break;
        }
    } else if executable == "/usr/bin/env" {
        if let Some(argument) = rest.iter().find(|a| !a.starts_with('-') && !a.contains('=')) {
            if argument.starts_with('/') {
                result.push(Target::Path(argument.clone()));
            }
        }
    } else if executable == "/usr/bin/open" {
        let mut index = 0;
        while index < rest.len() {
            let argument = &rest[index];
            if argument == "--args" {
                break;
            }
            if argument == "-a" || argument == "-b" {
                let Some(value) = rest.get(index + 1) else { break };
                if argument == "-b" {
                    result.push(Target::BundleIdentifier(value.clone()));
                } else if value.starts_with('/') {
                    result.push(Target::Path(value.clone()));
                }
                index += 2;
                continue;
            }
            if !argument.starts_with('-') && argument.starts_with('/') {
                result.push(Target::Path(argument.clone()));
            }
            index += 1;
        }
    }
    result
}

/// Why the launchd job defined by `plist` is an orphan, or None when it is not, or when that
/// cannot be known. A path on a volume that is not mounted (`/Volumes/<name>`) never makes
/// an orphan: the disk may simply be unplugged.
pub fn orphan_reason_for_plist(
    plist: &plist::Dictionary,
    file_exists: &dyn Fn(&str) -> bool,
    app_exists: &dyn Fn(&str) -> bool,
) -> Option<Reason> {
    let label = plist.get("Label").and_then(plist::Value::as_string).unwrap_or("");
    let program = plist.get("Program").and_then(plist::Value::as_string);
    let arguments: Vec<String> = plist
        .get("ProgramArguments")
        .and_then(plist::Value::as_array)
        .map(|a| a.iter().filter_map(|v| v.as_string().map(str::to_string)).collect())
        .unwrap_or_default();
    if label.is_empty() && program.unwrap_or("").is_empty() && arguments.is_empty() && plist.get("BundleProgram").is_none() {
        return Some(Reason::EmptyDefinition);
    }
    for target in targets(program, &arguments) {
        match target {
            Target::Path(path) => {
                if file_exists(&path) {
                    continue;
                }
                if volume_root(&path).is_some_and(|volume| !file_exists(&volume)) {
                    continue;
                }
                return Some(Reason::MissingProgram(path));
            }
            Target::BundleIdentifier(identifier) => {
                if !app_exists(&identifier) {
                    return Some(Reason::MissingApp(identifier));
                }
            }
        }
    }
    None
}

/// `/Volumes/<name>` for a path on another volume, None otherwise.
pub fn volume_root(path: &str) -> Option<String> {
    let components = paths::components(path);
    (components.len() >= 3 && components[0] == "/" && components[1] == "Volumes").then(|| format!("/Volumes/{}", components[2]))
}

// MARK: Updaters left behind

/// An updater that a vendor installs next to its apps. Its program lives outside the apps
/// (in Application Support or PrivilegedHelperTools), so deleting the last app leaves it
/// installed and its service in place: only the apps it updates tell whether it is needed.
pub struct Updater {
    pub vendor: &'static str,
    /// Labels of its launchd services.
    pub label_prefixes: &'static [&'static str],
    /// Bundle identifiers of the apps it updates.
    pub product_prefixes: &'static [&'static str],
    /// Its own bundles, which are not apps to update.
    pub own_prefixes: &'static [&'static str],
}

pub const UPDATERS: &[Updater] = &[
    // GoogleUpdater (com.google.GoogleUpdater.wake, .wake.system) and the older Keystone
    // (com.google.keystone.agent, .daemon, .xpcservice): Chrome, Drive, Earth…
    Updater {
        vendor: "Google",
        label_prefixes: &["com.google.GoogleUpdater.", "com.google.keystone."],
        product_prefixes: &["com.google."],
        own_prefixes: &["com.google.GoogleUpdater", "com.google.Keystone", "com.google.SoftwareUpdate"],
    },
    // Edge's updater (built like GoogleUpdater) only serves Edge.
    Updater {
        vendor: "Microsoft Edge",
        label_prefixes: &["com.microsoft.EdgeUpdater."],
        product_prefixes: &["com.microsoft.edgemac"],
        own_prefixes: &["com.microsoft.EdgeUpdater"],
    },
    // Microsoft AutoUpdate (com.microsoft.autoupdate.helper, com.microsoft.update.agent):
    // Word, Excel, PowerPoint, Outlook, Teams, OneDrive… Any other Microsoft app keeps it.
    Updater {
        vendor: "Microsoft",
        label_prefixes: &["com.microsoft.autoupdate.", "com.microsoft.update."],
        product_prefixes: &["com.microsoft."],
        own_prefixes: &["com.microsoft.autoupdate", "com.microsoft.update", "com.microsoft.errorreporting", "com.microsoft.EdgeUpdater"],
    },
];

/// `UnusedUpdater(vendor)` when `label` is the service of a known updater and none of
/// `installed_bundle_identifiers` is an app it updates. An empty list (the app list is not
/// loaded yet) judges nothing.
pub fn unused_updater_reason(label: &str, installed_bundle_identifiers: &HashSet<String>) -> Option<Reason> {
    if installed_bundle_identifiers.is_empty() {
        return None;
    }
    let starts = |text: &str, prefixes: &[&str]| {
        let text = text.to_lowercase();
        prefixes.iter().any(|p| text.starts_with(&p.to_lowercase()))
    };
    let updater = UPDATERS.iter().find(|u| starts(label, u.label_prefixes))?;
    let needed = installed_bundle_identifiers
        .iter()
        .any(|id| starts(id, updater.product_prefixes) && !starts(id, updater.own_prefixes));
    (!needed).then(|| Reason::UnusedUpdater(updater.vendor.to_string()))
}

// MARK: Which apps count as present

/// Keeps the app locations that really exist and are not in a Trash: the LaunchServices
/// database still lists apps that were deleted, and an app in the Trash is on its way out.
pub fn present_app_paths<S: AsRef<str>>(paths_found: &[S], file_exists: &dyn Fn(&str) -> bool) -> Vec<String> {
    paths_found
        .iter()
        .map(AsRef::as_ref)
        .filter(|p| file_exists(p) && !paths::components(p).contains(&".Trash"))
        .map(str::to_string)
        .collect()
}

// MARK: Removal

/// Property list folders where removing the file is what unregisters the service.
/// A plist inside an app bundle, or a service that has no file ("Runtime Only"), is never
/// moved: only the launchd registration is removed then.
pub fn is_removable_plist_location(path: &str, home_directory: &str) -> bool {
    let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
    let user_agents = format!("{}/Library/LaunchAgents", home_directory.trim_end_matches('/'));
    let allowed = ["/Library/LaunchAgents", "/Library/LaunchDaemons", user_agents.as_str()];
    path.ends_with(".plist") && allowed.contains(&folder) && path.starts_with('/') && paths::standardized(path) == path
}

/// launchctl answers these when the service is already gone: removing it again is a success.
pub fn is_already_gone(bootout_output: &str) -> bool {
    let text = bootout_output.to_lowercase();
    ["no such process", "could not find specified service", "could not find service", "boot-out failed: 3:", "boot-out failed: 113:"]
        .iter()
        .any(|needle| text.contains(needle))
}

#[cfg(test)]
#[path = "orphaned_services_tests.rs"]
mod tests;
