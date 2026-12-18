//! What the Services page asks for (port of the actions of Views/DaemonView.swift and of its
//! `OrphanServiceRemover`): the list of launchd services, Start/Stop/Restart/Remove, and the
//! removal of services with their property list.
//!
//! The window names services by their number in the last listing: the paths, domains and
//! labels used by launchctl are those read here, never ones sent by the window.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use pware_core::launch_services::{self, Context, LaunchItem, RuntimeStatus, StatusInfo};
use pware_core::orphaned_services;
use pware_helper::protocol;
use tauri::Manager;

use crate::removal::{run_with_admin_prompt, shq};
use crate::services::mac;

/// The last listing the window received.
#[derive(Default)]
pub struct Listing(Mutex<Vec<LaunchItem>>);

impl Listing {
    fn items(&self, ids: &[usize], labels: &[String]) -> Result<Vec<LaunchItem>, String> {
        let listing = self.0.lock().unwrap_or_else(|e| e.into_inner());
        ids.iter()
            .zip(labels)
            .map(|(id, label)| {
                listing.get(*id).filter(|item| &item.label == label).cloned().ok_or_else(|| format!("{label}: the list changed, refresh it"))
            })
            .collect()
    }
}

/// A service, as a row of the page shows it.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceRow {
    pub id: usize,
    #[serde(flatten)]
    pub item: LaunchItem,
    pub status_info: StatusInfo,
    /// A property list of a LaunchAgents/LaunchDaemons folder: Remove moves it to the Trash.
    pub removable_plist: bool,
}

fn user_domain() -> String {
    format!("gui/{}", unsafe { libc::getuid() })
}

/// /bin/launchctl as the user, without a shell: success and the output (errors included).
fn run_launchctl(arguments: &[String]) -> (bool, String) {
    match std::process::Command::new("/bin/launchctl").args(arguments).output() {
        Ok(output) => {
            let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
            (output.status.success(), text)
        }
        Err(error) => (false, error.to_string()),
    }
}

fn helper_enabled() -> bool {
    crate::services::services_status().helper_enabled()
}

/// The state of the services: `launchctl list` as the user, then the system domain, from the
/// helper (`launchctl list` as root) or, without it, from `launchctl print system`, which
/// needs no administrator rights.
fn runtime_status(print: &dyn Fn(&str) -> Option<String>) -> RuntimeStatus {
    let mut map = RuntimeStatus::new();
    let (ok, output) = run_launchctl(&["list".into()]);
    if ok {
        launch_services::parse_list_output(&output, Context::User, &mut map);
    }
    let from_helper = helper_enabled()
        .then(|| mac::helper_request(|r| r.set_string(protocol::OP, protocol::LIST_SYSTEM_SERVICES)).ok())
        .flatten()
        .and_then(|reply| reply.string("output"));
    match from_helper {
        Some(output) => launch_services::parse_list_output(&output, Context::System, &mut map),
        None => {
            if let Some(text) = print("system") {
                launch_services::add_domain_print(&text, Context::System, &mut map);
            }
        }
    }
    map
}

fn read_plist(path: &str) -> Option<plist::Dictionary> {
    plist::Value::from_file(path).ok()?.into_dictionary()
}

fn list_services(known_bundle_identifiers: &HashSet<String>) -> Vec<LaunchItem> {
    let home = crate::searches::home();
    let user = user_domain();
    let printed = RefCell::new(HashMap::<String, Option<String>>::new());
    let print = |target: &str| -> Option<String> {
        if let Some(text) = printed.borrow().get(target) {
            return text.clone();
        }
        let (ok, output) = run_launchctl(&["print".into(), target.into()]);
        let text = ok.then_some(output);
        printed.borrow_mut().insert(target.to_string(), text.clone());
        text
    };
    let runtime = runtime_status(&print);
    let list_dir = |folder: &str| -> Vec<String> {
        std::fs::read_dir(folder)
            .map(|entries| entries.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect())
            .unwrap_or_default()
    };
    let read_label = |path: &str| read_plist(path).and_then(|d| d.get("Label")?.as_string().map(str::to_string));
    let file_exists = |path: &str| std::fs::symlink_metadata(path).is_ok();
    let sources = launch_services::Sources {
        home: &home,
        list_dir: &list_dir,
        read_label: &read_label,
        read_plist: &read_plist,
        file_exists: &file_exists,
        apps_with_identifier: &pware_mac::app_paths_for_bundle_identifier,
        launchctl_print: &print,
        user_domain: &user,
    };
    launch_services::list(&sources, &runtime, known_bundle_identifiers)
}

