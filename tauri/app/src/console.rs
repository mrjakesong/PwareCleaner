//! The console of the window (port of Logic/GlobalConsoleManager.swift): what the pages write
//! as they work, each line tagged with its page, shown at the bottom of the window.

use std::collections::HashMap;
use std::sync::Mutex;

use tauri::Emitter;

/// Lines kept at most (the Swift app kept all while the console was open, then 300).
const MAX_LINES: usize = 2000;

static OUTPUT: Mutex<String> = Mutex::new(String::new());

/// The titles of the pages in the language of the window (`CurrentPage.title`), by their
/// English title, as the window gives them.
static TITLES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

#[tauri::command]
pub fn console_set_titles(titles: HashMap<String, String>) {
    *TITLES.lock().unwrap_or_else(|e| e.into_inner()) = Some(titles);
}

/// What the window writes ("Refreshing plugins...").
#[tauri::command]
pub fn console_append(text: String, source: String) {
    append(&text, &source);
}

/// `appendOutput(_:source:)`: the text, tagged "[source] " when it starts a line; `source` is
/// the English title of the page, written in the language of the window.
pub fn append(text: &str, source: &str) {
    let source = TITLES.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|t| t.get(source).cloned()).unwrap_or_else(|| source.to_string());
    let source = source.as_str();
    let mut output = OUTPUT.lock().unwrap_or_else(|e| e.into_inner());
    let tagged = if !source.is_empty() && (output.is_empty() || output.ends_with('\n')) { format!("[{source}] {text}") } else { text.to_string() };
    output.push_str(&tagged);
    if let Some(app) = crate::prefs::app_handle() {
        let _ = app.emit("console-append", &tagged);
    }
    let lines = output.matches('\n').count();
    if lines > MAX_LINES {
        let cut = output.match_indices('\n').nth(lines - MAX_LINES - 1).map_or(0, |(i, _)| i + 1);
        output.drain(..cut);
    }
}

/// A line (a newline is added).
pub fn line(text: &str, source: &str) {
    append(&format!("{text}\n"), source);
}

#[tauri::command]
pub fn console_output() -> String {
    OUTPUT.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[tauri::command]
pub fn console_clear() {
    OUTPUT.lock().unwrap_or_else(|e| e.into_inner()).clear();
    if let Some(app) = crate::prefs::app_handle() {
        let _ = app.emit("console-cleared", ());
    }
}
