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
        other_copies: &[],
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

/// The folder of the app's sources, in the home folder, is listed for its name: what Spotlight
/// finds in it is never selected, and took its place line by line. The app in it is selected.
#[test]
fn a_folder_stands_for_what_is_not_selected_inside_it() {
    let home = Home::new("folder-stands");
    let sources = home.dir("viewerpro-src");
    let built = home.file("viewerpro-src/target/Viewer Pro");
    let object = home.file("viewerpro-src/target/com.example.ViewerPro.o");
    let locations = vec![home.0.clone()];
    let search = AppFileSearch {
        home: &home.0,
        locations: &locations,
        sensitivity: Sensitivity::Deep,
        conditions: &[],
        skip_conditions: &[],
        excluded_paths: &[],
        app_folders: &[],
        user_names: &[],
        other_apps: &[],
        other_copies: &[],
    };
    let found = search.search(&viewer(&home), &[built.clone(), object.clone()], &[]);
    assert_eq!(found.paths, [home.dir("Applications/Viewer Pro.app"), sources.clone()]);
    assert_eq!(found.loose, std::slice::from_ref(&sources));

    let inside = SearchedApp { path: home.dir("viewerpro-src/Viewer Pro.app"), ..viewer(&home) };
    let found = search.search(&inside, &[built, object], &[]);
    assert!(found.confirmed.contains(&inside.path) && !found.paths.contains(&sources), "{:?}", found.paths);
}

/// Spotlight gives its results in an order that changes: past the limit, the folder that holds
/// them all was in the list one time out of two, and its content in its place the other time.
#[test]
fn the_same_spotlight_results_are_kept_whatever_their_order() {
    let app = SearchedApp { app_name: "Viewer Pro".into(), bundle_identifier: "com.example.ViewerPro".into(), ..Default::default() };
    let mut results: Vec<String> = (0..2 * SPOTLIGHT_RESULT_LIMIT).map(|i| format!("/Users/me/viewer-src/target/{i}.o")).collect();
    results.push("/Users/me/viewer-src".into());
    let kept = spotlight_results(results.clone(), &app, Sensitivity::Deep);
    assert_eq!((kept.len(), kept[0].as_str()), (SPOTLIGHT_RESULT_LIMIT, "/Users/me/viewer-src"));
    results.reverse();
    assert_eq!(spotlight_results(results, &app, Sensitivity::Deep), kept);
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
        other_copies: &[],
    };
    let other = home.file("Library/Application Support/GitKrakenCLI/gk_cli.log");
    let own = home.file("Library/Logs/Viewer Pro.log");
    let found = search.search(&app, &[other.clone(), own.clone()], &[]);
    assert_eq!(found.loose, std::slice::from_ref(&other));
    assert_eq!(found.by_spotlight(), HashSet::from([other.as_str()]));
    assert!(found.confirmed.contains(&own));
    // Found by Spotlight alone: not a guess of the search itself.
    assert!(found.guessed.is_empty(), "{:?}", found.guessed);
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
        other_copies: &[],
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
            other_copies: &[],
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
        other_copies: &[],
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

/// The search `run` makes, with the other apps of ~/Applications.
fn run_among_others(home: &Home, app: &SearchedApp, sensitivity: Sensitivity) -> AppFiles {
    let h = home.0.as_str();
    let locations = vec![
        h.to_string(),
        format!("{h}/Library"),
        format!("{h}/Library/Application Support"),
        format!("{h}/Library/Caches"),
        format!("{h}/Library/Preferences"),
    ];
    let conditions: Vec<_> = conditions(h).into_iter().map(|c| c.existing_force_paths(&|p: &str| std::path::Path::new(p).exists())).collect();
    let skips = skip_conditions(h);
    let app_folders = vec![format!("{h}/Applications")];
    let others = other_apps(&app_folders, app);
    let search = AppFileSearch {
        home: h,
        locations: &locations,
        sensitivity,
        conditions: &conditions,
        skip_conditions: &skips,
        excluded_paths: &[],
        app_folders: &app_folders,
        user_names: &[],
        other_apps: &others,
        other_copies: &[],
    };
    search.search(app, &[], &[])
}

