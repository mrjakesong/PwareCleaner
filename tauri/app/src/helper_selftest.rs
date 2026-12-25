//! `--test helper`: every operation of the root helper, tried on the real Mac without
//! touching anything of the user's. A scratch folder in the build cache holds the items;
//! one goes to the Trash and back, a fake app is thinned, and requests the helper must
//! refuse are sent. Everything made is removed at the end, whatever the outcome.
//!
//! `--test sentinel`: Sentinel shows an app put in the Trash, and not while the app has
//! stopped it (with the helper registered, to put the fake apps back).

use pware_helper::protocol::*;
use serde_json::{json, Value};

use crate::services::mac::{helper_request, move_items, post_notification};

/// A request to send, filled in place.
type Fill<'a> = Box<dyn FnOnce(&pware_xpc::Message) + Send + 'a>;

struct Report {
    checks: Vec<Value>,
    passed: bool,
}

impl Report {
    fn check(&mut self, name: &str, ok: bool, detail: impl Into<String>) {
        self.passed &= ok;
        self.checks.push(json!({ "check": name, "ok": ok, "detail": detail.into() }));
    }
}

fn exists(path: &str) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

/// Removes the folder of a test. macOS registers the apps it sees: a fake one would stay in the
/// list of the installed apps (LaunchServices) after its folder is gone.
fn remove_scratch(scratch: &str) -> std::io::Result<()> {
    const LSREGISTER: &str =
        "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";
    let apps = std::fs::read_dir(scratch)?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "app"));
    for app in apps {
        // It fails for an app that is not registered, which is what is wanted.
        let _ = std::process::Command::new(LSREGISTER).arg("-u").arg(app).output();
    }
    std::fs::remove_dir_all(scratch)
}

/// Runs a command of the command line without its texts: `--test` prints its report, alone.
fn quietly(command: &[String]) -> i32 {
    use std::io::Write;
    let _ = std::io::stdout().flush();
    unsafe {
        let kept = [1, 2].map(|fd| (fd, libc::dup(fd)));
        let null = libc::open(c"/dev/null".as_ptr(), libc::O_WRONLY);
        for (fd, copy) in kept {
            if null >= 0 && copy >= 0 {
                libc::dup2(null, fd);
            }
        }
        let code = crate::cli::run(command);
        let _ = std::io::stdout().flush();
        for (fd, copy) in kept {
            if copy >= 0 {
                libc::dup2(copy, fd);
                libc::close(copy);
            }
        }
        if null >= 0 {
            libc::close(null);
        }
        code
    }
}

/// A fake universal binary: an Intel slice of 96 bytes, then a slice for this Mac of 64.
fn fat_binary() -> (Vec<u8>, Vec<u8>) {
    let native: u32 = if cfg!(target_arch = "aarch64") { 0x0100_000C } else { 0x0100_0007 };
    let other: u32 = if native == 0x0100_000C { 0x0100_0007 } else { 0x0100_000C };
    let slice = |filler: u8, len: usize| {
        let mut b = vec![0xcf, 0xfa, 0xed, 0xfe];
        b.resize(len, filler);
        b
    };
    let (other_slice, native_slice) = (slice(0xBB, 96), slice(0xAA, 64));
    let mut bytes = Vec::new();
    bytes.extend(0xcafe_babe_u32.to_be_bytes());
    bytes.extend(2u32.to_be_bytes());
    let first = 8 + 2 * 20;
    for (cpu, offset, size) in [(other, first, 96u32), (native, first + 96, 64)] {
        for v in [cpu, 0, offset, size, 0] {
            bytes.extend(v.to_be_bytes());
        }
    }
    bytes.extend(&other_slice);
    bytes.extend(&native_slice);
    (bytes, native_slice)
}

fn refused(reply: Result<pware_xpc::Message, String>) -> (bool, String) {
    match reply {
        Ok(_) => (false, "accepted".into()),
        Err(error) => (true, error),
    }
}

