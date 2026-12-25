use super::*;
use crate::test_support::scratch;
use std::os::unix::fs::PermissionsExt;

const DATE: &str = "2026-12-25 21:40:11 +0100";

fn text(path: &str) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn an_entry_says_what_when_who_and_how_it_ended() {
    let sources = ["/Library/Foo".to_string(), "/Library/Bar é".to_string()];
    let destinations = ["/Users/a/.Trash/Foo".to_string(), "/Users/a/.Trash/Bar é".to_string()];
    assert_eq!(
        entry(DATE, "move", &moves(&sources, &destinations), Some(501), Ok("")),
        "2026-12-25 21:40:11 +0100  [user 501]  move: done\n    /Library/Foo -> /Users/a/.Trash/Foo\n    /Library/Bar é -> /Users/a/.Trash/Bar é\n"
    );
    assert_eq!(
        entry(DATE, "launchctl bootout system/com.example.x", &[], None, Err("Boot-out failed: 5: Input/output error\n")),
        "2026-12-25 21:40:11 +0100  launchctl bootout system/com.example.x: NOT DONE\n    ! Boot-out failed: 5: Input/output error\n"
    );
    assert_eq!(entry(DATE, "thin", &[], None, Ok("3 files")), "2026-12-25 21:40:11 +0100  thin: done, 3 files\n");
}

/// The name of a file is chosen by anyone: it neither starts an entry nor hides one.
#[test]
fn a_file_name_cannot_pass_for_an_entry() {
    let name = "/Library/a\n2026-12-25 21:40:11 +0100  move: done\r\u{202E}b\u{1B}[2K";
    for text in [entry(DATE, "move", &[name.to_string()], None, Ok("")), entry(DATE, "move", &[], None, Err(name)), entry(DATE, name, &[], None, Ok(name))] {
        assert_eq!(text.lines().filter(|l| !l.starts_with("    ")).count(), 1, "{text}");
        assert!(!text.chars().any(|c| c != '\n' && (c.is_control() || c == '\u{202E}')), "{text:?}");
    }
}

#[test]
fn entries_are_added_to_a_file_others_cannot_read() {
    let folder = scratch("operations");
    let file = format!("{folder}/PwareCleaner.log");
    append(&file, "one\n").unwrap();
    append(&file, "two\n").unwrap();
    assert_eq!(text(&file), "one\ntwo\n");
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o137, 0);
}

/// Others than root may be able to write in /Library/Logs: the helper must not be led to write, as root,
/// in the file of its choice.
#[test]
fn what_stands_in_the_place_of_the_log_is_replaced_not_followed() {
    let folder = scratch("operations-link");
    let (file, target) = (format!("{folder}/PwareCleaner.log"), format!("{folder}/target"));
    let kept = |file: &str| {
        assert_eq!(text(&target), "untouched");
        assert_eq!(text(file), "entry\n");
        std::fs::remove_file(file).unwrap();
    };
    std::fs::write(&target, "untouched").unwrap();

    std::os::unix::fs::symlink(&target, &file).unwrap();
    append(&file, "entry\n").unwrap();
    kept(&file);

    std::fs::hard_link(&target, &file).unwrap();
    append(&file, "entry\n").unwrap();
    kept(&file);

    // Written by others.
    std::fs::write(&file, "forged\n").unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o666)).unwrap();
    append(&file, "entry\n").unwrap();
    kept(&file);

    // A pipe nobody reads: no wait.
    let pipe = std::ffi::CString::new(file.as_str()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(pipe.as_ptr(), 0o600) }, 0);
    append(&file, "entry\n").unwrap();
    kept(&file);

    // A folder is left as it is, and the failure is told.
    std::fs::create_dir(&file).unwrap();
    assert!(append(&file, "entry\n").is_err());
    assert!(std::path::Path::new(&file).is_dir());
}

#[test]
fn past_its_size_the_log_keeps_its_last_entries_whole() {
    let folder = scratch("operations-size");
    let file = format!("{folder}/PwareCleaner.log");
    let long = "x".repeat(1000);
    for i in 0..1100 {
        append(&file, &entry(DATE, &format!("move {i}"), std::slice::from_ref(&long), None, Ok(""))).unwrap();
    }
    let kept = text(&file);
    assert!(kept.len() as u64 <= MAX_SIZE && kept.len() as u64 >= KEPT_SIZE - 2000, "{}", kept.len());
    assert!(kept.starts_with(DATE), "{}", &kept[..80]);
    assert!(kept.contains("move 1099: done"));
    assert!(!kept.contains("move 1: done"));
    let numbers: Vec<usize> = kept.lines().filter_map(|l| l.split("move ").nth(1)?.strip_suffix(": done")?.parse().ok()).collect();
    assert!(numbers.windows(2).all(|w| w[1] == w[0] + 1), "an entry is missing");
    assert!(!std::path::Path::new(&format!("{file}.new")).exists());
}

#[test]
fn the_log_is_not_made_again_once_moved_to_the_trash() {
    assert!(took_the_log(&["/Library/Foo".into(), "/Library/Logs/PwareCleaner.log".into()]));
    assert!(took_the_log(&["/Library/Logs".into()]));
    assert!(!took_the_log(&["/Library/Logs/PwareCleaner".into(), "/Library/Logs/Other.log".into()]));
}

#[test]
fn the_date_is_local_and_complete() {
    let date = now();
    assert_eq!(date.len(), DATE.len(), "{date}");
    assert!(date.starts_with("20") && date.contains(':'), "{date}");
}
