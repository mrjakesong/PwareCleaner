use super::*;

fn app(name: &str, version: &str) -> UpdaterApp {
    UpdaterApp {
        path: format!("/Applications/{name}.app"),
        bundle_identifier: format!("com.example.{}", name.to_lowercase()),
        app_name: name.to_string(),
        version: version.to_string(),
        build_number: None,
        web_app: false,
        wrapped: false,
        cask: None,
        auto_updates: None,
        has_sparkle: false,
        is_app_store: false,
        adam_id: None,
    }
}

#[test]
fn settings_are_read_as_the_swift_app_wrote_them() {
    let sources = SourcesSettings::decode(br#"{"homebrew":{"enabled":false,"showAutoUpdates":true},"sparkle":{"enabled":true,"includePreReleases":false},"appStore":{"enabled":true}}"#);
    assert!(!sources.homebrew.enabled && sources.homebrew.show_auto_updates);
    assert!(sources.sparkle.enabled && !sources.sparkle.include_pre_releases);
    assert_eq!(SourcesSettings::decode(b""), SourcesSettings::default(), "nothing saved: every source on");
    let written = serde_json::to_string(&SourcesSettings::default()).unwrap();
    assert!(written.contains("\"appStore\"") && written.contains("\"includePreReleases\""), "{written}");
    let display = DisplaySettings::decode(br#"{"showUnsupported":false,"showCurrent":true}"#);
    assert!(!display.show_unsupported && display.show_current);
}

#[test]
fn hidden_and_skipped_apps() {
    let mut ignored = decode_ignored(br#"{"com.a":{"Sparkle":null},"com.b":{"Homebrew":"2.0"}}"#);
    assert_eq!(visibility(&ignored, "com.a", Source::Sparkle, Some("9")), Visibility::Hidden);
    assert_eq!(visibility(&ignored, "com.a", Source::Homebrew, Some("9")), Visibility::Visible, "hidden for one source only");
    assert_eq!(visibility(&ignored, "com.b", Source::Homebrew, Some("2.0")), Visibility::Skipped("2.0".into()));
    assert_eq!(visibility(&ignored, "com.b", Source::Homebrew, Some("2.1")), Visibility::Visible, "a newer version shows again");
    hide(&mut ignored, "com.c", Source::AppStore, None);
    assert_eq!(serde_json::to_string(&ignored["com.c"]).unwrap(), r#"{"App Store":null}"#);
    unhide(&mut ignored, "com.b", Source::Homebrew);
    assert!(!ignored.contains_key("com.b"));

    let migrated = migrate_hidden(br#"{"com.x":"Sparkle","com.y":"Nonsense"}"#, &Ignored::new()).unwrap();
    assert_eq!(migrated.len(), 1);
    assert_eq!(migrated["com.x"]["Sparkle"], None);
    assert!(migrate_hidden(br#"{"com.x":"Sparkle"}"#, &ignored).is_none(), "only once, while nothing is ignored");
}

#[test]
fn what_an_app_is() {
    let mut info = plist::Dictionary::new();
    info.insert("CFBundleIdentifier".into(), "com.example.app".into());
    assert!(!has_sparkle(&info));
    info.insert("SUFeedURL".into(), "\"https://example.com/appcast.xml\"".into());
    assert!(has_sparkle(&info));
    assert_eq!(feed_url(&info, &[]).as_deref(), Some("https://example.com/appcast.xml"), "quotes taken away");
    info.insert("CFBundleIdentifier".into(), "com.example.app-setapp".into());
    assert!(!has_sparkle(&info), "SetApp updates its own apps");

    let mut devmate = plist::Dictionary::new();
    devmate.insert("CFBundleIdentifier".into(), "com.example.dm".into());
    assert_eq!(feed_url(&devmate, &["DevMateKit.framework".into()]).as_deref(), Some("https://updates.devmate.com/com.example.dm.xml"));
    assert_eq!(feed_url(&devmate, &["Sparkle.framework".into()]), None);

    let files = ["/Applications/Pages.app/Contents/_MASReceipt/receipt", "/Applications/Game.app/Wrapper", "/Applications/Game.app/Wrapper/iTunesMetadata.plist"];
    let exists = |p: &str| files.contains(&p);
    assert!(is_app_store("/Applications/Pages.app", false, &exists));
    assert!(is_app_store("/Applications/Game.app", true, &exists), "outer bundle of an iOS app");
    assert!(is_app_store("/Applications/Game.app/Wrapper/Game.app", true, &exists), "inner bundle");
    assert!(!is_app_store("/Applications/Other.app", false, &exists));
}

#[test]
fn casks_are_found_by_their_apps_and_names() {
    let mut table = HashMap::new();
    add_to_cask_table(
        &mut table,
        &serde_json::json!({"full_token": "visual-studio-code", "auto_updates": true, "name": ["Microsoft Visual Studio Code"],
            "artifacts": [{"app": ["Visual Studio Code.app"]}, {"binary": ["x"]}]}),
    );
    add_to_cask_table(&mut table, &serde_json::json!({"full_token": "yandex-disk", "artifacts": [{"app": [{"target": "Yandex.Disk.2.app"}]}]}));
    let code = lookup_cask(&table, "Visual Studio Code", "/Applications/Visual Studio Code.app", "com.microsoft.VSCode").unwrap();
    assert_eq!(code.name, "visual-studio-code");
    assert_eq!(code.auto_updates, Some(true));
    assert_eq!(lookup_cask(&table, "Yandex Disk", "/Applications/Yandex.Disk.2.app", "").unwrap().name, "yandex-disk", "by the bundle's name");
    assert!(lookup_cask(&table, "Other", "/Applications/Other.app", "com.other").is_none());
}

#[test]
fn homebrew_app_store_unsupported_and_current() {
    let mut firefox = app("Firefox", "120.0");
    firefox.cask = Some("firefox".into());
    let mut chrome = app("Chrome", "120.0");
    chrome.cask = Some("google-chrome".into());
    chrome.auto_updates = Some(true);
    let mut same = app("Same", "2.0_1");
    same.cask = Some("same".into());
    let outdated = HashMap::from([("firefox".to_string(), "121.0".to_string()), ("google-chrome".to_string(), "121.0".into()), ("same".into(), "2.0".into())]);
    let found = homebrew_updates(&[firefox.clone(), chrome.clone(), same.clone()], &outdated, true);
    assert_eq!(found.iter().map(|u| u.app.app_name.as_str()).collect::<Vec<_>>(), ["Firefox", "Chrome"], "same version after the revision: no update");
    assert!(found.iter().all(|u| u.selected && u.source == Source::Homebrew));
    assert_eq!(homebrew_updates(&[firefox.clone(), chrome.clone()], &outdated, false).len(), 1, "apps updating themselves left out");

    let deduplicated = deduplicate_homebrew(found, &["/Applications/Chrome.app"]);
    assert_eq!(deduplicated.len(), 1, "Chrome updates itself and Sparkle lists it");

    let json = serde_json::json!({"resultCount": 1, "results": [{"trackId": 409201541u64, "version": "14.1", "trackViewUrl": "https://apps.apple.com/app/id409201541",
        "releaseNotes": "Fixes", "currentVersionReleaseDate": "2026-11-02T08:00:00Z"}]});
    let info = parse_lookup(&json).unwrap();
    assert_eq!(info.adam_id, 409201541);
    assert!(parse_lookup(&serde_json::json!({"resultCount": 0, "results": []})).is_none());
    let mut pages = app("Pages", "14.0");
    pages.is_app_store = true;
    let update = app_store_update(&pages, &info, "FR").unwrap();
    assert_eq!((update.available_version.as_deref(), update.found_in_region.as_deref()), (Some("14.1"), Some("FR")));
    pages.version = "14.1".into();
    assert!(app_store_update(&pages, &info, "FR").is_none());
    assert_eq!(
        lookup_url("bundleId", "com.apple.iWork Pages", "FR", false),
        "https://itunes.apple.com/lookup?bundleId=com.apple.iWork%20Pages&country=FR&limit=1&entity=desktopSoftware"
    );

    let mut web = app("Web", "1");
    web.web_app = true;
    let plain = app("Plain", "1");
    let all = vec![firefox, web, plain, pages];
    assert_eq!(unsupported(&all).iter().map(|u| u.app.app_name.as_str()).collect::<Vec<_>>(), ["Plain"]);
    let current = current(&all, &["/Applications/Firefox.app"]);
    assert_eq!(current.iter().map(|u| u.app.app_name.as_str()).collect::<Vec<_>>(), ["Pages"]);
    assert!(current.iter().all(|u| !u.selected));
}

#[test]
fn release_notes() {
    assert_eq!(preprocess_changelog_text("- One\n  continued\n- Two\n\nThree:"), "- One continued\n- Two\n\nThree:");
    assert_eq!(release_notes_html(Some("Line 1\nLine 2"), true).unwrap(), "Line 1<br>Line 2");
    assert_eq!(release_notes_html(Some("<ul> <li></li> </ul><p>Hi</p>"), false).unwrap(), "<p>Hi</p>");
    assert_eq!(release_notes_html(Some("   "), false), None);
    assert_eq!(release_notes_html(None, false), None);
}

#[test]
fn release_dates() {
    let expected = 1_765_900_800; // 2025-12-16T16:00:00Z
    assert_eq!(parse_release_date("Tue, 16 Dec 2025 17:00:00 +0100"), Some(expected));
    assert_eq!(parse_release_date("16 December 2025 16:00:00 +0000"), Some(expected));
    assert_eq!(parse_release_date("2025-12-16 16:00:00"), Some(expected));
    assert_eq!(parse_release_date("2025-12-16T16:00:00Z"), Some(expected));
    assert_eq!(parse_release_date("2025-12-16T16:00:00.250Z"), Some(expected));
    assert_eq!(parse_release_date("2025-12-16T18:00:00+02:00"), Some(expected));
    assert_eq!(parse_release_date("2025-12-16"), Some(expected - 16 * 3600));
    assert_eq!(parse_release_date("soon"), None);
}

#[test]
fn adoption() {
    let casks = vec![
        CaskCandidate {
            token: "firefox".into(),
            names: vec!["Mozilla Firefox".into()],
            description: Some("Web browser".into()),
            version: Some("121.0".into()),
            auto_updates: true,
            homepage: None,
            deprecated: false,
            disabled: false,
            artifacts: vec!["Firefox.app".into()],
        },
        CaskCandidate {
            token: "firefox@nightly".into(),
            names: vec!["Firefox Nightly".into()],
            description: None,
            version: Some("122.0a1".into()),
            auto_updates: false,
            homepage: None,
            deprecated: false,
            disabled: false,
            artifacts: vec!["Firefox Nightly.app".into()],
        },
        CaskCandidate {
            token: "old-firefox".into(),
            names: vec!["Firefox".into()],
            description: None,
            version: None,
            auto_updates: false,
            homepage: None,
            deprecated: true,
            disabled: false,
            artifacts: vec!["Firefox.app".into()],
        },
    ];
    let found = matching_casks("Firefox", "org.mozilla.firefox", "120.0", &casks);
    assert_eq!(found.iter().map(|c| c.token.as_str()).collect::<Vec<_>>(), ["firefox", "firefox@nightly"]);
    assert!(found[0].version_compatible, "a cask updating itself keeps the app");
    assert!(!found[1].version_compatible);
    assert_eq!(manual_cask("FireFox", "120.0", &casks).unwrap().score, 999);
    assert!(manual_cask("old-firefox", "1", &casks).is_none(), "deprecated");
}