/// Lists the services (`refreshLaunchItems`). `known_bundle_identifiers`: the apps of the app
/// list, a second source next to LaunchServices for the orphan rules.
#[tauri::command]
pub async fn launch_services(app: tauri::AppHandle, known_bundle_identifiers: Vec<String>) -> Result<Vec<ServiceRow>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let known: HashSet<String> = known_bundle_identifiers.into_iter().filter(|id| !id.is_empty()).collect();
        let items = list_services(&known);
        let home = crate::searches::home();
        let orphans: Vec<&str> = items.iter().filter(|i| i.orphan_reason.is_some() && !i.label.starts_with("com.apple.")).map(|i| i.label.as_str()).collect();
        pware_helper::log(&format!("Services: {} launch services loaded", items.len()));
        if !orphans.is_empty() {
            pware_helper::log(&format!("Services: {} orphaned service(s): {}", orphans.len(), orphans.join(", ")));
        }
        let rows = items
            .iter()
            .enumerate()
            .map(|(id, item)| ServiceRow {
                id,
                status_info: launch_services::status_info(&item.status, item.pid.as_deref()),
                removable_plist: orphaned_services::is_removable_plist_location(&item.path, &home),
                item: item.clone(),
            })
            .collect();
        *app.state::<Listing>().0.lock().unwrap_or_else(|e| e.into_inner()) = items;
        rows
    })
    .await
    .map_err(|e| e.to_string())
}

/// A launchctl operation on one service, through the helper (typed request: fixed executable,
/// checked label, domain and property list) or the administrator password for root, as the
/// user otherwise. Success, and launchctl's output.
fn launchctl(item: &LaunchItem, operation: &str, domain: &str, plist: Option<&str>) -> (bool, String) {
    let arguments = launch_services::launchctl_arguments(operation, domain, &item.label, plist);
    if !launch_services::needs_root(item) {
        return run_launchctl(&arguments);
    }
    if helper_enabled() {
        return match mac::helper_request(|r| {
            r.set_string(protocol::OP, protocol::LAUNCHCTL);
            r.set_string("action", operation);
            r.set_string("domain", domain);
            r.set_string("label", &item.label);
            if let Some(plist) = plist {
                r.set_string("plist", plist);
            }
        }) {
            Ok(reply) => (true, reply.string("output").unwrap_or_default()),
            Err(error) => (false, error),
        };
    }
    let command = std::iter::once("/bin/launchctl".to_string()).chain(arguments).map(|a| shq(&a)).collect::<Vec<_>>().join(" ");
    match run_with_admin_prompt(&command) {
        Ok(output) => (true, output),
        Err(error) => (false, error),
    }
}

