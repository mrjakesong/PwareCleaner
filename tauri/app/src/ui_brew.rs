//! What the Homebrew page asks for (port of Logic/Brew/HomebrewController.swift,
//! HomebrewUninstaller.swift and of the actions of Views/Brew): the installed packages, the
//! taps, the maintenance (version, update, doctor, cleanup, analytics), install, uninstall,
//! pin and upgrade.
//!
//! Every Swift error of these actions only went to the console: the window now gets it (and
//! shows it).

use std::time::Duration;

use pware_core::app_list::logical_size;
use pware_core::brew::{self, BrewError, Installed};

use crate::brew::{prefix, run, run_with_retry, BrewOutput};
use crate::searches::home;

type BrewResult<T> = Result<T, BrewError>;

fn failed(message: impl Into<String>) -> BrewError {
    BrewError::Failed { message: message.into().trim().to_string() }
}

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> BrewResult<T> + Send + 'static) -> BrewResult<T> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| failed(e.to_string()))?
}

fn brew(app: &tauri::AppHandle, arguments: &[&str]) -> BrewResult<BrewOutput> {
    run(Some(app), arguments).map_err(failed)
}

/// Whether Homebrew is here, and where.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrewStatus {
    installed: bool,
    prefix: String,
    running: bool,
}

#[tauri::command]
pub fn brew_status() -> BrewStatus {
    BrewStatus { installed: crate::brew::installed(), prefix: prefix().to_string(), running: crate::brew::is_running() }
}

/// The toolbar's Stop (`cancelOperation`).
#[tauri::command]
pub fn brew_cancel() {
    crate::brew::cancel();
}

/// The installed packages (`streamInstalledPackages`), formulae and casks.
#[derive(Debug, Clone, serde::Serialize)]
pub struct InstalledPackages {
    formulae: Vec<Installed>,
    casks: Vec<Installed>,
}

/// A line of the Homebrew page in the console.
pub(crate) fn say(text: &str) {
    crate::console::line(text, "Homebrew");
}

#[tauri::command]
pub async fn brew_installed() -> BrewResult<InstalledPackages> {
    blocking(|| {
        let prefix = prefix();
        say("Loading installed formulae...");
        let formulae: Vec<Installed> = brew::installed_names(prefix, false).iter().filter_map(|n| brew::installed_formula(prefix, n)).collect();
        say(&format!("Loaded {} formulae", formulae.len()));
        say("Loading installed casks...");
        let casks: Vec<Installed> = brew::installed_names(prefix, true).iter().filter_map(|n| brew::installed_cask(prefix, n)).collect();
        say(&format!("Loaded {} casks", casks.len()));
        Ok(InstalledPackages { formulae, casks })
    })
    .await
}

/// A tap, as its row shows it.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TapRow {
    name: String,
    is_official: bool,
    path: String,
}

#[tauri::command]
pub async fn brew_taps() -> BrewResult<Vec<TapRow>> {
    blocking(|| {
        Ok(brew::taps(prefix())
            .into_iter()
            .map(|name| TapRow { is_official: name.starts_with("homebrew/"), path: brew::tap_folder(prefix(), &name), name })
            .collect())
    })
    .await
}

/// "Add Tap".
#[tauri::command]
pub async fn brew_add_tap(app: tauri::AppHandle, name: String) -> BrewResult<()> {
    blocking(move || {
        let name = name.trim().to_string();
        if name.is_empty() || name.starts_with('-') {
            return Err(failed("invalid tap name"));
        }
        let output = brew(&app, &["tap", &name])?;
        if output.stderr.contains("Error") {
            return Err(failed(output.stderr));
        }
        Ok(())
    })
    .await
}

