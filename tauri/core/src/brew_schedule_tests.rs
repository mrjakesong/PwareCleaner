// Tests of Tests/unit/HomebrewScheduleTests (a fake `brew` in a scratch folder stands for
// Homebrew: nothing is installed, updated or removed), and the cases Rust adds.

use super::*;

fn scratch(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("pware-brewschedule-{name}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn run(command: &str) -> bool {
    std::process::Command::new("/bin/sh").args(["-c", command]).status().is_ok_and(|s| s.success())
}

fn disabled(mut schedule: Schedule) -> Schedule {
    schedule.is_enabled = false;
    schedule
}

#[test]
fn the_log_is_in_the_users_logs_folder() {
    let log = log_path("/Users/someone", "PwareCleaner");
    assert!(!log.starts_with("/tmp/") && !log.starts_with("/private/tmp/"), "not in the shared /tmp folder");
    assert_eq!(log, "/Users/someone/Library/Logs/PwareCleaner/homebrew-autoupdate.log");
}

#[test]
fn the_command_runs_whatever_the_paths_hold() {
    let folder = scratch("run");
    // The prefix of Homebrew with a space and a quote: the Swift app wrote it bare.
    let brew_folder = folder.join("Home brew's");
    std::fs::create_dir_all(&brew_folder).unwrap();
    let fake_brew = brew_folder.join("brew");
    std::fs::write(&fake_brew, "#!/bin/sh\necho \"fake brew $*\"\n").unwrap();
    std::process::Command::new("/bin/chmod").arg("755").arg(&fake_brew).status().unwrap();

    let log = folder.join("Logs d'été & co/PwareCleaner/homebrew-autoupdate.log");
    let actions = Actions { update: true, upgrade: true, cleanup: false };
    let command = command(fake_brew.to_str().unwrap(), actions, log.to_str().unwrap());
    assert!(run(&command), "the command ends without error");
    let written = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(written.contains("fake brew update") && written.contains("fake brew upgrade --greedy"), "{written}");
    assert!(!written.contains("fake brew autoremove"), "the cleanup that was not chosen did not run");
    let mut leftovers: Vec<String> = std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    leftovers.sort();
    assert_eq!(leftovers, ["Home brew's", "Logs d'été & co"], "nothing is written beside the log");

    // The cleanup runs both commands.
    let cleanup = command_for_cleanup(fake_brew.to_str().unwrap(), log.to_str().unwrap());
    assert!(run(&cleanup));
    let written = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(written.contains("fake brew autoremove") && written.contains("fake brew cleanup --scrub --prune=all"), "{written}");
    assert!(!written.contains("fake brew update"), "the log is overwritten at each run");
    std::fs::remove_dir_all(&folder).unwrap();
}

fn command_for_cleanup(brew: &str, log: &str) -> String {
    command(brew, Actions { update: false, upgrade: false, cleanup: true }, log)
}

#[test]
fn the_actions_are_read_back_from_the_command() {
    for update in [false, true] {
        for upgrade in [false, true] {
            for cleanup in [false, true] {
                let actions = Actions { update, upgrade, cleanup };
                assert_eq!(actions_from_command(&command("/opt/homebrew/bin/brew", actions, "/Users/a/x.log")), actions);
            }
        }
    }
    // A command of the Swift app (bare path).
    let swift = "/bin/mkdir -p '/x'; { echo \"\"; OUTPUT=$(/opt/homebrew/bin/brew update 2>&1); OUTPUT=$(/opt/homebrew/bin/brew autoremove 2>&1; /opt/homebrew/bin/brew cleanup --scrub --prune=all 2>&1); } > '/x/y.log' 2>&1";
    assert_eq!(actions_from_command(swift), Actions { update: true, upgrade: false, cleanup: true });
    let log = "/Users/a/Library/Logs/PwareCleaner/homebrew-autoupdate.log";
    assert!(command_is_current(&command("/opt/homebrew/bin/brew", Actions::default(), log), log));
    assert!(!command_is_current("{ echo; } > /tmp/homebrew-autoupdate.log 2>&1", log));
}

#[test]
fn the_property_list_keeps_every_path_and_the_enabled_schedules() {
    let daily = Schedule::new(Frequency::Daily, None, None, 9, 5);
    let weekly = Schedule::new(Frequency::Weekly, Some(0), None, 21, 30);
    let monthly = Schedule::new(Frequency::Monthly, None, Some(28), 0, 0);
    let paused = disabled(Schedule::new(Frequency::Weekly, Some(3), None, 7, 45));
    let ask_pass = "/Users/someone/Apps & Co/<Test> \"q\"/PwareCleaner.app/Contents/Resources/askpass.sh";
    let brew_command = command(
        "/opt/homebrew/bin/brew",
        Actions { update: true, upgrade: false, cleanup: true },
        "/Users/someone/Library/Logs/PwareCleaner/x & y.log",
    );
    let xml = plist_xml("com.example.autoupdate", &brew_command, "/opt/homebrew/bin:/usr/bin:/bin", ask_pass, &[daily.clone(), weekly.clone(), paused, monthly.clone()]);

    let value = plist::Value::from_reader_xml(std::io::Cursor::new(&xml)).expect("the property list can be read back");
    let root = value.as_dictionary().unwrap();
    let environment = root["EnvironmentVariables"].as_dictionary().unwrap();
    assert_eq!(environment["SUDO_ASKPASS"].as_string(), Some(ask_pass), "the askpass path is kept exactly");
    assert_eq!(environment["PATH"].as_string(), Some("/opt/homebrew/bin:/usr/bin:/bin"));
    let arguments: Vec<&str> = root["ProgramArguments"].as_array().unwrap().iter().map(|v| v.as_string().unwrap()).collect();
    assert_eq!(arguments, ["/bin/sh", "-c", brew_command.as_str()], "the command is kept exactly");
    assert_eq!(root["Label"].as_string(), Some("com.example.autoupdate"));
    assert_eq!(root["RunAtLoad"].as_boolean(), Some(false), "the agent does not run when it is loaded");

    let intervals: Vec<Vec<(String, i64)>> = root["StartCalendarInterval"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            let mut entries: Vec<(String, i64)> = i.as_dictionary().unwrap().iter().map(|(k, v)| (k.clone(), v.as_signed_integer().unwrap())).collect();
            entries.sort();
            entries
        })
        .collect();
    let entry = |pairs: &[(&str, i64)]| -> Vec<(String, i64)> {
        let mut entries: Vec<(String, i64)> = pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect();
        entries.sort();
        entries
    };
    assert_eq!(
        intervals,
        [entry(&[("Hour", 9), ("Minute", 5)]), entry(&[("Weekday", 0), ("Hour", 21), ("Minute", 30)]), entry(&[("Day", 28), ("Hour", 0), ("Minute", 0)])],
        "launchd gets the enabled schedules: daily, weekly (0 = Sunday), monthly"
    );

    let read = read_plist(&xml).expect("read back");
    assert_eq!(read.command.as_deref(), Some(brew_command.as_str()));
    assert_eq!(read.ask_pass.as_deref(), Some(ask_pass));
    let frequencies: Vec<Frequency> = read.schedules.iter().map(|s| s.frequency).collect();
    assert_eq!(frequencies, [Frequency::Daily, Frequency::Weekly, Frequency::Monthly]);
    assert_eq!(read.schedules.iter().map(|s| s.hour).collect::<Vec<_>>(), [9, 21, 0]);
    assert_eq!(read.schedules[1].weekday, Some(0));
    assert_eq!(read.schedules[2].day_of_month, Some(28));
    assert!(read.schedules.iter().all(|s| s.is_enabled));
    assert!(read_plist(b"not a property list").is_none());
}

