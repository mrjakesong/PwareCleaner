use super::*;

#[test]
fn the_list_keeps_this_app_and_its_data_only() {
    let home = "/Users/n";
    let bundle = "/Applications/PwareCleaner.app";
    let ticked = vec![
        "/Applications/PwareCleaner.app".to_string(),
        "/Applications/PwareCleaner.app/Contents/Info.plist".to_string(),
        "/Users/n/Library/Caches/com.mrjakesong.PwareCleaner".to_string(),
        "/Users/n/Library/Caches/com.mrjakesong.PwareCleaner/WebKit".to_string(),
        "/Users/n/.Trash/PwareCleaner_old".to_string(),
        // Found by Spotlight because its content cites the app (seen on the Mac).
        "/private/var/folders/xy/abc/C/Intervals_72C18177-39EF-59C0-AC27-BC855C8A4ED3.plist".to_string(),
        "/Users/n/Library/Application Support/Other/notes.txt".to_string(),
        // The sources of the app, and a document named after it: never data of the app.
        "/Users/n/Developments/PwareCleaner".to_string(),
        "/Users/n/Documents/PwareCleaner notes.txt".to_string(),
        "/private/var/folders/xy/abc/T/com.apple.WebKit.GPU+com.mrjakesong.PwareCleaner".to_string(),
    ];
    let present = [
        "/Users/n/Library/Application Support/PwareCleaner",
        "/Library/Application Support/PwareCleanerHelper",
        "/Library/Logs/PwareCleaner.log",
    ];
    let exists = |p: &str| present.contains(&p);
    let list = files_to_remove(&ticked, bundle, home, Some(("/usr/local/bin/pwarecleaner", "/Applications/PwareCleaner.app/Contents/MacOS/PwareCleaner")), &exists);
    assert_eq!(
        list,
        vec![
            "/Applications/PwareCleaner.app",
            "/Library/Application Support/PwareCleanerHelper",
            "/Library/Logs/PwareCleaner.log",
            "/Users/n/Library/Application Support/PwareCleaner",
            "/Users/n/Library/Caches/com.mrjakesong.PwareCleaner",
            "/private/var/folders/xy/abc/T/com.apple.WebKit.GPU+com.mrjakesong.PwareCleaner",
            "/usr/local/bin/pwarecleaner",
        ]
    );
}

#[test]
fn a_link_to_another_copy_stays() {
    let list = files_to_remove(&[], "/tmp/PwareCleaner.app", "/Users/n", Some(("/usr/local/bin/pwarecleaner", "/Applications/PwareCleaner.app/Contents/MacOS/x")), &|_| false);
    assert_eq!(list, vec!["/tmp/PwareCleaner.app"]);
}

#[test]
fn only_paths_naming_this_app() {
    assert!(names_this_app("/private/var/folders/x/T/com.mrjakesong.PwareCleaner.FinderOpen"));
    assert!(names_this_app("/usr/local/bin/pwarecleaner"));
    assert!(names_this_app("/Applications/PwareCleaner.app"));
    assert!(!names_this_app("/private/var/folders/x/C/Intervals_72C18177.plist"));
    assert!(!names_this_app("/Users/n/Library/Preferences/com.example.Other.plist"));
}
