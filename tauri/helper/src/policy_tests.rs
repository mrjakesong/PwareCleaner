//! Port of the path policy part of Tests/unit/HelperTests.

use super::*;

const TRASH_ITEM: &str = "/Users/a/.Trash/x";

#[test]
fn basic_refusals_and_acceptance() {
    assert!(basic_check("/private/var/db/dslocal/nodes/Default/users/someone.plist").is_some(), "/private/var/db is protected");
    assert!(basic_check("/Users/someone").is_some(), "a home folder is protected");
    assert!(basic_check("/Applications/../etc/hosts").is_some(), "a path with .. is refused");
    assert!(basic_check("relative/path").is_some(), "a relative path is refused");
    assert!(basic_check("/Applications//Some.app").is_some() && basic_check("/Applications/./Some.app").is_some());
    assert!(basic_check("/Applications/Some.app/").is_some(), "a trailing slash is refused");
    assert_eq!(basic_check("/Applications/Some.app"), None, "an app in /Applications is acceptable");
}

#[test]
fn trash_paths() {
    assert!(is_inside_user_trash("/Users/a/.Trash/x"));
    assert!(!is_inside_user_trash("/Users/a/.Trash"), "the Trash folder itself is not an item of it");
    assert!(!is_inside_user_trash("/Users/a/.Trashes/x"), "a look-alike folder is not a Trash");
    assert_eq!(trash_owner("/Users/a/.Trash/x/y"), Some("a"));
    assert_eq!(trash_owner("/Users/a/Documents/x"), None);
}

#[test]
fn app_bundles_that_may_be_thinned() {
    assert_eq!(validate_app_bundle("/Applications/Some.app"), None);
    assert!(validate_app_bundle("/Applications/Folder").is_some(), "a folder that is not an app");
    assert!(validate_app_bundle("/System/Applications/Chess.app").is_some(), "a system app");
    assert!(validate_app_bundle("/system/Applications/Chess.app").is_some(), "a system app, whatever the case");
}

#[test]
fn case_does_not_open_a_way_around_the_lists() {
    for path in ["/private/ETC", "/private/Etc", "/PRIVATE/var", "/private/TMP", "/applications", "/LIBRARY"] {
        assert!(basic_check(path).is_some(), "{path} is protected like the same folder in its usual case");
        assert!(validate_move(path, TRASH_ITEM).is_some(), "{path} cannot be moved to the Trash");
    }
    assert!(basic_check("/users/someone").is_some(), "a home folder whatever the case of /Users");
    assert!(basic_check("/private/var/DB/sudo/ts/someone").is_some());
    assert!(basic_check("/SYSTEM/Library/CoreServices/Finder.app").is_some());
}

#[test]
fn protected_trees_start_at_their_own_folder() {
    for path in ["/private/var/db", "/usr/bin", "/usr/sbin", "/usr/lib", "/usr/libexec", "/private/var/Db"] {
        assert!(basic_check(path).is_some(), "the folder {path} itself is protected");
    }
    assert_eq!(basic_check("/private/var/dbx"), None, "a name that only starts like a protected folder");
    assert_eq!(basic_check("/usr/binaries/tool"), None);
    assert_eq!(basic_check("/private/etc/paths.d/some-tool"), None, "what an app leaves in /private/etc");
    assert_eq!(basic_check("/Library/LaunchDaemons/com.example.plist"), None, "what an app leaves in /Library");
}

#[test]
fn moves_between_trash_folders_stay_inside_one_users_trash() {
    assert_eq!(validate_move("/Users/a/.Trash/Some.app", "/Users/a/.Trash/bundle_1/Some.app"), None);
    assert!(validate_move("/Users/b/.Trash/letter.pdf", "/Users/a/.Trash/letter.pdf").is_some());
    assert!(validate_move("/Applications/Some.app", "/Users/a/Documents/Some.app").is_some(), "no Trash at either end");
}

