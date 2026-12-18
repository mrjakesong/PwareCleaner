//! Links and files opened with the app: `pwarecleaner://` links (Sentinel, the Finder
//! extension, the Services menu, scripts, any web page) and apps dropped on the Dock icon
//! (port of the reception side of PwareCleaner/Logic/DeepLink.swift). What a link asks is
//! read by `pware_core::deep_link`; here the checks that need the disk are made, then the
//! request is handed to the window.

use std::sync::Mutex;

use pware_core::deep_link::{app_named, request, Request};
use tauri::{Emitter, Manager};

pub const SCHEME: &str = "pwarecleaner";

/// The event the window listens to.
pub const EVENT: &str = "link-request";

/// What the window receives.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Received {
    pub request: Request,
    /// The request changes the settings: the window asks before carrying it out.
    pub needs_confirmation: bool,
}

/// Requests the window has not taken yet: a link can open the app before its page is loaded.
#[derive(Default)]
pub struct Pending(pub Mutex<Vec<Received>>);

/// Reads a link and makes the checks that need the disk: the applications it names must
/// exist; an app named by its name is looked up in the app list.
///
/// The apps the list never shows (Safari, PwareCleaner itself: `is_restricted`) are refused
/// by path too. The Swift app refused them by name (they are not in the list) but showed
/// them by path, ready to be removed.
pub fn resolve(link: &str) -> Request {
    match request(link, SCHEME) {
        Request::ShowApps(paths) => {
            let existing: Vec<String> = paths
                .into_iter()
                .filter(|path| {
                    if pware_core::app_list::is_restricted(path, crate::searches::OWN_NAME) {
                        log(&format!("sent path is an app that is never removed: {path}"));
                        return false;
                    }
                    let found = std::path::Path::new(path).exists();
                    if !found {
                        log(&format!("sent path doesn't exist: {path}"));
                    }
                    found
                })
                .collect();
            if existing.is_empty() { Request::Ignored("no application left to show".into()) } else { Request::ShowApps(existing) }
        }
        Request::ShowAppNamed { name, contains } => {
            let apps = crate::searches::app_names_and_paths();
            match app_named(&apps, &name, contains) {
                Some(path) => Request::ShowApps(vec![path.to_string()]),
                None => Request::Ignored(format!(
                    "No app found matching the name '{name}' with matchType: {}",
                    if contains { "contains" } else { "exact" }
                )),
            }
        }
        other => other,
    }
}

/// The app was asked to open these URLs (RunEvent::Opened). Read off the main thread (the
/// app list can take a moment), then queued, sent to the window, and the window shown.
pub fn opened(app: &tauri::AppHandle, urls: Vec<String>) {
    let app = app.clone();
    std::thread::spawn(move || {
        for url in urls {
            let request = resolve(&url);
            if let Request::Ignored(reason) = &request {
                log(&format!("link ignored: {reason}"));
                continue;
            }
            log(&format!("link received: {request:?}"));
            let received = Received { needs_confirmation: request.needs_confirmation(), request };
            if let Ok(mut pending) = app.state::<Pending>().0.lock() {
                pending.push(received.clone());
            }
            let _ = app.emit(EVENT, received);
        }
        let shown = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(window) = shown.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        });
    });
}

/// The requests received so far and not yet taken; the window calls it once loaded, then
/// after each event.
#[tauri::command]
pub fn take_link_requests(pending: tauri::State<'_, Pending>) -> Vec<Received> {
    pending.0.lock().map(|mut p| std::mem::take(&mut *p)).unwrap_or_default()
}

/// Written to the system log (`log show --predicate 'process == "PwareCleaner"'`): the
/// window is not always there to show why a link was ignored.
fn log(text: &str) {
    pware_helper::log(&format!("Link: {text}"));
}
