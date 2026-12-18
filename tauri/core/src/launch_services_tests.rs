//! The listing of the Services page, on a made-up disk and made-up launchctl texts.

use std::collections::{HashMap, HashSet};

use super::*;

struct Disk {
    folders: HashMap<String, Vec<String>>,
    labels: HashMap<String, String>,
    plists: HashMap<String, plist::Dictionary>,
    files: HashSet<String>,
    apps: HashMap<String, Vec<String>>,
    prints: HashMap<String, String>,
}

impl Disk {
    fn new() -> Disk {
        Disk { folders: HashMap::new(), labels: HashMap::new(), plists: HashMap::new(), files: HashSet::new(), apps: HashMap::new(), prints: HashMap::new() }
    }

    fn plist(&mut self, folder: &str, name: &str, label: Option<&str>, program: Option<&str>) -> String {
        self.folders.entry(folder.into()).or_default().push(name.into());
        let path = format!("{folder}/{name}");
        let mut dict = plist::Dictionary::new();
        if let Some(label) = label {
            self.labels.insert(path.clone(), label.into());
            dict.insert("Label".into(), plist::Value::String(label.into()));
        }
        if let Some(program) = program {
            dict.insert("Program".into(), plist::Value::String(program.into()));
        }
        self.plists.insert(path.clone(), dict);
        path
    }

    fn list(&self, runtime: &RuntimeStatus, known: &HashSet<String>) -> Vec<LaunchItem> {
        let list_dir = |folder: &str| self.folders.get(folder).cloned().unwrap_or_default();
        let read_label = |path: &str| self.labels.get(path).cloned();
        let read_plist = |path: &str| self.plists.get(path).cloned();
        let file_exists = |path: &str| self.files.contains(path);
        let apps = |id: &str| self.apps.get(id).cloned().unwrap_or_default();
        let print = |target: &str| self.prints.get(target).cloned();
        let sources = Sources {
            home: "/Users/me",
            list_dir: &list_dir,
            read_label: &read_label,
            read_plist: &read_plist,
            file_exists: &file_exists,
            apps_with_identifier: &apps,
            launchctl_print: &print,
            user_domain: "gui/501",
        };
        list(&sources, runtime, known)
    }
}

fn find<'a>(items: &'a [LaunchItem], label: &str) -> &'a LaunchItem {
    items.iter().find(|i| i.label == label).unwrap_or_else(|| panic!("{label} not listed"))
}

#[test]
fn list_output_rows() {
    let mut map = RuntimeStatus::new();
    parse_list_output("PID\tStatus\tLabel\n-\t0\tcom.example.a\n412\t0\tcom.example.b\n-\t-15\tcom.example.c\n\nbad line\n", Context::User, &mut map);
    assert_eq!(map.len(), 3);
    assert_eq!(map["com.example.a"], Runtime { pid: None, status: "0".into(), context: Context::User });
    assert_eq!(map["com.example.b"].pid.as_deref(), Some("412"));
    assert_eq!(map["com.example.c"].status, "-15");
}

#[test]
fn domain_print_fills_only_missing_labels() {
    let mut map = RuntimeStatus::new();
    parse_list_output("-\t0\tcom.example.user\n", Context::User, &mut map);
    let print = "system = {\n\tservices = {\n\t\t       0      -  \tcom.example.idle\n\t\t     733      0  \tcom.example.running\n\t\t       0      0  \tcom.example.user\n\t}\n}\n";
    add_domain_print(print, Context::System, &mut map);
    assert_eq!(map["com.example.running"].pid.as_deref(), Some("733"));
    assert_eq!(map["com.example.running"].context, Context::System);
    assert!(map["com.example.idle"].pid.is_none());
    assert_eq!(map["com.example.user"].context, Context::User, "a label already known is kept");
}

#[test]
fn domains_of_folders() {
    assert_eq!(domain_from_path("/Users/me/Library/LaunchAgents"), "user");
    assert_eq!(domain_from_path("/Library/LaunchAgents"), "user", "agents of /Library run in the user's domain");
    assert_eq!(domain_from_path("/System/Library/LaunchAgents"), "system");
    assert_eq!(domain_from_path("/Library/LaunchDaemons"), "global");
    assert_eq!(domain_from_path("/System/Library/LaunchDaemons"), "system");
}

#[test]
fn kinds_of_runtime_services() {
    assert_eq!(runtime_only_kind("com.example.helper"), Kind::Daemon);
    assert_eq!(runtime_only_kind("com.example.daemon.x"), Kind::Daemon);
    assert_eq!(runtime_only_kind("com.example.xpc.x"), Kind::Service);
    assert_eq!(runtime_only_kind("com.example.SyncService"), Kind::Service);
    assert_eq!(runtime_only_kind("com.example.agent"), Kind::Agent);
}

