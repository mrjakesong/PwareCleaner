//! The scheduled Homebrew update (port of Logic/Brew/HomebrewAutoUpdateScript.swift and of the
//! pure parts of HomebrewAutoUpdateManager.swift): the schedules, the shell command that the
//! launchd agent runs, its property list, and the schedules read back from it.
//!
//! Differences with the Swift app:
//! - the path of `brew` is quoted in the command like every other path (the Swift app wrote it
//!   bare, so a Homebrew prefix with a space broke every scheduled run);
//! - the chosen actions are read back from the section titles of the command, which do not
//!   depend on how the path of `brew` is written (`"brew update"` is still recognised, for a
//!   property list written by the Swift app).

use serde::{Deserialize, Serialize};

/// `ScheduleFrequency`: the raw values are those of the Swift app's saved JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Frequency {
    Daily,
    Weekly,
    Monthly,
}

/// `ScheduleOccurrence`, with the field names of the Swift app's saved JSON (the optional
/// fields are left out when empty, as Swift's `JSONEncoder` does).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub id: String,
    pub frequency: Frequency,
    /// 0 = Sunday … 6 = Saturday (weekly).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weekday: Option<u32>,
    /// 1 to 28 (monthly).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day_of_month: Option<u32>,
    pub hour: u32,
    pub minute: u32,
    pub is_enabled: bool,
}

impl Schedule {
    /// A schedule with a new identifier (written in capitals, as Swift's `UUID` encodes it).
    pub fn new(frequency: Frequency, weekday: Option<u32>, day_of_month: Option<u32>, hour: u32, minute: u32) -> Self {
        Schedule {
            id: uuid::Uuid::new_v4().to_string().to_uppercase(),
            frequency,
            weekday: (frequency == Frequency::Weekly).then_some(weekday.unwrap_or(0)),
            day_of_month: (frequency == Frequency::Monthly).then_some(day_of_month.unwrap_or(1)),
            hour,
            minute,
            is_enabled: true,
        }
    }
}

/// The global actions of the schedules (`runUpdate`, `runUpgrade`, `runCleanup`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Actions {
    pub update: bool,
    pub upgrade: bool,
    pub cleanup: bool,
}

impl Default for Actions {
    /// The Swift app's defaults.
    fn default() -> Self {
        Actions { update: true, upgrade: true, cleanup: false }
    }
}

/// Where the scheduled run writes its log: in the user's own Logs folder (never in the shared
/// /tmp, where another account could create the file first or put a link there).
pub fn log_path(home: &str, app_folder: &str) -> String {
    format!("{}/Library/Logs/{app_folder}/homebrew-autoupdate.log", home.trim_end_matches('/'))
}

/// `text` as one word for /bin/sh, whatever it holds (spaces, accents, ', &, $…).
pub fn shell_quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

const UPDATE_TITLE: &str = "[ Updating Homebrew ]";
const UPGRADE_TITLE: &str = "[ Upgrading Packages ]";
const CLEANUP_TITLE: &str = "[ Cleaning Up ]";