/// "Remove": `brew untap --force` (the packages of the tap stay installed).
#[tauri::command]
pub async fn brew_remove_tap(app: tauri::AppHandle, name: String) -> BrewResult<()> {
    blocking(move || {
        if name.starts_with('-') {
            return Err(failed("invalid tap name"));
        }
        let output = brew(&app, &["untap", "--force", &name])?;
        if !output.stderr.contains("Untapped") && output.stderr.contains("Error") {
            return Err(failed(output.stderr));
        }
        Ok(())
    })
    .await
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct TapPackages {
    formulae: Vec<String>,
    casks: Vec<String>,
}

/// "See Packages".
#[tauri::command]
pub async fn brew_tap_packages(name: String) -> BrewResult<TapPackages> {
    blocking(move || {
        let (formulae, casks) = brew::tap_packages(prefix(), &name);
        Ok(TapPackages { formulae, casks })
    })
    .await
}

fn check_name(name: &str) -> BrewResult<()> {
    if name.is_empty() || name.starts_with('-') || name.contains(char::is_whitespace) {
        return Err(failed("invalid package name"));
    }
    Ok(())
}

/// `installPackage`. The Swift app installed casks with `--no-quarantine`, which Homebrew 5
/// deprecated (https://workbrew.com/blog/homebrew-5-0-0): casks keep macOS's check of
/// downloaded apps.
#[tauri::command]
pub async fn brew_install(app: tauri::AppHandle, name: String, cask: bool, force: bool) -> BrewResult<()> {
    blocking(move || {
        check_name(&name)?;
        let mut arguments = vec!["install", if cask { "--cask" } else { "--formula" }];
        if force {
            arguments.push("--force");
        }
        arguments.push(&name);
        let output = run_with_retry(Some(&app), &arguments).map_err(failed)?;
        let all = format!("{}{}", output.stdout, output.stderr);
        if output.stderr.contains("Error:") && !all.contains("was successfully installed") {
            return Err(brew::app_already_exists(&output.stderr, &name)
                .or_else(|| brew::formula_conflict(&output.stderr, &name))
                .unwrap_or_else(|| failed(output.stderr)));
        }
        pware_helper::log(&format!("Homebrew: installed {name}"));
        Ok(())
    })
    .await
}

/// What an uninstall left to say: Homebrew's warnings (an app that did not quit, files it
/// could not move).
#[derive(Debug, Clone, serde::Serialize)]
pub struct Uninstalled {
    warnings: Vec<String>,
}

/// `HomebrewUninstaller.uninstallPackage`: `brew uninstall --force` (`--zap` for a cask), what
/// Homebrew could not move to the Trash moved by the app, then the cleanup.
pub fn uninstall(app: &tauri::AppHandle, name: &str, cask: bool, zap: bool, ignore_dependencies: bool) -> BrewResult<Uninstalled> {
    check_name(name)?;
    // A pinned formula is unpinned first: the user chose to remove it.
    if !cask && std::path::Path::new(prefix()).join("var/homebrew/pinned").join(name).exists() {
        let _ = brew(app, &["unpin", name]);
    }
    let mut arguments = vec!["uninstall", if cask { "--cask" } else { "--formula" }];
    if cask && zap {
        arguments.push("--zap");
    }
    // "Uninstall anyway" after a dependency conflict.
    if !cask && ignore_dependencies {
        arguments.push("--ignore-dependencies");
    }
    arguments.extend(["--force", name]);
    let output = run_with_retry(Some(app), &arguments).map_err(failed)?;
    if output.stderr.contains("Error") || output.stderr.contains("because it is required by") {
        return Err(brew::dependency_conflict(&output.stderr, name).unwrap_or_else(|| failed(output.stderr)));
    }
    let found = brew::warnings(&output.stderr);
    let home = home();
    let leftovers = brew::paths_brew_could_not_trash(&found, &home, &|p| std::fs::symlink_metadata(p).is_ok());
    let mut remaining = found.clone();
    if !leftovers.is_empty() {
        let done = crate::removal::remove(&leftovers, Some(&format!("Homebrew-{name}-leftovers")), &[], false);
        crate::ui_history::removed(app, &done);
        remaining = brew::without_could_not_trash(&found);
        let still: Vec<String> = leftovers.into_iter().filter(|p| std::fs::symlink_metadata(p).is_ok()).collect();
        if !still.is_empty() {
            remaining.push("Neither Homebrew nor PwareCleaner could move these to the Trash:".to_string());
            remaining.extend(still);
            if !crate::ui_files::has_full_disk_access() {
                remaining.push("macOS protects these folders: grant PwareCleaner Full Disk Access (System Settings > Privacy & Security), relaunch it, then remove them from Orphaned Files.".to_string());
            }
        }
    }
    pware_helper::log(&format!("Homebrew: uninstalled {name}"));
    let _ = cleanup(app);
    Ok(Uninstalled { warnings: remaining })
}

#[tauri::command]
pub async fn brew_uninstall(app: tauri::AppHandle, name: String, cask: bool, zap: bool, ignore_dependencies: bool) -> BrewResult<Uninstalled> {
    blocking(move || uninstall(&app, &name, cask, zap, ignore_dependencies)).await
}

/// Pin or Unpin a formula.
#[tauri::command]
pub async fn brew_pin(app: tauri::AppHandle, name: String, pin: bool) -> BrewResult<()> {
    blocking(move || {
        check_name(&name)?;
        let output = brew(&app, &[if pin { "pin" } else { "unpin" }, &name])?;
        if output.stderr.contains("Error") {
            return Err(failed(output.stderr));
        }
        Ok(())
    })
    .await
}

/// Upgrade one package, or all of them without a name.
#[tauri::command]
pub async fn brew_upgrade(app: tauri::AppHandle, name: Option<String>, cask: bool) -> BrewResult<()> {
    blocking(move || upgrade(&app, name, cask)).await
}

/// `upgradePackage` (also the Updates page's Homebrew updates). Homebrew is told the kind of
/// the package: with a formula and a cask of the same name, it takes the formula.
pub fn upgrade(app: &tauri::AppHandle, name: Option<String>, cask: bool) -> BrewResult<()> {
    {
        let app = app.clone();
        let mut arguments = vec!["upgrade"];
        if let Some(name) = &name {
            check_name(name)?;
            arguments.extend([if cask { "--cask" } else { "--formula" }, name]);
        }
        // A pinned formula is unpinned for its update, then pinned again at its new version
        // (the Swift app did so only when no confirmation alert was asked).
        let pinned = !cask && name.as_deref().is_some_and(crate::ui_brew_browse::is_pinned);
        if let (true, Some(name)) = (pinned, &name) {
            let _ = brew(&app, &["unpin", name]);
        }
        let output = run_with_retry(Some(&app), &arguments).map_err(failed);
        if let (true, Some(name)) = (pinned, &name) {
            let _ = brew(&app, &["pin", name]);
        }
        let output = output?;
        if output.stderr.contains("Error") {
            return Err(failed(output.stderr));
        }
        Ok(())
    }
}

/// `adoptCask`: an app installed by other means put under Homebrew
/// (`brew install --cask --adopt`, without `--no-quarantine`: see `brew_install`).
pub fn adopt(app: &tauri::AppHandle, token: &str) -> BrewResult<()> {
    check_name(token)?;
    let output = run_with_retry(Some(app), &["install", "--cask", "--adopt", token]).map_err(failed)?;
    let all = format!("{}{}", output.stdout, output.stderr);
    if output.stderr.contains("Error:") && !all.contains("was successfully installed") {
        return Err(brew::formula_conflict(&output.stderr, token).unwrap_or_else(|| failed(output.stderr)));
    }
    pware_helper::log(&format!("Homebrew: adopted {token}"));
    Ok(())
}

fn git(arguments: &[&str]) -> Option<crate::user_env::Output> {
    let mut command = std::process::Command::new(crate::user_env::which("git").unwrap_or_else(|| "/usr/bin/git".to_string()));
    command.arg("-C").arg(prefix()).args(arguments).env_clear().envs(crate::user_env::user_environment()).current_dir("/");
    crate::user_env::run(command, Duration::from_secs(15)).ok()
}

/// `getBrewVersion`: the tag of Homebrew's repository ("4.6.19"), else `brew -v`.
fn brew_version(app: &tauri::AppHandle) -> Option<String> {
    if let Some(output) = git(&["describe", "--tags", "--abbrev=0"]) {
        let tag = output.stdout.trim().to_string();
        if output.success && !tag.is_empty() {
            return Some(tag);
        }
    }
    let output = run(Some(app), &["-v"]).ok()?;
    let version = output.stdout.split_whitespace().nth(1)?.to_string();
    let numbers: String = version.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    Some(if numbers.matches('.').count() >= 2 { numbers.trim_end_matches('.').to_string() } else { version })
}

/// `getLatestBrewVersionFromGitHub`.
fn latest_brew_version() -> Option<String> {
    let mut command = std::process::Command::new("/usr/bin/curl");
    command.args(["-fsSL", "--max-time", "15", "-H", "Accept: application/vnd.github+json", "https://api.github.com/repos/Homebrew/brew/releases/latest"]);
    let output = crate::user_env::run(command, Duration::from_secs(20)).ok()?;
    let json: serde_json::Value = serde_json::from_str(&output.stdout).ok()?;
    json["tag_name"].as_str().map(str::to_string)
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionInfo {
    current: Option<String>,
    latest: Option<String>,
    update_available: bool,
}

/// `checkForBrewUpdate`.
#[tauri::command]
pub async fn brew_version_info(app: tauri::AppHandle) -> BrewResult<VersionInfo> {
    blocking(move || {
        say("Getting Homebrew version...");
        let current = brew_version(&app);
        if let Some(version) = &current {
            say(&format!("Homebrew version: {version}"));
        }
        say("Checking for Homebrew updates...");
        let latest = latest_brew_version();
        let update_available = matches!((&current, &latest), (Some(c), Some(l)) if brew::brew_update_available(c, l));
        match (&current, &latest) {
            (Some(c), Some(l)) if update_available => say(&format!("Update available: {c} → {l}")),
            (Some(c), _) => say(&format!("Homebrew is up to date ({c})")),
            _ => {}
        }
        Ok(VersionInfo { current, latest, update_available })
    })
    .await
}

/// "Update Homebrew" (`brew update -v`).
#[tauri::command]
pub async fn brew_update(app: tauri::AppHandle) -> BrewResult<()> {
    blocking(move || {
        let output = brew(&app, &["update", "-v"])?;
        if output.stderr.contains("Error") {
            return Err(failed(output.stderr));
        }
        Ok(())
    })
    .await
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Doctor {
    output: String,
    healthy: bool,
}

/// "Run Doctor": what `brew doctor` printed, and whether it found nothing.
#[tauri::command]
pub async fn brew_doctor(app: tauri::AppHandle) -> BrewResult<Doctor> {
    blocking(move || {
        let output = brew(&app, &["doctor"])?;
        let output = format!("{}{}", output.stdout, output.stderr);
        Ok(Doctor { healthy: brew::doctor_is_healthy(&output), output })
    })
    .await
}

/// The size of what the cleanup would move (`calculateCacheSize`).
#[tauri::command]
pub async fn brew_cleanup_size() -> BrewResult<i64> {
    blocking(|| Ok(brew::cleanup_items(&home()).iter().map(|p| logical_size(p)).sum())).await
}

/// `runCleanup`: caches and logs to the Trash in one folder, "BrewCleanup".
fn cleanup(app: &tauri::AppHandle) -> BrewResult<()> {
    let items = brew::cleanup_items(&home());
    if items.is_empty() {
        say("No files to clean");
        return Ok(());
    }
    say(&format!("Cleaning {} items...", items.len()));
    let done = crate::removal::remove(&items, Some("BrewCleanup"), &[], false);
    crate::ui_history::removed(app, &done);
    match done.error {
        Some(error) => Err(failed(error)),
        None => {
            say("Cleanup complete");
            Ok(())
        }
    }
}

/// "Run Cleanup" (`performFullCleanup`): the cleanup, then `brew autoremove` in the
/// background.
#[tauri::command]
pub async fn brew_cleanup(app: tauri::AppHandle) -> BrewResult<()> {
    blocking(move || {
        cleanup(&app)?;
        std::thread::spawn(move || {
            let _ = run(Some(&app), &["autoremove"]);
        });
        Ok(())
    })
    .await
}

/// Analytics on or off (`homebrew.analyticsdisabled` in Homebrew's git configuration).
#[tauri::command]
pub async fn brew_analytics() -> BrewResult<bool> {
    blocking(|| {
        say("Checking analytics status...");
        let enabled = brew::analytics_enabled(&git(&["config", "--get", "homebrew.analyticsdisabled"]).map(|o| o.stdout).unwrap_or_default());
        say(&format!("Analytics are {}", if enabled { "enabled" } else { "disabled" }));
        Ok(enabled)
    })
    .await
}

#[tauri::command]
pub async fn brew_set_analytics(enabled: bool) -> BrewResult<()> {
    blocking(move || {
        say(&format!("Setting analytics to {}...", if enabled { "enabled" } else { "disabled" }));
        let output = git(&["config", "--replace-all", "homebrew.analyticsdisabled", if enabled { "false" } else { "true" }]).ok_or_else(|| failed("git"))?;
        if !output.success {
            let error = format!("Failed to set analytics status: {}{}", output.stdout, output.stderr);
            say(&format!("Error: {error}"));
            return Err(failed(error));
        }
        say("Analytics status updated successfully");
        Ok(())
    })
    .await
}
