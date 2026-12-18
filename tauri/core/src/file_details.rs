//! What the files view shows about an app and each of its files (port of the parts of
//! PwareCleaner/Logic/Utilities.swift, AppInfoFetch.swift and Views/FilesView/FileCategory.swift
//! the view uses): the architecture of the app, its update source, the badges of a file and
//! its category.

use std::io::Read;

use crate::paths;

/// The architectures of an app's executable (`Arch`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Arch {
    Arm,
    Intel,
    Universal,
    /// Unknown, or no executable.
    Empty,
}

const CPU_TYPE_ARM64: u32 = 0x0100_000c;
const CPU_TYPE_X86_64: u32 = 0x0100_0007;

/// The architecture of the executable of the app at `app_path` (`checkAppBundleArchitecture`).
pub fn app_architecture(app_path: &str) -> Arch {
    let Ok(info) = plist::Value::from_file(format!("{app_path}/Contents/Info.plist")) else { return Arch::Empty };
    let Some(name) = info.as_dictionary().and_then(|d| d.get("CFBundleExecutable")).and_then(plist::Value::as_string) else {
        return Arch::Empty;
    };
    let Ok(mut file) = std::fs::File::open(format!("{app_path}/Contents/MacOS/{name}")) else { return Arch::Empty };
    // The header and up to 64 entries of a universal binary.
    let mut header = Vec::new();
    if file.by_ref().take(8 + 64 * 32).read_to_end(&mut header).is_err() {
        return Arch::Empty;
    }
    architecture(&header)
}

/// The architecture named by the start of a Mach-O file.
///
/// A universal binary is "universal" only when it holds both an ARM and an Intel slice: the
/// Swift app said "universal" for any universal binary with other than one slice, so one with
/// arm64 and arm64e slices was offered "Lipo Architectures", which strips the Intel slice it
/// does not have. 64-bit universal headers (`FAT_MAGIC_64`) are read too.
pub fn architecture(header: &[u8]) -> Arch {
    let word = |at: usize, big: bool| -> Option<u32> {
        let bytes: [u8; 4] = header.get(at..at + 4)?.try_into().ok()?;
        Some(if big { u32::from_be_bytes(bytes) } else { u32::from_le_bytes(bytes) })
    };
    let Some(magic) = word(0, true) else { return Arch::Empty };
    if magic == 0xcafe_babe || magic == 0xcafe_babf {
        let entry_size = if magic == 0xcafe_babe { 20 } else { 32 };
        let Some(count) = word(4, true) else { return Arch::Empty };
        let (mut arm, mut intel) = (false, false);
        for index in 0..count.min(64) as usize {
            match word(8 + index * entry_size, true) {
                Some(CPU_TYPE_ARM64) => arm = true,
                Some(CPU_TYPE_X86_64) => intel = true,
                Some(_) => {}
                None => return Arch::Empty,
            }
        }
        return match (arm, intel) {
            (true, true) => Arch::Universal,
            (true, false) => Arch::Arm,
            (false, true) => Arch::Intel,
            (false, false) => Arch::Empty,
        };
    }
    // A single architecture: the CPU type follows the magic, in the byte order of the file.
    let big = match magic {
        0xfeed_facf | 0xfeed_face => true,
        0xcffa_edfe | 0xcefa_edfe => false,
        _ => return Arch::Empty,
    };
    match word(4, big) {
        Some(CPU_TYPE_ARM64) => Arch::Arm,
        Some(CPU_TYPE_X86_64) => Arch::Intel,
        _ => Arch::Empty,
    }
}

/// The app updates itself with Sparkle (`AppCategoryDetector.checkForSparkle`): one of
/// Sparkle's keys in its Info.plist, except for Setapp apps (Setapp updates them).
pub fn uses_sparkle(info: &plist::Dictionary) -> bool {
    let keys = ["SUFeedURL", "SUFeedUrl", "SUPublicEDKey", "SUPublicDSAKeyFile", "SUEnableAutomaticChecks"];
    let setapp = info.get("CFBundleIdentifier").and_then(plist::Value::as_string).is_some_and(|id| id.ends_with("-setapp"));
    keys.iter().any(|k| info.contains_key(k)) && !setapp
}