/// The command given to `/bin/sh -c`: the chosen brew commands, their output in the log (its
/// folder created first: it may have been deleted since the schedule was saved).
pub fn command(brew_path: &str, actions: Actions, log_path: &str) -> String {
    let brew = shell_quoted(brew_path);
    let mut lines: Vec<String> = vec![
        "echo \"\"".into(),
        "echo \"================================\"".into(),
        "echo \"Homebrew Auto-Update - $(date)\"".into(),
        "echo \"================================\"".into(),
        "echo \"\"".into(),
    ];
    let mut section = |title: &str, output: String| {
        lines.push(format!("echo \"{title}\""));
        lines.push(format!("OUTPUT=$({output})"));
        lines.push("if [ -z \"$OUTPUT\" ]; then echo \"No action needed\"; else echo \"$OUTPUT\"; fi".into());
        lines.push("echo \"\"".into());
    };
    if actions.update {
        section(UPDATE_TITLE, format!("{brew} update 2>&1"));
    }
    if actions.upgrade {
        section(UPGRADE_TITLE, format!("{brew} upgrade --greedy 2>&1"));
    }
    if actions.cleanup {
        section(CLEANUP_TITLE, format!("{brew} autoremove 2>&1; {brew} cleanup --scrub --prune=all 2>&1"));
    }
    lines.push("echo \"================================\"".into());
    lines.push("echo \"Completed at $(date)\"".into());
    lines.push("echo \"================================\"".into());
    let folder = log_path.rsplit_once('/').map_or("/", |(folder, _)| if folder.is_empty() { "/" } else { folder });
    format!("/bin/mkdir -p {}; {{ {}; }} > {} 2>&1", shell_quoted(folder), lines.join("; "), shell_quoted(log_path))
}

/// The actions of a command written by this app or by the Swift app (`schedulesInPlist`).
pub fn actions_from_command(command: &str) -> Actions {
    Actions {
        update: command.contains(UPDATE_TITLE) || command.contains("brew update"),
        upgrade: command.contains(UPGRADE_TITLE) || command.contains("brew upgrade"),
        cleanup: command.contains(CLEANUP_TITLE) || command.contains("brew autoremove") || command.contains("brew cleanup"),
    }
}

/// Whether the command writes its log at `log_path` (`plistIsCurrent`).
pub fn command_is_current(command: &str, log_path: &str) -> bool {
    command.contains(&shell_quoted(log_path))
}

/// One `StartCalendarInterval` entry, in the order launchd's manual gives the keys.
pub type Interval = Vec<(&'static str, i64)>;

/// `StartCalendarInterval` of the enabled schedules: Hour and Minute every day, with Weekday
/// (0 = Sunday) every week, with Day (1-28) every month.
pub fn calendar_intervals(schedules: &[Schedule]) -> Vec<Interval> {
    schedules
        .iter()
        .filter(|s| s.is_enabled)
        .map(|s| {
            let mut interval: Interval = Vec::new();
            match s.frequency {
                Frequency::Daily => {}
                Frequency::Weekly => interval.push(("Weekday", i64::from(s.weekday.unwrap_or(0)))),
                Frequency::Monthly => interval.push(("Day", i64::from(s.day_of_month.unwrap_or(1)))),
            }
            interval.push(("Hour", i64::from(s.hour)));
            interval.push(("Minute", i64::from(s.minute)));
            interval
        })
        .collect()
}

/// The agent's property list: the command, its environment and when it runs (the enabled
/// schedules only). Built by the plist crate, so the paths are written as they are, whatever
/// they hold ("&", "<", quotes).
pub fn plist_xml(label: &str, command: &str, path: &str, ask_pass_path: &str, schedules: &[Schedule]) -> Vec<u8> {
    use plist::{Dictionary, Value};
    let mut environment = Dictionary::new();
    environment.insert("PATH".into(), Value::String(path.into()));
    environment.insert("SUDO_ASKPASS".into(), Value::String(ask_pass_path.into()));
    let intervals = calendar_intervals(schedules)
        .into_iter()
        .map(|interval| Value::Dictionary(interval.into_iter().map(|(key, value)| (key.to_string(), Value::Integer(value.into()))).collect()))
        .collect();
    let mut root = Dictionary::new();
    root.insert("Label".into(), Value::String(label.into()));
    root.insert(
        "ProgramArguments".into(),
        Value::Array(vec![Value::String("/bin/sh".into()), Value::String("-c".into()), Value::String(command.into())]),
    );
    root.insert("EnvironmentVariables".into(), Value::Dictionary(environment));
    root.insert("RunAtLoad".into(), Value::Boolean(false));
    root.insert("StartCalendarInterval".into(), Value::Array(intervals));
    let mut xml = Vec::new();
    // Writing to memory cannot fail.
    let _ = Value::Dictionary(root).to_writer_xml(&mut xml);
    xml
}

/// What the agent's property list holds for the app: its schedules and actions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentPlist {
    pub schedules: Vec<Schedule>,
    /// None when the property list has no command (the actions then come from the settings).
    pub command: Option<String>,
    /// SUDO_ASKPASS: the app's askpass.sh when the agent was written.
    pub ask_pass: Option<String>,
}

