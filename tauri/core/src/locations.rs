//! Folders searched for an app's files, for orphaned files and for plug-ins (port of
//! PwareCleaner/Logic/Locations.swift and of `listAppSupportDirectories` in Logic.swift).

use std::collections::BTreeMap;

/// The folders of the search. `cache_dir` and `temp_dir` are the user's own Darwin folders
/// (`confstr(_CS_DARWIN_USER_CACHE_DIR)` and `_CS_DARWIN_USER_TEMP_DIR`); they are left out
/// when empty, where the Swift app added an empty path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Locations {
    pub apps: Vec<String>,
    pub reverse: Vec<String>,
    pub plugins: BTreeMap<&'static str, Vec<String>>,
}

impl Locations {
    /// `app_support_entries` are the entries of ~/Library/Application Support that are
    /// folders (see `app_support_subfolders`).
    pub fn new<S: AsRef<str>>(home: &str, cache_dir: &str, temp_dir: &str, app_support_entries: &[S]) -> Self {
        let h = |p: &str| format!("{home}{p}");
        let mut apps = vec![
            home.to_string(),
            h("/.config"),
            h("/Documents"),
            h("/Desktop"), // for Steam game shortcuts
            h("/Applications"),
            h("/Library"),
            h("/Library/Application Scripts"),
            h("/Library/Application Support"),
            h("/Library/Application Support/CrashReporter"),
            h("/Library/Application Support/Steam/steamapps"),
            h("/Library/Application Support/Steam/steamapps/common"),
            h("/Library/Application Support/com.apple.sharedfilelist/com.apple.LSSharedFileList.ApplicationRecentDocuments"),
            h("/Library/Containers"),
            h("/Library/Caches"),
            h("/Library/Caches/com.apple.helpd/Generated"),
            h("/Library/Caches/com.crashlytics"),
            h("/Library/Caches/com.google.SoftwareUpdate"),
            h("/Library/Caches/com.google.Keystone"),
            h("/Library/Caches/org.sparkle-project.Sparkle"),
            h("/Library/Caches/com.segment.analytics"),
            h("/Library/Caches/SentryCrash"),
            h("/Library/Caches/Rollbar"),
            h("/Library/Caches/Amplitude"),
            h("/Library/Caches/Realm"),
            h("/Library/Caches/Parse"),
            h("/Library/Group Containers"),
            h("/Library/HTTPStorages"),
            h("/Library/Internet Plug-Ins"),
            h("/Library/LaunchAgents"),
            h("/Library/Logs"),
            h("/Library/Logs/DiagnosticReports"),
            h("/Library/Preferences"),
            h("/Library/PreferencePanes"),
            h("/Library/Preferences/ByHost"),
            h("/Library/Saved Application State"),
            h("/Library/Services"),
            h("/Library/WebKit"),
        ];
        apps.extend(
            [
                "/Applications",
                "/Users/Shared",
                "/Users/Library",
                "/Users/Shared/Library/Application Support",
                "/Library",
                "/Library/Application Support",
                "/Library/Application Support/CrashReporter",
                "/Library/Caches",
                "/Library/Extensions",
                "/Library/Internet Plug-Ins",
                "/Library/LaunchAgents",
                "/Library/LaunchDaemons",
                "/Library/Logs",
                "/Library/Logs/DiagnosticReports",
                "/Library/Preferences",
                "/Library/PrivilegedHelperTools",
                "/private/var/db/receipts",
                "/private/tmp",
                "/usr/local/bin",
                "/usr/local/etc",
                "/usr/local/opt",
                "/usr/local/sbin",
                "/usr/local/share",
                "/usr/local/var",
            ]
            .map(String::from),
        );
        apps.extend([cache_dir, temp_dir].into_iter().filter(|d| !d.is_empty()).map(String::from));
        apps.extend(app_support_subfolders(app_support_entries).into_iter().map(|f| h(&format!("/Library/Application Support/{f}"))));

        let mut reverse: Vec<String> = [
            "/Library/Application Scripts",
            "/Library/Application Support",
            "/Library/Application Support/Caches",
            "/Library/Application Support/com.apple.sharedfilelist/com.apple.LSSharedFileList.ApplicationRecentDocuments",
            "/Library/Containers",
            "/Library/Group Containers",
            "/Library/Caches",
            "/Library/HTTPStorages",
            "/Library/Internet Plug-Ins",
            "/Library/LaunchAgents",
            "/Library/Logs",
            "/Library/Preferences",
            "/Library/PreferencePanes",
            "/Library/Preferences/ByHost",
            "/Library/Saved Application State",
            "/Library/WebKit",
        ]
        .iter()
        .map(|p| h(p))
        .collect();
        reverse.extend(
            [
                "/Users/Shared/Library/Application Support",
                "/Library/Application Support",
                "/Library/Application Support/CrashReporter",
                "/Library/Internet Plug-Ins",
                "/Library/LaunchAgents",
                "/Library/LaunchDaemons",
                "/Library/PrivilegedHelperTools",
            ]
            .map(String::from),
        );

        let both = |system: &[&str], user: &[&str]| -> Vec<String> {
            user.iter().map(|p| h(p)).chain(system.iter().map(|p| p.to_string())).collect()
        };
        let system_then_user = |name: &str| vec![format!("/Library/{name}"), h(&format!("/Library/{name}"))];
        let mut plugins = BTreeMap::new();
        plugins.insert(
            "Audio",
            both(
                &[
                    "/Library/Audio/Plug-Ins/HAL",
                    "/Library/Audio/Plug-Ins/VST",
                    "/Library/Audio/Plug-Ins/VST3",
                    "/Library/Audio/Plug-Ins/CLAP",
                    "/Library/Audio/Plug-Ins/Components",
                    "/Library/Application Support/Avid/Audio/Plug-Ins",
                    "/Library/Application Support/Digidesign/Plug-Ins",
                ],
                &[
                    "/Library/Audio/Plug-Ins/Components",
                    "/Library/Audio/Plug-Ins/HAL",
                    "/Library/Audio/Plug-Ins/MAS",
                    "/Library/Audio/Plug-Ins/VST",
                    "/Library/Audio/Plug-Ins/VST3",
                    "/Library/Audio/Plug-Ins/CLAP",
                ],
            ),
        );
        plugins.insert("PreferencePanes", system_then_user("PreferencePanes"));
        plugins.insert("QuickLook", system_then_user("QuickLook"));
        plugins.insert("Screen Savers", system_then_user("Screen Savers"));
        plugins.insert("Internet Plug-Ins", system_then_user("Internet Plug-Ins"));
        plugins.insert("Core Image", system_then_user("CoreImage"));
        plugins.insert("ColorPickers", system_then_user("ColorPickers"));
        plugins.insert("Fonts", vec![h("/Library/Fonts")]);
        plugins.insert("Dictionaries", system_then_user("Dictionaries"));
        plugins.insert("Automator", system_then_user("Automator"));
        plugins.insert("Safari Extensions", system_then_user("Safari/Extensions"));
        plugins.insert(
            "Motion Templates",
            vec![h("/Movies/Motion Templates"), "/Library/Application Support/Final Cut Pro System Support/Plug-ins".into()],
        );
        plugins.insert("Spotlight", system_then_user("Spotlight"));
        plugins.insert("Services", system_then_user("Services"));
        plugins.insert("Address Book", vec![h("/Library/Address Book Plug-Ins")]);
        plugins.insert("Contextual Menu", system_then_user("Contextual Menu Items"));
        plugins.insert("Input Methods", system_then_user("Input Methods"));
        plugins.insert("Widgets", system_then_user("Widgets"));

        Locations { apps, reverse, plugins }
    }
}