/// The app comes from the App Store (`AppCategoryDetector.checkForAppStore`): the receipt of
/// a Mac app, or the iTunes metadata of an iPhone or iPad app.
pub fn from_app_store(app_path: &str, wrapped: bool, exists: &dyn Fn(&str) -> bool) -> bool {
    if wrapped {
        let outer = if exists(&format!("{app_path}/Wrapper")) {
            app_path.to_string()
        } else {
            parent(&parent(app_path))
        };
        if exists(&format!("{outer}/Wrapper/iTunesMetadata.plist")) {
            return true;
        }
    }
    exists(&format!("{app_path}/Contents/_MASReceipt/receipt"))
}

fn parent(path: &str) -> String {
    match path.trim_end_matches('/').rsplit_once('/') {
        Some(("", _)) => "/".to_string(),
        Some((parent, _)) => parent.to_string(),
        None => String::new(),
    }
}

/// An app inside a folder of /Applications or ~/Applications (`isNested`): PwareCleaner
/// leaves the folder alone, and says so next to the app.
pub fn is_nested(path: &str, home: &str) -> bool {
    if !path.contains("Applications") {
        return false;
    }
    let folder = parent(path);
    folder != "/Applications" && folder != format!("{home}/Applications")
}

/// The small symbol next to the name of a file (`folderImages`).
pub fn folder_badge(path: &str) -> Option<&'static str> {
    if path.contains("/Library/Containers/") || path.contains("/Library/Group Containers/") {
        Some("container")
    } else if path.contains("/Library/Application Scripts/") {
        Some("script")
    } else if path.contains(".plist") {
        Some("plist")
    } else {
        None
    }
}

/// The categories of the categorized view, in their order (`FileCategory`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    Application,
    Preferences,
    Caches,
    ApplicationSupport,
    Containers,
    Logs,
    LaunchAgents,
    SavedState,
    InternetPlugins,
    ApplicationScripts,
    SystemFiles,
    UserFiles,
    Other,
}

