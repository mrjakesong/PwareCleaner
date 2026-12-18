//! Same checks as Tests/unit/OrphanedServicesTests/main.swift. The launchctl texts are copied
//! from macOS 27.3 (indentation with tabs, as launchctl prints it).

use super::*;

fn lines(items: &[&str]) -> String {
    items.join("\n")
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

fn dict(entries: &[(&str, plist::Value)]) -> plist::Dictionary {
    entries.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
}

fn args(items: &[&str]) -> plist::Value {
    plist::Value::Array(items.iter().map(|s| plist::Value::String(s.to_string())).collect())
}

fn text(value: &str) -> plist::Value {
    plist::Value::String(value.to_string())
}

#[test]
fn domain_print_services_section() {
    let domain = lines(&[
        "system = {",
        "\ttype = system",
        "\thandle = 0",
        "\tservice stats = {",
        "\t\tcom.apple.launchd.service-stats-default (4096 records)",
        "\t}",
        "\tservices = {",
        "\t\t       0      - \tcom.vix.cron",
        "\t\t       0      0 \tcom.example.GoneApp.Helper",
        "\t\t    1347      - \tNetworkExtension.io.tailscale.ipn.macsys.network-extension.1.106.4.101.106.4",
        "\t\t       0  (pe) \tcom.example.pending",
        "\t}",
        "\tendpoints = {",
        "\t\t0x172bc3    M   D   com.example.GoneApp.Helper",
        "\t}",
        "\tdisabled services = {",
        "\t\t\"com.example.OtherGone.Helper\" => enabled",
        "\t}",
        "}",
    ]);
    let services = services_in_domain_print(&domain);
    let labels: Vec<&str> = services.iter().map(|s| s.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "com.vix.cron",
            "com.example.GoneApp.Helper",
            "NetworkExtension.io.tailscale.ipn.macsys.network-extension.1.106.4.101.106.4",
            "com.example.pending"
        ],
        "only the lines of the services section are read"
    );
    assert!(services[0].pid.is_none() && services[0].status == "-", "PID 0 means not running");
    assert_eq!(services[2].pid.as_deref(), Some("1347"), "the PID of a running service is kept");
    assert_eq!(services[3].status, "(pe)", "a status in parentheses is kept as printed");
    assert!(services_in_domain_print("").is_empty());
}

#[test]
fn job_print() {
    let orphan_helper = lines(&[
        "system/com.example.GoneApp.Helper = {",
        "\tactive count = 0",
        "\tpath = (submitted by smd.36642)",
        "\ttype = Submitted",
        "\tmanaged_by = com.apple.xpc.ServiceManagement",
        "\tstate = not running",
        "",
        "\tprogram identifier = Contents/MacOS/Helper (mode: 2)",
        "\tparent bundle identifier = com.example.GoneApp",
        "\tparent bundle version = 121",
        "\tBTM uuid = 685D6F7B-567D-4018-BB61-41864CDC6649",
        "\tdefault environment = {",
        "\t\tPATH => /usr/bin:/bin:/usr/sbin:/sbin",
        "\t}",
        "",
        "\tresource coalition = {",
        "\t\tID = 33724",
        "\t\ttype = resource",
        "\t\tstate = active",
        "\t}",
        "",
        "\tdomain = system",
        "\truns = 40",
        "\tlast exit code = 0",
        "\tspawn type = daemon (3)",
        "\tjob state = exited",
        "",
        "\tproperties = partial import | resolve program | has LWCR",
        "}",
    ]);
    let job = job_info(&orphan_helper).expect("the description of an SMAppService daemon is read");
    assert!(job.is_submitted_by_service_management);
    assert_eq!(job.parent_bundle_identifier.as_deref(), Some("com.example.GoneApp"));
    assert_eq!(job.program_identifier.as_deref(), Some("Contents/MacOS/Helper"), "read without its mode");
    assert!(!job.is_running && job.pid.is_none(), "'state = not running' is not running, nested 'state = active' ignored");
    assert_eq!(job.last_exit_code.as_deref(), Some("0"));
    assert_eq!(orphan_reason_for_job(&job, &|_| false), Some(Reason::MissingApp("com.example.GoneApp".into())));
    assert_eq!(orphan_reason_for_job(&job, &|id| id == "com.example.GoneApp"), None);

    let login_item = lines(&[
        "gui/501/com.1password.1password-launcher = {",
        "\tactive count = 0",
        "\tpath = (submitted by smd.553)",
        "\ttype = Submitted",
        "\tmanaged_by = com.apple.xpc.ServiceManagement",
        "\tstate = not running",
        "",
        "\tprogram identifier = com.1password.1password-launcher (mode: 1)",
        "\tparent bundle identifier = com.1password.1password",
        "\tlast exit code = 0",
        "}",
    ]);
    let job = job_info(&login_item).unwrap();
    assert_eq!(job.parent_bundle_identifier.as_deref(), Some("com.1password.1password"));
    assert_eq!(job.program_identifier.as_deref(), Some("com.1password.1password-launcher"));

    let plain = lines(&[
        "system/com.vix.cron = {",
        "\tactive count = 1",
        "\tpath = /System/Library/LaunchDaemons/com.vix.cron.plist",
        "\ttype = LaunchDaemon",
        "\tstate = running",
        "\tprogram = /usr/sbin/cron",
        "\tpid = 412",
        "}",
    ]);
    let job = job_info(&plain).unwrap();
    assert!(!job.is_submitted_by_service_management);
    assert!(job.is_running && job.pid.as_deref() == Some("412"));
    assert_eq!(orphan_reason_for_job(&job, &|_| false), None, "not from SMAppService: never judged by its parent app");

    let running = JobInfo {
        is_submitted_by_service_management: true,
        parent_bundle_identifier: Some("com.gone.App".into()),
        program_identifier: None,
        is_running: true,
        pid: Some("9".into()),
        last_exit_code: None,
    };
    assert_eq!(orphan_reason_for_job(&running, &|_| false), None, "a running service is never an orphan");
    let no_parent = JobInfo { parent_bundle_identifier: None, is_running: false, pid: None, ..running };
    assert_eq!(orphan_reason_for_job(&no_parent, &|_| false), None, "no parent app: not judged");

    assert!(job_info("Bad request.\nCould not find service \"com.example.OtherGone.Helper\" in domain for system").is_none());
}

