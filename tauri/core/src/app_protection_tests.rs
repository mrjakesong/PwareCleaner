//! Same checks as Tests/unit/AppProtectionTests/main.swift.

use super::*;
use crate::protected_folders::{home_folders, library_folders, SYSTEM_FOLDERS, SYSTEM_ONLY_FILES, SYSTEM_ONLY_TREES};

const NONE: &[&str] = &[];
const HOME: &str = "/Users/someone";

fn h(rest: &str) -> String {
    format!("{HOME}{rest}")
}

#[test]
fn apps_of_macos() {
    assert_eq!(app_protection("/System/Applications/Notes.app", "com.apple.Notes", NONE), Protection::MacOs);
    assert_eq!(app_protection("/System/Applications/Utilities/Terminal.app", "com.apple.Terminal", NONE), Protection::MacOs);
    assert_eq!(
        app_protection("/System/Volumes/Preboot/Cryptexes/App/System/Applications/Safari.app", "com.apple.Safari", NONE),
        Protection::MacOs,
        "Safari, in its cryptex, is protected by macOS"
    );
    assert_eq!(app_protection("/Applications/Safari.app", "com.apple.Safari", NONE), Protection::MacOs, "Safari through an unresolved path");
    assert_eq!(app_protection("/Applications/Xcode.app", "com.apple.dt.Xcode", NONE), Protection::None, "Xcode can be removed");
    assert_eq!(app_protection("/Applications/Utilities/Some Tool.app", "com.example.tool", NONE), Protection::None);
    assert_eq!(app_protection("/SystemTools/Tool.app", "com.example.tool", NONE), Protection::None, "/SystemTools is not /System");
}

#[test]
fn apps_protected_by_the_user() {
    assert_eq!(app_protection("/Applications/Firefox.app", "org.mozilla.firefox", &["org.mozilla.firefox"]), Protection::User);
    assert_eq!(app_protection("/Applications/Firefox.app", "org.mozilla.Firefox", &["ORG.MOZILLA.FIREFOX"]), Protection::User);
    assert_eq!(app_protection("/Applications/Thing.app", "", &[""]), Protection::None, "no bundle identifier, never matched");
}

#[test]
fn the_saved_list() {
    let list = protect_app(&[], "com.example.one");
    let list = protect_app(&list, "COM.EXAMPLE.ONE");
    let list = protect_app(&list, "  ");
    assert_eq!(list, ["com.example.one"], "an app is added once, and a blank identifier is ignored");
    assert_eq!(app_protection(&resolved_path("/Applications/One.app"), "com.example.one", &list), Protection::User);
    assert!(unprotect_app(&list, "Com.Example.One").is_empty(), "an app is taken off the list");
}

