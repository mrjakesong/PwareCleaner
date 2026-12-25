//! What the File Search page asks for (port of Logic/FileSearch/FileSearchLogic.swift and of
//! the actions of Views/FileSearchView.swift).
//!
//! The search runs in a thread of its own and sends what it finds in batches
//! ("file-search-found", at most every 150 ms; the Swift page redrew its table for every item
//! found), then "file-search-done"; a new search or Stop ends the one running.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSModalResponseOK, NSOpenPanel, NSWorkspace};
use objc2_foundation::{NSByteCountFormatter, NSByteCountFormatterCountStyle, NSDate, NSDateFormatter, NSDateFormatterStyle, NSFileManager, NSNumber, NSString, NSURL};
use pware_core::file_search::{Filter, Found, Inspector, Matcher, Options, Search};
use tauri::{Emitter, Manager};

use crate::removal::{run_with_admin_prompt, shq};
use crate::searches::{home, Settings};

/// The search running, if any: its number and what stops it.
#[derive(Default)]
pub struct FileSearchScan {
    current: Mutex<Option<(u64, Arc<AtomicBool>)>>,
}

impl FileSearchScan {
    fn stop_current(&self) {
        if let Some((_, stop)) = self.current.lock().unwrap_or_else(|e| e.into_inner()).take() {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

/// What macOS knows of an item: packages (`isPackage`) and extended attributes.
struct MacInspector;

impl Inspector for MacInspector {
    fn is_package(&self, path: &str) -> bool {
        let url = NSURL::fileURLWithPath(&NSString::from_str(path));
        let mut value = None;
        let read = unsafe { url.getResourceValue_forKey_error(&mut value, objc2_foundation::NSURLIsPackageKey) };
        read.is_ok() && value.and_then(|v| v.downcast::<NSNumber>().ok()).is_some_and(|n| n.boolValue())
    }

    fn xattr(&self, path: &str, name: &str) -> Option<Vec<u8>> {
        let path = std::ffi::CString::new(path).ok()?;
        let name = std::ffi::CString::new(name).ok()?;
        // The attributes of a link are its own, as the Swift page read them.
        let options = libc::XATTR_NOFOLLOW;
        let length = unsafe { libc::getxattr(path.as_ptr(), name.as_ptr(), std::ptr::null_mut(), 0, 0, options) };
        if length <= 0 {
            return None;
        }
        let mut data = vec![0u8; length as usize];
        let read = unsafe { libc::getxattr(path.as_ptr(), name.as_ptr(), data.as_mut_ptr().cast(), data.len(), 0, options) };
        if read <= 0 {
            return None;
        }
        data.truncate(read as usize);
        Some(data)
    }
}

/// One item found, as a line of the table shows it.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchRow {
    path: String,
    name: String,
    is_directory: bool,
    /// A file's size; a folder's is measured when its line is shown.
    size: i64,
    /// Seconds since 1970.
    modified: Option<f64>,
    /// Short date and short time (`formatDate`).
    modified_text: String,
}

/// `formatDate`: short date, short time, in the user's settings.
struct Dates(Retained<NSDateFormatter>);

impl Dates {
    fn new() -> Dates {
        let formatter = NSDateFormatter::new();
        formatter.setDateStyle(NSDateFormatterStyle::ShortStyle);
        formatter.setTimeStyle(NSDateFormatterStyle::ShortStyle);
        Dates(formatter)
    }

    fn text(&self, seconds: Option<f64>) -> String {
        seconds.map(|s| self.0.stringFromDate(&NSDate::dateWithTimeIntervalSince1970(s)).to_string()).unwrap_or_default()
    }
}

fn row(found: Found, dates: &Dates) -> SearchRow {
    SearchRow {
        modified_text: dates.text(found.modified),
        path: found.path,
        name: found.name,
        is_directory: found.is_directory,
        size: found.size,
        modified: found.modified,
    }
}

#[derive(Debug, Clone, serde::Serialize)]
struct FoundRows {
    run: u64,
    rows: Vec<SearchRow>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Done {
    run: u64,
    count: usize,
    stopped: bool,
    /// How many folders could not be read, and the first ones (`file_search::Unread`).
    unread: usize,
    unread_paths: Vec<String>,
}

const BATCH_TIME: Duration = Duration::from_millis(150);
const BATCH_SIZE: usize = 500;

/// Starts a search of `root`, ending the one running. `run`, chosen by the window, is carried
/// by its events. Fails at once on an invalid regular expression.
#[tauri::command]
pub fn start_file_search(
    app: tauri::AppHandle,
    scan: tauri::State<'_, FileSearchScan>,
    run: u64,
    root: String,
    filters: Vec<Filter>,
    options: Options,
) -> Result<(), String> {
    let matcher = Matcher::new(&filters, options.case_sensitive)?;
    scan.stop_current();
    let stop = Arc::new(AtomicBool::new(false));
    *scan.current.lock().unwrap_or_else(|e| e.into_inner()) = Some((run, stop.clone()));
    std::thread::spawn(move || {
        let started = Instant::now();
        pware_helper::log(&format!("File Search: starting in {root}"));
        let dates = Dates::new();
        let mut batch = Vec::new();
        let mut sent = Instant::now();
        let mut count = 0;
        let send = |batch: &mut Vec<SearchRow>| {
            if !batch.is_empty() {
                let _ = app.emit("file-search-found", FoundRows { run, rows: std::mem::take(batch) });
            }
        };
        let unread = Search::new(&matcher, options, &MacInspector, &stop).run(&root, &mut |found| {
            batch.push(row(found, &dates));
            count += 1;
            // The first item at once, for immediate feedback, as in Swift.
            if count == 1 || batch.len() >= BATCH_SIZE || sent.elapsed() >= BATCH_TIME {
                send(&mut batch);
                sent = Instant::now();
            }
        });
        send(&mut batch);
        let stopped = stop.load(Ordering::Relaxed);
        pware_helper::log(&format!(
            "File Search: {} with {count} found, {} folders unread ({} ms)",
            if stopped { "stopped" } else { "completed" },
            unread.count,
            started.elapsed().as_millis()
        ));
        let state = app.state::<FileSearchScan>();
        let mut current = state.current.lock().unwrap_or_else(|e| e.into_inner());
        if current.as_ref().is_some_and(|(r, _)| *r == run) {
            *current = None;
        }
        drop(current);
        let _ = app.emit("file-search-done", Done { run, count, stopped, unread: unread.count, unread_paths: unread.paths });
    });
    Ok(())
}

/// Stop: the search ends after the item it is looking at; what it found stays listed.
#[tauri::command]
pub fn stop_file_search(scan: tauri::State<'_, FileSearchScan>) {
    scan.stop_current();
}

/// Whether a name filter's regular expression can be used (the Swift page took an invalid one
/// and then matched nothing).
#[tauri::command]
pub fn check_name_regex(pattern: String) -> bool {
    Matcher::new(&[Filter::Name { mode: pware_core::file_search::NameMode::Regex, value: pattern }], false).is_ok()
}

/// Sizes as the filters show them (ByteCountFormatter, binary style).
#[tauri::command]
pub fn format_binary_sizes(sizes: Vec<i64>) -> Vec<String> {
    sizes
        .into_iter()
        .map(|s| NSByteCountFormatter::stringFromByteCount_countStyle(s, NSByteCountFormatterCountStyle::Binary).to_string())
        .collect()
}

/// "Choose Folder...": the folder to search.
#[tauri::command]
pub async fn choose_search_folder(app: tauri::AppHandle, prompt: String) -> Result<Option<String>, String> {
    let (sender, receiver) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let chosen = MainThreadMarker::new().and_then(|mtm| {
            let panel = NSOpenPanel::openPanel(mtm);
            panel.setCanChooseFiles(false);
            panel.setCanChooseDirectories(true);
            panel.setAllowsMultipleSelection(false);
            panel.setPrompt(Some(&NSString::from_str(&prompt)));
            if panel.runModal() != NSModalResponseOK {
                return None;
            }
            panel.URLs().iter().next().and_then(|url| url.path().map(|p| p.to_string()))
        });
        let _ = sender.send(chosen);
    })
    .map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || receiver.recv().ok().flatten()).await.map_err(|e| e.to_string())
}