#[test]
fn listing_of_folders_apps_and_runtime() {
    let mut disk = Disk::new();
    let user_agent = disk.plist("/Users/me/Library/LaunchAgents", "com.example.agent.plist", Some("com.example.agent"), None);
    disk.plist("/Library/LaunchDaemons", "nolabel.plist", None, None);
    disk.plist("/Library/LaunchDaemons", "notes.txt", None, None);
    disk.folders.insert("/Applications".into(), vec!["Tool.app".into(), "Readme.txt".into()]);
    let embedded = disk.plist("/Applications/Tool.app/Contents/Library/LaunchAgents", "agent.plist", Some("com.example.agent"), None);
    let own = disk.plist("/Applications/Tool.app/Contents/Library/LaunchDaemons", "d.plist", Some("com.example.tool.daemon"), None);
    disk.files.insert("/Applications/Tool.app".into());

    let mut runtime = RuntimeStatus::new();
    parse_list_output("88\t0\tcom.example.agent\n-\t0\tcom.example.helper\n-\t0\tcom.apple.x\n-\t0\tapplication.com.x.1\n", Context::User, &mut runtime);
    parse_list_output("-\t0\tcom.example.root\n", Context::System, &mut runtime);
    let items = disk.list(&runtime, &HashSet::new());

    let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
    assert_eq!(labels, ["com.example.agent", "com.example.helper", "com.example.root", "com.example.tool.daemon", "nolabel"], "sorted by label");

    let agent = find(&items, "com.example.agent");
    assert_eq!(agent.path, user_agent);
    assert_eq!(agent.domain, "user");
    assert_eq!(agent.pid.as_deref(), Some("88"));
    assert_eq!(agent.embedded_plist_paths, [embedded], "the copy inside the app is shown, not listed twice");

    let no_label = find(&items, "nolabel");
    assert_eq!(no_label.status, NOT_LOADED);
    assert_eq!(no_label.domain, "global");
    assert_eq!(no_label.kind, Kind::Daemon);

    let daemon = find(&items, "com.example.tool.daemon");
    assert_eq!(daemon.path, own);
    assert_eq!(daemon.bundle_path.as_deref(), Some("/Applications/Tool.app"));
    assert_eq!(daemon.domain, "global");

    let helper = find(&items, "com.example.helper");
    assert_eq!(helper.path, RUNTIME_ONLY);
    assert_eq!(helper.domain, "user", "found by `launchctl list` run as the user");
    assert_eq!(helper.kind, Kind::Daemon);
    assert_eq!(find(&items, "com.example.root").domain, "global");
}

#[test]
fn orphans_among_services() {
    let mut disk = Disk::new();
    disk.plist("/Library/LaunchDaemons", "gone.plist", Some("com.example.gone"), Some("/Library/PrivilegedHelperTools/com.example.gone"));
    disk.plist("/Library/LaunchDaemons", "here.plist", Some("com.example.here"), Some("/usr/local/bin/here"));
    disk.files.insert("/usr/local/bin/here".into());
    disk.plist("/System/Library/LaunchDaemons", "sys.plist", Some("com.example.sys"), Some("/nowhere"));
    disk.plist("/Users/me/Library/LaunchAgents", "g.plist", Some("com.google.keystone.agent"), Some("/Users/me/Library/Google/ks"));
    disk.files.insert("/Users/me/Library/Google/ks".into());

    disk.prints.insert(
        "system".into(),
        "system = {\n\tservices = {\n\t\t       0      0  \tcom.example.sm\n\t\t       0      0  \tcom.example.plain\n\t}\n}\n".into(),
    );
    disk.prints.insert("system/com.example.sm".into(), "system/com.example.sm = {\n\tpath = (submitted by smd.36642)\n\tparent bundle identifier = com.example.gone.app\n\tstate = not running\n}\n".into());
    disk.prints.insert("system/com.example.plain".into(), "system/com.example.plain = {\n\tstate = not running\n}\n".into());

    let known: HashSet<String> = ["com.example.other".to_string()].into();
    let items = disk.list(&RuntimeStatus::new(), &known);

    assert_eq!(find(&items, "com.example.gone").orphan_reason, Some(Reason::MissingProgram("/Library/PrivilegedHelperTools/com.example.gone".into())));
    assert_eq!(find(&items, "com.example.here").orphan_reason, None);
    assert_eq!(find(&items, "com.example.sys").orphan_reason, None, "/System is never judged");
    assert_eq!(find(&items, "com.google.keystone.agent").orphan_reason, Some(Reason::UnusedUpdater("Google".into())));

    let sm = find(&items, "com.example.sm");
    assert!(sm.submitted_by_service_management);
    assert_eq!(sm.orphan_reason, Some(Reason::MissingApp("com.example.gone.app".into())));
    assert_eq!(sm.path, RUNTIME_ONLY);
    assert_eq!(sm.kind, Kind::Daemon);
    assert!(!items.iter().any(|i| i.label == "com.example.plain"), "only SMAppService registrations are added");
}