fn searched(path: String, identifier: &str, name: &str) -> SearchedApp {
    SearchedApp { path, bundle_identifier: identifier.into(), app_name: name.into(), ..Default::default() }
}

/// Selected automatically: listed and not loose.
fn selected(home: &Home, files: &AppFiles) -> Vec<String> {
    let all = relative(home, files);
    let loose: Vec<String> = files.loose.iter().map(|p| p.strip_prefix(&format!("{}/", home.0)).unwrap_or(p).to_string()).collect();
    all.into_iter().filter(|p| !loose.contains(p)).collect()
}

/// Chrome's rule takes what holds "google": with Google Drive installed, the folder they share
/// (~/Library/Application Support/Google, with Drive's files in it) was selected whole.
#[test]
fn a_vendor_folder_shared_with_another_installed_app_is_not_selected() {
    let home = Home::new("vendor-shared");
    let chrome = bundle(&home, "Applications/Google Chrome.app", "com.google.Chrome", "Google Chrome");
    bundle(&home, "Applications/Google Drive.app", "com.google.drivefs", "Google Drive");
    home.file("Library/Application Support/Google/Chrome/Default/History");
    home.file("Library/Application Support/Google/DriveFS/account.db");
    home.file("Library/Preferences/com.google.Chrome.plist");
    home.file("Library/Preferences/com.google.drivefs.plist");
    home.file("Library/Preferences/com.google.Keystone.Agent.plist");
    let app = searched(chrome, "com.google.Chrome", "Google Chrome");

    let found = run_among_others(&home, &app, Sensitivity::Strict);
    let ticked = selected(&home, &found);
    assert!(ticked.contains(&"Library/Application Support/Google/Chrome".to_string()), "{ticked:?}");
    assert!(ticked.contains(&"Library/Preferences/com.google.Chrome.plist".to_string()), "{ticked:?}");
    for kept in ["Library/Application Support/Google", "Library/Application Support/Google/DriveFS", "Library/Preferences/com.google.drivefs.plist", "Library/Preferences/com.google.Keystone.Agent.plist"] {
        assert!(!ticked.contains(&kept.to_string()), "{kept} selected: {ticked:?}");
    }
    // What only holds the vendor's name is listed for the user to decide.
    assert!(relative(&home, &found).contains(&"Library/Preferences/com.google.Keystone.Agent.plist".to_string()));
    // The search itself guessed it: it is not shown as found by Spotlight in another app's files.
    assert!(found.guessed.contains(&format!("{}/Library/Preferences/com.google.Keystone.Agent.plist", home.0)), "{:?}", found.guessed);
    assert!(found.by_spotlight().is_empty(), "{:?}", found.by_spotlight());
    assert!(found.of_other_copy.is_empty(), "{:?}", found.of_other_copy);
}

/// Without another app of the vendor, the rule works as before.
#[test]
fn a_vendor_folder_of_the_app_alone_is_selected() {
    let home = Home::new("vendor-alone");
    let chrome = bundle(&home, "Applications/Google Chrome.app", "com.google.Chrome", "Google Chrome");
    bundle(&home, "Applications/Notes Plus.app", "com.example.notesplus", "Notes Plus");
    home.file("Library/Application Support/Google/Chrome/Default/History");
    home.file("Library/Preferences/com.google.Keystone.Agent.plist");
    let app = searched(chrome, "com.google.Chrome", "Google Chrome");
    let ticked = selected(&home, &run_among_others(&home, &app, Sensitivity::Strict));
    assert!(ticked.contains(&"Library/Application Support/Google".to_string()), "{ticked:?}");
    assert!(ticked.contains(&"Library/Preferences/com.google.Keystone.Agent.plist".to_string()), "{ticked:?}");
}