pub fn run() -> Value {
    let mut report = Report { checks: Vec::new(), passed: true };
    let home = std::env::var("HOME").unwrap_or_default();
    let id = std::process::id();
    let scratch = format!("{home}/Library/Caches/PwareCleaner-build/helper-selftest-{id}");
    let trash_folder = format!("{home}/.Trash/PwareCleaner-selftest-{id}");
    if let Err(error) = std::fs::create_dir_all(&scratch) {
        report.check("scratch folder", false, error.to_string());
        return json!({ "passed": false, "checks": report.checks });
    }

    match crate::services::mac::whoami() {
        Ok(who) => {
            let value = json!(who);
            report.check("whoami: the helper runs as root", value["euid"] == 0, value.to_string());
        }
        Err(error) => report.check("whoami", false, error),
    }

    match helper_request(|r| r.set_string(OP, LIST_SYSTEM_SERVICES)) {
        Ok(reply) => {
            let output = reply.string("output").unwrap_or_default();
            report.check("launchctl list as root", output.lines().count() > 1, format!("{} lines", output.lines().count()));
        }
        Err(error) => report.check("launchctl list as root", false, error),
    }

    // An item to the Trash and back.
    let item = format!("{scratch}/item.txt");
    let trashed = format!("{trash_folder}/item.txt");
    let _ = std::fs::write(&item, "PwareCleaner helper self-test");
    let moved = move_items(std::slice::from_ref(&item), std::slice::from_ref(&trashed), Some(&trash_folder), None);
    report.check("move to the Trash, folder created", moved.is_ok() && !exists(&item), format!("{moved:?}"));

    let elsewhere = format!("{scratch}/elsewhere.txt");
    let (ok, detail) = refused(move_items(std::slice::from_ref(&trashed), std::slice::from_ref(&elsewhere), None, None).map(|_| pware_xpc::Message::new()));
    report.check("refused: out of the Trash to another place", ok && !exists(&elsewhere), detail);

    let back = move_items(std::slice::from_ref(&trashed), std::slice::from_ref(&item), None, Some(&trash_folder));
    let content = std::fs::read_to_string(&item).unwrap_or_default();
    report.check(
        "back where it came from, Trash folder removed",
        back.is_ok() && content == "PwareCleaner helper self-test",
        format!("{back:?}"),
    );

    // The command line link as it is before the refused requests (it may be installed):
    // they must leave it as it was, not point it elsewhere.
    let cli_link_before = std::fs::read_link(CLI_LINK).ok();
    // Requests the helper must refuse.
    let refusals: Vec<(&str, Fill)> = vec![
        ("a system file to the Trash", Box::new(|r: &pware_xpc::Message| {
            r.set_string(OP, MOVE_ITEMS);
            r.set_strings("sources", &["/private/etc/hosts".into()]);
            r.set_strings("destinations", &[format!("{home}/.Trash/hosts")]);
        })),
        ("a folder shared by every app to the Trash", Box::new(|r: &pware_xpc::Message| {
            r.set_string(OP, MOVE_ITEMS);
            r.set_strings("sources", &["/Library/LaunchDaemons".into()]);
            r.set_strings("destinations", &[format!("{home}/.Trash/LaunchDaemons")]);
        })),
        ("a move with no Trash at either end", Box::new(|r: &pware_xpc::Message| {
            r.set_string(OP, MOVE_ITEMS);
            r.set_strings("sources", &[format!("{scratch}/item.txt")]);
            r.set_strings("destinations", &["/Library/LaunchDaemons/item.plist".into()]);
        })),
        ("launchctl with a label that is not one", Box::new(|r: &pware_xpc::Message| {
            r.set_string(OP, LAUNCHCTL);
            r.set_string("action", "bootout");
            r.set_string("domain", "system");
            r.set_string("label", "com.example;id");
        })),
        ("launchctl with an action not allowed", Box::new(|r: &pware_xpc::Message| {
            r.set_string(OP, LAUNCHCTL);
            r.set_string("action", "submit");
            r.set_string("domain", "system");
            r.set_string("label", "com.example.none");
        })),
        ("thinning an app of macOS", Box::new(|r: &pware_xpc::Message| {
            r.set_string(OP, THIN_BUNDLE);
            r.set_string("path", "/System/Applications/Calculator.app");
        })),
        ("a command line link to another program", Box::new(|r: &pware_xpc::Message| {
            r.set_string(OP, INSTALL_CLI_LINK);
            r.set_string("target", "/bin/ls");
        })),
        ("an unknown operation", Box::new(|r: &pware_xpc::Message| r.set_string(OP, "run_command"))),
    ];
    for (name, fill) in refusals {
        let (ok, detail) = refused(helper_request(fill));
        report.check(&format!("refused: {name}"), ok, detail);
    }
    let cli_link_after = std::fs::read_link(CLI_LINK).ok();
    report.check(
        "refused requests changed nothing",
        exists(&item) && exists("/private/etc/hosts") && cli_link_after == cli_link_before,
        format!("command line link: {cli_link_before:?} → {cli_link_after:?}"),
    );

    // Thinning a fake app of the scratch folder.
    let app = format!("{scratch}/Fake.app");
    let tool = format!("{app}/Contents/MacOS/tool");
    let (fat, native) = fat_binary();
    let made = std::fs::create_dir_all(format!("{app}/Contents/MacOS")).and_then(|_| std::fs::write(&tool, &fat));
    match made.map_err(|e| e.to_string()).and_then(|_| helper_request(|r| {
        r.set_string(OP, THIN_BUNDLE);
        r.set_string("path", &app);
    })) {
        Ok(reply) => {
            let (thinned, pre, post) = (reply.i64("thinned"), reply.i64("pre"), reply.i64("post"));
            let now = std::fs::read(&tool).unwrap_or_default();
            report.check(
                "thinning a fake app: native slice kept, size measured",
                thinned == 1 && now == native && pre == fat.len() as i64 && post == native.len() as i64,
                format!("thinned {thinned}, {pre} -> {post} bytes"),
            );
        }
        Err(error) => report.check("thinning a fake app", false, error),
    }

    let removed = remove_scratch(&scratch);
    report.check("scratch folder removed", removed.is_ok() && !exists(&trash_folder), format!("{removed:?}"));
    json!({ "passed": report.passed, "checks": report.checks })
}

