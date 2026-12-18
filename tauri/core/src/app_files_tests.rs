use super::*;
use crate::matching::{conditions, skip_conditions};
use std::fs;

/// A home folder in the temporary folder, removed at the end of the test.
struct Home(String);

impl Home {
    fn new(test: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("pware-appfiles-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Home(dir.to_str().unwrap().to_string())
    }
    fn dir(&self, relative: &str) -> String {
        let p = format!("{}/{relative}", self.0);
        fs::create_dir_all(&p).unwrap();
        p
    }
    fn file(&self, relative: &str) -> String {
        let p = format!("{}/{relative}", self.0);
        fs::create_dir_all(std::path::Path::new(&p).parent().unwrap()).unwrap();
        fs::write(&p, b"").unwrap();
        p
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn viewer(home: &Home) -> SearchedApp {
    SearchedApp {
        path: home.dir("Applications/Viewer Pro.app"),
        bundle_identifier: "com.example.ViewerPro".into(),
        app_name: "Viewer Pro".into(),
        ..Default::default()
    }
}

fn run(home: &Home, app: &SearchedApp, sensitivity: Sensitivity, excluded: &[String]) -> AppFiles {
    let h = home.0.as_str();
    let locations = vec![
        format!("{h}/Library"),
        format!("{h}/Library/Application Support"),
        format!("{h}/Library/Preferences"),
        format!("{h}/Library/Containers"),
        format!("{h}/Desktop"),
    ];
    let conditions: Vec<_> = conditions(h).into_iter().map(|c| c.existing_force_paths(&|p: &str| std::path::Path::new(p).exists())).collect();
    let skips = skip_conditions(h);
    let search = AppFileSearch {
        home: h,
        locations: &locations,
        sensitivity,
        conditions: &conditions,
        skip_conditions: &skips,
        excluded_paths: excluded,
        app_folders: &[format!("{h}/Applications")],
        user_names: &[],
        other_apps: &[],
    };
    search.search(app, &[], &[])
}

fn relative(home: &Home, files: &AppFiles) -> Vec<String> {
    files.paths.iter().map(|p| p.strip_prefix(&format!("{}/", home.0)).unwrap_or(p).to_string()).collect()
}

#[test]
fn trailing_versions_are_taken_out_of_names() {
    assert_eq!(stripping_trailing_digits("Bartender 6"), "Bartender");
    assert_eq!(stripping_trailing_digits("Firefox 120.0"), "Firefox");
    assert_eq!(stripping_trailing_digits("Foo 1 2"), "Foo 1");
    assert_eq!(stripping_trailing_digits("App 1.2."), "App 1.2.");
    assert_eq!(stripping_trailing_digits("1Password 8 "), "1Password");
    assert_eq!(stripping_trailing_digits("  Things3 "), "Things3");
    assert_eq!(stripping_trailing_digits("12"), "12");
}

#[test]
fn the_app_and_its_own_files_are_found() {
    let home = Home::new("own");
    let app = viewer(&home);
    home.file("Library/Preferences/com.example.ViewerPro.plist");
    home.dir("Library/Application Support/Viewer Pro");
    home.file("Library/Preferences/com.other.App.plist");
    home.dir("Library/Application Support/Other");
    let found = run(&home, &app, Sensitivity::Strict, &[]);
    assert_eq!(
        relative(&home, &found),
        ["Applications/Viewer Pro.app", "Library/Application Support/Viewer Pro", "Library/Preferences/com.example.ViewerPro.plist"]
    );
}

#[test]
fn strict_compares_whole_names_enhanced_parts() {
    let home = Home::new("sensitivity");
    let app = viewer(&home);
    home.dir("Library/Application Support/Viewer Pro Backups");
    let strict = run(&home, &app, Sensitivity::Strict, &[]);
    assert!(!relative(&home, &strict).iter().any(|p| p.ends_with("Backups")));
    let enhanced = run(&home, &app, Sensitivity::Enhanced, &[]);
    assert!(relative(&home, &enhanced).iter().any(|p| p.ends_with("Viewer Pro Backups")));
}

#[test]
fn bundle_file_name_is_compared_in_match_format() {
    let home = Home::new("filename");
    let mut app = viewer(&home);
    app.app_name = "VP".into();
    home.dir("Library/Application Support/Viewer Pro");
    let found = run(&home, &app, Sensitivity::Strict, &[]);
    assert!(relative(&home, &found).contains(&"Library/Application Support/Viewer Pro".to_string()));
}

#[test]
fn last_two_parts_of_the_identifier_match_in_enhanced() {
    let home = Home::new("twoparts");
    let app = SearchedApp {
        path: home.dir("Applications/LuLu.app"),
        bundle_identifier: "com.objective-see.lulu".into(),
        app_name: "LuLu".into(),
        ..Default::default()
    };
    home.file("Library/Caches/objective-see.lulu.cache");
    let found = run(&home, &app, Sensitivity::Enhanced, &[]);
    assert!(relative(&home, &found).contains(&"Library/Caches/objective-see.lulu.cache".to_string()), "{found:?}");
}

#[test]
fn vendor_folder_is_taken_only_when_it_holds_the_app_alone() {
    let home = Home::new("vendor");
    let app = SearchedApp {
        path: home.dir("Applications/LuLu.app"),
        bundle_identifier: "com.objective-see.lulu".into(),
        app_name: "LuLu".into(),
        ..Default::default()
    };
    home.file("Library/Objective-See/LuLu/rules.plist");
    let alone = run(&home, &app, Sensitivity::Strict, &[]);
    assert!(relative(&home, &alone).contains(&"Library/Objective-See/LuLu".to_string()), "{alone:?}");

    // Two levels into Library: the vendor's folder stands for the app when it holds nothing else.
    home.file("Library/Application Support/Objective-See/LuLu/rules.plist");
    home.file("Library/Application Support/Objective-See/.DS_Store");
    let found = run(&home, &app, Sensitivity::Strict, &[]);
    assert!(relative(&home, &found).contains(&"Library/Application Support/Objective-See".to_string()), "{found:?}");

    home.dir("Library/Application Support/Objective-See/BlockBlock");
    let found = run(&home, &app, Sensitivity::Strict, &[]);
    let found = relative(&home, &found);
    assert!(found.contains(&"Library/Application Support/Objective-See/LuLu".to_string()), "{found:?}");
    assert!(!found.contains(&"Library/Application Support/Objective-See".to_string()));
}

#[test]
fn skipped_items_and_exclusions_are_never_listed() {
    let home = Home::new("skip");
    let mut app = viewer(&home);
    app.app_name = "Reminders Pro".into();
    app.bundle_identifier = "com.example.RemindersPro".into();
    home.file("Library/Preferences/reminderspro.plist");
    home.file("Library/Preferences/com.example.RemindersPro.plist");
    let excluded = [format!("{}/Library/Preferences/com.example.RemindersPro.plist", home.0)];
    let found = run(&home, &app, Sensitivity::Strict, &excluded);
    assert_eq!(relative(&home, &found), ["Applications/Viewer Pro.app"], "the prefix 'reminders' is skipped");
}

#[test]
fn containers_are_found_by_their_metadata() {
    let home = Home::new("containers");
    let app = viewer(&home);
    let uuid = home.dir("Library/Containers/6F9619FF-8B86-D011-B42D-00C04FC964FF");
    let mut dict = plist::Dictionary::new();
    dict.insert("MCMMetadataIdentifier".into(), plist::Value::String("com.example.ViewerPro".into()));
    plist::Value::Dictionary(dict).to_file_binary(format!("{uuid}/.com.apple.containermanagerd.metadata.plist")).unwrap();
    let other = home.dir("Library/Containers/11111111-2222-3333-4444-555555555555");
    let mut dict = plist::Dictionary::new();
    dict.insert("MCMMetadataIdentifier".into(), plist::Value::String("com.other".into()));
    plist::Value::Dictionary(dict).to_file_binary(format!("{other}/.com.apple.containermanagerd.metadata.plist")).unwrap();
    let group = home.dir("Library/Group Containers/com.example.ViewerPro");

    assert_eq!(containers_of("com.example.ViewerPro", &home.0), [group.clone(), uuid.clone()]);
    let found = run(&home, &app, Sensitivity::Strict, &[]);
    assert!(found.paths.contains(&uuid) && found.paths.contains(&group));
}

#[test]
fn web_apps_only_list_their_bundle_and_containers() {
    let home = Home::new("webapp");
    let mut app = viewer(&home);
    app.web_app = true;
    home.dir("Library/Application Support/Viewer Pro");
    let found = run(&home, &app, Sensitivity::Strict, &[]);
    assert_eq!(relative(&home, &found), ["Applications/Viewer Pro.app"]);
}

#[test]
fn ios_apps_list_their_outer_bundle() {
    assert_eq!(bundle_to_list("/Applications/Game.app/Wrapper/Game.app"), "/Applications/Game.app");
    assert_eq!(bundle_to_list("/Applications/WrapperTool.app"), "/Applications/WrapperTool.app");
}

#[test]
fn paths_inside_found_folders_are_dropped() {
    let sorted = ["/a/b", "/a/b c", "/a/b/x", "/a/bc", "/a/b c/y"].map(String::from);
    let mut sorted = sorted.to_vec();
    sorted.sort();
    assert_eq!(outermost(sorted), ["/a/b", "/a/b c", "/a/bc"]);
}

#[test]
fn steam_manifests_follow_the_launcher() {
    assert_eq!(steam_game_id_in("#!/bin/sh\nopen steam://run/1289310\n"), Some("1289310".into()));
    assert_eq!(steam_game_id_in("open steam://run/"), None);
    assert_eq!(manifest_game_id("appmanifest_1289310.acf"), Some("1289310"));
}

#[test]
fn spotlight_strict_keeps_exact_names_only() {
    let app = SearchedApp { app_name: "Viewer Pro".into(), bundle_identifier: "com.example.ViewerPro".into(), ..Default::default() };
    let results = ["/Users/me/Viewer Pro", "/Users/me/viewerpro.log", "/Users/me/Viewer Pro Notes.txt", "/Users/me/com.example.ViewerPro"]
        .map(String::from)
        .to_vec();
    assert_eq!(spotlight_results(results.clone(), &app, Sensitivity::Strict), ["/Users/me/Viewer Pro", "/Users/me/com.example.ViewerPro"]);
    assert_eq!(spotlight_results(results, &app, Sensitivity::Enhanced).len(), 4);
}

#[test]
fn spotlight_only_results_in_another_app_folder_are_loose() {
    let home = Home::new("loose");
    let app = viewer(&home);
    let h = home.0.clone();
    let locations: Vec<String> = vec![];
    let search = AppFileSearch {
        home: &h,
        locations: &locations,
        sensitivity: Sensitivity::Enhanced,
        conditions: &[],
        skip_conditions: &[],
        excluded_paths: &[],
        app_folders: &[],
        user_names: &[],
        other_apps: &[],
    };
    let other = home.file("Library/Application Support/GitKrakenCLI/gk_cli.log");
    let own = home.file("Library/Logs/Viewer Pro.log");
    let found = search.search(&app, &[other.clone(), own.clone()], &[]);
    assert_eq!(found.loose, [other]);
    assert!(found.confirmed.contains(&own));
}

#[test]
fn associated_files_are_added_when_they_exist() {
    let home = Home::new("associated");
    let app = viewer(&home);
    let h = home.0.clone();
    let search = AppFileSearch {
        home: &h,
        locations: &[],
        sensitivity: Sensitivity::Strict,
        conditions: &[],
        skip_conditions: &[],
        excluded_paths: &[],
        app_folders: &[],
        user_names: &[],
        other_apps: &[],
    };
    let kept = home.file("Documents/viewer-notes.txt");
    let gone = format!("{h}/Documents/gone.txt");
    let found = search.search(&app, &[], &[kept.clone(), gone]);
    assert_eq!(found.paths, [app.path.clone(), kept]);
}

#[test]
fn spotlight_query_texts() {
    let app = SearchedApp { app_name: "Viewer Pro".into(), bundle_identifier: "com.example.ViewerPro".into(), ..Default::default() };
    assert_eq!(
        spotlight_query(&app, Sensitivity::Strict, false).text(),
        r#"kMDItemDisplayName == "Viewer Pro"cd || kMDItemDisplayName == "com.example.ViewerPro"cd"#
    );
    assert_eq!(
        spotlight_query(&app, Sensitivity::Enhanced, false).text(),
        r#"kMDItemDisplayName == "*Viewer Pro*"cd || kMDItemPath == "*com.example.ViewerPro*"cd"#
    );
    let deep = spotlight_query(&app, Sensitivity::Deep, true).text();
    assert!(deep.contains(r#"(kMDItemCreator == "Viewer Pro"cd || kMDItemCreator == "com.example.ViewerPro"cd)"#));
    assert!(deep.contains("kMDItemTextContent"));
    assert!(deep.ends_with(r#"((kMDItemDisplayName == "*Viewer*"cd || kMDItemPath == "*Viewer*"cd) && (kMDItemDisplayName == "*Pro*"cd || kMDItemPath == "*Pro*"cd))"#));
    assert!(!spotlight_query(&app, Sensitivity::Deep, false).text().contains("kMDItemTextContent"));

    let odd = SearchedApp { app_name: r#"Say "Hi"*"#.into(), bundle_identifier: "a\\b".into(), ..Default::default() };
    assert_eq!(
        spotlight_query(&odd, Sensitivity::Strict, false).text(),
        r#"kMDItemDisplayName == "Say \"Hi\"\*"cd || kMDItemDisplayName == "a\\b"cd"#
    );
}

#[test]
fn the_users_own_name_is_not_a_publisher() {
    let home = Home::new("username");
    let app = SearchedApp {
        path: home.dir("Applications/Echo.app"),
        bundle_identifier: "com.janedoe.Echo".into(),
        app_name: "Echo".into(),
        ..Default::default()
    };
    home.file("Library/Caches/hsperfdata_janedoe");
    home.file("Library/Caches/janedoe-tools");
    let h = home.0.clone();
    let locations = vec![format!("{h}/Library/Caches")];
    let search = |user_names: &[String]| {
        AppFileSearch {
            home: &h,
            locations: &locations,
            sensitivity: Sensitivity::Deep,
            conditions: &[],
            skip_conditions: &[],
            excluded_paths: &[],
            app_folders: &[],
            user_names,
            other_apps: &[],
        }
        .search(&app, &[], &[])
        .paths
        .len()
    };
    assert_eq!(search(&[]), 3, "without the user's names, the publisher part matches");
    assert_eq!(search(&["janedoe".into(), "Jane Doe".into()]), 1, "only the app itself");
}

#[test]
fn generic_program_names_of_an_app_match_nothing_else() {
    // Firefox ships programs named "updater" and "crashreporter": at Enhanced and Deep
    // sensitivity the Swift app ticked every file whose name held one of them.
    let home = Home::new("generic-programs");
    let app = SearchedApp {
        path: home.dir("Applications/Firefox.app"),
        bundle_identifier: "org.mozilla.firefox".into(),
        app_name: "Firefox".into(),
        entitlements: vec!["updater.app".into(), "updater".into(), "crashreporter".into(), "pingsender".into(), "firefox-bin".into()],
        ..Default::default()
    };
    home.file("Library/Preferences/com.apple.UserAccountUpdater.plist");
    home.dir("Library/Application Support/com.google.GoogleUpdater");
    home.dir("Library/Application Support/com.plausiblelabs.crashreporter.data");
    home.dir("Library/Application Support/pingsender");
    home.dir("Library/Application Support/pingsender-backup");
    home.file("Library/Application Support/firefox-bin-state.json");
    for sensitivity in [Sensitivity::Enhanced, Sensitivity::Deep] {
        let found = relative(&home, &run(&home, &app, sensitivity, &[]));
        assert!(found.contains(&"Library/Application Support/pingsender".to_string()), "{found:?}");
        assert!(found.contains(&"Library/Application Support/firefox-bin-state.json".to_string()), "{found:?}");
        for other in ["UserAccountUpdater", "GoogleUpdater", "crashreporter.data", "pingsender-backup"] {
            assert!(!found.iter().any(|p| p.contains(other)), "{other} in {found:?}");
        }
    }
}

#[test]
fn apple_is_not_a_publisher_to_search_for() {
    let home = Home::new("apple-publisher");
    let app = SearchedApp {
        path: home.dir("Applications/GarageBand.app"),
        bundle_identifier: "com.apple.garageband10".into(),
        app_name: "GarageBand".into(),
        ..Default::default()
    };
    home.file("Library/Preferences/com.apple.garageband10.plist");
    home.file("Library/Preferences/com.apple.dock.plist");
    home.dir("Library/Application Support/com.apple.sharedfilelist");
    let found = relative(&home, &run(&home, &app, Sensitivity::Deep, &[]));
    assert!(found.contains(&"Library/Preferences/com.apple.garageband10.plist".to_string()), "{found:?}");
    assert!(!found.iter().any(|p| p.contains("dock") || p.contains("sharedfilelist")), "{found:?}");
}

/// An app bundle with its Info.plist.
fn bundle(home: &Home, relative: &str, identifier: &str, name: &str) -> String {
    let path = home.dir(relative);
    let info = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\
         <key>CFBundleIdentifier</key><string>{identifier}</string>\
         <key>CFBundleName</key><string>{name}</string></dict></plist>"
    );
    home.dir(&format!("{relative}/Contents"));
    fs::write(format!("{path}/Contents/Info.plist"), info).unwrap();
    path
}

#[test]
fn words_are_cut_at_separators_and_case_changes() {
    assert_eq!(words("CorePersonalization"), ["core", "personalization"]);
    assert_eq!(words("com.apple.PersonalAudio"), ["com", "apple", "personal", "audio"]);
    assert_eq!(words("MSOffice 2024"), ["ms", "office", "2024"]);
    assert!(has_words("com.apple.PersonalAudio", "personal"));
    assert!(!has_words("PersonalizationPortrait", "personal"));
    assert!(has_words("Objective-See", "objectivesee"));
}

/// The uninstallation of an app "Echo" (dev.personal.Echo) in Deep took the other installed
/// app "Echo Serveur" (fr.echo.serveur) with its data and launch agent, and Apple's files
/// holding "personal". Another app's bundle and items are never listed; Apple's are never
/// taken on a guess; a name merely holding "echo" is listed but not selected automatically.
#[test]
fn another_installed_app_and_apples_files_are_never_taken() {
    let home = Home::new("echo");
    let h = home.0.clone();
    let echo = bundle(&home, "Applications/Echo.app", "dev.personal.Echo", "Echo");
    let serveur = bundle(&home, "Applications/Echo Serveur.app", "fr.echo.serveur", "Echo Serveur");
    let own_support = home.dir("Library/Application Support/dev.personal.Echo");
    let own_prefs = home.file("Library/Preferences/dev.personal.Echo.plist");
    let echo_data = home.dir("Library/Application Support/EchoData");
    let serveur_support = home.dir("Library/Application Support/Echo Serveur");
    let serveur_prefs = home.file("Library/Preferences/fr.echo.serveur.plist");
    let serveur_agent = home.file("Library/LaunchAgents/fr.echo.serveur.plist");
    let serveur_webkit = home.dir("Library/Caches/com.apple.WebKit.Networking+fr.echo.serveur");
    let apple_audio = home.file("Library/Preferences/com.apple.PersonalAudio.plist");
    let apple_portrait = home.file("Library/Preferences/com.apple.proactive.PersonalizationPortrait.plist");
    let core_personalization = home.dir("Library/CorePersonalization");
    let portrait = home.dir("Library/PersonalizationPortrait");

    let app = SearchedApp {
        path: echo.clone(),
        bundle_identifier: "dev.personal.Echo".into(),
        app_name: "Echo".into(),
        ..Default::default()
    };
    let app_folders = vec![format!("{h}/Applications")];
    let others = other_apps(&app_folders, &app);
    assert_eq!(others.len(), 1);
    assert_eq!(others[0].bundle_identifier, "fr.echo.serveur");

    let locations = vec![format!("{h}/Library"), format!("{h}/Library/Application Support"), format!("{h}/Library/Preferences")];
    let skips = skip_conditions(&h);
    let search = AppFileSearch {
        home: &h,
        locations: &locations,
        sensitivity: Sensitivity::Deep,
        conditions: &[],
        skip_conditions: &skips,
        excluded_paths: &[],
        app_folders: &app_folders,
        user_names: &[],
        other_apps: &others,
    };
    // Spotlight (Deep) finds the other bundle by its name, and Apple's file by its content.
    let found = search.search(&app, &[serveur.clone(), apple_audio.clone()], &[]);

    for wanted in [&echo, &own_support, &own_prefs, &echo_data] {
        assert!(found.paths.contains(wanted), "{wanted} missing from {:?}", found.paths);
    }
    for never in [&serveur, &serveur_support, &serveur_prefs, &serveur_agent, &serveur_webkit, &apple_audio, &apple_portrait, &core_personalization, &portrait] {
        assert!(!found.paths.iter().any(|p| p == never || never.starts_with(&format!("{p}/"))), "{never} listed: {:?}", found.paths);
    }
    // Named after the app: selected. Holding "echo" only: listed, not selected.
    assert_eq!(found.loose, [echo_data]);
}

#[test]
fn a_part_of_the_name_is_a_guess_in_enhanced_but_the_name_itself_is_not() {
    let home = Home::new("guess");
    let app = viewer(&home);
    let exact = home.dir("Library/Application Support/Viewer Pro");
    let longer = home.dir("Library/Application Support/Viewer Pro Backups");
    let found = run(&home, &app, Sensitivity::Enhanced, &[]);
    assert!(found.paths.contains(&exact) && found.paths.contains(&longer), "{:?}", found.paths);
    assert_eq!(found.loose, [longer]);
}

/// A program of the app named in an item (Discord's "discord") is only a guess, but the item
/// holding the bundle identifier too is the app's: com.hnc.Discord.plist stays selected.
#[test]
fn an_item_holding_the_bundle_identifier_is_sure_even_when_a_program_name_is_in_it() {
    let home = Home::new("program");
    let app = SearchedApp {
        path: home.dir("Applications/Discord.app"),
        bundle_identifier: "com.hnc.Discord".into(),
        app_name: "Discord".into(),
        entitlements: vec!["Discord Helper".into(), "discord".into()],
        ..Default::default()
    };
    let prefs = home.file("Library/Preferences/com.hnc.Discord.plist");
    let renderer = home.file("Library/Preferences/com.hnc.Discord.helper.Renderer.plist");
    let storage = home.dir("Library/Application Support/com.discord.libdiscord.storage.discord");
    let found = run(&home, &app, Sensitivity::Enhanced, &[]);
    for path in [&prefs, &renderer, &storage] {
        assert!(found.paths.contains(path), "{path} missing: {:?}", found.paths);
    }
    assert_eq!(found.loose, [storage]);
}

/// A helper bundle inside the app has its own identifier (1Password's login item
/// "2BUA8C4S2C.com.1password.browser-helper"): its items are the app's, selected.
#[test]
fn the_items_of_a_bundle_inside_the_app_are_the_apps() {
    let home = Home::new("nested");
    let app_path = bundle(&home, "Applications/1Password.app", "com.1password.1password", "1Password");
    bundle(&home, "Applications/1Password.app/Contents/Library/LoginItems/1Password Browser Helper.app", "2BUA8C4S2C.com.1password.browser-helper", "1Password Browser Helper");
    let app = SearchedApp {
        path: app_path,
        bundle_identifier: "com.1password.1password".into(),
        app_name: "1Password".into(),
        ..Default::default()
    };
    let helper_container = home.dir("Library/Containers/2BUA8C4S2C.com.1password.browser-helper");
    let found = run(&home, &app, Sensitivity::Deep, &[]);
    assert!(found.paths.contains(&helper_container), "{:?}", found.paths);
    assert!(!found.loose.contains(&helper_container), "{:?}", found.loose);
}

#[test]
fn an_embedded_frameworks_service_inside_the_app_is_not_a_key() {
    let home = Home::new("sparkle");
    let app_path = bundle(&home, "Applications/Viewer Pro.app", "com.example.ViewerPro", "Viewer Pro");
    bundle(&home, "Applications/Viewer Pro.app/Contents/XPCServices/Installer.xpc", "org.sparkle-project.InstallerLauncher", "Installer");
    let app = SearchedApp { path: app_path, bundle_identifier: "com.example.ViewerPro".into(), app_name: "Viewer Pro".into(), ..Default::default() };
    let shared = home.dir("Library/Caches/org.sparkle-project.InstallerLauncher");
    let found = run(&home, &app, Sensitivity::Enhanced, &[]);
    assert!(!found.paths.contains(&shared), "{:?}", found.paths);
}
