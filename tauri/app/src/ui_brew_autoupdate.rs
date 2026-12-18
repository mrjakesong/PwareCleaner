//! The Auto Update section of the Homebrew page (port of Logic/Brew/HomebrewAutoUpdateManager.swift):
//! a launchd agent of the user, ~/Library/LaunchAgents/com.mrjakesong.PwareCleaner.homebrew-autoupdate.plist,
//! runs the chosen brew commands at the enabled schedules. The command, the property list and
//! the schedules read back are in pware_core::brew_schedule.
//!
//!
//! Differences with the Swift app:
//! - with no agent loaded, launchd is not asked to remove it (`bootout` then failed, and deleting
//!   the last schedule showed an error);
//! - the agent is written again when it no longer matches this copy of the app (askpass.sh of an
//!   app that was moved since, another Homebrew path), not only when its log was in /tmp;
//! - the chosen actions are kept in the settings, so they survive the switch turned off (the
//!   Swift app only read them back from the agent, deleted when the switch is turned off);
//! - with an agent in place but the switch saved as off (settings reset), the switch shows on:
//!   the agent runs, the Swift app said "Disabled";
//! - a save writes the saved schedules only: the Swift app also wrote the changes not yet
//!   saved of the other rows, and the schedules just added (the window sends the right list).

use std::time::Duration;

use pware_core::brew_schedule::{self, Actions, Schedule};
use pware_core::orphaned_services::is_already_gone;
use serde_json::Value;

use crate::prefs;
use crate::searches::home;

const ENABLED_KEY: &str = "settings.brew.autoUpdateEnabled";
const SAVED_KEY: &str = "settings.brew.autoUpdatePreservedSchedules";
/// This app only: the actions, as `{"update": true, "upgrade": true, "cleanup": false}`.
const ACTIONS_KEY: &str = "settings.brew.autoUpdateActions";

fn label() -> String {
    format!("{}.homebrew-autoupdate", crate::services::OWN_IDENTIFIER)
}

fn plist_path() -> String {
    format!("{}/Library/LaunchAgents/{}.plist", home(), label())
}

fn log_path() -> String {
    brew_schedule::log_path(&home(), "PwareCleaner")
}

fn target() -> String {
    format!("gui/{}/{}", unsafe { libc::getuid() }, label())
}

/// /bin/launchctl as the user, without a shell: success and the output (errors included).
fn launchctl(arguments: &[&str]) -> (bool, String) {
    match std::process::Command::new("/bin/launchctl").args(arguments).output() {
        Ok(output) => (output.status.success(), format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr))),
        Err(error) => (false, error.to_string()),
    }
}

/// `checkAgentStatus`: launchd knows the agent.
fn agent_loaded() -> bool {
    launchctl(&["print", &target()]).0
}

/// An error, with the text of the Swift app (translated by the window).
#[derive(Debug, Clone, serde::Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AutoUpdateError {
    /// "Invalid plist format: %@"
    InvalidFormat { detail: String },
    /// "Failed to write plist file to LaunchAgents directory" (and why)
    FileWriteFailed { detail: String },
    /// "Failed to register LaunchAgent: %@"
    RegistrationFailed { detail: String },
    /// "Could not read log file"
    LogUnreadable,
}

type AutoUpdateResult<T> = Result<T, AutoUpdateError>;

fn write_failed(error: impl ToString) -> AutoUpdateError {
    AutoUpdateError::FileWriteFailed { detail: error.to_string() }
}

/// `unregisterAgent`: only when launchd has it.
pub(crate) fn unregister() -> AutoUpdateResult<()> {
    if !agent_loaded() {
        return Ok(());
    }
    let (ok, output) = launchctl(&["bootout", &target()]);
    if ok || is_already_gone(&output) {
        Ok(())
    } else {
        Err(AutoUpdateError::RegistrationFailed { detail: output.trim().to_string() })
    }
}

fn remove_plist() -> AutoUpdateResult<()> {
    match std::fs::remove_file(plist_path()) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(write_failed(error)),
        _ => Ok(()),
    }
}

fn saved_schedules() -> Vec<Schedule> {
    match prefs::get(SAVED_KEY) {
        Some(Value::Array(bytes)) => brew_schedule::decode_schedules(&bytes.iter().filter_map(|b| b.as_u64().map(|b| b as u8)).collect::<Vec<_>>()),
        _ => Vec::new(),
    }
}