/// A part of the path bar: a Finder window opened on that folder
/// (`selectFile(nil, inFileViewerRootedAtPath:)`).
#[tauri::command]
pub fn open_finder_at(path: String) {
    let workspace = NSWorkspace::sharedWorkspace();
    workspace.selectFile_inFileViewerRootedAtPath(None, &NSString::from_str(&path));
}

/// `performRename`: the item takes a new name in its folder, as the user, or behind the
/// administrator password when macOS refuses (an item owned by root). Never replaces an item
/// of that name. Returns the line of the item under its new name.
///
/// The Swift page took a `mv -n` behind the password that left both items in place (an item
/// of that name existed) as a rename, and kept the type of the old name.
#[tauri::command]
pub async fn rename_search_item(path: String, new_name: String) -> Result<SearchRow, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if new_name.is_empty() || new_name.contains('/') || new_name.contains('\0') || new_name == "." || new_name == ".." {
            pware_helper::log("File Search: rename refused, invalid name");
            return Err("invalid name".to_string());
        }
        let parent = std::path::Path::new(&path).parent().ok_or("no folder")?.to_string_lossy().into_owned();
        let target = if parent.ends_with('/') { format!("{parent}{new_name}") } else { format!("{parent}/{new_name}") };
        let manager = NSFileManager::defaultManager();
        if let Err(error) = manager.moveItemAtPath_toPath_error(&NSString::from_str(&path), &NSString::from_str(&target)) {
            // NSFileWriteNoPermissionError
            if error.code() != 513 {
                pware_helper::log(&format!("Failed to rename file: {}", error.localizedDescription()));
                return Err(error.localizedDescription().to_string());
            }
            run_with_admin_prompt(&format!("/bin/mv -n {} {}", shq(&path), shq(&target)))?;
            let moved = std::fs::symlink_metadata(&target).is_ok() && std::fs::symlink_metadata(&path).is_err();
            if !moved {
                return Err(error.localizedDescription().to_string());
            }
        }
        let metadata = std::fs::symlink_metadata(&target).map_err(|e| e.to_string())?;
        let modified = metadata.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs_f64());
        let found = Found {
            path: target,
            name: new_name,
            is_directory: metadata.is_dir(),
            size: if metadata.is_dir() { 0 } else { metadata.len() as i64 },
            modified,
        };
        Ok(row(found, &Dates::new()))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Delete and "Delete N Selected": the items go to one folder of the Trash ("File Search - <name>",
/// "File Search (N items)"), ready to be put back. Returns those that left their place.
#[tauri::command]
pub async fn remove_search_items(app: tauri::AppHandle, paths: Vec<String>) -> Result<crate::ui_files::Removed, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let settings = Settings::load(&home());
        let name = match paths.as_slice() {
            [one] => format!("File Search - {}", one.rsplit('/').next().unwrap_or(one)),
            _ => format!("File Search ({} items)", paths.len()),
        };
        let done = crate::removal::remove(&paths, Some(&name), &settings.app_folders, false);
        crate::ui_history::removed(&app, &done);
        if let Some(error) = &done.error {
            pware_helper::log(&format!("Trash Error: {error}"));
        }
        let gone = paths.iter().filter(|f| std::fs::symlink_metadata(f).is_err()).cloned().collect();
        crate::ui_files::Removed {
            gone,
            app_removed: false,
            no_full_disk_access: done.error.is_some() && crate::removal::trash_closed_to_this_app(),
            error: done.error,
        }
    })
    .await
    .map_err(|e| e.to_string())
}

/// After Undo Removal: which of the items removed from the page are back in their place.
#[tauri::command]
pub fn existing_paths(paths: Vec<String>) -> Vec<String> {
    paths.into_iter().filter(|p| std::fs::symlink_metadata(p).is_ok()).collect()
}