/// The folders JetBrains' apps share were selected whole for any of them: with another one
/// installed, only the folders named after the app are.
#[test]
fn folders_forced_for_a_vendor_are_not_selected_while_another_of_its_apps_is_installed() {
    let home = Home::new("forced-shared");
    let pycharm = bundle(&home, "Applications/PyCharm.app", "com.jetbrains.pycharm", "PyCharm");
    bundle(&home, "Applications/IntelliJ IDEA.app", "com.jetbrains.intellij", "IntelliJ IDEA");
    home.file("Library/Application Support/JetBrains/PyCharm2024.1/options/ide.xml");
    home.file("Library/Application Support/JetBrains/IntelliJIdea2024.1/options/ide.xml");
    home.file("Library/Caches/JetBrains/PyCharm2024.1/caches/names.dat");
    home.file("Library/Caches/JetBrains/IntelliJIdea2024.1/caches/names.dat");
    let app = searched(pycharm, "com.jetbrains.pycharm", "PyCharm");

    let found = run_among_others(&home, &app, Sensitivity::Strict);
    let ticked = selected(&home, &found);
    assert!(ticked.contains(&"Library/Application Support/JetBrains/PyCharm2024.1".to_string()), "{ticked:?}");
    assert!(ticked.contains(&"Library/Caches/JetBrains/PyCharm2024.1".to_string()), "{ticked:?}");
    let listed = relative(&home, &found);
    for kept in ["Library/Application Support/JetBrains", "Library/Caches/JetBrains", "Library/Application Support/JetBrains/IntelliJIdea2024.1", "Library/Caches/JetBrains/IntelliJIdea2024.1"] {
        assert!(!listed.contains(&kept.to_string()), "{kept} listed: {listed:?}");
    }
}

/// Alone, the app takes the vendor's folders as before.
#[test]
fn folders_forced_for_a_vendor_are_selected_for_its_only_app() {
    let home = Home::new("forced-alone");
    let pycharm = bundle(&home, "Applications/PyCharm.app", "com.jetbrains.pycharm", "PyCharm");
    home.file("Library/Application Support/JetBrains/PyCharm2024.1/options/ide.xml");
    let app = searched(pycharm, "com.jetbrains.pycharm", "PyCharm");
    let ticked = selected(&home, &run_among_others(&home, &app, Sensitivity::Strict));
    assert!(ticked.contains(&"Library/Application Support/JetBrains".to_string()), "{ticked:?}");
}

/// The identifier of VS Code Insiders holds VS Code's: the rule of VS Code applied to it too,
/// left out what is named "insiders" and selected VS Code's own folder.
#[test]
fn the_rule_of_the_longest_identifier_applies_alone() {
    let home = Home::new("specific-rule");
    bundle(&home, "Applications/Visual Studio Code.app", "com.microsoft.VSCode", "Code");
    let insiders = bundle(&home, "Applications/Visual Studio Code - Insiders.app", "com.microsoft.VSCodeInsiders", "Code - Insiders");
    home.file("Library/Application Support/Code/User/settings.json");
    home.file("Library/Application Support/Code - Insiders/User/settings.json");
    home.file("Library/Preferences/com.microsoft.VSCode.plist");
    home.file("Library/Preferences/com.microsoft.VSCodeInsiders.plist");
    home.file(".vscode/extensions/extensions.json");
    home.file(".vscode-insiders/extensions/extensions.json");
    let app = searched(insiders, "com.microsoft.VSCodeInsiders", "Code - Insiders");

    let found = run_among_others(&home, &app, Sensitivity::Strict);
    let listed = relative(&home, &found);
    let ticked = selected(&home, &found);
    for own in ["Library/Application Support/Code - Insiders", "Library/Preferences/com.microsoft.VSCodeInsiders.plist", ".vscode-insiders"] {
        assert!(ticked.contains(&own.to_string()), "{own} not selected: {ticked:?}");
    }
    for other in ["Library/Application Support/Code", "Library/Preferences/com.microsoft.VSCode.plist", ".vscode"] {
        assert!(!listed.contains(&other.to_string()), "{other} listed: {listed:?}");
    }
}