#[test]
fn folders_shared_by_every_app_are_never_moved() {
    for path in [
        "/Library/LaunchDaemons", "/Library/LaunchAgents", "/Library/Application Support", "/Library/Preferences",
        "/Library/Keychains", "/Library/Keychains/System.keychain", "/library/launchdaemons",
        "/private/etc/sudoers", "/private/etc/pam.d", "/private/etc/pam.d/sudo", "/private/etc/master.passwd",
        "/private/etc/sudoers.d", "/private/var/root", "/private/var/root/.ssh/authorized_keys",
        "/Users/Shared", "/Users/a/Library", "/Users/a/Documents", "/Users/a/Library/Preferences",
        "/Users/a/Library/Application Support", "/Users/a/Library/Keychains/login.keychain-db",
        "/usr/local", "/usr/local/bin", "/opt/homebrew", "/Applications/Utilities", "/Volumes/Backup",
    ] {
        assert!(validate_move(path, TRASH_ITEM).is_some(), "{path} cannot be moved to the Trash");
    }
    for path in [
        "/Library/LaunchDaemons/com.example.service.plist", "/Library/LaunchAgents/com.example.agent.plist",
        "/Library/Application Support/Some Vendor", "/Library/PrivilegedHelperTools/com.example.helper",
        "/Users/a/Library/Preferences/com.example.plist", "/Users/a/Library/Application Support/Some App",
        "/Users/a/Documents/Some App", "/private/etc/sudoers.d/some-vendor", "/private/etc/paths.d/some-tool",
        "/usr/local/bin/some-tool", "/Applications/Some.app", "/Applications/Utilities/Some.app",
        "/Volumes/Backup/Apps/Some.app",
    ] {
        assert_eq!(validate_move(path, TRASH_ITEM), None, "{path} can still be moved to the Trash");
    }
}

#[test]
fn the_shared_list_is_applied_by_the_helper() {
    use pware_core::protected_folders::*;
    let mut paths: Vec<String> =
        SYSTEM_FOLDERS.iter().chain(SYSTEM_ONLY_FILES).chain(SYSTEM_ONLY_TREES).map(|p| p.to_string()).collect();
    paths.extend(home_folders("/Users/a"));
    paths.extend(library_folders("/Library"));
    for path in paths {
        assert!(basic_check(&path).is_some(), "shared list: {path} is protected in the helper");
    }
}

#[test]
fn package_receipts() {
    for path in ["/private/var/db/receipts/com.example.pkg.bom", "/private/var/db/receipts/com.example.pkg.plist"] {
        assert_eq!(validate_move(path, TRASH_ITEM), None, "{path} can be moved to the Trash");
        assert!(is_package_receipt(path));
    }
    for path in [
        "/private/var/db/receipts", "/private/var/db/receipts/sub/com.example.pkg.bom", "/private/var/db/receipts/sub",
        "/private/var/db/receipts/com.example.pkg.txt", "/private/var/db/receipts/com.example.pkg",
        "/private/var/db/receipts/.bom", "/private/var/db/receiptsx/com.example.pkg.bom",
        "/private/var/db/other/com.example.pkg.bom", "/private/var/db/com.example.pkg.plist",
    ] {
        assert!(validate_move(path, TRASH_ITEM).is_some(), "{path} cannot be moved to the Trash");
        assert!(!is_package_receipt(path), "{path} is not a package receipt");
    }
    for path in [
        "/private/var/db/receipts/com.apple.pkg.CLTools_Executables.bom",
        "/private/var/db/receipts/com.apple.pkg.Numbers16.plist",
        "/private/var/db/receipts/COM.APPLE.PKG.Something.bom",
    ] {
        assert!(validate_move(path, TRASH_ITEM).is_some(), "Apple's {path} stays");
        assert!(!is_package_receipt(path));
    }
    assert_eq!(validate_move("/private/var/db/receipts/com.apple-like.vendor.pkg.bom", TRASH_ITEM), None);
}

#[test]
fn restores_are_judged_by_the_journal_not_by_the_lists() {
    let (trashed, place) = ("/Users/a/.Trash/Logs_1/DiagnosticReports", "/Library/Logs/DiagnosticReports");
    assert!(validate_move(trashed, place).is_some(), "as an ordinary move, a protected destination is refused");
    assert_eq!(validate_restore(trashed, place), None, "as a restore, the journal decides afterwards");
    assert!(validate_restore("/Library/Logs/DiagnosticReports", "/Library/Logs/Other").is_some(), "source outside a Trash");
    assert!(validate_restore(TRASH_ITEM, "/Users/a/.Trash/y").is_some(), "destination inside a Trash");
    assert!(validate_restore(TRASH_ITEM, "relative/place").is_some());
    assert!(validate_restore(TRASH_ITEM, "/Library/../etc/sudoers").is_some());
}