fn save_schedules(schedules: &[Schedule]) -> AutoUpdateResult<()> {
    prefs::set_data(SAVED_KEY, serde_json::to_vec(schedules).unwrap_or_default()).map_err(write_failed)
}

fn saved_actions() -> Option<Actions> {
    prefs::get(ACTIONS_KEY).and_then(|value| serde_json::from_value(value).ok())
}

fn save_actions(actions: Actions) -> AutoUpdateResult<()> {
    prefs::set(ACTIONS_KEY, &serde_json::to_value(actions).unwrap_or_default()).map_err(write_failed)
}

fn is_enabled() -> bool {
    matches!(prefs::get(ENABLED_KEY), Some(Value::Bool(true)))
}

fn set_enabled(enabled: bool) -> AutoUpdateResult<()> {
    prefs::set(ENABLED_KEY, &Value::Bool(enabled)).map_err(write_failed)
}

fn read_agent() -> Option<brew_schedule::AgentPlist> {
    std::fs::read(plist_path()).ok().and_then(|data| brew_schedule::read_plist(&data))
}

fn ask_pass() -> String {
    crate::brew::askpass_path().unwrap_or_default()
}

/// The command and property list for this copy of the app.
fn agent_command(actions: Actions) -> String {
    brew_schedule::command(&crate::brew::brew_path(), actions, &log_path())
}

/// Whether the agent's property list is the one this copy of the app writes (its log, its
/// askpass.sh, its brew): otherwise it is written again.
fn agent_is_current(agent: &brew_schedule::AgentPlist) -> bool {
    let Some(command) = agent.command.as_deref() else { return false };
    command == agent_command(brew_schedule::actions_from_command(command)) && agent.ask_pass.as_deref() == Some(ask_pass().as_str())
}

/// `applySchedule`: the enabled schedules given to launchd (agent written and loaded), or no
/// agent when none is enabled. The whole list is saved, so that a disabled schedule is still
/// there after a relaunch.
fn apply(schedules: &[Schedule], actions: Actions) -> AutoUpdateResult<()> {
    save_actions(actions)?;
    if !is_enabled() {
        return Ok(());
    }
    save_schedules(schedules)?;
    if !schedules.iter().any(|s| s.is_enabled) {
        unregister()?;
        return remove_plist();
    }
    let prefix = crate::brew::prefix();
    let xml = brew_schedule::plist_xml(
        &label(),
        &agent_command(actions),
        &format!("{prefix}/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin"),
        &ask_pass(),
        schedules,
    );
    if brew_schedule::read_plist(&xml).is_none() {
        return Err(AutoUpdateError::InvalidFormat { detail: String::from_utf8_lossy(&xml).into_owned() });
    }
    let path = plist_path();
    if let Some(folder) = std::path::Path::new(&path).parent() {
        std::fs::create_dir_all(folder).map_err(write_failed)?;
    }
    std::fs::write(&path, &xml).map_err(write_failed)?;
    let _ = unregister();
    // launchd can refuse a bootstrap that follows a bootout too closely ("Input/output
    // error"): tried again twice.
    let domain = format!("gui/{}", unsafe { libc::getuid() });
    let mut last = String::new();
    for attempt in 0..3 {
        if attempt > 0 {
            std::thread::sleep(Duration::from_millis(400));
        }
        let (ok, output) = launchctl(&["bootstrap", &domain, &path]);
        if ok {
            return Ok(());
        }
        last = output;
    }
    pware_helper::log(&format!("Homebrew auto update: bootstrap failed: {}", last.trim()));
    Err(AutoUpdateError::RegistrationFailed { detail: last.trim().to_string() })
}

/// What the section shows.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoUpdateState {
    enabled: bool,
    schedules: Vec<Schedule>,
    actions: Actions,
    agent_loaded: bool,
    log_exists: bool,
}