/// And VS Code does not take what is the Insiders'.
#[test]
fn an_app_does_not_take_the_files_of_its_variant() {
    let home = Home::new("variant");
    let code = bundle(&home, "Applications/Visual Studio Code.app", "com.microsoft.VSCode", "Code");
    bundle(&home, "Applications/Visual Studio Code - Insiders.app", "com.microsoft.VSCodeInsiders", "Code - Insiders");
    home.file("Library/Application Support/Code/User/settings.json");
    home.file("Library/Application Support/Code - Insiders/User/settings.json");
    home.file("Library/Preferences/com.microsoft.VSCode.plist");
    home.file("Library/Preferences/com.microsoft.VSCodeInsiders.plist");
    home.file(".vscode-insiders/extensions/extensions.json");
    let app = searched(code, "com.microsoft.VSCode", "Code");

    let found = run_among_others(&home, &app, Sensitivity::Strict);
    let listed = relative(&home, &found);
    let ticked = selected(&home, &found);
    for own in ["Library/Application Support/Code", "Library/Preferences/com.microsoft.VSCode.plist"] {
        assert!(ticked.contains(&own.to_string()), "{own} not selected: {ticked:?}");
    }
    for other in ["Library/Application Support/Code - Insiders", "Library/Preferences/com.microsoft.VSCodeInsiders.plist", ".vscode-insiders"] {
        assert!(!listed.contains(&other.to_string()), "{other} listed: {listed:?}");
    }
}

/// "logi" of Logi Options+ is a word of its own: not the start of "Logitech"'s neighbours
/// such as "technologies" or "Logic Pro".
#[test]
fn a_short_vendor_word_is_compared_as_a_whole_word() {
    let home = Home::new("short-word");
    let options = bundle(&home, "Applications/logioptionsplus.app", "com.logi.optionsplus", "Logi Options+");
    home.dir("Library/Application Support/LogiOptionsPlus");
    home.file("Library/Preferences/com.logi.cp-dev-mgr.plist");
    home.file("Library/Preferences/com.acme.technologies.plist");
    home.dir("Library/Application Support/Biologie");
    let app = searched(options, "com.logi.optionsplus", "Logi Options+");
    let listed = relative(&home, &run_among_others(&home, &app, Sensitivity::Strict));
    assert!(listed.contains(&"Library/Application Support/LogiOptionsPlus".to_string()), "{listed:?}");
    assert!(listed.contains(&"Library/Preferences/com.logi.cp-dev-mgr.plist".to_string()), "{listed:?}");
    for other in ["Library/Preferences/com.acme.technologies.plist", "Library/Application Support/Biologie"] {
        assert!(!listed.contains(&other.to_string()), "{other} listed: {listed:?}");
    }
}

/// An app installed outside the app folders (known to LaunchServices) is another app too.
#[test]
fn other_apps_can_be_given_by_their_bundles() {
    let home = Home::new("others-at");
    let echo = bundle(&home, "Applications/Echo.app", "dev.personal.Echo", "Echo");
    let shared = bundle(&home, "Shared/Echo Serveur.app", "fr.echo.serveur", "Echo Serveur");
    let copy = bundle(&home, "Shared/Echo copy.app", "dev.personal.Echo", "Echo");
    let app = searched(echo.clone(), "dev.personal.Echo", "Echo");
    let others = other_apps_at(&[echo, shared.clone(), shared.clone(), copy, format!("{}/Shared/Gone.app", home.0)], &app);
    assert_eq!(others.len(), 1);
    assert_eq!(others[0].path, shared);
    assert_eq!(others[0].bundle_identifier, "fr.echo.serveur");
}

/// The other copies of an app: the same bundle identifier, in another place.
#[test]
fn other_copies_are_the_bundles_of_the_same_identifier_elsewhere() {
    let home = Home::new("copies-at");
    let echo = bundle(&home, "Applications/Echo.app", "dev.personal.Echo", "Echo");
    let server = bundle(&home, "Shared/Echo Serveur.app", "fr.echo.serveur", "Echo Serveur");
    let copy = bundle(&home, "Shared/Echo copy.app", "DEV.personal.echo", "Echo");
    let inside = bundle(&home, "Applications/Echo.app/Contents/Helpers/Echo.app", "dev.personal.Echo", "Echo");
    // The app itself reached through a link is not another copy.
    let link = format!("{}/Shared/Echo link.app", home.0);
    std::os::unix::fs::symlink(&echo, &link).unwrap();
    let app = searched(echo.clone(), "dev.personal.Echo", "Echo");
    let bundles = [echo.clone(), server, copy.clone(), copy.clone(), inside, link, format!("{}/Shared/Gone.app", home.0)];
    assert_eq!(other_copies_at(&bundles, &app), [copy]);
    // Without an identifier, nothing says two bundles are the same app.
    let unnamed = searched(echo, "", "Echo");
    assert!(other_copies_at(&bundles, &unnamed).is_empty());
}

