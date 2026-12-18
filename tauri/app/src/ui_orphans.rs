//! What the orphaned files page asks for (port of the streaming search of
//! Logic/ReversePathsFetch.swift, of the actions of Views/ZombieView/ZombieView.swift and of
//! the excluded paths of ZombieSidebarView.swift).
//!
//! The search runs in a thread of its own and sends what it finds ten at a time
//! ("orphans-found"), then "orphans-done"; a new search or Stop ends the one running.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use pware_core::activity::{self, Activity};
use pware_core::{orphans, paths};
use tauri::{Emitter, Manager};

use crate::searches::{self, home, Settings};
use crate::ui_files::{file_row, FileRow, Loose, Removed};

/// The search running, if any: its number and what stops it.
#[derive(Default)]
pub struct OrphanScan {
    current: Mutex<Option<(u64, Arc<AtomicBool>)>>,
}

impl OrphanScan {
    fn stop_current(&self) {
        if let Some((_, stop)) = self.current.lock().unwrap_or_else(|e| e.into_inner()).take() {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

/// The last activity of an orphan, for the "Safe to delete" badge.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityRow {
    /// Seconds since 1970.
    pub last_activity: Option<f64>,
    pub complete: bool,
    pub includes_reads: bool,
}

impl From<Activity> for ActivityRow {
    fn from(a: Activity) -> Self {
        ActivityRow {
            last_activity: a.last_activity.and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map(|d| d.as_secs_f64()),
            complete: a.complete,
            includes_reads: a.includes_reads,
        }
    }
}

/// One orphan, as a line of the list shows it.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrphanRow {
    #[serde(flatten)]
    pub file: FileRow,
    pub activity: ActivityRow,
    /// The app it is linked to ("Link To"), if any.
    pub linked_app: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
struct Found {
    run: u64,
    rows: Vec<OrphanRow>,
}

#[derive(Debug, Clone, serde::Serialize)]
struct Done {
    run: u64,
    count: usize,
    stopped: bool,
    error: Option<String>,
}

fn orphan_row(path: &str, home: &str, loose: &pware_core::app_protection::LooseSpotlightMatches, associations: &HashMap<String, Vec<String>>) -> OrphanRow {
    let (size, found) = activity::size_and_activity(path, activity::volume_records_every_read(path));
    let linked_app = associations.iter().find(|(_, files)| files.iter().any(|f| f == path)).map(|(app, _)| app.clone());
    OrphanRow { file: file_row(path, size, home, loose, false), activity: found.into(), linked_app }
}

/// Number of orphans sent at once (`batchSize` of the Swift search).
const BATCH: usize = 10;

/// Starts a search of the orphaned files, ending the one running. `run`, chosen by the window,
/// is carried by its events, so that those of an earlier search are told apart (even those
/// sent before this call returns).
#[tauri::command]
pub fn start_orphan_search(app: tauri::AppHandle, scan: tauri::State<'_, OrphanScan>, run: u64) {
    scan.stop_current();
    let stop = Arc::new(AtomicBool::new(false));
    *scan.current.lock().unwrap_or_else(|e| e.into_inner()) = Some((run, stop.clone()));
    std::thread::spawn(move || {
        let started = std::time::Instant::now();
        let home = home();
        let settings = Settings::load(&home);
        let mut count = 0;
        let error = match searches::orphan_filter(&settings) {
            Err(error) => {
                pware_helper::log(&format!("Orphans: search not run, {error}"));
                Some(error)
            }
            Ok((filter, folders)) => {
                pware_helper::log(&format!("Orphans: scanning {} locations", folders.len()));
                let loose = &app.state::<Loose>().0;
                let mut batch = Vec::new();
                let send = |batch: &mut Vec<OrphanRow>| {
                    if !batch.is_empty() {
                        let _ = app.emit("orphans-found", Found { run, rows: std::mem::take(batch) });
                    }
                };
                orphans::search(
                    &folders,
                    &filter,
                    &stop,
                    &mut |path| {
                        batch.push(orphan_row(path, &home, loose, &settings.associations));
                        count += 1;
                        if batch.len() >= BATCH {
                            send(&mut batch);
                        }
                    },
                    &mut |folder, error| pware_helper::log(&format!("Orphans: cannot read {folder}: {error}")),
                );
                send(&mut batch);
                None
            }
        };
        let stopped = stop.load(Ordering::Relaxed);
        pware_helper::log(&format!(
            "Orphans: {} with {count} found ({} ms)",
            if stopped { "stopped" } else { "done" },
            started.elapsed().as_millis()
        ));
        let state = app.state::<OrphanScan>();
        let mut current = state.current.lock().unwrap_or_else(|e| e.into_inner());
        if current.as_ref().is_some_and(|(r, _)| *r == run) {
            *current = None;
        }
        drop(current);
        let _ = app.emit("orphans-done", Done { run, count, stopped, error });
    });
}

/// Stop: the search ends after the item it is looking at; what it found stays listed.
#[tauri::command]
pub fn stop_orphan_search(scan: tauri::State<'_, OrphanScan>) {
    scan.stop_current();
}

fn save_exclusions(list: &[String]) -> Result<(), String> {
    let values = list.iter().map(|p| serde_json::Value::from(p.as_str())).collect();
    crate::prefs::set("settings.folders.zombie", &serde_json::Value::Array(values))
}

fn save_associations(associations: &HashMap<String, Vec<String>>) -> Result<(), String> {
    let json = serde_json::to_vec(associations).map_err(|e| e.to_string())?;
    crate::prefs::set_data("settings.general.zombie.associations", json)
}

/// `addPathZ`: the path, standardized, joins the exclusions once.
fn add_exclusions(list: &mut Vec<String>, items: &[String]) {
    for item in items {
        let path = paths::standardized(item);
        if !list.contains(&path) {
            list.push(path);
        }
    }
}

/// "Exclude" and "Exclude N Selected": the items are left out of the next searches
/// (Settings › Folders, or the sidebar of the page).
#[tauri::command]
pub fn exclude_orphans(items: Vec<String>) -> Result<(), String> {
    let mut list = Settings::load(&home()).orphan_exclusions;
    add_exclusions(&mut list, &items);
    save_exclusions(&list)
}

/// "Link To" and "Link Selected to App": the items are listed with the app from now on, and
/// left out of the searches; with `link` false, an item linked to the app is untied from it
/// and searched again.
#[tauri::command]
pub fn link_orphans(app_path: String, items: Vec<String>, link: bool) -> Result<(), String> {
    let mut settings = Settings::load(&home());
    if link {
        let files = settings.associations.entry(app_path).or_default();
        for item in &items {
            if !files.contains(item) {
                files.push(item.clone());
            }
        }
        add_exclusions(&mut settings.orphan_exclusions, &items);
    } else {
        if let Some(files) = settings.associations.get_mut(&app_path) {
            files.retain(|f| !items.contains(f));
            if files.is_empty() {
                settings.associations.remove(&app_path);
            }
        }
        settings.orphan_exclusions.retain(|p| !items.contains(p));
    }
    save_associations(&settings.associations)?;
    save_exclusions(&settings.orphan_exclusions)
}

/// An excluded path of the sidebar, with the app it is linked to, if any.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Excluded {
    pub path: String,
    pub app_path: Option<String>,
}

/// The excluded paths, as the sidebar lists them (it sorts them).
#[tauri::command]
pub fn orphan_exclusions() -> Vec<Excluded> {
    let settings = Settings::load(&home());
    settings
        .orphan_exclusions
        .iter()
        .map(|path| Excluded {
            path: path.clone(),
            app_path: settings.associations.iter().find(|(_, files)| files.contains(path)).map(|(app, _)| app.clone()),
        })
        .collect()
}

/// The minus button of an excluded path: it leaves the exclusions (and the app it was linked
/// to), and comes back to the list when it is an orphan.
///
/// The Swift app put any existing path back in the list, an exclusion that holds an installed
/// app's files or a whole folder of ~/Library too; and with the size of a folder as 0.
#[tauri::command]
pub async fn restore_orphan(app: tauri::AppHandle, path: String) -> Result<Option<OrphanRow>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let home = home();
        let mut settings = Settings::load(&home);
        settings.orphan_exclusions.retain(|p| p != &path);
        save_exclusions(&settings.orphan_exclusions)?;
        let mut linked = false;
        for files in settings.associations.values_mut() {
            let count = files.len();
            files.retain(|f| f != &path);
            linked |= files.len() != count;
        }
        if linked {
            settings.associations.retain(|_, files| !files.is_empty());
            save_associations(&settings.associations)?;
        }
        if std::fs::symlink_metadata(&path).is_err() {
            return Ok(None);
        }
        let (filter, folders) = searches::orphan_filter(&settings)?;
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path.as_str()));
        let in_search = folders.iter().any(|f| f.trim_end_matches('/') == folder);
        if !in_search || !filter.is_orphan(folder, name, &orphans::is_supported_file_type) {
            return Ok(None);
        }
        Ok(Some(orphan_row(&path, &home, &app.state::<Loose>().0, &settings.associations)))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// "Delete N Selected": the items go to one folder of the Trash, "Orphaned Files (N)", ready
/// to be put back. Only the items that really left their place leave the list.
#[tauri::command]
pub async fn remove_orphans(app: tauri::AppHandle, items: Vec<String>) -> Result<Removed, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let settings = Settings::load(&home());
        let name = format!("Orphaned Files ({})", items.len());
        let done = crate::removal::remove(&items, Some(&name), &settings.app_folders, false);
        crate::ui_history::removed(&app, &done);
        if let Some(error) = &done.error {
            pware_helper::log(&format!("Trash Error: {error}"));
        }
        let gone = items.iter().filter(|f| std::fs::symlink_metadata(f).is_err()).cloned().collect();
        Removed { gone, app_removed: false, no_full_disk_access: done.error.is_some() && crate::removal::trash_closed_to_this_app(), error: done.error }
    })
    .await
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exclusion_is_standardized_and_added_once() {
        let mut list = vec!["/Users/a/Library/Caches/x".to_string()];
        add_exclusions(&mut list, &["/Users/a/Library/Caches/./x".into(), "/Users/a/Library/Logs/y/".into(), "/Users/a/Library/Logs/y".into()]);
        assert_eq!(list, ["/Users/a/Library/Caches/x", "/Users/a/Library/Logs/y"]);
    }
}
