//! What the Developer page asks for (port of Views/DevelopmentView.swift): the cache folders
//! of development tools, their removal (folder or contents), the workspace storage of VS Code
//! and Cursor whose project is gone, and the pip packages of a Python.
//!
//! The paths removed are always among those this side lists: the paths the window sends are
//! checked against them.

use std::time::Duration;

use objc2::MainThreadMarker;
use objc2_app_kit::{NSModalResponseOK, NSOpenPanel};
use objc2_foundation::NSString;
use pware_core::app_list::logical_size;
use pware_core::dev_paths::{self, Disk, Kind, PipPackage};

use crate::searches::home;
use crate::user_env;

fn entries(path: &str) -> Option<Option<Vec<String>>> {
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_dir() {
        return Some(None);
    }
    Some(Some(std::fs::read_dir(path).map(|d| d.flatten().filter_map(|e| e.file_name().into_string().ok()).collect()).unwrap_or_default()))
}

fn environments() -> Vec<(String, Vec<(String, Kind)>)> {
    dev_paths::environments(&home(), &Disk { entries: &entries }).into_iter().collect()
}

/// A path of a tool; a file has no Delete Contents.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DevPath {
    path: String,
    is_folder: bool,
    /// "cache", "logs" or "data": what its row says it holds.
    kind: Kind,
}

/// A tool and its folders, as the menu of the page lists them.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Environment {
    name: String,
    paths: Vec<DevPath>,
}

#[tauri::command]
pub async fn dev_environments() -> Result<Vec<Environment>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        environments()
            .into_iter()
            .map(|(name, paths)| Environment {
                name,
                paths: paths.into_iter().map(|(path, kind)| DevPath { is_folder: std::path::Path::new(&path).is_dir(), path, kind }).collect(),
            })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

/// What a removal did: the paths that left their place.
#[derive(Debug, Clone, serde::Serialize)]
pub struct DevRemoval {
    gone: Vec<String>,
    error: Option<String>,
}

fn last_component(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn move_to_trash(app: &tauri::AppHandle, items: &[String], name: &str) -> Option<String> {
    if items.is_empty() {
        return None;
    }
    let done = crate::removal::remove(items, Some(name), &[], false);
    crate::ui_history::removed(app, &done);
    if let Some(error) = &done.error {
        pware_helper::log(&format!("Development: {error}"));
    }
    done.error
}

/// Delete Folder (`contents` false) or Delete Contents of listed folders, one or several.
#[tauri::command]
pub async fn remove_dev_paths(app: tauri::AppHandle, paths: Vec<String>, contents: bool) -> Result<DevRemoval, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let listed: Vec<String> = environments().into_iter().flat_map(|(_, paths)| paths).map(|(path, _)| path).collect();
        let chosen = dev_paths::outermost(&paths.into_iter().filter(|p| listed.contains(p)).collect::<Vec<_>>());
        let name = match (chosen.as_slice(), contents) {
            ([one], false) => format!("Development - {}", last_component(one)),
            ([one], true) => format!("Development - {} Contents", last_component(one)),
            (_, false) => format!("Development - Folders ({})", chosen.len()),
            (_, true) => format!("Development - Contents ({})", chosen.len()),
        };
        let items: Vec<String> = if contents {
            chosen
                .iter()
                .flat_map(|folder| match entries(folder) {
                    Some(Some(names)) => names.into_iter().map(|n| format!("{folder}/{n}")).collect(),
                    _ => Vec::new(),
                })
                .collect()
        } else {
            chosen
        };
        let error = move_to_trash(&app, &items, &name);
        let gone = items.into_iter().filter(|p| std::fs::symlink_metadata(p).is_err()).collect();
        DevRemoval { gone, error }
    })
    .await
    .map_err(|e| e.to_string())
}

/// The workspace storage folder of an IDE.
fn storage_folder(ide: &str) -> Option<String> {
    dev_paths::workspace_storage(ide).map(|folder| format!("{}/Library/Application Support/{folder}/User/workspaceStorage", home()))
}

/// A workspace storage whose project is gone.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    name: String,
    path: String,
    folder_path: String,
    size: i64,
}

fn orphaned_workspaces(ide: &str) -> Vec<Workspace> {
    let Some(storage) = storage_folder(ide) else { return Vec::new() };
    let Ok(folders) = std::fs::read_dir(&storage) else { return Vec::new() };
    let exists = |p: &str| std::path::Path::new(p).exists();
    let mut found: Vec<Workspace> = folders
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let path = format!("{storage}/{name}");
            let json = std::fs::read_to_string(format!("{path}/workspace.json")).ok()?;
            let folder_path = dev_paths::workspace_folder(&json)?;
            dev_paths::project_gone(&folder_path, &exists).then(|| Workspace { size: logical_size(&path), name, path, folder_path })
        })
        .collect();
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

