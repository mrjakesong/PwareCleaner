use super::*;
use crate::matching::conditions;

const HOME: &str = "/Users/me";

fn app(bundle_identifier: &str, app_name: &str) -> InstalledApp {
    InstalledApp {
        path: format!("/Applications/{app_name}.app"),
        bundle_identifier: bundle_identifier.into(),
        app_name: app_name.into(),
        listed: true,
        ..Default::default()
    }
}

fn filter(apps: &[InstalledApp]) -> OrphanFilter {
    OrphanFilter::new(apps, &[] as &[&str], conditions(HOME)).unwrap()
}

fn always(_: &str) -> bool {
    true
}

fn orphan(f: &OrphanFilter, folder: &str, name: &str) -> bool {
    f.is_orphan(&format!("{HOME}{folder}"), name, &always)
}

#[test]
fn no_search_without_installed_apps() {
    assert!(OrphanFilter::new(&[], &[] as &[&str], vec![]).is_none());
    let mut only_launch_services = app("com.example.Thing", "Thing");
    only_launch_services.listed = false;
    assert!(OrphanFilter::new(&[only_launch_services], &[] as &[&str], vec![]).is_none());
}

#[test]
fn files_of_installed_apps_are_not_orphans() {
    let f = filter(&[app("com.example.Thingamajig", "Thingamajig")]);
    assert!(!orphan(&f, "/Library/Preferences", "com.example.Thingamajig.plist"), "bundle identifier in the path");
    assert!(!orphan(&f, "/Library/Application Support", "Thingamajig"), "app name of 5 characters or more");
    assert!(orphan(&f, "/Library/Application Support", "Gone App"), "nothing ties it to an installed app");
    assert!(orphan(&f, "/Library/Preferences", "com.other.Gone.plist"));
}

#[test]
fn short_names_need_the_short_name_rule() {
    let f = filter(&[app("net.short.Echo", "Echo")]);
    assert!(!orphan(&f, "/Library/Logs", "EchoServer"));
    assert!(orphan(&f, "/Library/Logs", "Echoes"), "a name of 4 letters does not match everywhere");
    let f = filter(&[app("io.ab.Ab", "Ab")]);
    assert!(orphan(&f, "/Library/Logs", "Abacus"), "2-letter names never protect a file");
}

#[test]
fn publisher_folders_are_kept_for_listed_apps_only() {
    let riot = app("com.riotgames.RiotGames.RiotClient", "Riot Client");
    assert!(!orphan(&filter(std::slice::from_ref(&riot)), "/Library/Application Support", "Riot Games"));

    let mut only_launch_services = app("com.examplesoft.Updater", "Updater");
    only_launch_services.listed = false;
    let f = filter(&[riot, only_launch_services]);
    assert!(orphan(&f, "/Library/Application Support", "Examplesoft"), "an updater does not keep its vendor's folders");
    let f = filter(&[app("com.examplesoft.Updater", "Updater")]);
    assert!(!orphan(&f, "/Library/Application Support", "Examplesoft"), "a listed app does");
}

#[test]
fn entitlements_tie_files_to_their_app() {
    let mut a = app("com.example.Viewer", "Viewer");
    a.entitlements = vec!["com.example.shared-cache".into()];
    let f = filter(&[a]);
    assert!(!orphan(&f, "/Library/Caches", "com.example.shared-cache"));
}

#[test]
fn skip_words_hide_system_and_vendor_names() {
    let f = filter(&[app("com.example.Viewer", "Viewer")]);
    assert!(!orphan(&f, "/Library/Preferences", "com.apple.dock.plist"));
    assert!(!orphan(&f, "/Library/Caches", "com.microsoft.autoupdate"));
    assert!(!orphan(&f, "/Library/Application Support", ".DS_Store"));
    assert!(!orphan(&f, "/Library/Caches", "6F9619FF-8B86-D011-B42D-00C04FC964FF"), "UUID names never name an app");
}

#[test]
fn vendor_words_do_not_hide_group_containers() {
    let f = filter(&[app("com.example.Viewer", "Viewer")]);
    assert!(orphan(&f, "/Library/Group Containers", "UBF8T346G9.Office"), "Office was uninstalled");
    assert!(!orphan(&f, "/Library/Group Containers", "group.com.apple.notes"), "Apple stays hidden everywhere");
}

