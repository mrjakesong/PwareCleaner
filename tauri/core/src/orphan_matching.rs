//! Extra rules of the orphaned files search (port of PwareCleaner/Logic/OrphanMatching.swift).
//!
//! The search knows that a file belongs to an installed app when its path contains the
//! app's bundle identifier, or its name when the name has 5 characters or more. Two cases
//! escape that: a folder named after the publisher only ("Riot Games" for
//! com.riotgames.RiotGames.RiotClient), and the files of an app with a short name ("Echo").
//! Both rules only ever keep a file out of the orphan list.

use std::collections::HashSet;

use crate::paths;

/// Parts of a bundle identifier that name neither a publisher nor a product: a folder
/// called "Helper" or "Desktop" says nothing about who owns it.
pub const GENERIC_PARTS: &[&str] = &[
    "com", "org", "net", "edu", "gov", "www", "info", "tech", "name", "cloud", "online", "site", "store", "studio",
    "app", "apps", "application", "mac", "macos", "osx", "ios", "desktop", "client", "helper", "agent", "daemon",
    "launcher", "updater", "installer", "software", "labs", "group", "team", "inc", "ltd", "llc", "gmbh",
];

/// Shorter parts are too common as ordinary words to protect a folder.
pub const MINIMUM_PUBLISHER_KEY_LENGTH: usize = 4;

/// App names of this length are handled here; longer ones by the general rule, and
/// shorter ones are never used (too many unrelated names start with two letters).
pub const SHORT_APP_NAME_LENGTHS: std::ops::RangeInclusive<usize> = 3..=4;

