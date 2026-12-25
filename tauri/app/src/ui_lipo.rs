//! What the Lipo page asks for (port of Views/LipoView and of `thinAppBundleArchitecture`):
//! what thinning each app would save, and the thinning itself (through the helper when it
//! is enabled, here otherwise), with the removal of unused translations.

use pware_core::translations;
use pware_helper::thinner;

/// An app's size and what thinning it would save.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Savings {
    size: i64,
    savings: i64,
}

/// The estimate of each app (the same walk as the thinning, nothing changed).
#[tauri::command]
pub async fn lipo_savings(paths: Vec<String>) -> Result<Vec<Savings>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        paths
            .iter()
            .map(|path| match thinner::bundle_savings(path) {
                Ok((size, savings)) => Savings { size: size as i64, savings: savings as i64 },
                Err(_) => Savings { size: 0, savings: 0 },
            })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

/// An app to thin.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LipoApp {
    path: String,
    bundle_identifier: String,
    name: String,
}

/// What a Start Lipo did, over all apps.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct LipoDone {
    pre: i64,
    post: i64,
    /// "App: reason" for each app that could not be thinned, or whose translations stayed.
    failures: Vec<String>,
}

fn thin(path: &str) -> Result<(u64, u64), String> {
    if crate::removal::helper_enabled() {
        let reply = crate::services::mac::helper_request(|r| {
            r.set_string(pware_helper::protocol::OP, pware_helper::protocol::THIN_BUNDLE);
            r.set_string("path", path);
        });
        match reply {
            Ok(reply) => return Ok((reply.i64("pre").max(0) as u64, reply.i64("post").max(0) as u64)),
            // As in Swift, the app tries itself when the helper fails.
            Err(error) => pware_helper::log(&format!("Lipo: helper: {error}")),
        }
    }
    thinner::thin_bundle(path, &pware_helper::policy::validate_app_bundle, true).map(|done| (done.pre, done.post))
}

/// The .lproj folders of an app (in Resources, PlugIns and Frameworks, links not followed).
fn translation_folders(app: &str) -> Vec<String> {
    fn walk(folder: &str, depth: usize, found: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(folder) else { return };
        for entry in entries.flatten() {
            let Ok(name) = entry.file_name().into_string() else { continue };
            if name.starts_with('.') || !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let path = format!("{folder}/{name}");
            if name.ends_with(".lproj") {
                found.push(path);
            } else if depth < 32 {
                walk(&path, depth + 1, found);
            }
        }
    }
    let mut found = Vec::new();
    for sub in ["Contents/Resources", "Contents/PlugIns", "Contents/Frameworks"] {
        walk(&format!("{app}/{sub}"), 0, &mut found);
    }
    found
}

/// Start Lipo: each app is asked to quit, then thinned; with `prune`, its unused translations
/// go to the Trash ("<app> - Translations", undone like any removal).
#[tauri::command]
pub async fn lipo_apps(app: tauri::AppHandle, apps: Vec<LipoApp>, prune: bool) -> Result<LipoDone, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let preferred = crate::ui_apps::preferred_languages();
        let own = std::env::current_exe().ok().and_then(|exe| exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(|p| p.to_string_lossy().into_owned()));
        let mut done = LipoDone::default();
        for item in &apps {
            // Not this app while it runs.
            if own.as_deref() == Some(item.path.as_str()) {
                continue;
            }
            crate::removal::quit_running_app(&item.bundle_identifier);
            match thin(&item.path) {
                Ok((pre, post)) => {
                    done.pre += pre as i64;
                    done.post += post as i64;
                }
                Err(error) => {
                    pware_helper::log(&format!("Lipo: {}: {error}", item.path));
                    done.failures.push(format!("{}: {error}", item.name));
                }
            }
            if prune {
                let folders = translations::folders_to_remove(&translation_folders(&item.path), &preferred);
                if !folders.is_empty() {
                    let removed = crate::removal::remove(&folders, Some(&format!("{} - Translations", item.name)), &[], false);
                    crate::ui_history::removed(&app, &removed);
                    if let Some(error) = removed.error {
                        pware_helper::log(&format!("Lipo: translations of {}: {error}", item.path));
                        done.failures.push(format!("{}: {error}", item.name));
                    }
                }
            }
        }
        done
    })
    .await
    .map_err(|e| e.to_string())
}

