//! What the Plugins page asks for (port of the listing, sizes, related files search and
//! removals of Views/PluginsView.swift).

use pware_core::app_list::logical_size;
use pware_core::plugins::{self, Entry, Plugin};

use crate::searches::{home, locations};

/// The items of a folder, None when it cannot be read. Links are not followed (a link to a
/// folder is not a folder, as `isDirectoryKey` said).
fn list_dir(folder: &str) -> Option<Vec<Entry>> {
    let entries = std::fs::read_dir(folder).ok()?;
    Some(
        entries
            .flatten()
            .filter_map(|e| {
                let metadata = std::fs::symlink_metadata(e.path()).ok()?;
                Some(Entry {
                    name: e.file_name().into_string().ok()?,
                    is_directory: metadata.is_dir(),
                    modified: metadata.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs_f64()),
                })
            })
            .collect(),
    )
}

/// Every plug-in of the folders of `Locations.plugins`.
#[tauri::command]
pub async fn list_plugins() -> Result<Vec<Plugin>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let found = plugins::list(&locations(&home()).plugins, &list_dir);
        pware_helper::log(&format!("Plugins: {} plugins loaded", found.len()));
        found
    })
    .await
    .map_err(|e| e.to_string())
}

/// The sizes of items (`totalSizeOnDisk` for a folder, the file's size otherwise).
#[tauri::command]
pub async fn item_sizes(paths: Vec<String>) -> Result<Vec<i64>, String> {
    tauri::async_runtime::spawn_blocking(move || paths.iter().map(|p| logical_size(p)).collect())
        .await
        .map_err(|e| e.to_string())
}

/// A file related to a plug-in, with its size.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelatedRow {
    #[serde(flatten)]
    related: plugins::Related,
    /// Folders count too: the Swift page showed "Zero KB" for every folder.
    size: i64,
}

/// The files related to an audio plug-in: its name, and for a driver its bundle identifier,
/// in the folders searched for an app's files (one level).
#[tauri::command]
pub async fn plugin_related_files(path: String, name: String, is_directory: bool) -> Result<Vec<RelatedRow>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let read_plist = |p: &str| plist::Value::from_file(p).ok()?.into_dictionary();
        let identifier = plugins::driver_bundle_identifier(&path, is_directory, &read_plist);
        let roots = locations(&home()).apps;
        plugins::related_files(&path, &name, identifier.as_deref(), &roots, &list_dir)
            .into_iter()
            .map(|related| RelatedRow { size: logical_size(&related.path), related })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

/// A plug-in to remove: its path, category and name (for the name of the Trash folder).
#[derive(Debug, Clone, serde::Deserialize)]
pub struct PluginRef {
    path: String,
    category: String,
    name: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PluginsRemoved {
    /// Gone from where they were (moved to the Trash, or already missing).
    gone: Vec<String>,
    error: Option<String>,
}

/// Moves plug-ins, and files related to them, to one folder of the Trash (history, ⌘Z).
/// A related file alone goes to "Related File - <name>".
#[tauri::command]
pub async fn remove_plugin_files(app: tauri::AppHandle, plugins: Vec<PluginRef>, related: Vec<String>) -> Result<PluginsRemoved, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let name = match (plugins.as_slice(), related.as_slice()) {
            ([], [only]) => format!("Related File - {}", pware_core::paths::last_component(only)),
            _ => {
                let pairs: Vec<(&str, &str)> = plugins.iter().map(|p| (p.category.as_str(), p.name.as_str())).collect();
                plugins::removal_name(&pairs, related.len())
            }
        };
        let items: Vec<String> = plugins.iter().map(|p| p.path.clone()).chain(related).collect();
        let done = crate::removal::remove(&items, Some(&name), &[], false);
        crate::ui_history::removed(&app, &done);
        if let Some(error) = &done.error {
            pware_helper::log(&format!("Plugins: {error}"));
        }
        let gone = items.into_iter().filter(|p| std::fs::symlink_metadata(p).is_err()).collect();
        PluginsRemoved { gone, error: done.error }
    })
    .await
    .map_err(|e| e.to_string())
}