/// Scan of the Workspace Storage Cleaner.
#[tauri::command]
pub async fn workspace_orphans(ide: String) -> Result<Vec<Workspace>, String> {
    tauri::async_runtime::spawn_blocking(move || orphaned_workspaces(&ide)).await.map_err(|e| e.to_string())
}

/// Delete (one) or Delete All of the Workspace Storage Cleaner: only storages found orphaned again.
#[tauri::command]
pub async fn remove_workspaces(app: tauri::AppHandle, ide: String, paths: Vec<String>) -> Result<DevRemoval, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let orphans = orphaned_workspaces(&ide);
        let chosen: Vec<&Workspace> = orphans.iter().filter(|w| paths.contains(&w.path)).collect();
        let name = match chosen.as_slice() {
            [one] => format!("Development - Workspace ({})", one.name),
            _ => format!("Development - Workspaces ({})", chosen.len()),
        };
        let items: Vec<String> = chosen.iter().map(|w| w.path.clone()).collect();
        let error = move_to_trash(&app, &items, &name);
        let gone = items.into_iter().filter(|p| std::fs::symlink_metadata(p).is_err()).collect();
        DevRemoval { gone, error }
    })
    .await
    .map_err(|e| e.to_string())
}

/// `detectActivePython`: python3 in the user's PATH, or the system one.
#[tauri::command]
pub async fn detect_python() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| user_env::which("python3").unwrap_or_else(|| "/usr/bin/python3".into()))
        .await
        .map_err(|e| e.to_string())
}

/// The Python program with the user's environment, its folder first in PATH (`runPipCommand`).
/// Run from "/": Python puts the working folder at the front of its module path.
fn python(python: &str, arguments: &[&str]) -> Result<std::process::Command, String> {
    use std::os::unix::fs::PermissionsExt;
    let metadata = std::fs::metadata(python).map_err(|e| format!("{python}: {e}"))?;
    if !metadata.is_file() || metadata.permissions().mode() & 0o111 == 0 {
        return Err(format!("{python}: not a program"));
    }
    let mut env = user_env::user_environment().clone();
    let folder = std::path::Path::new(python).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let path = match env.get("PATH") {
        Some(old) if !old.is_empty() => format!("{folder}:{old}"),
        _ => folder,
    };
    env.insert("PATH".into(), path);
    let mut command = std::process::Command::new(python);
    command.args(arguments).env_clear().envs(env).current_dir("/");
    Ok(command)
}

fn pip(python_path: &str, arguments: &[&str], limit: Duration) -> Result<String, String> {
    let mut all = vec!["-m", "pip"];
    all.extend_from_slice(arguments);
    all.push("--disable-pip-version-check");
    let output = user_env::run(python(python_path, &all)?, limit)?;
    if output.success {
        Ok(output.stdout)
    } else if output.timed_out {
        Err(format!("pip {}: no answer after {} s", arguments.first().unwrap_or(&""), limit.as_secs()))
    } else {
        Err(output.stderr.trim().to_string())
    }
}

/// Scan Packages: `pip list --format=json`. The Swift page stopped pip after 5 s.
#[tauri::command]
pub async fn pip_list(python: String) -> Result<Vec<PipPackage>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let output = pip(&python, &["list", "--format=json"], Duration::from_secs(60))?;
        let mut list = dev_paths::parse_pip_list(&output).ok_or("pip list: no list")?;
        list.sort_by_key(|p| p.name.to_lowercase());
        Ok(list)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The sizes on disk of the installed packages, by normalized name (one run for all).
#[tauri::command]
pub async fn pip_sizes(python: String) -> Result<std::collections::BTreeMap<String, i64>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let output = user_env::run(self::python(&python, &["-c", dev_paths::PIP_SIZES_SCRIPT])?, Duration::from_secs(120))?;
        if !output.success {
            return Err(output.stderr.trim().to_string());
        }
        Ok(dev_paths::parse_pip_sizes(&output.stdout))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// `pip uninstall -y <name>`. Not stopped after 5 s and run again as in Swift: a package
/// stopped halfway is left broken.
#[tauri::command]
pub async fn pip_uninstall(python: String, name: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        if name.starts_with('-') || name.is_empty() {
            return Err("invalid package name".to_string());
        }
        pip(&python, &["uninstall", "-y", &name], Duration::from_secs(300))?;
        pware_helper::log(&format!("Development: pip uninstalled {name}"));
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Change: an open panel for a program (`fileImporter` with executables).
#[tauri::command]
pub async fn choose_python(app: tauri::AppHandle, title: String) -> Result<Option<String>, String> {
    let (sender, receiver) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let chosen = MainThreadMarker::new().and_then(|mtm| {
            let panel = NSOpenPanel::openPanel(mtm);
            panel.setMessage(Some(&NSString::from_str(&title)));
            panel.setCanChooseDirectories(false);
            panel.setCanChooseFiles(true);
            panel.setAllowsMultipleSelection(false);
            panel.setShowsHiddenFiles(true);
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