#[test]
fn group_containers_of_installed_apps_are_kept() {
    let mut office = app("com.microsoft.Word", "Microsoft Word");
    office.team_identifier = Some("ubf8t346g9".into());
    office.app_groups = vec!["UBF8T346G9.ms".into()];
    let f = filter(&[office.clone()]);
    assert!(!orphan(&f, "/Library/Group Containers", "UBF8T346G9.OfficeOsfWebHost"), "same team");
    assert!(!orphan(&f, "/Library/Group Containers", "group.UBF8T346G9.something"), "team after group.");
    assert!(!orphan(&f, "/Library/Group Containers", "ubf8t346g9.ms"), "app group, any case");
    assert!(orphan(&f, "/Library/Group Containers", "ABCDE12345.other"));

    // The team of an app only LaunchServices knows protects nothing.
    let mut updater = office;
    updater.listed = false;
    let f = filter(&[app("com.example.Viewer", "Viewer"), updater]);
    assert!(orphan(&f, "/Library/Group Containers", "UBF8T346G9.OfficeOsfWebHost"));
    assert!(!orphan(&f, "/Library/Group Containers", "UBF8T346G9.ms"), "its own app group still counts");
}

#[test]
fn conditions_apply_only_when_their_app_is_installed() {
    let viewer = app("com.example.Viewer", "Viewer");
    let f = filter(std::slice::from_ref(&viewer));
    assert!(orphan(&f, "/Library/Application Support", "BraveSoftware"));
    let f = filter(&[viewer.clone(), app("com.brave.Browser", "Brave Browser")]);
    assert!(!orphan(&f, "/Library/Application Support", "BraveSoftware"));

    let jetbrains_forced = conditions(HOME)
        .into_iter()
        .map(|c| c.existing_force_paths(&|p: &str| p.ends_with("/Logs/JetBrains/")))
        .collect();
    let f = OrphanFilter::new(&[viewer, app("com.jetbrains.intellij", "IntelliJ IDEA")], &[] as &[&str], jetbrains_forced)
        .unwrap();
    assert!(!orphan(&f, "/Library/Logs", "JetBrains"));
}

#[test]
fn excluded_paths_are_never_shown() {
    let apps = [app("com.example.Viewer", "Viewer")];
    let excluded = [format!("{HOME}/Library/Application Support/Keep Me"), String::new()];
    let f = OrphanFilter::new(&apps, &excluded, vec![]).unwrap();
    assert!(!orphan(&f, "/Library/Application Support", "Keep Me"));
    assert!(orphan(&f, "/Library/Application Support", "Gone App"), "an empty exclusion hides nothing");
}

#[test]
fn unsupported_file_types_are_not_shown() {
    let f = filter(&[app("com.example.Viewer", "Viewer")]);
    assert!(!f.is_orphan(&format!("{HOME}/Library/Caches"), "gone.sock", &|_: &str| false));
}

#[test]
fn search_reads_the_folders_in_order() {
    let root = std::env::temp_dir().join(format!("pware-orphans-{}", std::process::id()));
    let support = root.join("Application Support");
    let prefs = root.join("Preferences");
    std::fs::create_dir_all(support.join("Gone App")).unwrap();
    std::fs::create_dir_all(support.join("Viewer")).unwrap();
    std::fs::create_dir_all(&prefs).unwrap();
    std::fs::write(prefs.join("com.gone.App.plist"), b"").unwrap();
    std::fs::write(prefs.join("com.example.Viewer.plist"), b"").unwrap();

    let folders = [
        support.to_str().unwrap().to_string(),
        root.join("Missing").to_str().unwrap().to_string(),
        prefs.to_str().unwrap().to_string(),
    ];
    let f = filter(&[app("com.example.Viewer", "Viewer")]);
    let stop = AtomicBool::new(false);
    let mut heard = Vec::new();
    let found = search(&folders, &f, &stop, &mut |p: &str| heard.push(p.to_string()), &mut |_, _| panic!("unreadable"));
    assert_eq!(found, [format!("{}/Gone App", folders[0]), format!("{}/com.gone.App.plist", folders[2])]);
    assert_eq!(heard, found);

    stop.store(true, Ordering::Relaxed);
    assert!(search(&folders, &f, &stop, &mut |_| {}, &mut |_, _| {}).is_empty(), "a stopped search reads nothing");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn supported_file_types() {
    let dir = std::env::temp_dir().join(format!("pware-types-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("f");
    std::fs::write(&file, b"").unwrap();
    let link = dir.join("dangling");
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.join("nowhere"), &link).unwrap();
    assert!(is_supported_file_type(file.to_str().unwrap()));
    assert!(is_supported_file_type(dir.to_str().unwrap()));
    #[cfg(unix)]
    assert!(is_supported_file_type(link.to_str().unwrap()), "a link is shown even when its target is gone");
    assert!(!is_supported_file_type(dir.join("missing").to_str().unwrap()));
    std::fs::remove_dir_all(&dir).unwrap();
}
