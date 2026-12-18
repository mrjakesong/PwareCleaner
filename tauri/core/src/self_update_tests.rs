use super::*;

fn asset(name: &str) -> Asset {
    Asset { name: name.into(), url: format!("https://api.github.com/assets/{name}"), browser_download_url: String::new() }
}

fn release(id: u64, tag: &str, assets: &[&str]) -> Release {
    Release { id, tag_name: tag.into(), name: Some(tag.into()), body: None, assets: assets.iter().map(|a| asset(a)).collect(), draft: false }
}

#[test]
fn releases_are_read_from_the_api_answer() {
    let json = r#"[{"id": 7, "tag_name": "v1.2.0", "name": null, "body": "Notes", "draft": false,
        "assets": [{"name": "PwareCleaner.zip", "url": "https://api.github.com/x", "browser_download_url": "https://github.com/x"}]}]"#;
    let releases = parse_releases(json).unwrap();
    assert_eq!(releases[0].tag_name, "v1.2.0");
    assert_eq!(releases[0].assets[0].name, "PwareCleaner.zip");
    assert!(parse_releases(r#"{"message": "API rate limit exceeded"}"#).is_none());
}

#[test]
fn only_this_apps_archives_are_taken() {
    let assets = [asset("Other.zip"), asset("PwareCleaner.zip"), asset("PwareCleaner-arm.zip")];
    assert_eq!(select_asset(&assets, true).unwrap().name, "PwareCleaner-arm.zip");
    assert_eq!(select_asset(&assets, false).unwrap().name, "PwareCleaner.zip");
    // The Swift app fell back on the first .zip: another app's archive.
    assert!(select_asset(&[asset("Other.zip")], true).is_none());
    assert!(select_asset(&[asset("PwareCleaner-intel.zip")], true).is_none());
}

#[test]
fn drafts_and_releases_without_an_archive_are_left_out() {
    let mut draft = release(4, "v1.4.0", &["PwareCleaner.zip"]);
    draft.draft = true;
    let list = vec![
        draft,
        release(3, "v1.3.0", &["Other.zip"]),
        release(2, "v1.2.0", &["PwareCleaner.zip"]),
        release(1, "v1.1.0", &["PwareCleaner-arm.zip"]),
        release(0, "v1.0.0", &["PwareCleaner.zip"]),
        release(9, "v0.9.0", &["PwareCleaner.zip"]),
    ];
    let ids: Vec<u64> = own_releases(list, true).iter().map(|r| r.id).collect();
    assert_eq!(ids, vec![2, 1, 0]);
}

#[test]
fn versions_compare_as_numbers() {
    assert!(is_newer("v0.10.0", "0.9.0"));
    assert!(is_newer(" V1.0 ", "0.9.9"));
    assert!(!is_newer("v0.1.0", "0.1.0"));
    assert!(!is_newer("0.1", "0.1.0"));
    assert!(check_not_older(Some("0.2.0"), "0.2.0").is_ok());
    assert!(check_not_older(Some("0.1.9"), "0.2.0").is_err());
    assert!(check_not_older(None, "0.2.0").is_err());
}

#[test]
fn frequency_keeps_the_swift_names() {
    assert_eq!(Frequency::from_raw(Some("Weekly")), Frequency::Weekly);
    assert_eq!(Frequency::from_raw(Some("Never")), Frequency::Never);
    assert_eq!(Frequency::from_raw(Some("weekly")), Frequency::Daily);
    assert_eq!(Frequency::from_raw(None), Frequency::Daily);
}

#[test]
fn next_check_dates() {
    // 2026-12-18 10:00:00 UTC.
    let now = 1_797_588_000.0 - REFERENCE_DATE_OFFSET;
    assert_eq!(next_update_date(Frequency::Daily, now), now + 1.0);
    assert_eq!(next_update_date(Frequency::Weekly, now), now + 604_800.0);
    assert_eq!(next_update_date(Frequency::Never, now), DISTANT_FUTURE);
    // 2027-01-18 10:00:00 UTC.
    assert_eq!(next_update_date(Frequency::Monthly, now), 1_800_266_400.0 - REFERENCE_DATE_OFFSET);
    // 2027-01-31 08:30:00 UTC + 1 month = 2027-02-28 08:30:00 UTC.
    let end_of_january = 1_801_384_200.0 - REFERENCE_DATE_OFFSET;
    assert_eq!(next_update_date(Frequency::Monthly, end_of_january), 1_803_803_400.0 - REFERENCE_DATE_OFFSET);
    // 2028 is a leap year: 2028-01-31 -> 2028-02-29.
    let leap = 1_832_889_600.0 - REFERENCE_DATE_OFFSET;
    assert_eq!(next_update_date(Frequency::Monthly, leap), 1_835_395_200.0 - REFERENCE_DATE_OFFSET);
    // December -> January of the next year.
    assert_eq!(civil_from_days(days_from_civil(2026, 12, 31)), (2026, 12, 31));
}

#[test]
fn launch_check_is_due_once_the_date_has_passed() {
    assert!(check_due(Frequency::Daily, 100.0, None));
    assert!(check_due(Frequency::Weekly, 100.0, Some(100.0)));
    assert!(!check_due(Frequency::Weekly, 100.0, Some(101.0)));
    assert!(!check_due(Frequency::Never, 100.0, Some(0.0)));
}

#[test]
fn announcements_of_this_version_only() {
    let json = r#"{"0.2.0": {"features": ["A", "B"], "caveats": ["C"]}, "0.1.0": {"features": ["Old"]}}"#;
    let (entry, available) = parse_announcement(json, "0.2.0").unwrap();
    assert!(available);
    assert_eq!(entry.features, vec!["A", "B"]);
    assert_eq!(entry.caveats, Some(vec!["C".to_string()]));
    let (entry, available) = parse_announcement(json, "0.3.0").unwrap();
    assert!(!available);
    assert_eq!(entry.features, vec![NO_ANNOUNCEMENT]);
    assert!(parse_announcement("[1, 2]", "0.2.0").is_none());
}

#[test]
fn the_archive_must_hold_one_app_of_the_same_name() {
    let name = "PwareCleaner.app";
    let entry = |n: &str, link: bool| (n.to_string(), link);
    assert_eq!(locate_single_app(&[entry(name, false), entry("__MACOSX", false), entry(".DS_Store", false)], name).unwrap(), name);
    assert!(locate_single_app(&[entry(name, false), entry("Other.app", false)], name).is_err());
    assert!(locate_single_app(&[entry("Other Name.app", false)], name).is_err());
    assert!(locate_single_app(&[entry(name, true)], name).is_err());
    assert!(locate_single_app(&[], name).is_err());
}

#[test]
fn applications_folders() {
    assert!(in_applications_folder("/Applications", "/Users/n"));
    assert!(in_applications_folder("/Applications/Utilities", "/Users/n"));
    assert!(in_applications_folder("/Users/n/Applications", "/Users/n/"));
    assert!(!in_applications_folder("/Applications Old", "/Users/n"));
    assert!(!in_applications_folder("/Users/n/Downloads", "/Users/n"));
}

#[test]
fn requirement_pins_identifier_and_team() {
    assert_eq!(
        update_requirement("com.mrjakesong.PwareCleaner", "ABCDE12345"),
        "identifier \"com.mrjakesong.PwareCleaner\" and anchor apple generic and certificate leaf[subject.OU] = \"ABCDE12345\""
    );
}

#[test]
fn admin_command_quotes_every_path() {
    let command = admin_install_command(
        "/private/var/folders/x/T/it's \"$(x)\"/PwareCleaner.app",
        "/Applications/PwareCleaner.app",
        &update_requirement("com.example", "TEAM"),
        "0:0",
        ROOT_WORK_TEMPLATE,
    );
    assert!(command.contains("'/private/var/folders/x/T/it'\\''s \"$(x)\"/PwareCleaner.app'"));
    assert!(command.contains("\"$WORK\"/'PwareCleaner.app'"));
    assert!(command.contains("/usr/bin/codesign --verify --deep --strict -R='identifier \"com.example\""));
    assert!(command.contains("/usr/bin/mktemp -d '/private/tmp/pwarecleaner-update.XXXXXXXX'"));
    // The shell reads it as one valid script.
    let status = std::process::Command::new("/bin/sh").args(["-n", "-c", &command]).status().unwrap();
    assert!(status.success());
}

#[test]
fn relaunch_passes_the_path_as_an_argument() {
    let args = relaunch_arguments("/Applications/$(evil).app", 1.0);
    assert_eq!(args[1], "/bin/sleep \"$1\"; exec \"$2\" \"$3\"");
    assert_eq!(&args[3..], ["1", "/usr/bin/open", "/Applications/$(evil).app"]);
}