#[test]
fn what_a_property_list_starts() {
    use Target::{BundleIdentifier as B, Path as P};
    let p = |s: &str| P(s.to_string());
    assert_eq!(targets(None, &strings(&["/opt/app/bin/agent", "--quiet"])), [p("/opt/app/bin/agent")]);
    assert_eq!(targets(Some("/opt/app/bin/agent"), &strings(&["agent", "/tmp/x"])), [p("/opt/app/bin/agent")]);
    assert_eq!(
        targets(None, &strings(&["/bin/zsh", "/Users/n/EchoAuto/src/auto/echo-auto.sh"])),
        [p("/bin/zsh"), p("/Users/n/EchoAuto/src/auto/echo-auto.sh")]
    );
    assert_eq!(targets(None, &strings(&["/bin/bash", "-l", "/opt/run.sh"])), [p("/bin/bash"), p("/opt/run.sh")]);
    assert_eq!(targets(None, &strings(&["/bin/sh", "-c", "/opt/gone/tool --flag"])), [p("/bin/sh")]);
    assert_eq!(targets(None, &strings(&["/bin/zsh", "-lc", "/opt/gone/tool"])), [p("/bin/zsh")]);
    assert_eq!(
        targets(None, &strings(&["/usr/bin/open", "-a", "/Applications/Baskul.app"])),
        [p("/usr/bin/open"), p("/Applications/Baskul.app")]
    );
    assert_eq!(
        targets(None, &strings(&["/usr/bin/open", "-b", "com.example.App", "--args", "/nope"])),
        [p("/usr/bin/open"), B("com.example.App".into())]
    );
    assert_eq!(targets(None, &strings(&["/usr/bin/open", "-a", "Safari"])), [p("/usr/bin/open")]);
    assert_eq!(targets(None, &strings(&["/usr/bin/env", "PATH=/x", "/opt/tool"])), [p("/usr/bin/env"), p("/opt/tool")]);
    assert!(targets(None, &strings(&["relative/tool"])).is_empty());
    assert!(targets(None, &[]).is_empty());
}

