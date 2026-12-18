//! The rules of the Packages page, on a made-up disk.

use std::collections::HashMap;

use super::*;

fn s(items: &[&str]) -> Vec<String> {
    items.iter().map(|i| i.to_string()).collect()
}

#[test]
fn names_and_locations() {
    assert_eq!(display_name("Wireshark.pkg", "org.wireshark.pkg"), "Wireshark");
    assert_eq!(display_name("Tool", "id"), "Tool");
    assert_eq!(display_name("", "com.example.pkg"), "com.example.pkg");
    assert_eq!(install_location_path("Library/Foo"), "/Library/Foo");
    assert_eq!(install_location_path("/"), "/");
    assert_eq!(group_name("com.apple.group.documentation"), "documentation");
    assert_eq!(receipt_path("/var/db/receipts/x.bom"), "/private/var/db/receipts/x.bom");
}

#[test]
fn bom_entries_become_absolute() {
    let entries = ["./Applications/Foo.app", "Applications/Foo.app/Contents/._Info.plist", "/usr/local/bin/foo", "."];
    assert_eq!(absolute_files(&entries, "/"), ["/Applications/Foo.app", "/usr/local/bin/foo", "/"]);
    assert_eq!(absolute_files(&["bin/tool"], "/opt/x"), ["/opt/x/bin/tool"]);
}

#[test]
fn app_insides_leave_the_list() {
    let files = s(&["/Applications/Foo.app", "/Applications/Foo.app/Contents/Info.plist", "/Applications/Foo.appendix"]);
    assert_eq!(without_app_insides(&files), s(&["/Applications/Foo.app", "/Applications/Foo.appendix"]));
    let app = Some(("Foo.app".to_string(), "/Applications/Foo.app".to_string()));
    assert_eq!(app_bundle(&files), app);
    // Found in the list without the insides too (the Swift app could not).
    assert_eq!(app_bundle(&without_app_insides(&files)), app);
    assert_eq!(app_bundle(&s(&["/usr/local/bin/x", "/Applications/Utilities/Bar.app/Contents"])), Some(("Bar.app".to_string(), "/Applications/Utilities/Bar.app".to_string())));
    assert_eq!(app_bundle(&s(&["/usr/local/bin/x"])), None);
}

fn check(bom: &[&str], location: &str, disk: &[(&str, Option<&[&str]>)]) -> Vec<String> {
    let map: HashMap<String, Option<Vec<String>>> = disk.iter().map(|(p, names)| (p.to_string(), names.map(s))).collect();
    let exists = |p: &str| map.contains_key(p);
    let folder_names = |p: &str| map.get(p).cloned().flatten();
    removable_items(&s(bom), location, &Disk { exists: &exists, folder_names: &folder_names })
}

#[test]
fn shared_folders_are_never_listed() {
    let found = check(
        &["/usr/local", "/usr/local/include", "/usr/local/include/foo.h", "/usr/local/bin", "/usr/local/bin/foo", "/Library/Application Support/Vendor", "/Library/Application Support/Vendor/Tool"],
        "/",
        &[
            ("/usr/local", Some(&["include", "bin"])),
            ("/usr/local/include", Some(&["foo.h", "openssl"])),
            ("/usr/local/include/foo.h", None),
            ("/usr/local/bin", Some(&["foo", "brew"])),
            ("/usr/local/bin/foo", None),
            ("/Library/Application Support/Vendor", Some(&["Tool", "OtherProduct"])),
            ("/Library/Application Support/Vendor/Tool", Some(&[".DS_Store"])),
        ],
    );
    assert_eq!(
        found,
        s(&["/Library/Application Support/Vendor/Tool", "/usr/local/bin/foo", "/usr/local/include/foo.h"]),
        "a folder holding anything else stays; its own items are listed"
    );
}

#[test]
fn owned_folders_and_bundles_stand_for_their_insides() {
    let found = check(
        &["/Applications/Foo.app", "/Library/Foo", "/Library/Foo/a", "/Library/Foo/b", "/Library/Gone", "/Library/Extensions/Foo.kext", "/Library/Extensions/Foo.kext/Contents"],
        "/opt/foo",
        &[
            ("/Applications/Foo.app", Some(&["Contents", "extra"])),
            ("/Library/Foo", Some(&["a", "b"])),
            ("/Library/Foo/a", None),
            ("/Library/Foo/b", Some(&[])),
            ("/Library/Extensions/Foo.kext", Some(&["Contents"])),
            ("/Library/Extensions/Foo.kext/Contents", Some(&[])),
            ("/opt/foo", Some(&["x"])),
        ],
    );
    assert_eq!(found, s(&["/Applications/Foo.app", "/Library/Extensions/Foo.kext", "/Library/Foo"]), "/opt/foo holds x, not the package's");
}

#[test]
fn the_install_location_is_added_when_owned() {
    let found = check(&["/Library/Tool/x"], "Library/Tool", &[("/Library/Tool", Some(&["x"])), ("/Library/Tool/x", None)]);
    assert_eq!(found, s(&["/Library/Tool"]));
    assert!(check(&[], "/usr/local", &[("/usr/local", Some(&[]))]).is_empty(), "a system folder never");
}
