//! The listing of the Plugins page, on a made-up disk.

use std::collections::{BTreeMap, HashMap};

use super::*;

fn entry(name: &str, is_directory: bool) -> Entry {
    Entry { name: name.into(), is_directory, modified: Some(1.0) }
}

fn disk(folders: &[(&str, Vec<Entry>)]) -> HashMap<String, Vec<Entry>> {
    folders.iter().map(|(f, e)| (f.to_string(), e.clone())).collect()
}

#[test]
fn kinds_of_each_category() {
    assert!(should_include("Anything", false, "Audio"));
    assert!(should_include("Foo.prefPane", true, "PreferencePanes"));
    assert!(!should_include("Foo.app", true, "PreferencePanes"));
    assert!(should_include("x.QLGenerator", true, "QuickLook"));
    assert!(should_include("a.webplugin", true, "Internet Plug-Ins"));
    assert!(should_include("Font.TTC", false, "Fonts"));
    assert!(!should_include("Font.woff", false, "Fonts"));
    assert!(should_include("My Template", false, "Motion Templates"));
    assert!(should_include("folder", true, "Motion Templates"));
    assert!(should_include("ext.appex", true, "Widgets"));
    assert!(should_include("folder", true, "Input Methods"));
    assert!(!should_include("file.txt", false, "Input Methods"));
    assert!(should_include("x", false, "Unknown"));
}

#[test]
fn listing_skips_hidden_items_and_other_kinds() {
    let d = disk(&[
        ("/Library/QuickLook", vec![entry("A.qlgenerator", true), entry(".hidden.qlgenerator", true), entry("readme.txt", false)]),
        ("/Users/me/Library/QuickLook", vec![entry("~temp.qlgenerator", true), entry("B.qlgenerator", true)]),
        ("/Users/me/Library/Fonts", vec![entry("F.otf", false)]),
    ]);
    let mut folders = BTreeMap::new();
    folders.insert("QuickLook", vec!["/Library/QuickLook".to_string(), "/Users/me/Library/QuickLook".into(), "/Library/QuickLook/".into()]);
    folders.insert("Fonts", vec!["/Users/me/Library/Fonts".to_string(), "/nowhere".into()]);
    let list_dir = |f: &str| d.get(f.trim_end_matches('/')).cloned();
    let plugins = list(&folders, &list_dir);
    let paths: Vec<&str> = plugins.iter().map(|p| p.path.as_str()).collect();
    assert_eq!(paths, ["/Users/me/Library/Fonts/F.otf", "/Library/QuickLook/A.qlgenerator", "/Users/me/Library/QuickLook/B.qlgenerator"]);
    assert_eq!(plugins[0].category, "Fonts");
    assert!(!plugins[0].is_directory);
    assert!(plugins[1].is_directory);
}

#[test]
fn related_files_by_name_and_identifier() {
    let d = disk(&[
        ("/Users/me/Library/Preferences", vec![entry("com.zoom.ZoomAudioDevice.plist", false), entry("zoomaudiodevice.log", false), entry(".ZoomAudioDevice", false)]),
        ("/Library/Application Support", vec![entry("ZoomAudioDevice", true), entry("Other", true)]),
        ("/", vec![entry("System", true), entry("ZoomAudioDevice-notes", false)]),
    ]);
    let list_dir = |f: &str| d.get(f).cloned();
    let roots = ["/Users/me/Library/Preferences".to_string(), "/Library/Application Support".into(), "/".into(), "/Users/me/Library/Preferences".into()];
    let found = related_files("/Library/Audio/Plug-Ins/HAL/ZoomAudioDevice.driver", "ZoomAudioDevice.driver", Some("com.zoom.ZoomAudioDevice"), &roots, &list_dir);
    let paths: Vec<&str> = found.iter().map(|r| r.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "/Users/me/Library/Preferences/com.zoom.ZoomAudioDevice.plist",
            "/Users/me/Library/Preferences/zoomaudiodevice.log",
            "/Library/Application Support/ZoomAudioDevice",
            "/ZoomAudioDevice-notes",
        ],
        "whatever the case, once each, no hidden or system folder"
    );
    assert!(found[2].is_directory);
}

#[test]
fn the_plugin_itself_is_not_related() {
    let d = disk(&[("/Library/Audio/Plug-Ins/HAL", vec![entry("X.driver", true)])]);
    let list_dir = |f: &str| d.get(f).cloned();
    let found = related_files("/Library/Audio/Plug-Ins/HAL/X.driver", "X.driver", None, &["/Library/Audio/Plug-Ins/HAL".into()], &list_dir);
    assert!(found.is_empty());
}

#[test]
fn bundle_identifier_of_drivers_only() {
    let read = |path: &str| {
        (path == "/HAL/A.driver/Contents/Info.plist").then(|| {
            let mut d = plist::Dictionary::new();
            d.insert("CFBundleIdentifier".into(), plist::Value::String("com.example.a".into()));
            d
        })
    };
    assert_eq!(driver_bundle_identifier("/HAL/A.driver", true, &read).as_deref(), Some("com.example.a"));
    assert_eq!(driver_bundle_identifier("/HAL/A.driver", false, &read), None);
    assert_eq!(driver_bundle_identifier("/HAL/A.component", true, &read), None);
}

#[test]
fn names_of_removals() {
    assert_eq!(removal_name(&[("Audio", "X.driver")], 0), "Audio Plugin - X.driver");
    assert_eq!(removal_name(&[("Audio", "X.driver")], 2), "Audio Plugin - X.driver (+2)");
    assert_eq!(removal_name(&[("Fonts", "a.otf"), ("Fonts", "b.otf")], 0), "Fonts Plugins (2 items)");
    assert_eq!(removal_name(&[("Fonts", "a.otf"), ("Audio", "b")], 0), "Mixed Plugins (2 items)");
    assert_eq!(search_name("ZoomAudioDevice.driver"), "ZoomAudioDevice");
}
