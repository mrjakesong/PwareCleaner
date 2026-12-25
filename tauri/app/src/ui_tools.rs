//! The Tools menu on the files ticked in the files view (port of `saveURLsToFile` and
//! `createTarArchive` in Logic/Logic.swift): copy or export their paths, or put them in an
//! archive.

use objc2::MainThreadMarker;
use objc2_app_kit::{NSModalResponseOK, NSOpenPanel, NSSavePanel};
use objc2_foundation::NSString;

use crate::searches::home;

/// The paths, sorted, one per line, the home folder written "~".
fn paths_text(paths: &[String]) -> String {
    let home = home();
    let mut sorted: Vec<&String> = paths.iter().collect();
    sorted.sort();
    sorted.into_iter().map(|p| format!("{}\n", p.replace(&home, "~"))).collect()
}

/// Runs `panel` on the main thread and returns what it gives.
pub(crate) fn on_main<T: Send + 'static>(app: &tauri::AppHandle, panel: impl FnOnce(MainThreadMarker) -> Option<T> + Send + 'static) -> Option<T> {
    let (sender, receiver) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let result = MainThreadMarker::new().and_then(panel);
        let _ = sender.send(result);
    })
    .ok()?;
    receiver.recv().ok().flatten()
}

/// "Copy File Paths" (⌥⌘C).
#[tauri::command]
pub fn copy_file_paths(paths: Vec<String>) {
    crate::ui_files::copy_text(paths_text(&paths));
}

/// "Export File Paths..." (⌘E): a text file "Export-<app>(v<version>).txt" in the folder
/// chosen, then shown in the Finder.
#[tauri::command]
pub async fn export_file_paths(app: tauri::AppHandle, app_name: String, version: String, paths: Vec<String>, prompt: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let folder = on_main(&app, move |mtm| {
            let panel = NSOpenPanel::openPanel(mtm);
            panel.setCanChooseFiles(false);
            panel.setCanChooseDirectories(true);
            panel.setAllowsMultipleSelection(false);
            panel.setPrompt(Some(&NSString::from_str(&prompt)));
            if panel.runModal() != NSModalResponseOK {
                return None;
            }
            panel.URL().and_then(|url| url.path()).map(|p| p.to_string())
        });
        let Some(folder) = folder else {
            pware_helper::log("Folder selection was canceled.");
            return Ok(());
        };
        let file = format!("{folder}/Export-{app_name}(v{version}).txt");
        std::fs::write(&file, paths_text(&paths)).map_err(|e| format!("Error saving file: {e}"))?;
        crate::ui_files::reveal_in_finder(file);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Where a file goes in the archive: the home folders without "/Users/", the apps under
/// "Applications/"; nothing else is archived.
fn archive_path(path: &str) -> Option<String> {
    if let Some(rest) = path.strip_prefix("/Users/") {
        return Some(rest.to_string());
    }
    path.strip_prefix("/Applications/").map(|rest| format!("Applications/{rest}"))
}

/// "Bundle Files..." (⌘B): the ticked files of /Users and /Applications in one tar archive,
/// under a folder "Bundle-<app>".
///
/// The Swift app made a ZIP archive (ditto -c -k) named ".tar", after copying every file to
/// a temporary folder that an earlier export left in place made fail; here a real tar archive
/// is written straight from the files.
#[tauri::command]
pub async fn bundle_files(app: tauri::AppHandle, app_name: String, paths: Vec<String>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let entries: Vec<(String, String)> = paths.iter().filter_map(|p| archive_path(p).map(|a| (p.clone(), a))).collect();
        if entries.is_empty() {
            // Nothing ticked lies in /Users or /Applications.
            return Err("No valid paths provided.".to_string());
        }
        let name = format!("Bundle-{app_name}.tar");
        let destination = on_main(&app, move |mtm| {
            let panel = NSSavePanel::savePanel(mtm);
            panel.setCanCreateDirectories(true);
            panel.setShowsTagField(false);
            panel.setNameFieldStringValue(&NSString::from_str(&name));
            if panel.runModal() != NSModalResponseOK {
                return None;
            }
            panel.URL().and_then(|url| url.path()).map(|p| p.to_string())
        });
        let Some(mut destination) = destination else {
            pware_helper::log("Archive export cancelled.");
            return Ok(());
        };
        if !destination.ends_with(".tar") {
            destination.push_str(".tar");
        }
        let mut command = std::process::Command::new("/usr/bin/tar");
        command.arg("-c").arg("-f").arg(&destination);
        // Each entry is read from its own place and stored under "Bundle-<app>/".
        command.arg("-s").arg(format!(",^,Bundle-{}/,", replacement_text(&app_name)));
        for (source, inside) in &entries {
            command.arg("-C").arg(&source[..source.len() - inside.len()]).arg(inside);
        }
        let output = command.output().map_err(|e| format!("Error creating tar archive: {e}"))?;
        if !output.status.success() {
            return Err(format!("Error creating tar archive: {}", String::from_utf8_lossy(&output.stderr).trim()));
        }
        pware_helper::log(&format!("Archive created successfully at {destination}"));
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// A text written as is in the replacement of `tar -s ,pattern,replacement,`.
fn replacement_text(text: &str) -> String {
    text.chars().fold(String::new(), |mut out, c| {
        if matches!(c, '\\' | '&' | ',') {
            out.push('\\');
        }
        out.push(c);
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_home_folders_and_apps_are_archived() {
        assert_eq!(archive_path("/Users/a/Library/Caches/x").as_deref(), Some("a/Library/Caches/x"));
        assert_eq!(archive_path("/Applications/X.app").as_deref(), Some("Applications/X.app"));
        assert_eq!(archive_path("/Library/LaunchDaemons/x.plist"), None);
    }

    #[test]
    fn app_names_are_written_as_is_in_the_archive() {
        assert_eq!(replacement_text("A & B, C\\D"), "A \\& B\\, C\\\\D");
    }
}