#[test]
fn orphaned_property_lists() {
    let existing = ["/bin/zsh", "/usr/bin/open", "/Applications/Baskul.app", "/Volumes/Macintosh NVMe"];
    let exists = |p: &str| existing.contains(&p);
    let no_app = |_: &str| false;

    assert_eq!(orphan_reason_for_plist(&dict(&[]), &exists, &no_app), Some(Reason::EmptyDefinition));
    let steam = "/Users/n/Library/Application Support/Steam/SteamApps/steamclean";
    assert_eq!(
        orphan_reason_for_plist(&dict(&[("Label", text("com.valvesoftware.steamclean")), ("ProgramArguments", args(&[steam]))]), &exists, &no_app),
        Some(Reason::MissingProgram(steam.into()))
    );
    assert_eq!(
        orphan_reason_for_plist(
            &dict(&[("Label", text("net.starbreakers.baskul")), ("ProgramArguments", args(&["/usr/bin/open", "-a", "/Applications/Baskul.app"]))]),
            &exists,
            &no_app
        ),
        None
    );
    assert_eq!(
        orphan_reason_for_plist(&dict(&[("Label", text("x")), ("ProgramArguments", args(&["/bin/zsh", "/opt/gone.sh"]))]), &exists, &no_app),
        Some(Reason::MissingProgram("/opt/gone.sh".into()))
    );
    assert_eq!(
        orphan_reason_for_plist(&dict(&[("Label", text("x")), ("ProgramArguments", args(&["/usr/bin/open", "-b", "com.gone.App"]))]), &exists, &no_app),
        Some(Reason::MissingApp("com.gone.App".into()))
    );
    assert_eq!(
        orphan_reason_for_plist(&dict(&[("Label", text("x")), ("Program", text("/Volumes/Offline Disk/App.app/Contents/MacOS/App"))]), &exists, &no_app),
        None,
        "a program on a volume that is not mounted is not called an orphan"
    );
    assert_eq!(
        orphan_reason_for_plist(&dict(&[("Label", text("x")), ("Program", text("/Volumes/Macintosh NVMe/gone/tool"))]), &exists, &no_app),
        Some(Reason::MissingProgram("/Volumes/Macintosh NVMe/gone/tool".into()))
    );
    assert_eq!(orphan_reason_for_plist(&dict(&[("Label", text("x")), ("ProgramArguments", args(&["tool"]))]), &exists, &no_app), None);
    assert_eq!(
        orphan_reason_for_plist(&dict(&[("Label", text("x")), ("BundleProgram", text("Contents/MacOS/x"))]), &exists, &no_app),
        None,
        "a plist with only a BundleProgram is not called empty"
    );
}

#[test]
fn updaters_left_behind() {
    let others: HashSet<String> = ["com.agilebits.onepassword7", "com.apple.dt.Xcode"].iter().map(|s| s.to_string()).collect();
    let with = |extra: &[&str]| -> HashSet<String> { others.iter().cloned().chain(extra.iter().map(|s| s.to_string())).collect() };
    let unused = |vendor: &str| Some(Reason::UnusedUpdater(vendor.into()));
    assert_eq!(unused_updater_reason("com.google.GoogleUpdater.wake", &others), unused("Google"));
    assert_eq!(unused_updater_reason("com.google.keystone.agent", &with(&["com.google.Keystone.Agent"])), unused("Google"));
    assert_eq!(unused_updater_reason("com.google.GoogleUpdater.wake", &with(&["com.google.Chrome"])), None);
    assert_eq!(unused_updater_reason("com.google.GoogleUpdater.wake.system", &with(&["com.google.drivefs"])), None);
    assert_eq!(
        unused_updater_reason("com.microsoft.autoupdate.helper", &with(&["com.microsoft.autoupdate2", "com.microsoft.autoupdate.fba"])),
        unused("Microsoft")
    );
    assert_eq!(unused_updater_reason("com.microsoft.update.agent", &others), unused("Microsoft"));
    assert_eq!(unused_updater_reason("com.microsoft.autoupdate.helper", &with(&["com.microsoft.Word"])), None);
    assert_eq!(unused_updater_reason("com.microsoft.EdgeUpdater.wake.system", &with(&["com.microsoft.Word"])), unused("Microsoft Edge"));
    assert_eq!(unused_updater_reason("com.microsoft.EdgeUpdater.wake.system", &with(&["com.microsoft.edgemac"])), None);
    assert_eq!(unused_updater_reason("com.google.GoogleUpdater.wake", &HashSet::new()), None, "nothing judged before the app list loads");
    assert_eq!(unused_updater_reason("com.google.drivefs.finderhelper", &others), None);
}

#[test]
fn present_apps_and_removal_rules() {
    let existing = ["/Applications/PwareCleaner.app", "/Users/n/.Trash/Old.app"];
    assert_eq!(
        present_app_paths(&["/Applications/PwareCleaner.app", "/Users/n/.Trash/Old.app", "/Applications/Gone.app"], &|p| existing.contains(&p)),
        ["/Applications/PwareCleaner.app"]
    );
    let home = "/Users/n";
    assert!(is_removable_plist_location("/Users/n/Library/LaunchAgents/com.x.plist", home));
    assert!(is_removable_plist_location("/Library/LaunchDaemons/com.x.plist", home));
    assert!(!is_removable_plist_location("/System/Library/LaunchDaemons/com.x.plist", home));
    assert!(!is_removable_plist_location("/Applications/A.app/Contents/Library/LaunchDaemons/com.x.plist", home));
    assert!(!is_removable_plist_location("/Library/LaunchDaemons/../LaunchDaemons/com.x.plist", home));
    assert!(!is_removable_plist_location("Runtime Only", home));

    assert!(is_already_gone("Boot-out failed: 3: No such process"));
    assert!(is_already_gone("Boot-out failed: 113: Could not find specified service"));
    assert!(!is_already_gone("Boot-out failed: 1: Operation not permitted"));
}