/// Reads the agent's property list (`schedulesInPlist`); None when it cannot be read.
pub fn read_plist(data: &[u8]) -> Option<AgentPlist> {
    let value = plist::Value::from_reader(std::io::Cursor::new(data)).ok()?;
    let root = value.as_dictionary()?;
    let intervals: Vec<Vec<(String, i64)>> = root
        .get("StartCalendarInterval")
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_dictionary())
                .map(|dict| dict.iter().filter_map(|(k, v)| v.as_signed_integer().map(|n| (k.clone(), n))).collect())
                .collect()
        })
        .unwrap_or_default();
    let command = root
        .get("ProgramArguments")
        .and_then(|v| v.as_array())
        .and_then(|arguments| arguments.get(2))
        .and_then(|v| v.as_string())
        .map(str::to_string);
    let ask_pass = root
        .get("EnvironmentVariables")
        .and_then(|v| v.as_dictionary())
        .and_then(|environment| environment.get("SUDO_ASKPASS"))
        .and_then(|v| v.as_string())
        .map(str::to_string);
    Some(AgentPlist { schedules: schedules_from_intervals(&intervals), command, ask_pass })
}

/// The schedules written in a `StartCalendarInterval` (an entry without Hour or Minute, or
/// with a value launchd cannot hold, is left out).
pub fn schedules_from_intervals(intervals: &[Vec<(String, i64)>]) -> Vec<Schedule> {
    intervals
        .iter()
        .filter_map(|interval| {
            let get = |key: &str| interval.iter().find(|(k, _)| k == key).and_then(|(_, v)| u32::try_from(*v).ok());
            let (hour, minute) = (get("Hour")?, get("Minute")?);
            Some(if let Some(day) = get("Day") {
                Schedule::new(Frequency::Monthly, None, Some(day), hour, minute)
            } else if let Some(weekday) = get("Weekday") {
                Schedule::new(Frequency::Weekly, Some(weekday), None, hour, minute)
            } else {
                Schedule::new(Frequency::Daily, None, None, hour, minute)
            })
        })
        .collect()
}

/// The schedules shown after a launch: those of the property list (`loaded`), and those
/// saved in the settings at the last change (`saved`). launchd only gets the enabled ones: the
/// saved list is shown when its enabled schedules are those of the property list (same times,
/// in any order); if the property list was changed outside the app, its schedules are shown,
/// followed by the saved disabled ones.
pub fn restored_schedules(loaded: &[Schedule], saved: &[Schedule]) -> Vec<Schedule> {
    fn times(schedules: &[Schedule]) -> Vec<String> {
        let mut list: Vec<String> = calendar_intervals(schedules)
            .into_iter()
            .map(|mut interval| {
                interval.sort_by_key(|(key, _)| *key);
                interval.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(",")
            })
            .collect();
        list.sort();
        list
    }
    if times(saved) == times(loaded) {
        return saved.to_vec();
    }
    loaded.iter().cloned().chain(saved.iter().filter(|s| !s.is_enabled).cloned()).collect()
}

/// The saved schedules (`settings.brew.autoUpdatePreservedSchedules`, Data holding JSON):
/// empty when unreadable, as in Swift.
pub fn decode_schedules(json: &[u8]) -> Vec<Schedule> {
    serde_json::from_slice(json).unwrap_or_default()
}

#[cfg(test)]
#[path = "brew_schedule_tests.rs"]
mod tests;