/// The search of `app` while `copies` of it are installed; `spotlight` is what Spotlight found
/// (it finds the other copy by its name).
fn run_with_copies(home: &Home, app: &SearchedApp, copies: &[String], spotlight: &[String]) -> AppFiles {
    let h = home.0.as_str();
    let locations =
        vec![format!("{h}/Library"), format!("{h}/Library/Application Support"), format!("{h}/Library/Caches"), format!("{h}/Library/Preferences")];
    let conditions: Vec<_> = conditions(h).into_iter().map(|c| c.existing_force_paths(&|p: &str| std::path::Path::new(p).exists())).collect();
    let skips = skip_conditions(h);
    let app_folders = vec![format!("{h}/Applications")];
    let others = other_apps(&app_folders, app);
    let search = AppFileSearch {
        home: h,
        locations: &locations,
        sensitivity: Sensitivity::Strict,
        conditions: &conditions,
        skip_conditions: &skips,
        excluded_paths: &[],
        app_folders: &app_folders,
        user_names: &[],
        other_apps: &others,
        other_copies: copies,
    };
    search.search(app, spotlight, &[])
}

/// Removing a copy of an app (the one left in Downloads) selected the preferences, caches and
/// data that the installed copy still uses. While another copy is installed, only the app
/// asked for is selected; the rest stays listed.
#[test]
fn the_files_of_an_app_are_not_selected_while_another_copy_is_installed() {
    let home = Home::new("copy-installed");
    let installed = bundle(&home, "Applications/Viewer Pro.app", "com.example.ViewerPro", "Viewer Pro");
    let stray = bundle(&home, "Downloads/Viewer Pro.app", "com.example.ViewerPro", "Viewer Pro");
    let data = home.dir("Library/Application Support/Viewer Pro");
    let cache = home.dir("Library/Caches/com.example.ViewerPro");
    let prefs = home.file("Library/Preferences/com.example.ViewerPro.plist");
    let app = searched(stray.clone(), "com.example.ViewerPro", "Viewer Pro");
    let copies = other_copies_at(&[installed.clone(), stray.clone()], &app);
    assert_eq!(copies, std::slice::from_ref(&installed));

    let found = run_with_copies(&home, &app, &copies, std::slice::from_ref(&installed));
    for listed in [&stray, &installed, &data, &cache, &prefs] {
        assert!(found.paths.contains(listed), "{listed} not listed: {:?}", found.paths);
    }
    assert_eq!(selected(&home, &found), ["Downloads/Viewer Pro.app"]);
    for kept in [&installed, &data, &cache, &prefs] {
        assert!(found.of_other_copy.contains(kept), "{kept}: {:?}", found.of_other_copy);
    }
    assert!(found.guessed.is_empty(), "{:?}", found.guessed);
    assert!(found.by_spotlight().is_empty(), "{:?}", found.by_spotlight());

    // The last copy takes its files with it, as before.
    fs::remove_dir_all(&installed).unwrap();
    let alone = run_with_copies(&home, &app, &other_copies_at(&[installed, stray], &app), &[]);
    assert_eq!(selected(&home, &alone), ["Downloads/Viewer Pro.app", "Library/Application Support/Viewer Pro", "Library/Caches/com.example.ViewerPro", "Library/Preferences/com.example.ViewerPro.plist"]);
    assert!(alone.of_other_copy.is_empty(), "{:?}", alone.of_other_copy);
}

