use super::*;

fn record(pairs: &str) -> String {
    format!(
        r#"{{"id":"9F1D7C0E-3C1B-4C5E-9B8A-1D2E3F4A5B6C","timestamp":"2026-12-13T10:00:00Z","appName":"Foo",
      "bundleFolderPath":"/Users/someone/.Trash/Foo_2026-12-13_10-00-00","fileCount":1,"filePairs":{pairs}}}"#
    )
}

fn decode(json: &str) -> Option<Vec<Record>> {
    serde_json::from_str(json).ok()
}

/// The folder of a test, removed when the test ends, failed or not. What stayed held a folder
/// "PwareCleaner", which the app's own search then found on the Mac where the tests run.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn temp_file(test: &str) -> (PathBuf, Scratch) {
    let dir = std::env::temp_dir().join(format!("pware-history-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    (dir.join("PwareCleaner/UndoHistory.json"), Scratch(dir))
}

fn always(_: &str) -> bool {
    true
}

// The checks of UndoHistoryTests.
#[test]
fn a_saved_record_is_read_back() {
    let good = decode(&format!("[{}]", record(r#"[["/Applications/Foo.app","/Users/someone/.Trash/Foo_2026-12-13_10-00-00/Foo.app"]]"#)));
    assert_eq!(good.unwrap()[0].file_pairs[0].original, "/Applications/Foo.app");
}

#[test]
fn a_damaged_pair_is_refused_without_a_crash() {
    assert!(decode(&format!("[{}]", record(r#"[["/Applications/Foo.app"]]"#))).is_none());
    assert!(decode(&format!("[{}]", record("[[]]"))).is_none());
}

#[test]
fn dates_follow_the_swift_format() {
    let t = iso8601::parse("2026-12-13T10:00:00Z").unwrap();
    assert_eq!(t.duration_since(UNIX_EPOCH).unwrap().as_secs(), 1_797_156_000);
    assert_eq!(iso8601::format(t), "2026-12-13T10:00:00Z");
    assert_eq!(iso8601::parse("2026-12-13T11:00:00+01:00"), Some(t));
    assert_eq!(iso8601::parse("2026-12-13T10:00:00.250Z"), Some(t + Duration::from_millis(250)));
    assert_eq!(iso8601::format(UNIX_EPOCH), "1970-01-01T00:00:00Z");
    assert_eq!(iso8601::format(iso8601::parse("2024-02-29T23:59:59Z").unwrap()), "2024-02-29T23:59:59Z");
    for bad in ["2026-12-13", "2026-13-13T10:00:00Z", "2026-12-13T10:00:00", "2026-12-13T10:00:00.Z", "2026-12-13T10:00:00+0100"] {
        assert!(iso8601::parse(bad).is_none(), "{bad}");
    }
}

#[test]
fn records_are_kept_most_recent_first_ten_at_most() {
    let (file, _scratch) = temp_file("cap");
    let mut history = History::load(&file, &always);
    assert!(history.records().is_empty(), "no file: an empty history");
    for i in 0..12 {
        let pair = FilePair { original: format!("/Applications/App{i}.app"), trashed: format!("/Users/me/.Trash/App{i}") };
        history.add(&format!("App{i}"), &format!("/Users/me/.Trash/App{i}"), vec![pair], UNIX_EPOCH).unwrap();
    }
    assert_eq!(history.records().len(), MAX_RECORDS);
    assert_eq!(history.records()[0].app_name, "App11");
    assert_eq!(history.records()[9].app_name, "App2");
    assert_eq!(history.records()[0].id.len(), 36);
    assert_eq!(history.records()[0].id, history.records()[0].id.to_uppercase());

    let read_back = History::load(&file, &always);
    assert_eq!(read_back.records(), history.records());
}

#[test]
fn removals_whose_trash_folder_is_gone_are_forgotten() {
    let (file, _scratch) = temp_file("stale");
    let mut history = History::load(&file, &always);
    history.add("Kept", "/Users/me/.Trash/Kept", vec![], UNIX_EPOCH).unwrap();
    history.add("Gone", "/Users/me/.Trash/Gone", vec![], UNIX_EPOCH).unwrap();
    let history = History::load(&file, &|p: &str| p.ends_with("Kept"));
    assert_eq!(history.records().len(), 1);
    assert_eq!(History::load(&file, &always).records().len(), 1, "the file was saved without it");

    let mut history = History::load(&file, &always);
    history.remove_bundle_folder("/Users/me/.Trash/Kept").unwrap();
    assert!(History::load(&file, &always).records().is_empty());
}

#[test]
fn a_damaged_record_does_not_lose_the_others() {
    let (file, _scratch) = temp_file("damaged");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let good = record(r#"[["/Applications/Foo.app","/Users/someone/.Trash/Foo/Foo.app"]]"#);
    let bad = record(r#"[["/Applications/Foo.app"]]"#);
    std::fs::write(&file, format!("[{bad},{good}]")).unwrap();
    let mut history = History::load(&file, &always);
    assert_eq!(history.records().len(), 1);
    history.remove_ids(&[history.records()[0].id.clone()]).unwrap();
    assert!(History::load(&file, &always).records().is_empty());
}

#[test]
fn the_swift_history_is_merged_in() {
    let (own_file, _own_scratch) = temp_file("merge-own");
    let (swift_file, _swift_scratch) = temp_file("merge-swift");
    let at = |seconds: u64| UNIX_EPOCH + std::time::Duration::from_secs(seconds);
    let pair = |n: &str| vec![FilePair { original: format!("/x/{n}"), trashed: format!("/t/{n}") }];
    let mut own = History::load(&own_file, &always);
    own.add("Own", "/t/Own_2", pair("own"), at(2_000)).unwrap();
    let mut swift = History::load(&swift_file, &always);
    swift.add("Old", "/t/Old_1", pair("old"), at(1_000)).unwrap();
    swift.add("New", "/t/New_3", pair("new"), at(3_000)).unwrap();
    swift.add("Same", "/t/Own_2", pair("own"), at(2_000)).unwrap();

    let added = own.merge(History::load(&swift_file, &always)).unwrap();
    assert_eq!(added, 2, "the removal already in the history is not taken twice");
    let names: Vec<&str> = own.records().iter().map(|r| r.app_name.as_str()).collect();
    assert_eq!(names, ["New", "Own", "Old"], "the most recent first");
    let read_back = History::load(&own_file, &always);
    assert_eq!(read_back.records().len(), 3, "saved");
    assert_eq!(own.merge(History::load(&swift_file, &always)).unwrap(), 0, "a second merge adds nothing");
}

#[test]
fn a_restore_in_part_keeps_only_what_is_still_in_the_trash() {
    let (file, _scratch) = temp_file("partial");
    let mut history = History::load(&file, &always);
    let pairs = vec![
        FilePair { original: "/a/One".into(), trashed: "/t/One".into() },
        FilePair { original: "/a/Two".into(), trashed: "/t/Two".into() },
    ];
    history.add("Echo", "/t", pairs, SystemTime::now()).unwrap();
    history.keep_still_trashed("/t", &|p: &str| p == "/t/Two").unwrap();
    let kept = History::load(&file, &always);
    assert_eq!(kept.records()[0].file_count, 1);
    assert_eq!(kept.records()[0].file_pairs[0].original, "/a/Two");
    let mut history = kept;
    history.keep_still_trashed("/t", &|_: &str| false).unwrap();
    assert!(History::load(&file, &always).records().is_empty());
    let _ = std::fs::remove_file(&file);
}
