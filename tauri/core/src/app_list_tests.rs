use super::*;
use std::collections::HashMap;
use std::fs;

struct Folder(String);

impl Folder {
    fn new(test: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("pware-applist-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Folder(dir.to_str().unwrap().to_string())
    }
    fn path(&self, relative: &str) -> String {
        format!("{}/{relative}", self.0)
    }
    /// A bundle with an Info.plist made of `keys`.
    fn app(&self, relative: &str, keys: &[(&str, plist::Value)]) -> String {
        let path = self.path(relative);
        fs::create_dir_all(format!("{path}/Contents/MacOS")).unwrap();
        let info: plist::Dictionary = keys.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
        plist::Value::Dictionary(info).to_file_xml(format!("{path}/Contents/Info.plist")).unwrap();
        path
    }
    fn file(&self, relative: &str) {
        let p = self.path(relative);
        fs::create_dir_all(std::path::Path::new(&p).parent().unwrap()).unwrap();
        fs::write(p, b"").unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn s(text: &str) -> plist::Value {
    plist::Value::String(text.into())
}

#[derive(Default)]
struct FakeSystem {
    metadata: HashMap<String, Metadata>,
    signing: HashMap<String, Signing>,
    localized: HashMap<String, String>,
    sizes: HashMap<String, i64>,
}

impl AppSystem for FakeSystem {
    fn metadata(&self, path: &str) -> Option<Metadata> {
        self.metadata.get(path).cloned()
    }
    fn signing(&self, path: &str) -> Signing {
        self.signing.get(path).cloned().unwrap_or_default()
    }
    fn localized_name(&self, path: &str) -> Option<String> {
        self.localized.get(path).cloned()
    }
    fn size_on_disk(&self, path: &str) -> i64 {
        self.sizes.get(path).copied().unwrap_or(42)
    }
}

fn groups(list: &[&str]) -> plist::Dictionary {
    let mut d = plist::Dictionary::new();
    d.insert("com.apple.security.application-groups".into(), plist::Value::Array(list.iter().map(|g| s(g)).collect()));
    d
}

#[test]
fn bundles_are_collected_without_links_restricted_apps_or_bundle_contents() {
    let f = Folder::new("collect");
    let a = f.app("Applications/Alpha.app", &[]);
    f.app("Applications/Alpha.app/Contents/Helpers/Inner.app", &[]);
    let b = f.app("Applications/Tools/Beta.app", &[]);
    f.app("Applications/PwareCleaner.app", &[]);
    // Seen on the Mac: the Sparkle updater inside the Swift app was listed as an app.
    f.app("Applications/PwareCleaner.app/Contents/Frameworks/Sparkle.framework/Versions/B/Updater.app", &[]);
    f.app("Applications/Safari.app", &[]);
    std::os::unix::fs::symlink(&b, f.path("Applications/Linked.app")).unwrap();
    std::os::unix::fs::symlink(f.path("Applications/Tools"), f.path("Applications/ToolsLink")).unwrap();

    let folders = [f.path("Applications")];
    assert_eq!(collect_app_paths(&folders, false, "PwareCleaner"), [a.clone(), b.clone()]);
    let all = collect_app_paths(&folders, true, "PwareCleaner");
    assert_eq!(all.len(), 4, "macOS apps are listed when asked: {all:?}");
    assert_eq!(apps_linked_into(&folders), [fs::canonicalize(&b).unwrap().to_str().unwrap().to_string()]);
}

#[test]
fn spotlight_gives_the_name_and_the_bundle_the_version() {
    let f = Folder::new("metadata");
    let path = f.app("Applications/Foo.app", &[("CFBundleShortVersionString", s("2.1")), ("CFBundleVersion", s("210"))]);
    let mut system = FakeSystem::default();
    system.metadata.insert(
        path.clone(),
        Metadata { display_name: Some("Foo Pro.app".into()), bundle_identifier: Some("com.foo.Pro".into()), logical_size: Some(0), ..Default::default() },
    );
    system.signing.insert(path.clone(), Signing { team_identifier: Some("ABCDE12345".into()), entitlements: Some(groups(&["ABCDE12345.foo"])) });
    let app = app_info(&path, "/Users/me", &system).unwrap();
    assert_eq!((app.app_name.as_str(), app.bundle_identifier.as_str(), app.version.as_str()), ("Foo Pro", "com.foo.Pro", "2.1"));
    assert_eq!(app.build_number.as_deref(), Some("210"));
    assert_eq!(app.bundle_size, 42, "no size from Spotlight: measured");
    assert!(app.system, "outside the home folder");
    assert_eq!(app.team_identifier.as_deref(), Some("ABCDE12345"));
    assert_eq!(app.app_groups, ["ABCDE12345.foo"]);
    assert_eq!(app.entitlements.as_deref(), Some(&["ABCDE12345.foo".to_string()][..]));
}

#[test]
fn without_spotlight_the_bundle_and_the_finder_name_are_used() {
    let f = Folder::new("bundle");
    let path = f.app("Applications/Bar.app", &[("CFBundleIdentifier", s("org.bar.Bar")), ("CFBundleVersion", s("7"))]);
    let mut system = FakeSystem::default();
    system.localized.insert(path.clone(), "Barre.app".into());
    let app = app_info(&path, "/Users/me", &system).unwrap();
    assert_eq!((app.app_name.as_str(), app.version.as_str()), ("Barre", ""));
    assert_eq!(app.build_number.as_deref(), Some("7"));
    assert_eq!(app.entitlements, None, "no entitlements in the signature");

    // With Spotlight, its name wins; the version falls back to CFBundleVersion.
    system.metadata.insert(path.clone(), Metadata { display_name: Some("Bar".into()), bundle_identifier: Some("org.bar.Bar".into()), ..Default::default() });
    let app = app_info(&path, "/Users/me", &system).unwrap();
    assert_eq!((app.app_name.as_str(), app.version.as_str(), app.build_number.as_deref()), ("Bar", "7", None));

    // Spotlight, but no version at all in the bundle: the bundle is read instead.
    let bare = f.app("Applications/Bare.app", &[("CFBundleIdentifier", s("org.bare"))]);
    system.metadata.insert(bare.clone(), Metadata { display_name: Some("Bare".into()), bundle_identifier: Some("org.bare".into()), ..Default::default() });
    system.localized.insert(bare.clone(), "Nu.app".into());
    assert_eq!(app_info(&bare, "/Users/me", &system).unwrap().app_name, "Nu");
}

#[test]
fn ios_apps_are_read_from_their_inner_bundle() {
    let f = Folder::new("wrapped");
    let outer = f.path("Applications/Game.app");
    let inner = f.app("Applications/Game.app/Wrapper/GameInner.app", &[("CFBundleIdentifier", s("com.game.ios"))]);
    let app = app_info(&outer, "/Users/me", &FakeSystem::default()).unwrap();
    assert_eq!(app.path, inner);
    assert!(app.wrapped);
    assert_eq!(app.app_name, "Game");
}

#[test]
fn steam_launchers_point_to_their_game() {
    let f = Folder::new("steam");
    let home = f.path("home");
    let launcher = format!("{home}/Applications/helltaker.app");
    fs::create_dir_all(format!("{launcher}/Contents/MacOS")).unwrap();
    f.app("home/Library/Application Support/Steam/steamapps/common/helltaker/Helltaker.app", &[("CFBundleShortVersionString", s("1.0"))]);
    let app = app_info(&launcher, &home, &FakeSystem::default()).unwrap();
    assert!(app.steam);
    assert_eq!(app.path, launcher);
    assert_eq!(app.app_name, "Helltaker");
    assert_eq!(app.bundle_identifier, "com.no.bundleid");
}

// Seen on the Mac: an app put back by Undo Removal was listed without a size until the next
// refresh, Spotlight not having read it yet.
#[test]
fn apps_spotlight_does_not_know_get_their_size_measured() {
    let f = Folder::new("sizes");
    let home = f.path("home");
    let plain = f.app("home/Applications/Plain.app", &[("CFBundleIdentifier", s("org.plain"))]);
    let known = f.app("home/Applications/Known.app", &[("CFBundleShortVersionString", s("1.0"))]);
    let outer = f.path("home/Applications/Game.app");
    f.app("home/Applications/Game.app/Wrapper/GameInner.app", &[("CFBundleIdentifier", s("com.game.ios"))]);
    let launcher = format!("{home}/Applications/helltaker.app");
    fs::create_dir_all(format!("{launcher}/Contents/MacOS")).unwrap();
    f.app("home/Library/Application Support/Steam/steamapps/common/helltaker/Helltaker.app", &[("CFBundleShortVersionString", s("1.0"))]);
    let mut system = FakeSystem::default();
    system.metadata.insert(
        known.clone(),
        Metadata { display_name: Some("Known".into()), bundle_identifier: Some("org.known".into()), logical_size: Some(7), ..Default::default() },
    );
    system.sizes.insert(outer.clone(), 1000);

    let mut apps = sorted_apps(&[f.path("home/Applications")], false, "PwareCleaner", &home, &system);
    let sizes = |apps: &[AppInfo]| apps.iter().map(|a| (a.app_name.clone(), a.bundle_size)).collect::<Vec<_>>();
    let named = |list: &[(&str, i64)]| list.iter().map(|(n, s)| (n.to_string(), *s)).collect::<Vec<_>>();
    assert_eq!(sizes(&apps), named(&[("Game", 0), ("Helltaker", 0), ("Known", 7), ("Plain", 0)]), "read from the bundle: no size");

    measure_missing_sizes(&mut apps, &system);
    assert_eq!(
        sizes(&apps),
        named(&[("Game", 1000), ("Helltaker", 0), ("Known", 7), ("Plain", 42)]),
        "measured, the outer bundle for an iOS app; Spotlight's size is kept, a Steam launcher has none"
    );
    assert_eq!(apps[3].path, plain);
}

#[test]
fn web_apps_are_recognized() {
    let f = Folder::new("webapp");
    let path = f.app("Applications/Docs.app", &[("CFBundleIdentifier", s("com.google.Chrome.app.x")), ("CFBundleExecutable", s("app_mode_loader"))]);
    assert!(app_info(&path, "/Users/me", &FakeSystem::default()).unwrap().web_app);
}

#[test]
fn entitlement_names_come_from_the_signature_and_the_bundle() {
    let f = Folder::new("entitlements");
    let path = f.app("Applications/Writer.app", &[]);
    f.file("Applications/Writer.app/Contents/MacOS/WriterCore");
    f.file("Applications/Writer.app/Contents/MacOS/Elec");
    f.file("Applications/Writer.app/Contents/MacOS/Electron");
    f.file("Applications/Writer.app/Contents/MacOS/.hidden-file");
    f.app("Applications/Writer.app/Contents/SharedSupport/wpscloudsvr.app", &[]);
    f.file("Applications/Writer.app/Contents/SharedSupport/wpscloudsvr.app/Contents/MacOS/cloudsvr");
    let mut ents = groups(&["group.writer"]);
    ents.insert("com.apple.developer.icloud-container-identifiers".into(), plist::Value::Array(vec![s("iCloud.writer")]));
    assert_eq!(
        entitlement_names(&path, Some(&ents)).unwrap(),
        ["group.writer", "iCloud.writer", "WriterCore", "wpscloudsvr", "cloudsvr"]
    );
    assert_eq!(entitlement_names(&path, None), None);
}

#[test]
fn installed_apps_for_the_orphan_search() {
    let listed = AppInfo { path: "/Applications/A.app".into(), bundle_identifier: "a".into(), ..Default::default() };
    let same_by_link = AppInfo { path: "/Applications/A.app".into(), bundle_identifier: "a".into(), ..Default::default() };
    let linked = AppInfo { path: "/Users/Shared/B.app".into(), bundle_identifier: "b".into(), ..Default::default() };
    let ls = AppInfo { path: "/opt/C.app".into(), bundle_identifier: "c".into(), ..Default::default() };
    let apps = installed_apps_for_orphans(&[listed], &[same_by_link, linked], &[ls]);
    let summary: Vec<(&str, bool)> = apps.iter().map(|a| (a.bundle_identifier.as_str(), a.listed)).collect();
    assert_eq!(summary, [("a", true), ("b", true), ("c", false)]);
}

#[test]
fn restricted_apps_are_known_by_their_bundle_name() {
    assert!(is_restricted("/Applications/Safari.app", "PwareCleaner"));
    assert!(is_restricted("/System/Volumes/Preboot/Cryptexes/App/System/Applications/Safari.app/", "PwareCleaner"));
    assert!(is_restricted("/Applications/PwareCleaner.app", "PwareCleaner"));
    assert!(is_restricted("/Users/ann/Applications/PwareCleaner.app", "PwareCleaner"));
    assert!(!is_restricted("/Applications/Safari Technology Preview.app", "PwareCleaner"));
    assert!(!is_restricted("/Users/ann/Library/Caches/PwareCleaner-build/test/Test.app", "PwareCleaner"));
}