/// Start ("load"), Stop ("unload"), Restart ("kickstart") or Remove ("remove") of one
/// service. Fails with launchctl's output.
#[tauri::command]
pub async fn launch_service_action(app: tauri::AppHandle, id: usize, label: String, action: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let item = app.state::<Listing>().items(&[id], &[label])?.remove(0);
        let (operation, plist) = launch_services::launchctl_operation(&item, &action).ok_or("unknown action")?;
        let domain = launch_services::action_domain(&item, &user_domain());
        let (ok, output) = launchctl(&item, operation, &domain, plist.as_deref());
        // A service that launchd no longer knows is already removed.
        if ok || (matches!(operation, "remove" | "bootout") && orphaned_services::is_already_gone(&output)) {
            pware_helper::log(&format!("Services: {operation} {domain}/{} done", item.label));
            Ok(())
        } else {
            pware_helper::log(&format!("Services: {operation} {domain}/{} failed: {}", item.label, output.trim()));
            Err(output.trim().to_string())
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// One failure of a removal. No label: property lists not moved to the Trash. No detail: the
/// service is still registered after the administrator prompt.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Failure {
    label: Option<String>,
    detail: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServicesRemoved {
    failures: Vec<Failure>,
    /// Among them, services registered through SMAppService: macOS may keep showing them in
    /// Login Items for a while.
    submitted_by_service_management: bool,
}

/// Removes services (`OrphanServiceRemover.remove`): their launchd registration first
/// (`bootout`), then, for a property list of a LaunchAgents/LaunchDaemons folder, the file,
/// moved to the Trash with undo and history like every other removal.
#[tauri::command]
pub async fn remove_launch_services(app: tauri::AppHandle, ids: Vec<usize>, labels: Vec<String>) -> Result<ServicesRemoved, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let items = app.state::<Listing>().items(&ids, &labels)?;
        let user = user_domain();
        let mut failures = Vec::new();
        let mut failed: HashSet<String> = HashSet::new();
        let mut system = Vec::new();
        let fail = |label: &str, detail: Option<String>, failures: &mut Vec<Failure>, failed: &mut HashSet<String>| {
            pware_helper::log(&format!("Services: removal of {label} failed: {}", detail.as_deref().unwrap_or("still registered")));
            failures.push(Failure { label: Some(label.to_string()), detail });
            failed.insert(label.to_string());
        };

        for item in items.iter().filter(|i| i.is_loaded()) {
            let target = launch_services::removal_domain(item, &user);
            if target == "system" {
                system.push(item);
                continue;
            }
            let (ok, output) = run_launchctl(&["bootout".into(), format!("{target}/{}", item.label)]);
            if !ok && !orphaned_services::is_already_gone(&output) {
                fail(&item.label, Some(output.trim().to_string()), &mut failures, &mut failed);
            }
        }

        if !system.is_empty() {
            if helper_enabled() {
                for item in &system {
                    let (ok, output) = launchctl(item, "bootout", "system", None);
                    if !ok && !orphaned_services::is_already_gone(&output) {
                        fail(&item.label, Some(output.trim().to_string()), &mut failures, &mut failed);
                    }
                }
            } else {
                // One password prompt for all of them; each service is looked up afterwards.
                let command = system.iter().map(|i| format!("/bin/launchctl bootout {}", shq(&format!("system/{}", i.label)))).collect::<Vec<_>>().join("; ");
                let prompt = run_with_admin_prompt(&command);
                for item in &system {
                    let (still_there, _) = run_launchctl(&["print".into(), format!("system/{}", item.label)]);
                    if still_there {
                        let detail = match &prompt {
                            Ok(output) | Err(output) => Some(output.trim().to_string()).filter(|d| !d.is_empty()),
                        };
                        fail(&item.label, detail, &mut failures, &mut failed);
                    }
                }
            }
        }

        let home = crate::searches::home();
        let plists: Vec<String> = items
            .iter()
            .filter(|i| !failed.contains(&i.label))
            .map(|i| i.path.clone())
            .filter(|p| orphaned_services::is_removable_plist_location(p, &home) && std::fs::symlink_metadata(p).is_ok())
            .collect();
        if !plists.is_empty() {
            let done = crate::removal::remove(&plists, Some("Services"), &[], false);
            crate::ui_history::removed(&app, &done);
            if let Some(error) = &done.error {
                pware_helper::log(&format!("Services: {error}"));
                failures.push(Failure { label: None, detail: None });
            }
        }
        if failures.is_empty() {
            let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
            pware_helper::log(&format!("Services: removed {}", labels.join(", ")));
        }
        Ok(ServicesRemoved { failures, submitted_by_service_management: items.iter().any(|i| i.submitted_by_service_management) })
    })
    .await
    .map_err(|e| e.to_string())?
}