/// `loadSchedule` with `checkAgentStatus` and `checkLogFiles`.
fn state() -> AutoUpdateState {
    let saved = saved_schedules();
    let agent = read_agent();
    let loaded = agent.as_ref().map(|a| a.schedules.clone()).unwrap_or_default();
    let mut enabled = is_enabled();
    if !enabled && !loaded.is_empty() {
        // The agent is there and runs: the switch says so (settings reset since).
        enabled = set_enabled(true).is_ok();
    }
    // With no property list at all (deleted, or this copy of the app has another identifier),
    // the saved schedules are the ones to give back to launchd.
    let mut schedules = match (&agent, enabled) {
        (None, true) => saved.clone(),
        (Some(_), true) => brew_schedule::restored_schedules(&loaded, &saved),
        (_, false) => loaded,
    };
    if !enabled && schedules.is_empty() {
        schedules = saved;
    }
    let actions = agent
        .as_ref()
        .and_then(|a| a.command.as_deref())
        .map(brew_schedule::actions_from_command)
        .or_else(saved_actions)
        .unwrap_or_default();
    AutoUpdateState { enabled, schedules, actions, agent_loaded: agent_loaded(), log_exists: std::path::Path::new(&log_path()).is_file() }
}

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> AutoUpdateResult<T> + Send + 'static) -> AutoUpdateResult<T> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| AutoUpdateError::RegistrationFailed { detail: e.to_string() })?
}

/// At launch: with the switch on and an enabled schedule, the agent is given back to launchd
/// when it is missing or written for another copy of the app, without waiting for the Homebrew
/// page to be opened.
pub fn restore_at_launch() {
    if crate::brew::installed() {
        reapply_if_needed(&state());
    }
}

/// Gives the agent back to launchd when the switch is on with an enabled schedule and the agent
/// is missing or not this copy's: whether it was tried.
fn reapply_if_needed(current: &AutoUpdateState) -> bool {
    let needed = current.enabled && current.schedules.iter().any(|s| s.is_enabled) && (!current.agent_loaded || !read_agent().is_some_and(|a| agent_is_current(&a)));
    if needed {
        if let Err(error) = apply(&current.schedules, current.actions) {
            pware_helper::log(&format!("Homebrew auto update: the agent could not be registered at launch: {error:?}"));
        }
    }
    needed
}

/// The section's state; the agent is loaded again, or written again for this copy of the app,
/// when the switch is on with an enabled schedule (the Swift manager did so at its start).
#[tauri::command]
pub async fn brew_autoupdate_state() -> AutoUpdateResult<AutoUpdateState> {
    blocking(|| {
        let current = state();
        Ok(if reapply_if_needed(&current) { state() } else { current })
    })
    .await
}

/// The switch (`toggleEnabled`). On: the saved schedules come back and are applied. Off: the
/// schedules (`schedules`, the saved ones of the window) are kept, the agent is removed.
#[tauri::command]
pub async fn brew_autoupdate_set_enabled(enabled: bool, schedules: Vec<Schedule>, actions: Actions) -> AutoUpdateResult<AutoUpdateState> {
    blocking(move || {
        if enabled {
            set_enabled(true)?;
            let saved = saved_schedules();
            let list = if saved.is_empty() { schedules } else { saved };
            if list.iter().any(|s| s.is_enabled) {
                apply(&list, actions)?;
            } else {
                save_actions(actions)?;
            }
        } else {
            set_enabled(false)?;
            save_schedules(&schedules)?;
            save_actions(actions)?;
            let _ = unregister();
            remove_plist()?;
        }
        Ok(state())
    })
    .await
}

/// A save, a deletion, a schedule's switch or an action changed (`applySchedule`): `schedules`
/// is the saved list. Gives back whether launchd has the agent, and the log.
#[tauri::command]
pub async fn brew_autoupdate_apply(schedules: Vec<Schedule>, actions: Actions) -> AutoUpdateResult<AutoUpdateState> {
    blocking(move || {
        let result = apply(&schedules, actions);
        let mut current = state();
        // The window keeps its rows (and their order); the state only tells the agent.
        current.schedules = schedules;
        result.map(|()| current)
    })
    .await
}

/// The log of the last scheduled run (View Log).
#[tauri::command]
pub async fn brew_autoupdate_log() -> AutoUpdateResult<String> {
    blocking(|| std::fs::read(log_path()).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).map_err(|_| AutoUpdateError::LogUnreadable)).await
}

/// Whether this Mac shows hours from 1 to 12 with AM/PM (`usesTwelveHourClock`): the region and
/// the "24-hour time" setting, as macOS gives them.
#[tauri::command]
pub fn uses_twelve_hour_clock() -> bool {
    use objc2_foundation::{NSDateFormatter, NSLocale, NSString};
    let locale = NSLocale::currentLocale();
    let pattern = NSDateFormatter::dateFormatFromTemplate_options_locale(&NSString::from_str("j"), 0, Some(&locale))
        .map(|p| p.to_string())
        .unwrap_or_else(|| "HH".to_string());
    pware_core::clock::pattern_uses_twelve_hour_clock(&pattern)
}