// MARK: - The options of the files view (ExtraOptions of FilesSidebarView.swift)

/// A language of the app, as "Choose Languages..." lists it.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppLanguage {
    code: String,
    preferred: bool,
    /// Files of its first .lproj folder (`fileCount`).
    file_count: usize,
}

/// `findAvailableLanguages`: the languages of an app.
#[tauri::command]
pub async fn app_languages(path: String) -> Vec<AppLanguage> {
    tauri::async_runtime::spawn_blocking(move || {
        let preferred = crate::ui_apps::preferred_languages();
        translations::languages(&translation_folders(&path), &preferred)
            .into_iter()
            .map(|l| AppLanguage {
                file_count: l.folders.first().and_then(|f| std::fs::read_dir(f).ok()).map_or(0, |d| d.count()),
                code: l.code,
                preferred: l.preferred,
            })
            .collect()
    })
    .await
    .unwrap_or_default()
}

/// What a pruning did: languages removed and kept, and the error of the move if any.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Pruned {
    removed: usize,
    kept: usize,
    error: Option<String>,
}

fn prune(app: &tauri::AppHandle, path: &str, name: &str, codes: Option<&[String]>) -> Pruned {
    let preferred = crate::ui_apps::preferred_languages();
    let folders = translation_folders(path);
    let all = translations::languages(&folders, &preferred);
    // The folders are read again here: the window only names the languages.
    let chosen: Vec<String> = match codes {
        Some(codes) => all.iter().filter(|l| codes.contains(&l.code)).flat_map(|l| l.folders.clone()).collect(),
        None => translations::folders_to_remove(&folders, &preferred),
    };
    let removed = all.iter().filter(|l| l.folders.iter().any(|f| chosen.contains(f))).count();
    if chosen.is_empty() {
        return Pruned { removed: 0, kept: all.len(), error: None };
    }
    let done = crate::removal::remove(&chosen, Some(&format!("{name} - Translations")), &[], false);
    crate::ui_history::removed(app, &done);
    Pruned { removed, kept: all.len() - removed, error: done.error }
}

/// "Translations › Auto Prune (Keep macOS Language)" (`pruneLanguages`).
#[tauri::command]
pub async fn auto_prune_languages(app: tauri::AppHandle, path: String, name: String) -> Pruned {
    tauri::async_runtime::spawn_blocking(move || prune(&app, &path, &name, None))
        .await
        .unwrap_or(Pruned { removed: 0, kept: 0, error: Some("interrupted".into()) })
}

/// "Translations › Choose Languages..." confirmed (`pruneLanguagesManual`).
#[tauri::command]
pub async fn prune_languages(app: tauri::AppHandle, path: String, name: String, codes: Vec<String>) -> Pruned {
    tauri::async_runtime::spawn_blocking(move || prune(&app, &path, &name, Some(&codes)))
        .await
        .unwrap_or(Pruned { removed: 0, kept: 0, error: Some("interrupted".into()) })
}

/// `isOSArm`: the Mac has Apple silicon (the architecture Lipo keeps), whatever this
/// process runs as.
#[tauri::command]
pub fn machine_is_arm() -> bool {
    let mut value: libc::c_int = 0;
    let mut size = std::mem::size_of::<libc::c_int>();
    // SAFETY: the buffer is an int of the size given; the name is a valid C string.
    let found = unsafe { libc::sysctlbyname(c"hw.optional.arm64".as_ptr(), (&mut value as *mut libc::c_int).cast(), &mut size, std::ptr::null_mut(), 0) } == 0;
    found && value == 1
}