#[test]
fn launchd_arguments() {
    assert!(is_valid_identifier("com.example.service-1_a"));
    for bad in ["", ".hidden", "-flag", "com.example;rm", "com example", "é.example", &"a".repeat(256)] {
        assert!(!is_valid_identifier(bad), "{bad:?} is not an identifier");
    }
    for good in ["system", "gui/501", "user/0"] {
        assert!(is_valid_domain(good));
    }
    for bad in ["gui/", "gui/50a", "user/12345678901", "pid/1", "gui/501/x", "gui/٥٠١"] {
        assert!(!is_valid_domain(bad), "{bad:?} is not a domain");
    }
    assert_eq!(launchctl_arguments("bootout", "system", "com.example.d", None).unwrap(), ["bootout", "system/com.example.d"]);
    assert_eq!(launchctl_arguments("kickstart", "gui/501", "com.example.a", None).unwrap(), ["kickstart", "-k", "gui/501/com.example.a"]);
    assert_eq!(launchctl_arguments("remove", "system", "com.example.d", None).unwrap(), ["remove", "com.example.d"]);
    assert!(launchctl_arguments("submit", "system", "com.example.d", None).is_err(), "only fixed actions");
    assert!(launchctl_arguments("bootout", "system", "x;y", None).is_err());
    assert!(launchctl_arguments("bootout", "pid/1", "com.example.d", None).is_err());
    assert!(launchctl_arguments("load", "system", "com.example.d", None).is_err(), "load needs a plist");
    for path in ["/tmp/com.example.d.plist", "/Library/LaunchDaemons/../LaunchDaemons/x.plist",
                 "/Library/LaunchDaemons/.x.plist", "/Library/LaunchDaemons/x.txt", "/Library/LaunchDaemons/sub/x.plist"] {
        assert!(launchctl_arguments("load", "system", "com.example.d", Some(path)).is_err(), "{path} is refused");
    }
}

#[test]
fn a_launchd_plist_must_be_a_root_owned_file_nobody_else_can_write() {
    let dir = crate::test_support::scratch("plist");
    let file = format!("{dir}/x.plist");
    std::fs::write(&file, "x").unwrap();
    let link = format!("{dir}/link.plist");
    std::os::unix::fs::symlink(&file, &link).unwrap();
    assert_eq!(validate_root_owned_file(&link), Some("not a regular file"));
    assert_eq!(validate_root_owned_file(&dir), Some("not a regular file"));
    assert_eq!(validate_root_owned_file(&format!("{dir}/none")), Some("does not exist"));
    if unsafe { libc::geteuid() } == 0 {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(validate_root_owned_file(&file), None);
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o666)).unwrap();
        assert_eq!(validate_root_owned_file(&file), Some("writable by group or others"));
    } else {
        assert_eq!(validate_root_owned_file(&file), Some("not owned by root"));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn app_executables() {
    assert_eq!(bundle_of_app_executable("/Applications/X.app/Contents/MacOS/x").unwrap(), "/Applications/X.app");
    for bad in ["/Applications/X.app/Contents/Resources/x", "/Applications/X/Contents/MacOS/x", "Contents/MacOS/x",
                "/Applications/X.app/Contents/MacOS/../MacOS/x", "/X.app/Contents/MacOS"] {
        assert!(bundle_of_app_executable(bad).is_err(), "{bad} is not an app executable");
    }
}

#[test]
fn tools_run_without_a_shell() {
    let (ok, output) = run_tool("/bin/echo", &["$(id)".into(), "a;b".into()]);
    assert!(ok);
    assert_eq!(output, "$(id) a;b", "arguments are passed as they are");
    let (ok, output) = run_tool("/nonexistent/tool", &[]);
    assert!(!ok && output.starts_with("Failed to run"));
}