/// A second version beside the first, under another file name (Xcode and Xcode-beta), is
/// never selected with the app either.
#[test]
fn another_copy_under_another_name_is_not_selected() {
    let home = Home::new("copy-renamed");
    let beta = bundle(&home, "Applications/Viewer Pro-beta.app", "com.example.ViewerPro", "Viewer Pro");
    let stable = bundle(&home, "Applications/Viewer Pro.app", "com.example.ViewerPro", "Viewer Pro");
    let prefs = home.file("Library/Preferences/com.example.ViewerPro.plist");
    let app = searched(beta.clone(), "com.example.ViewerPro", "Viewer Pro");
    let found = run_with_copies(&home, &app, &other_copies_at(&[beta, stable.clone()], &app), std::slice::from_ref(&stable));
    assert_eq!(selected(&home, &found), ["Applications/Viewer Pro-beta.app"]);
    for kept in [&stable, &prefs] {
        assert!(found.paths.contains(kept) && found.of_other_copy.contains(kept), "{kept}: {:?} {:?}", found.paths, found.of_other_copy);
    }
}


/// The files Homebrew lists for these apps (`zap` and `uninstall` of formulae.brew.sh), in the
/// folders the tests search and that only the app's rule recognises: still selected.
#[test]
fn the_files_homebrew_knows_for_an_app_are_selected_by_its_rule() {
    let cases: &[(&str, &str, &str, &[&str])] = &[
        ("zoom.us.app", "us.zoom.xos", "zoom.us", &[
            "Library/Application Support/zoom.us", "Library/Application Support/ZoomUpdater", "Library/Preferences/ZoomChat.plist",
            "Library/Preferences/us.zoom.updater.config.plist", "Library/Group Containers/BJ4HAAB9B3.ZoomClient3rd", "Library/Logs/ZoomPhone",
        ]),
        ("Brave Browser.app", "com.brave.Browser", "Brave Browser", &[
            "Library/Application Support/BraveSoftware", "Library/Caches/BraveSoftware", "Library/Preferences/com.brave.Browser.plist",
        ]),
        ("Okta Verify.app", "com.okta.mobile", "Okta Verify", &[
            "Library/Application Support/com.okta.deviceaccess.servicedaemon", "Library/Preferences/B7F62B65BN.group.okta.verify.shared.plist",
            "Library/Preferences/group.com.okta.mobile.firebase.plist",
        ]),
        ("Google Chrome.app", "com.google.Chrome", "Google Chrome", &[
            "Library/Google/Google Chrome Brand.plist", "Library/Google/GoogleSoftwareUpdate", "Library/Caches/com.google.Keystone", "Library/Caches/com.google.SoftwareUpdate", "Library/Preferences/com.google.Keystone.Agent.plist",
            "Library/Logs/GoogleSoftwareUpdateAgent.log",
        ]),
        ("Firefox Nightly.app", "org.mozilla.nightly", "Firefox Nightly", &[
            "Library/Application Support/Firefox", "Library/Caches/Firefox", "Library/Preferences/org.mozilla.nightly.plist",
        ]),
        ("logioptionsplus.app", "com.logi.optionsplus", "Logi Options+", &[
            "Library/Application Support/Logi", "Library/Application Support/LogiOptionsPlus", "Library/HTTPStorages/LogiPluginServiceNative",
            "Library/Preferences/com.logi.cp-dev-mgr.plist", "Library/Preferences/com.logi.lps.settings.plist", "Library/Preferences/com.logi.pluginservice.plist",
        ]),
        ("Native Access.app", "com.native-instruments.nativeaccess", "Native Access", &[
            "Library/Application Support/Native Access", "Library/Preferences/com.native-instruments.NTKDaemon.plist",
        ]),
        ("Visual Studio Code - Insiders.app", "com.microsoft.VSCodeInsiders", "Code - Insiders", &[
            "Library/Application Support/Code - Insiders", "Library/Caches/com.microsoft.VSCodeInsiders.ShipIt", ".vscode-insiders",
        ]),
        ("Xcode-beta.app", "com.apple.dt.Xcode", "Xcode-beta", &[
            "Library/Caches/com.apple.dt.xcodebuild", "Library/Preferences/com.apple.iphonesimulator.plist", "Library/Logs/CoreSimulator",
            "Library/Application Support/Xcode",
        ]),
    ];
    for (file, identifier, name, own) in cases {
        let home = Home::new(&format!("homebrew-{}", identifier.to_lowercase()));
        let app = searched(bundle(&home, &format!("Applications/{file}"), identifier, name), identifier, name);
        for path in *own {
            match *path {
                "Library/Application Support/BraveSoftware" => home.file("Library/Application Support/BraveSoftware/Brave-Browser/Default/History"),
                path if path.ends_with(".plist") || path.ends_with(".log") => home.file(path),
                path => home.dir(path),
            };
        }
        let ticked = selected(&home, &run_among_others(&home, &app, Sensitivity::Strict));
        for path in *own {
            assert!(ticked.contains(&path.to_string()), "{name}: {path} not selected: {ticked:?}");
        }
    }
}