/// Lowercased letters and digits only, as the rest of the search compares names.
/// (Foundation's `alphanumerics` also counts combining marks; they are kept here too.)
pub fn normalized(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric() || is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

fn is_combining_mark(c: char) -> bool {
    matches!(c as u32, 0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F)
}

/// The parts of a bundle identifier that can name a publisher's or a product's folder.
pub fn publisher_keys(bundle_identifier: &str) -> HashSet<String> {
    bundle_identifier
        .split('.')
        .map(normalized)
        .filter(|p| p.chars().count() >= MINIMUM_PUBLISHER_KEY_LENGTH && !GENERIC_PARTS.contains(&p.as_str()))
        .collect()
}

/// The publisher keys of the installed apps. Only the apps of the app list give one: an
/// app found by LaunchServices protects its own files, and a vendor's updater
/// (GoogleUpdater) would otherwise keep the folders of every uninstalled app of the vendor.
pub fn publisher_keys_of_listed_apps<S: AsRef<str>>(listed_bundle_identifiers: &[S]) -> HashSet<String> {
    listed_bundle_identifiers.iter().flat_map(|id| publisher_keys(id.as_ref())).collect()
}

/// True when the item's whole name is one of the keys ("Riot Games" for "riotgames").
pub fn is_named_after_publisher(item_name: &str, publisher_keys: &HashSet<String>) -> bool {
    publisher_keys.contains(&normalized(item_name))
}

/// True when `item_name` starts with the short app name and the name ends there: end of
/// the item's name, a character that is not a letter, or a capital letter after a small
/// one ("EchoServer", "echo-1.log", "Echo.plist", but not "Echoes").
pub fn starts_with_short_app_name(item_name: &str, app_name: &str) -> bool {
    let name: Vec<char> = app_name.trim_matches(crate::text::is_horizontal_space).chars().collect();
    if !SHORT_APP_NAME_LENGTHS.contains(&name.len()) || !name.iter().all(|c| c.is_alphanumeric()) {
        return false;
    }
    let item: Vec<char> = item_name.chars().collect();
    if item.len() < name.len()
        || !item.iter().zip(&name).all(|(a, b)| a.to_lowercase().eq(b.to_lowercase()))
    {
        return false;
    }
    let Some(&next) = item.get(name.len()) else { return true };
    let last = item[name.len() - 1];
    if !next.is_alphabetic() {
        return true;
    }
    next.is_uppercase() && last.is_lowercase()
}

fn is_copy_rather_than_installation(path: &str, components: &[&str], home: &str, file_exists: &dyn Fn(&str) -> bool) -> bool {
    let name = paths::last_component(paths::deleting_extension(path)).to_lowercase();
    if name.starts_with("install ") || name.ends_with(" installer") {
        return true;
    }
    let personal_copies = ["Downloads", "Desktop", "Library/Mobile Documents", "Library/Developer/Xcode/Archives"];
    if personal_copies.iter().any(|folder| path.starts_with(&format!("{home}/{folder}/"))) {
        return true;
    }
    if components.iter().any(|c| {
        c.ends_with(".xcarchive") || *c == "Backups.backupdb" || *c == ".timemachine" || *c == "com.apple.TimeMachine.localsnapshots"
    }) {
        return true;
    }
    // Another volume that holds a system (a clone) or a Time Machine backup
    if components.len() > 3 && components[1] == "Volumes" {
        let root = format!("/Volumes/{}", components[2]);
        if file_exists(&format!("{root}/System/Library/CoreServices/SystemVersion.plist"))
            || file_exists(&format!("{root}/Backups.backupdb"))
            || file_exists(&format!("{root}/.timemachine"))
        {
            return true;
        }
    }
    false
}

/// Apps that LaunchServices knows outside the app folders of the settings (Discord in
/// ~/Library/Application Support/discord, Riot Client in /Users/Shared, a game on another
/// disk…): they are installed, so their files are not orphans. Used by the orphan search
/// only; the app list is not changed.
///
/// LaunchServices keeps the records of deleted apps, so a path counts only if its bundle
/// still exists, and not when it is: in a Trash, on a mounted disk image
/// (`excluded_volume_roots`), a build product (DerivedData, a build cache), inside another
/// app (its helpers: the app itself is listed), part of macOS, or already in `listed_paths`.
/// Nor when it is a copy rather than an installation, which would hide the orphans of the
/// app: an installer ("Install Foo.app"), an app in Downloads, on the Desktop or in iCloud
/// Drive, an Xcode archive, or an app on a volume that is a clone of a system or a Time
/// Machine backup. An app installed on another data disk (a game in a Steam library) counts.
pub fn launch_services_app_paths<S: AsRef<str>>(
    paths_found: &[S],
    listed_paths: &HashSet<String>,
    excluded_volume_roots: &[S],
    home: &str,
    file_exists: &dyn Fn(&str) -> bool,
) -> Vec<String> {
    const BUILD_FOLDERS: [&str; 4] = ["/DerivedData/", "/Library/Caches/", "/Build/Products/", "/Build/Intermediates.noindex/"];
    let volume_roots: Vec<&str> = excluded_volume_roots
        .iter()
        .map(|r| r.as_ref().strip_suffix('/').unwrap_or(r.as_ref()))
        .filter(|r| !r.is_empty())
        .collect();
    let mut seen = HashSet::new();
    let mut kept = Vec::new();
    for path in paths_found.iter().map(AsRef::as_ref) {
        let components = paths::components(path);
        let rejected = !path.starts_with('/')
            || !path.ends_with(".app")
            || listed_paths.contains(path)
            || !seen.insert(path.to_string())
            || path.starts_with("/System/")
            || path.starts_with("/Library/Apple/")
            || components.contains(&".Trash")
            || components.contains(&".Trashes")
            // Inside another app: one of the folders above it is an app bundle
            || components[..components.len() - 1].iter().any(|c| c.ends_with(".app"))
            || BUILD_FOLDERS.iter().any(|f| path.contains(f))
            || volume_roots.iter().any(|r| path == *r || path.starts_with(&format!("{r}/")))
            || is_copy_rather_than_installation(path, &components, home, file_exists);
        if !rejected && file_exists(path) {
            kept.push(path.to_string());
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    //! Same checks as Tests/unit/OrphanMatchingTests/main.swift.
    use super::*;

    fn set(items: &[&str]) -> HashSet<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn rule_1_publisher_folder() {
        let keys = publisher_keys("com.riotgames.RiotGames.RiotClient");
        assert!(is_named_after_publisher("Riot Games", &keys), "the folder 'Riot Games' belongs to an installed app of com.riotgames");
        assert!(is_named_after_publisher("riotgames", &keys), "the comparison ignores case and spaces");
        assert!(!is_named_after_publisher("Riot Games Old Launcher", &keys), "a longer name is not taken for the publisher folder");
        assert!(!is_named_after_publisher("com", &keys), "'com' is not a publisher");
        assert!(!keys.contains("com"), "generic parts (com, org, app…) are left out of the keys");

        let keys = publisher_keys("io.abc.App");
        assert!(keys.is_empty(), "parts shorter than 4 characters and generic parts give no key");
        assert!(!is_named_after_publisher("abc", &keys), "a 3-letter part does not protect a folder");
    }

    #[test]
    fn rule_2_short_app_name() {
        let yes = ["Echo", "EchoServer", "EchoData", "echo-2026-12-11.log", "Echo.plist", "echo 2"];
        for item in yes {
            assert!(starts_with_short_app_name(item, "Echo"), "{item} belongs to Echo");
        }
        for item in ["Echoes", "echolocation", "MyEcho"] {
            assert!(!starts_with_short_app_name(item, "Echo"), "{item} is not Echo's");
        }
        assert!(!starts_with_short_app_name("GoLand", "Go"), "names of fewer than 3 characters are never used");
        assert!(!starts_with_short_app_name("Notes Helper", "Notes"), "names of 5 characters or more are left to the general rule");
    }

    #[test]
    fn rule_3_apps_known_to_launch_services() {
        let existing = set(&[
            "/Users/someone/Library/Application Support/discord/app-0.0.427/Discord.app",
            "/Users/Shared/Riot Games/Riot Client.app",
            "/Volumes/Games/SteamLibrary/steamapps/common/Business Tour/BusinessTour.app",
            "/Applications/Firefox.app",
            "/Users/someone/.Trash/Old.app",
            "/Volumes/Some Installer/Some Installer.app",
            "/Users/someone/Library/Developer/Xcode/DerivedData/Echo-abc/Build/Products/Debug/Echo.app",
            "/Users/someone/Library/Caches/PwareCleaner-build/Build/Products/Release/PwareCleaner.app",
            "/Users/Shared/Riot Games/Riot Client.app/Contents/Frameworks/Riot Client Helper.app",
            "/System/Library/CoreServices/Finder.app",
            "/Library/Apple/System/Library/CoreServices/XProtect.app",
        ]);
        let mut known: Vec<String> = existing.iter().cloned().collect();
        known.push("/Users/someone/Downloads/Deleted.app".into());
        let kept = launch_services_app_paths(
            &known,
            &set(&["/Applications/Firefox.app"]),
            &["/Volumes/Some Installer".to_string()],
            "/Users/someone",
            &|p| existing.contains(p),
        );
        let has = |p: &str| kept.iter().any(|k| k == p);
        assert!(has("/Users/someone/Library/Application Support/discord/app-0.0.427/Discord.app"), "an app installed in Application Support (Discord) counts as installed");
        assert!(has("/Users/Shared/Riot Games/Riot Client.app"), "an app installed in /Users/Shared counts as installed");
        assert!(has("/Volumes/Games/SteamLibrary/steamapps/common/Business Tour/BusinessTour.app"), "an app installed on another disk counts as installed");
        assert!(!has("/Users/someone/Downloads/Deleted.app"), "a deleted app that LaunchServices still lists does not count");
        assert!(!has("/Users/someone/.Trash/Old.app"), "an app in the Trash does not count");
        assert!(!has("/Volumes/Some Installer/Some Installer.app"), "an app on a mounted disk image does not count");
        assert!(!kept.iter().any(|k| k.contains("/DerivedData/") || k.contains("/Caches/")), "build products do not count");
        assert!(!kept.iter().any(|k| k.contains(".app/")), "the helpers inside an app are left to the app");
        assert!(!kept.iter().any(|k| k.starts_with("/System/") || k.starts_with("/Library/Apple/")), "the apps of macOS are left out");
        assert!(!has("/Applications/Firefox.app"), "an app already in the app list is not added twice");
        assert_eq!(kept.len(), 3, "only the three installed apps are added");
    }

    #[test]
    fn rule_3_copies_are_not_installations() {
        let existing = set(&[
            "/Users/someone/Downloads/Install Foo.app",
            "/Users/someone/Downloads/Foo.app",
            "/Users/someone/Desktop/Bar.app",
            "/Users/someone/Library/Mobile Documents/com~apple~CloudDocs/Téléchargements/Install League of Legends euw.app",
            "/Applications/Install macOS Tahoe.app",
            "/Users/someone/Library/Developer/Xcode/Archives/2026-12-13/Echo 13-12-2026.xcarchive/Products/Applications/Echo.app",
            "/Volumes/Clone/Applications/Old.app",
            "/Volumes/Clone/System/Library/CoreServices/SystemVersion.plist",
            "/Volumes/TM/Backups.backupdb/Mac/2026-12-01-120000/Macintosh HD/Applications/Old.app",
            "/Volumes/TM2/2026-12-01-120000.previous/Macintosh HD - Data/Applications/Old.app",
            "/Volumes/TM2/.timemachine",
            "/Volumes/com.apple.TimeMachine.localsnapshots/Backups.backupdb/Mac/Data/Applications/Old.app",
            "/Volumes/Macintosh NVMe/SteamLibrary/steamapps/common/Business Tour/BusinessTour.app",
        ]);
        let all: Vec<String> = existing.iter().cloned().collect();
        let kept = launch_services_app_paths(&all, &HashSet::new(), &[], "/Users/someone", &|p| existing.contains(p));
        assert_eq!(
            kept,
            ["/Volumes/Macintosh NVMe/SteamLibrary/steamapps/common/Business Tour/BusinessTour.app"],
            "installers, apps in Downloads, on the Desktop or in iCloud Drive, Xcode archives, clones of a system and Time Machine backups do not count; an app on another data disk does"
        );
    }

    #[test]
    fn launch_services_apps_give_no_publisher_key() {
        let keys = publisher_keys_of_listed_apps(&["com.riotgames.RiotGames.RiotClient"]);
        assert!(keys.contains("riotgames"), "a listed app gives its publisher's key");
        assert!(!keys.contains("google") && !keys.contains("googleupdater"), "an app found by LaunchServices gives no publisher key");
    }
}