/// Folders of ~/Library/Application Support that the search of an app's files also opens,
/// from the names of the entries there that are folders: all but those of macOS.
pub fn app_support_subfolders<S: AsRef<str>>(folder_names: &[S]) -> Vec<String> {
    const EXCLUSIONS: &[&str] = &[
        "MobileSync", ".DS_Store", "Xcode", "SyncServices", "networkserviceproxy", "DiskImages",
        "CallHistoryTransactions", "App Store", "CloudDocs", "icdd", "iCloud", "Instruments",
        "AddressBook", "FaceTime", "AskPermission", "CallHistoryDB",
    ];
    folder_names
        .iter()
        .map(AsRef::as_ref)
        .filter(|name| !EXCLUSIONS.contains(name) && !contains_word_com_apple(name))
        .map(String::from)
        .collect()
}

/// True when `name` contains "com.apple" as whole words (the regular expression
/// `\bcom\.apple\b` of the Swift app): "com.apple.Foo" but not "com.applesauce".
fn contains_word_com_apple(name: &str) -> bool {
    const WORD: &str = "com.apple";
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    name.match_indices(WORD).any(|(start, _)| {
        let before = name[..start].chars().next_back();
        let after = name[start + WORD.len()..].chars().next();
        !before.is_some_and(is_word) && !after.is_some_and(is_word)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_support_folders_of_macos_are_left_out() {
        let names = ["Xcode", "com.apple.TCC", "com.applesauce", "Foo", "my.com.apple.x", "iCloud", "Code"];
        assert_eq!(app_support_subfolders(&names), ["com.applesauce", "Foo", "Code"]);
    }

    #[test]
    fn locations_follow_the_swift_lists() {
        let l = Locations::new("/Users/me", "/var/folders/x/C/", "", &["Code"]);
        assert_eq!(l.reverse.len(), 23);
        assert_eq!(l.reverse[0], "/Users/me/Library/Application Scripts");
        assert_eq!(l.reverse.last().unwrap(), "/Library/PrivilegedHelperTools");
        assert!(l.apps.contains(&"/var/folders/x/C/".to_string()));
        assert!(!l.apps.contains(&String::new()), "an unknown Darwin folder is not searched");
        assert_eq!(l.apps.last().unwrap(), "/Users/me/Library/Application Support/Code");
        assert_eq!(l.plugins.len(), 18);
        assert_eq!(l.plugins["QuickLook"], ["/Library/QuickLook", "/Users/me/Library/QuickLook"]);
        assert_eq!(l.plugins["Audio"].len(), 13);
    }
}