#[test]
fn links_are_resolved() {
    let scratch = std::env::temp_dir().join(format!("pwarecleaner-tests-protection-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let scratch = std::fs::canonicalize(&scratch).unwrap();
    let link = scratch.join("Linked.app");
    let _ = std::fs::remove_file(&link);
    // A link to a folder that starts with "/System" on macOS; on another system, to "/".
    let target = if cfg!(target_os = "macos") { "/System" } else { "/" };
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, &link).unwrap();
    assert_eq!(resolved_path(link.to_str().unwrap()), target, "a link is resolved");
    let missing = scratch.join("missing.app");
    assert_eq!(resolved_path(missing.to_str().unwrap()), missing.to_str().unwrap(), "a missing path is kept as is");
    std::fs::remove_dir_all(&scratch).unwrap();
}

#[test]
fn the_app_list() {
    assert!(is_listed(Protection::None, false));
    assert!(!is_listed(Protection::MacOs, false) && !is_listed(Protection::User, false), "protected apps are hidden by default");
    assert!(is_listed(Protection::MacOs, true) && is_listed(Protection::User, true));
}

#[test]
fn personal_folders() {
    for path in [
        h("/Documents/OpenSCAD"),
        h("/Projects"),
        h("/Projects/Rectangle/settings.json"),
        h("/Dropbox/Box notes.txt"),
        h("/Library/Mobile Documents/com~apple~CloudDocs/Box"),
        h("/Library/CloudStorage/OneDrive-Personal"),
        h("/Library/CloudStorage/Dropbox/Box/report.pdf"),
    ] {
        assert!(is_user_content_path(&path, HOME), "{path} is personal");
    }
    for path in [
        h("/.config/rectangle"),
        h("/Library/Application Support/Rectangle"),
        h("/Applications/Chrome Apps.localized/Mail.app"),
        "/Users/someoneelse/Documents/x".to_string(),
    ] {
        assert!(!is_user_content_path(&path, HOME), "{path} is not personal");
    }
    let loose = LooseSpotlightMatches::default();
    assert!(needs_explicit_selection(&h("/Library/Group Containers/ABCDE12345.com.example"), HOME, &loose));

    let found = [
        h("/Downloads/Foo.app"),
        h("/Library/Caches/com.example.foo"),
        h("/Documents/Foo"),
        h("/Library/Group Containers/ABCDE12345.com.example.foo"),
    ];
    let selection = automatic_selection(&found, &h("/Downloads/Foo.app"), HOME, &loose);
    assert!(selection.contains(&h("/Downloads/Foo.app")), "the app to remove is selected even in Downloads");
    assert!(selection.contains(&h("/Library/Caches/com.example.foo")), "its caches are selected");
    assert!(!selection.contains(&h("/Documents/Foo")) && !selection.contains(&h("/Library/Group Containers/ABCDE12345.com.example.foo")));
    assert!(
        !automatic_selection(&[h("/Documents/Foo")], &h("/Downloads/Foo.app"), HOME, &loose).contains(&h("/Downloads/Foo.app")),
        "the app bundle is selected only when it was found"
    );
}

#[test]
fn folders_shared_by_several_apps() {
    let set = |items: &[&str]| items.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
    let by_host = h("/Library/Preferences/ByHost");
    let entries = [
        "com.apple.screensaver.72C18177.plist",
        "com.apple.Bluetooth.72C18177.plist",
        "com.anthropic.claudefordesktop.ShipIt.72C18177.plist",
        ".DS_Store",
    ];
    assert_eq!(
        vendor_folder_leftovers(&by_host, &entries, &set(&["com.anthropic.claudefordesktop.ShipIt.72C18177.plist"])),
        [format!("{by_host}/com.anthropic.claudefordesktop.ShipIt.72C18177.plist")]
    );
    let jet = h("/Library/Application Support/JetBrains");
    assert_eq!(
        vendor_folder_leftovers(&jet, &["PyCharm2024.1", "IntelliJIdea2024.1"], &set(&["PyCharm2024.1"])),
        [format!("{jet}/PyCharm2024.1")]
    );
    let os = "/Library/Application Support/Objective-See";
    assert_eq!(vendor_folder_leftovers(os, &["LuLu", ".DS_Store"], &set(&["LuLu"])), [os]);
    let reports = h("/Library/Logs/DiagnosticReports");
    assert_eq!(
        vendor_folder_leftovers(&reports, &["Foo-2026-12-13.ips"], &set(&["Foo-2026-12-13.ips"])),
        [format!("{reports}/Foo-2026-12-13.ips")],
        "a folder of macOS shared by every app is never taken whole"
    );
}

#[test]
fn folders_never_moved_to_the_trash() {
    let app_folders = ["/Applications".to_string(), h("/Applications")];
    let protected = [
        "/", "/Applications", "/Library", "/Users", "/Users/Shared", "/Library/Application Support", "/Library/LaunchDaemons",
        "/Library/Preferences/SystemConfiguration", "/Library/Logs/DiagnosticReports", "/library/application support",
    ]
    .iter()
    .map(|s| s.to_string())
    .chain(
        [
            "", "/", "/Documents", "/Library", "/Library/Preferences", "/Library/Preferences/ByHost", "/Library/Application Support",
            "/Library/Application Support/CrashReporter", "/Library/Logs/DiagnosticReports", "/Library/Caches", "/Library/Containers",
            "/Library/Group Containers", "/Library/LaunchAgents", "/Library/CloudStorage", "/Library/Mobile Documents",
        ]
        .iter()
        .map(|r| h(r)),
    );
    for path in protected {
        assert!(is_protected_folder(&path, HOME, &app_folders), "{path} is never moved to the Trash itself");
    }
    for path in [
        h("/Library/Application Support/Rectangle"),
        h("/Library/Preferences/com.knollsoft.Rectangle.plist"),
        h("/Library/Preferences/ByHost/com.example.foo.72C18177.plist"),
        "/Applications/Rectangle.app".into(),
        "/Library/Application Support/Objective-See".into(),
        h("/Documents/Foo"),
    ] {
        assert!(!is_protected_folder(&path, HOME, &app_folders), "{path} can be moved to the Trash");
    }
}

#[test]
fn one_list_for_the_app_and_the_helper() {
    let app_folders = ["/Applications".to_string(), h("/Applications")];
    for path in [
        "/private/etc/sudoers", "/etc/sudoers", "/private/etc/pam.d", "/private/etc/pam.d/sudo", "/etc/hosts", "/Library/Keychains",
        "/Library/Keychains/System.keychain", "/Users/someone/Library/Keychains/login.keychain-db", "/private/var/root",
        "/private/var/root/Library", "/usr/local/bin", "/private/etc/sudoers.d", "/private/var/db/receipts",
        "/private/var/db/receipts/com.apple.pkg.CLTools_Executables.bom", "/var/db/receipts/com.apple.pkg.Numbers16.plist",
        "/private/etc/paths.d", "/private/var/log", "/Users/someone-else", "/Users/someone-else/Library",
        "/Users/someone-else/Documents", "/Volumes/Backup", "/PRIVATE/ETC/SUDOERS",
    ] {
        assert!(is_protected_folder(path, HOME, &app_folders), "{path} is never moved to the Trash");
    }
    for path in [
        "/Library/LaunchDaemons/com.example.service.plist", "/Library/LaunchAgents/com.example.agent.plist",
        "/private/etc/paths.d/some-tool", "/private/etc/sudoers.d/some-vendor", "/usr/local/bin/some-tool",
        "/private/var/log/some-vendor.log", "/Library/PrivilegedHelperTools/com.example.helper",
        "/Users/someone-else/Library/Preferences/com.example.plist", "/Volumes/Backup/Apps/Some.app",
        "/private/var/db/receipts/com.example.pkg.bom",
    ] {
        assert!(!is_protected_folder(path, HOME, &app_folders), "{path} can be moved to the Trash");
    }
    let shared: Vec<String> = SYSTEM_FOLDERS
        .iter()
        .chain(SYSTEM_ONLY_FILES)
        .chain(SYSTEM_ONLY_TREES)
        .map(|s| s.to_string())
        .chain(home_folders(HOME))
        .chain(library_folders("/Library"))
        .collect();
    for path in shared {
        assert!(is_protected_folder(&path, HOME, &[] as &[&str]), "shared list: {path} is protected in the app");
    }
}

#[test]
fn loose_spotlight_matches() {
    let support = h("/Library/Application Support");
    let loose = |p: &str| is_loose_spotlight_match(p, "Claude", "com.anthropic.claudefordesktop", HOME);
    for path in [
        format!("{support}/EchoAuto/src/ios/Echo/Views/Components.swift"),
        format!("{support}/EchoAuto/src/auto/publier.sh"),
        format!("{support}/EchoAuto/src/server/tests/fixtures/accueil.json"),
        format!("{support}/GitKrakenCLI/versions/11.2.0/git_overview.bundle.js"),
        format!("{support}/GitKrakenCLI/gk_cli.log"),
        format!("{support}/Keyboard Maestro/Keyboard Maestro Recent Applications.plist"),
        format!("{support}/Echo Serveur/modules/yt_dlp/extractor/radiofrance.py"),
        h("/.nvm/CLAUDE.md"),
        format!("{support}/Notes App/claude-prompts.txt"),
        "/Library/Application Support/Other/claude.log".into(),
    ] {
        assert!(loose(&path), "only found by Spotlight, {path} is not selected automatically");
    }
    for path in [
        h("/.claude"),
        h("/.claude.json"),
        h("/.claude/settings.json"),
        h("/Library/Logs/Claude"),
        format!("{support}/Claude"),
        format!("{support}/Claude/Cache/data_0"),
        h("/Library/Caches/com.anthropic.claudefordesktop"),
        h("/Library/Preferences/com.anthropic.claudefordesktop.plist"),
        "/Library/Application Support/Claude".into(),
        h("/Library/HTTPStorages/com.anthropic.claudefordesktop.binarycookies"),
    ] {
        assert!(!loose(&path), "{path}, named after the app, stays selected");
    }

    let matches = LooseSpotlightMatches::default();
    let gk = format!("{support}/GitKrakenCLI/gk_cli.log");
    let logs = h("/Library/Logs/Claude");
    let app = "/Applications/Claude.app".to_string();
    matches.record(std::slice::from_ref(&gk), &[logs.clone(), app.clone()]);
    let picked = automatic_selection(&[gk.clone(), logs.clone(), app.clone()], &app, HOME, &matches);
    assert!(!picked.contains(&gk), "a loose Spotlight match is not selected");
    assert!(picked.contains(&logs) && picked.contains(&app), "the app and its own files stay selected");
    assert!(!excluding_user_content(std::slice::from_ref(&gk), HOME, &matches).contains(&gk), "the command line leaves it out too");
    matches.record(&[] as &[String], std::slice::from_ref(&gk));
    assert!(
        automatic_selection(std::slice::from_ref(&gk), "/Applications/GitKraken.app", HOME, &matches).contains(&gk),
        "found by the search of its own app, the file is selected again"
    );
}

#[test]
fn another_copy_of_the_app_is_not_selected() {
    // The app opened from a disk image: its installed copy is found too (same name).
    let loose = LooseSpotlightMatches::default();
    let image = "/Volumes/Test/Foo.app".to_string();
    let installed = h("/Applications/Foo.app");
    let prefs = h("/Library/Preferences/com.foo.plist");
    let picked = automatic_selection(&[image.clone(), installed.clone(), prefs.clone()], &image, HOME, &loose);
    assert!(picked.contains(&image));
    assert!(picked.contains(&prefs));
    assert!(!picked.contains(&installed));
}