#[test]
fn a_disabled_schedule_comes_back_after_a_launch() {
    let daily = Schedule::new(Frequency::Daily, None, None, 9, 5);
    let weekly = Schedule::new(Frequency::Weekly, Some(0), None, 21, 30);
    let monthly = Schedule::new(Frequency::Monthly, None, Some(28), 0, 0);
    let paused = disabled(Schedule::new(Frequency::Weekly, Some(3), None, 7, 45));
    let saved = vec![daily.clone(), paused.clone(), weekly.clone()];
    let in_plist = read_plist(&plist_xml("l", "c", "p", "a", &[weekly.clone(), daily.clone()])).unwrap().schedules;

    let after_launch = restored_schedules(&in_plist, &saved);
    assert_eq!(after_launch, saved, "the saved schedules come back in their order, the disabled one included");
    assert_eq!(restored_schedules(&[], std::slice::from_ref(&paused)), std::slice::from_ref(&paused), "every schedule disabled (no property list)");
    let changed_outside = restored_schedules(std::slice::from_ref(&monthly), &saved);
    assert_eq!(changed_outside, [monthly, paused], "a property list changed outside the app wins, the disabled ones are kept");
}

#[test]
fn the_saved_schedules_of_the_swift_app_are_read() {
    // As Swift's JSONEncoder writes [ScheduleOccurrence] (nil optionals left out).
    let json = br#"[{"id":"0F6C3C1E-8B7A-4D2B-9C55-3A1E2F4B5C6D","frequency":"Weekly","weekday":3,"hour":7,"minute":45,"isEnabled":false},
                    {"id":"A1B2C3D4-0000-4000-8000-000000000001","frequency":"Daily","hour":9,"minute":5,"isEnabled":true}]"#;
    let schedules = decode_schedules(json);
    assert_eq!(schedules.len(), 2);
    assert_eq!(schedules[0].frequency, Frequency::Weekly);
    assert_eq!(schedules[0].weekday, Some(3));
    assert!(!schedules[0].is_enabled);
    assert_eq!(schedules[1].day_of_month, None);
    let written = serde_json::to_string(&schedules[1]).unwrap();
    assert!(!written.contains("weekday") && !written.contains("dayOfMonth"), "{written}");
    assert_eq!(decode_schedules(&serde_json::to_vec(&schedules).unwrap()), schedules);
    assert!(decode_schedules(b"").is_empty(), "nothing saved yet");
    let new = Schedule::new(Frequency::Monthly, None, None, 1, 2);
    assert_eq!(new.id, new.id.to_uppercase());
    assert_eq!((new.weekday, new.day_of_month), (None, Some(1)));
}