#[test]
fn statuses() {
    let s = |status: &str, pid: Option<&str>| status_info(status, pid);
    assert_eq!(s(NOT_LOADED, None).key, "Not Loaded");
    assert!(s("0", Some("12")).is_running);
    assert_eq!(s("0", None).key, "Loaded");
    let exit = s("78", None);
    assert_eq!((exit.key, exit.arg.as_deref(), exit.is_error), ("Error (Exit %lld)", Some("78"), true));
    let term = s("-15", None);
    assert_eq!((term.key, term.arg.as_deref(), term.is_error), ("Loaded (stopped by %@)", Some("SIGTERM"), false), "kickstart -k is no error");
    let crash = s("-11", None);
    assert_eq!((crash.key, crash.arg.as_deref(), crash.is_error), ("Crashed (%@)", Some("SIGSEGV"), true));
    assert_eq!(s("-30", None).arg.as_deref(), Some("signal 30"));
    assert_eq!(s("-", None).key, "Loaded", "`launchctl print`: never exited");
    assert_eq!(s("spawn failed", None).arg.as_deref(), Some("Spawn Failed"));
}

fn item(path: &str, domain: &str, kind: Kind) -> LaunchItem {
    LaunchItem {
        label: "com.example.s".into(),
        path: path.into(),
        domain: domain.into(),
        status: "0".into(),
        pid: None,
        kind,
        bundle_path: None,
        embedded_plist_paths: Vec::new(),
        orphan_reason: None,
        submitted_by_service_management: false,
    }
}

#[test]
fn operations_of_buttons() {
    let with_plist = item("/Users/me/Library/LaunchAgents/s.plist", "user", Kind::Agent);
    assert_eq!(launchctl_operation(&with_plist, "unload"), Some(("unload", Some(with_plist.path.clone()))));
    assert_eq!(launchctl_operation(&with_plist, "load"), Some(("load", Some(with_plist.path.clone()))));
    let runtime = item(RUNTIME_ONLY, "user", Kind::Agent);
    assert_eq!(launchctl_operation(&runtime, "unload"), Some(("bootout", None)), "never `unload \"Runtime Only\"`");
    assert_eq!(launchctl_operation(&runtime, "load"), Some(("enable", None)));
    assert_eq!(launchctl_operation(&runtime, "kickstart"), Some(("kickstart", None)));
    assert_eq!(launchctl_operation(&runtime, "submit"), None);

    assert_eq!(launchctl_arguments("kickstart", "gui/501", "com.example.s", None), ["kickstart", "-k", "gui/501/com.example.s"]);
    assert_eq!(launchctl_arguments("bootout", "system", "com.example.s", None), ["bootout", "system/com.example.s"]);
    assert_eq!(launchctl_arguments("remove", "system", "com.example.s", None), ["remove", "com.example.s"]);
    assert_eq!(launchctl_arguments("unload", "gui/501", "x", Some("/a.plist")), ["unload", "/a.plist"]);
}

#[test]
fn domains_and_root() {
    let agent = item("/Library/LaunchAgents/s.plist", "user", Kind::Agent);
    assert!(!needs_root(&agent));
    assert_eq!(action_domain(&agent, "gui/501"), "gui/501");
    assert_eq!(removal_domain(&agent, "gui/501"), "gui/501");
    let daemon = item("/Library/LaunchDaemons/s.plist", "global", Kind::Daemon);
    assert!(needs_root(&daemon));
    assert_eq!(removal_domain(&daemon, "gui/501"), "system");
    let runtime = item(RUNTIME_ONLY, "global", Kind::Agent);
    assert!(needs_root(&runtime));
    assert_eq!(removal_domain(&runtime, "gui/501"), "system");
    assert_eq!(removal_domain(&item(RUNTIME_ONLY, "user", Kind::Agent), "gui/501"), "gui/501");
}