/// The category of a file (`categorizeFile`).
pub fn category(path: &str, home: &str) -> Category {
    let has = |part: &str| path.contains(part);
    if paths::extension(path) == Some("app") {
        Category::Application
    } else if has("/Library/Preferences") {
        Category::Preferences
    } else if has("/Library/Caches") {
        Category::Caches
    } else if has("/Library/Application Support") {
        Category::ApplicationSupport
    } else if has("/Library/Containers") || has("/Library/Group Containers") {
        Category::Containers
    } else if has("/Library/Logs") {
        Category::Logs
    } else if has("/LaunchAgents") || has("/LaunchDaemons") {
        Category::LaunchAgents
    } else if has("/Saved Application State") {
        Category::SavedState
    } else if has("/Internet Plug-Ins") {
        Category::InternetPlugins
    } else if has("/Application Scripts") {
        Category::ApplicationScripts
    } else if has("/Library/Extensions")
        || has("/Library/PrivilegedHelperTools")
        || has("/private/var/db/receipts")
        || has("/HTTPStorages")
        || has("/Library/WebKit")
    {
        Category::SystemFiles
    } else if path.starts_with(home) && !path.contains(&format!("{home}/Applications")) {
        Category::UserFiles
    } else {
        Category::Other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fat(magic: u32, cpus: &[u32]) -> Vec<u8> {
        let entry = if magic == 0xcafe_babe { 20 } else { 32 };
        let mut bytes = magic.to_be_bytes().to_vec();
        bytes.extend((cpus.len() as u32).to_be_bytes());
        for cpu in cpus {
            let mut slice = vec![0u8; entry];
            slice[..4].copy_from_slice(&cpu.to_be_bytes());
            bytes.extend(slice);
        }
        bytes
    }

    #[test]
    fn universal_binaries() {
        assert_eq!(architecture(&fat(0xcafe_babe, &[CPU_TYPE_X86_64, CPU_TYPE_ARM64])), Arch::Universal);
        assert_eq!(architecture(&fat(0xcafe_babf, &[CPU_TYPE_ARM64, CPU_TYPE_X86_64])), Arch::Universal);
        assert_eq!(architecture(&fat(0xcafe_babe, &[CPU_TYPE_ARM64])), Arch::Arm);
        // arm64 + arm64e (same CPU type): nothing to strip, not "universal".
        assert_eq!(architecture(&fat(0xcafe_babe, &[CPU_TYPE_ARM64, CPU_TYPE_ARM64])), Arch::Arm);
        assert_eq!(architecture(&fat(0xcafe_babe, &[7, 18])), Arch::Empty);
        // Cut short.
        assert_eq!(architecture(&fat(0xcafe_babe, &[CPU_TYPE_ARM64, CPU_TYPE_X86_64])[..20]), Arch::Empty);
    }

    #[test]
    fn single_architecture() {
        let mut arm = 0xfeed_facf_u32.to_le_bytes().to_vec();
        arm.extend(CPU_TYPE_ARM64.to_le_bytes());
        assert_eq!(architecture(&arm), Arch::Arm);
        let mut intel = 0xfeed_facf_u32.to_be_bytes().to_vec();
        intel.extend(CPU_TYPE_X86_64.to_be_bytes());
        assert_eq!(architecture(&intel), Arch::Intel);
        assert_eq!(architecture(b"#!/bin/sh\n"), Arch::Empty);
        assert_eq!(architecture(&[]), Arch::Empty);
    }

    #[test]
    fn architecture_of_an_app() {
        let dir = std::env::temp_dir().join(format!("pware-arch-{}", std::process::id()));
        let app = dir.join("Test.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        let mut info = plist::Dictionary::new();
        info.insert("CFBundleExecutable".into(), "Test".into());
        plist::Value::Dictionary(info).to_file_xml(app.join("Contents/Info.plist")).unwrap();
        std::fs::write(app.join("Contents/MacOS/Test"), fat(0xcafe_babe, &[CPU_TYPE_X86_64, CPU_TYPE_ARM64])).unwrap();
        assert_eq!(app_architecture(app.to_str().unwrap()), Arch::Universal);
        std::fs::remove_file(app.join("Contents/MacOS/Test")).unwrap();
        assert_eq!(app_architecture(app.to_str().unwrap()), Arch::Empty);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn sparkle() {
        let mut info = plist::Dictionary::new();
        assert!(!uses_sparkle(&info));
        info.insert("SUFeedURL".into(), "https://example.com/appcast.xml".into());
        assert!(uses_sparkle(&info));
        info.insert("CFBundleIdentifier".into(), "com.example.app-setapp".into());
        assert!(!uses_sparkle(&info));
    }

    #[test]
    fn app_store() {
        let existing = ["/Applications/A.app/Contents/_MASReceipt/receipt", "/Applications/B.app/Wrapper", "/Applications/B.app/Wrapper/iTunesMetadata.plist"];
        let exists = |p: &str| existing.contains(&p);
        assert!(from_app_store("/Applications/A.app", false, &exists));
        assert!(!from_app_store("/Applications/C.app", false, &exists));
        assert!(from_app_store("/Applications/B.app", true, &exists));
        assert!(from_app_store("/Applications/B.app/Wrapper/B.app", true, &exists));
    }

    #[test]
    fn nested_apps() {
        let home = "/Users/ann";
        assert!(!is_nested("/Applications/A.app", home));
        assert!(!is_nested("/Users/ann/Applications/A.app", home));
        assert!(is_nested("/Applications/Tools/A.app", home));
        assert!(!is_nested("/Users/ann/Library/Caches/com.a", home));
    }

    #[test]
    fn badges() {
        assert_eq!(folder_badge("/Users/ann/Library/Containers/com.a"), Some("container"));
        assert_eq!(folder_badge("/Users/ann/Library/Group Containers/T.com.a"), Some("container"));
        assert_eq!(folder_badge("/Users/ann/Library/Application Scripts/com.a"), Some("script"));
        assert_eq!(folder_badge("/Users/ann/Library/Preferences/com.a.plist"), Some("plist"));
        assert_eq!(folder_badge("/Users/ann/Library/Caches/com.a"), None);
    }

    #[test]
    fn categories() {
        let home = "/Users/ann";
        assert_eq!(category("/Applications/A.app", home), Category::Application);
        assert_eq!(category("/Users/ann/Library/Preferences/com.a.plist", home), Category::Preferences);
        assert_eq!(category("/Users/ann/Library/Group Containers/T.com.a", home), Category::Containers);
        assert_eq!(category("/Library/LaunchDaemons/com.a.plist", home), Category::LaunchAgents);
        assert_eq!(category("/Library/PrivilegedHelperTools/com.a.helper", home), Category::SystemFiles);
        assert_eq!(category("/Users/ann/.a", home), Category::UserFiles);
        assert_eq!(category("/Users/ann/Applications/A Folder", home), Category::Other);
        assert_eq!(category("/usr/local/bin/a", home), Category::Other);
    }
}