/// A fake app in `folder`, with a bundle identifier of its own.
fn fake_app(folder: &str, name: &str) -> std::io::Result<String> {
    let app = format!("{folder}/{name}.app");
    std::fs::create_dir_all(format!("{app}/Contents"))?;
    let info = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>com.example.pwarecleaner-selftest.{name}</string></dict></plist>\n"
    );
    std::fs::write(format!("{app}/Contents/Info.plist"), info)?;
    Ok(app)
}

/// What Sentinel wrote in the system log during the last `seconds`.
fn sentinel_log(seconds: u64) -> String {
    let output = std::process::Command::new("/usr/bin/log")
        .args(["show", "--style", "compact", "--last", &format!("{seconds}s"), "--predicate", "process == \"PwareCleanerSentinel\""])
        .output();
    output.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

pub fn run_sentinel() -> Value {
    use pware_core::sentinel::{START_NOTIFICATION, STOP_NOTIFICATION};
    let mut report = Report { checks: Vec::new(), passed: true };
    let home = std::env::var("HOME").unwrap_or_default();
    let id = std::process::id();
    let scratch = format!("{home}/Library/Caches/PwareCleaner-build/sentinel-selftest-{id}");
    let trash_folder = format!("{home}/.Trash/PwareCleaner-sentinel-{id}");
    let started = std::time::Instant::now();
    let pause = || std::thread::sleep(std::time::Duration::from_secs(2));

    let round = |report: &mut Report, name: &str, notification: &str| -> Option<String> {
        post_notification(notification);
        pause();
        let app = match fake_app(&scratch, name) {
            Ok(app) => app,
            Err(error) => {
                report.check(&format!("fake app {name}"), false, error.to_string());
                return None;
            }
        };
        let trashed = format!("{trash_folder}/{name}.app");
        let moved = move_items(std::slice::from_ref(&app), std::slice::from_ref(&trashed), Some(&trash_folder), None);
        report.check(&format!("{name}.app moved to the Trash"), moved.is_ok(), format!("{moved:?}"));
        pause();
        let back = move_items(std::slice::from_ref(&trashed), std::slice::from_ref(&app), None, Some(&trash_folder));
        report.check(&format!("{name}.app back out of the Trash"), back.is_ok(), format!("{back:?}"));
        Some(trashed)
    };

    let stopped = round(&mut report, "SentinelStopped", STOP_NOTIFICATION);
    let watching = round(&mut report, "SentinelWatching", START_NOTIFICATION);
    let log = sentinel_log(started.elapsed().as_secs() + 5);
    if let Some(path) = stopped {
        report.check("not shown while stopped by the app", !log.contains(&format!("showing {path}")), "");
    }
    if let Some(path) = watching {
        let times = log.matches(&format!("showing {path}")).count();
        report.check("shown once when watching", times == 1, format!("{times} time(s)"));
    }
    report.check("stop and start received", log.contains("received stop notification") && log.contains("received start notification"), "");

    let removed = remove_scratch(&scratch);
    report.check("scratch folder removed", removed.is_ok() && !exists(&trash_folder), format!("{removed:?}"));
    json!({ "passed": report.passed, "checks": report.checks })
}

/// `--test removal`: removals to the Trash and their undoing, on items of a scratch folder of
/// the build cache: two items of the same name, a locked file, a link whose target is gone,
/// then a fake app removed by the command `uninstall-all`. Everything is put back and the
/// scratch folder removed. Works with or without the helper (the report says which way).
pub fn run_removal() -> Value {
    use pware_core::history::{FilePair, History};
    let mut report = Report { checks: Vec::new(), passed: true };
    let home = std::env::var("HOME").unwrap_or_default();
    let scratch = format!("{home}/Library/Caches/PwareCleaner-build/removal-selftest-{}", std::process::id());
    let helper = crate::services::services_status().helper_enabled();
    report.check("way used", true, if helper { "privileged helper" } else { "in this process (helper not enabled)" });
    if !helper && crate::removal::trash_closed_to_this_app() {
        // Without the helper and without Full Disk Access, nothing could come back out of the
        // Trash: only the refusal of an undo is checked, and nothing is moved.
        let pair = FilePair {
            original: format!("{scratch}/never-made"),
            trashed: format!("{home}/.Trash/PwareCleaner-selftest-{}/never-made", std::process::id()),
        };
        let refused = crate::removal::restore(&[pair], false);
        report.check(
            "undo refused with the reason (no helper, no Full Disk Access), nothing moved",
            refused.as_ref().is_err_and(|e| e.contains(crate::removal::TRASH_CLOSED)),
            format!("{refused:?}"),
        );
        report.check("rest of the test not run: it needs the helper or Full Disk Access", false, "");
        return json!({ "passed": report.passed, "checks": report.checks });
    }
    let made = (|| -> std::io::Result<Vec<String>> {
        for dir in ["one", "two"] {
            std::fs::create_dir_all(format!("{scratch}/{dir}"))?;
            std::fs::write(format!("{scratch}/{dir}/same.txt"), dir)?;
        }
        std::fs::write(format!("{scratch}/locked.txt"), "locked")?;
        let locked = std::ffi::CString::new(format!("{scratch}/locked.txt")).unwrap_or_default();
        unsafe { libc::chflags(locked.as_ptr(), libc::UF_IMMUTABLE) };
        std::os::unix::fs::symlink(format!("{scratch}/gone"), format!("{scratch}/dangling"))?;
        Ok(["one/same.txt", "two/same.txt", "locked.txt", "dangling"].iter().map(|n| format!("{scratch}/{n}")).collect())
    })();
    let items = match made {
        Ok(items) => items,
        Err(error) => {
            report.check("scratch items", false, error.to_string());
            let _ = std::fs::remove_dir_all(&scratch);
            return json!({ "passed": false, "checks": report.checks });
        }
    };

    let done = crate::removal::remove(&items, Some("PwareCleaner removal self-test"), &[], false);
    let names: Vec<String> = done.moved.iter().map(|(_, t)| t.rsplit('/').next().unwrap_or_default().to_string()).collect();
    report.check(
        "four items in one folder of the Trash",
        done.error.is_none() && done.moved.len() == 4 && items.iter().all(|i| !exists(i)),
        format!("{:?} {:?} -> {}", done.error, names, done.bundle_folder),
    );
    report.check("same names kept apart", names.contains(&"same.txt".into()) && names.contains(&"same.txt-1".into()), "");
    let history = History::load(crate::removal::history_file(&home), &exists);
    let recorded = history.records().first().is_some_and(|r| r.bundle_folder_path == done.bundle_folder && r.file_count == 4);
    report.check("removal recorded in the history", recorded, "");

    let pairs: Vec<FilePair> = done.moved.iter().map(|(o, t)| FilePair { original: o.clone(), trashed: t.clone() }).collect();
    let back = crate::removal::restore(&pairs, false);
    let history = History::load(crate::removal::history_file(&home), &exists);
    report.check(
        "everything put back, Trash folder removed, history entry gone",
        back.is_ok() && items.iter().all(|i| exists(i)) && !exists(&done.bundle_folder)
            && !history.records().iter().any(|r| r.bundle_folder_path == done.bundle_folder),
        format!("{back:?}"),
    );
    if back.is_err() {
        forget_left_in_trash(&mut report, &home, &done.bundle_folder);
    }
    let contents = ["one", "two"].map(|d| std::fs::read_to_string(format!("{scratch}/{d}/same.txt")).unwrap_or_default());
    report.check("each item back in its own place", contents == ["one", "two"], format!("{contents:?}"));

    // A fake app, removed by the command line with all its files, then put back.
    let app = format!("{scratch}/Zqxselftest.app");
    let _ = std::fs::create_dir_all(format!("{app}/Contents/MacOS"));
    let _ = std::fs::write(
        format!("{app}/Contents/Info.plist"),
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>com.example.zqxselftest</string><key>CFBundleName</key><string>Zqxselftest</string></dict></plist>\n",
    );
    let code = quietly(&["uninstall-all".into(), app.clone(), "--force".into()]);
    let history = History::load(crate::removal::history_file(&home), &exists);
    let record = history.records().first().filter(|r| r.app_name == "Zqxselftest").cloned();
    report.check(
        "uninstall-all removes the fake app",
        code == 0 && !exists(&app) && record.is_some(),
        format!("exit {code}, {} item(s)", record.as_ref().map_or(0, |r| r.file_count)),
    );
    if let Some(record) = record {
        let code = quietly(&["undo".into()]);
        report.check("undo puts the fake app back", code == 0 && exists(&app), format!("exit {code}"));
        if code != 0 {
            forget_left_in_trash(&mut report, &home, &record.bundle_folder_path);
        }
    }

    let unlocked = std::ffi::CString::new(format!("{scratch}/locked.txt")).unwrap_or_default();
    unsafe { libc::chflags(unlocked.as_ptr(), 0) };
    let removed = remove_scratch(&scratch);
    report.check("scratch folder removed", removed.is_ok(), format!("{removed:?}"));
    json!({ "passed": report.passed, "checks": report.checks })
}

/// After an undo of the test that failed: the removal is taken out of the history (it is the
/// test's own), and what stays in the Trash is named in the report, to be put away by hand.
fn forget_left_in_trash(report: &mut Report, home: &str, bundle_folder: &str) {
    let mut history = pware_core::history::History::load(crate::removal::history_file(home), &exists);
    let forgotten = history.remove_bundle_folder(bundle_folder);
    report.check("failed undo: test removal taken out of the history", forgotten.is_ok(), format!("{forgotten:?}"));
    report.check("failed undo: left in the Trash", !exists(bundle_folder), bundle_folder.to_string());
}