/// A word that other programs use too no longer selects what holds it: listed, for the user to
/// decide.
#[test]
fn a_mere_word_of_a_rule_lists_without_selecting() {
    let cases: &[(&str, &str, &str, &[&str])] = &[
        ("Xcode.app", "com.apple.dt.Xcode", "Xcode", &["Euro Truck Simulator 2", "XcodeGen", "FlightSimulator"]),
        ("Arc.app", "company.thebrowser.Browser", "Arc", &["firestore"]),
        ("1Password.app", "com.1password.1password", "1Password", &["WaveboxApp", "Sidekick"]),
        ("PyCharm.app", "com.jetbrains.pycharm", "PyCharm", &["jcef_cache"]),
        ("GitHub Desktop.app", "com.github.GitHubClient", "GitHub Desktop", &["com.github.Electron"]),
        ("Native Access.app", "com.native-instruments.nativeaccess", "Native Access", &["Native Instruments"]),
        ("Okta Verify.app", "com.okta.mobile", "Okta Verify", &["okta-aws-cli"]),
        ("Brave Browser.app", "com.brave.Browser", "Brave Browser", &["Brave New World"]),
        ("zoom.us.app", "us.zoom.xos", "zoom.us", &["ZoomIt"]),
        ("logioptionsplus.app", "com.logi.optionsplus", "Logi Options+", &["logitune", "com.logi.ghub"]),
    ];
    for (file, identifier, name, others) in cases {
        let home = Home::new(&format!("hint-{}", identifier.to_lowercase()));
        let app = searched(bundle(&home, &format!("Applications/{file}"), identifier, name), identifier, name);
        for other in *others {
            home.file(&format!("Library/Application Support/{other}/data.db"));
        }
        let found = run_among_others(&home, &app, Sensitivity::Strict);
        let (listed, ticked) = (relative(&home, &found), selected(&home, &found));
        for other in *others {
            let path = format!("Library/Application Support/{other}");
            assert!(listed.contains(&path), "{name}: {path} not listed: {listed:?}");
            assert!(!ticked.contains(&path), "{name}: {path} selected");
            assert!(found.guessed.iter().any(|g| g.ends_with(&path)), "{name}: {path} not shown as a guess");
        }
    }
}

/// What another app of Google's left behind was selected with Chrome, the only one installed:
/// Chrome's own folder is now selected inside the shared one.
#[test]
fn what_another_app_of_the_vendor_left_is_not_selected() {
    let home = Home::new("vendor-leftover");
    let app = searched(bundle(&home, "Applications/Google Chrome.app", "com.google.Chrome", "Google Chrome"), "com.google.Chrome", "Google Chrome");
    home.file("Library/Application Support/Google/Chrome/Default/History");
    home.file("Library/Application Support/Google/DriveFS/account.db");
    let found = run_among_others(&home, &app, Sensitivity::Strict);
    let (listed, ticked) = (relative(&home, &found), selected(&home, &found));
    assert!(ticked.contains(&"Library/Application Support/Google/Chrome".to_string()), "{ticked:?}");
    assert!(!listed.contains(&"Library/Application Support/Google".to_string()), "{listed:?}");
    assert!(!ticked.iter().any(|p| p.contains("DriveFS")), "{ticked:?}");
}

