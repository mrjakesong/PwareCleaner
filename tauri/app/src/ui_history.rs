//! Undo Removal (⌘Z) and the Delete History sheet (port of `undoTrash` in Logic/Logic.swift,
//! of the undo registered by Logic/UndoManager.swift and of Views/DeleteHistoryView.swift).
//!
//! The removals made from the window in this session can be undone, the last first; the
//! history keeps the last ten removals of every session, as long as their Trash folder is
//! there.

use std::sync::Mutex;
use std::time::SystemTime;

use pware_core::history::History;

use crate::removal::{self, Removal};
use crate::searches::home;

/// The Trash folders of the removals of this session, the last at the end.
#[derive(Default)]
pub struct UndoStack(Mutex<Vec<String>>);

impl UndoStack {
    fn folders(&self) -> std::sync::MutexGuard<'_, Vec<String>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn exists(path: &str) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

fn history() -> History {
    History::load(removal::history_file(&home()), &removal::may_exist)
}

/// After a removal from the window: it can be undone, and the Dock sound is played when
/// every item reached the Trash (as `deleteFiles` did).
pub fn removed(app: &tauri::AppHandle, done: &Removal) {
    use tauri::Manager;
    if !done.moved.is_empty() {
        app.state::<UndoStack>().folders().push(done.bundle_folder.clone());
    }
    if done.error.is_none() && !done.moved.is_empty() {
        crate::sound::play_trash_sound(false);
    }
}

/// The removal that ⌘Z puts back: the last of this session still in the history (the Swift
/// app tried again a removal already put back from the history, or whose Trash was emptied).
fn last_undoable(stack: &UndoStack) -> Option<pware_core::history::Record> {
    let history = history();
    let mut folders = stack.folders();
    while let Some(folder) = folders.last() {
        if let Some(record) = history.records().iter().find(|r| &r.bundle_folder_path == folder) {
            return Some(record.clone());
        }
        folders.pop();
    }
    None
}

/// Whether "Undo Removal" can do anything.
#[tauri::command]
pub fn can_undo(stack: tauri::State<'_, UndoStack>) -> bool {
    last_undoable(&stack).is_some()
}

/// "Undo Removal": puts back the last removal of this session. False when there is none.
#[tauri::command]
pub async fn undo_removal(app: tauri::AppHandle) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;
        let stack = app.state::<UndoStack>();
        let Some(record) = last_undoable(&stack) else {
            pware_helper::log("Undo Trash Error: No undo action available.");
            return Ok(false);
        };
        stack.folders().pop();
        removal::restore(&record.file_pairs, false).inspect_err(|e| pware_helper::log(e))?;
        crate::sound::play_trash_sound(true);
        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// A removal of the history, as the sheet lists it.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRow {
    pub id: String,
    pub app_name: String,
    /// Seconds since 1970.
    pub timestamp: f64,
    pub file_count: usize,
    /// Its Trash folder is still there.
    pub valid: bool,
}

/// The history, the most recent first.
#[tauri::command]
pub fn history_records() -> Vec<HistoryRow> {
    history()
        .records()
        .iter()
        .map(|r| HistoryRow {
            id: r.id.clone(),
            app_name: r.app_name.clone(),
            timestamp: r.timestamp.duration_since(SystemTime::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()),
            file_count: r.file_count,
            valid: exists(&r.bundle_folder_path),
        })
        .collect()
}

/// "Restore N": puts back the chosen removals, in the order of the list, and stops at the
/// first that fails (`restoreRecords`).
#[tauri::command]
pub async fn restore_history(ids: Vec<String>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let records: Vec<_> = history().records().iter().filter(|r| ids.contains(&r.id)).cloned().collect();
        for record in records {
            if !exists(&record.bundle_folder_path) {
                pware_helper::log(&format!("Skipping restore for {}: bundle folder no longer exists", record.app_name));
                continue;
            }
            removal::restore(&record.file_pairs, false).inspect_err(|e| pware_helper::log(e))?;
            history().remove_ids(std::slice::from_ref(&record.id)).map_err(|e| e.to_string())?;
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}