/// The subfolder of the app in its vendor's folder ("Alpha Pro" of Acme Alpha Pro in "Acme")
/// stayed behind: it is listed, not selected, in the place of the whole folder.
#[test]
fn the_apps_subfolder_of_a_shared_vendor_folder_is_listed() {
    for sensitivity in [Sensitivity::Strict, Sensitivity::Enhanced, Sensitivity::Deep] {
        let home = Home::new(&format!("vendor-subfolder-{sensitivity:?}"));
        let app = searched(bundle(&home, "Applications/Acme Alpha Pro.app", "com.acme.alphapro", "Acme Alpha Pro"), "com.acme.alphapro", "Acme Alpha Pro");
        home.file("Library/Application Support/Acme/Alpha Pro/data.db");
        home.file("Library/Application Support/Acme/Beta/data.db");
        home.file("Library/Caches/Acme/Alpha Pro/data.db");
        let found = run_among_others(&home, &app, sensitivity);
        let (listed, ticked) = (relative(&home, &found), selected(&home, &found));
        for own in ["Library/Application Support/Acme/Alpha Pro", "Library/Caches/Acme"] {
            assert!(listed.contains(&own.to_string()), "{sensitivity:?}: {own} not listed: {listed:?}");
            assert!(!ticked.contains(&own.to_string()), "{sensitivity:?}: {own} selected");
            assert!(found.guessed.iter().any(|g| g.ends_with(own)), "{sensitivity:?}: {own} not shown as a guess");
        }
        assert!(!listed.iter().any(|p| p == "Library/Application Support/Acme" || p.contains("Beta")), "{sensitivity:?}: {listed:?}");
    }
}

/// The groups of Word are those of Excel: uninstalling Word selected Excel's scripts and
/// settings, under the name of the group (~/Library/Group Containers never was).
#[test]
fn what_is_named_after_an_app_group_is_not_selected() {
    let home = Home::new("app-group");
    let groups = ["UBF8T346G9.Office", "UBF8T346G9.com.microsoft.Word.shared"];
    let word = SearchedApp {
        entitlements: ["UBF8T346G9.Office", "UBF8T346G9.com.microsoft.Word.shared", "Setup Assistant"].map(String::from).to_vec(),
        app_groups: groups.map(String::from).to_vec(),
        ..searched(bundle(&home, "Applications/Microsoft Word.app", "com.microsoft.Word", "Microsoft Word"), "com.microsoft.Word", "Microsoft Word")
    };
    let shared = [home.dir("Library/Caches/UBF8T346G9.Office"), home.file("Library/Preferences/UBF8T346G9.Office.plist")];
    let own = ["Library/Caches/UBF8T346G9.com.microsoft.Word.shared", "Library/Caches/Setup Assistant", "Library/Caches/com.microsoft.Word"];
    own.iter().for_each(|path| drop(home.dir(path)));
    for sensitivity in [Sensitivity::Strict, Sensitivity::Enhanced, Sensitivity::Deep] {
        let files = run_among_others(&home, &word, sensitivity);
        for path in &shared {
            assert!(files.paths.contains(path) && files.loose.contains(path), "{path}: {:?} {:?}", files.paths, files.loose);
        }
        let ticked = selected(&home, &files);
        assert!(own.iter().all(|path| ticked.contains(&path.to_string())), "{ticked:?}");
    }

    // 1Password for Safari belongs to the group that holds the name of 1Password.
    let group = "2BUA8C4S2C.com.1password";
    let app = SearchedApp {
        entitlements: vec![group.into()],
        app_groups: vec![group.into()],
        ..searched(bundle(&home, "Applications/1Password.app", "com.1password.1password", "1Password"), "com.1password.1password", "1Password")
    };
    let path = home.dir(&format!("Library/Caches/{group}"));
    for sensitivity in [Sensitivity::Strict, Sensitivity::Enhanced, Sensitivity::Deep] {
        let files = run_among_others(&home, &app, sensitivity);
        assert!(files.paths.contains(&path) && files.loose.contains(&path), "{:?} {:?}", files.paths, files.loose);
    }
}
