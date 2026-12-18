//! Port of the move part of Tests/unit/HelperTests: a folder of the scratch area plays the
//! part of the user's Trash.

use super::*;
use crate::dirs::{Access, OpenDirectory};
use crate::journal::{self, Entry};
use crate::test_support::{exists, scratch, write};

struct Area {
    root: String,
    trash: String,
    data: String,
    outside: String,
}

fn area(label: &str) -> Area {
    let root = scratch(label);
    let area = Area { trash: format!("{root}/trash"), data: format!("{root}/data"), outside: format!("{root}/outside"), root };
    for dir in [&area.trash, &area.data, &area.outside] {
        std::fs::create_dir_all(dir).unwrap();
    }
    area
}

fn trash_rules(trash: &str) -> MoveRules {
    let prefix = format!("{trash}/");
    let (p1, p2, p3) = (prefix.clone(), prefix.clone(), prefix);
    MoveRules {
        validate_move: Box::new(move |s, d| {
            (!s.starts_with(&p1) && !d.starts_with(&p1)).then(|| "neither source nor destination is inside the Trash".into())
        }),
        validate_trash_path: Box::new(move |p| (!p.starts_with(&p2)).then(|| "not inside the Trash".into())),
        is_inside_trash: Box::new(move |p| p.starts_with(&p3)),
        must_be_plain_file: Box::new(|_| false),
        validate_restore: None,
    }
}

fn run(sources: &[&str], destinations: &[&str], create: Option<&str>, remove: Option<&str>, rules: &MoveRules, journal: &mut Journal) -> Result<(), String> {
    let sources: Vec<String> = sources.iter().map(|s| s.to_string()).collect();
    let destinations: Vec<String> = destinations.iter().map(|s| s.to_string()).collect();
    let request = MoveRequest { sources: &sources, destinations: &destinations, create_directory: create, remove_empty_directory: remove };
    move_items(&request, rules, journal)
}

#[test]
fn moves_restores_and_links() {
    let Area { root, trash, data, outside } = area("moves");
    let rules = trash_rules(&trash);
    let mut journal = Journal::new();
    let (a, a_trashed) = (format!("{data}/a.txt"), format!("{trash}/bundle_1/a.txt"));

    // 1. A plain move into the Trash, with the folder created for it.
    write(&a, "a");
    let result = run(&[&a], &[&a_trashed], Some(&format!("{trash}/bundle_1")), None, &rules, &mut journal);
    assert_eq!(result, Ok(()));
    assert!(!exists(&a) && exists(&a_trashed));
    assert_eq!(journal[&a_trashed].original, a, "the journal remembers where it came from");

    // 2. Putting it back anywhere else than its original place is refused.
    let elsewhere = format!("{outside}/a.txt");
    assert!(run(&[&a_trashed], &[&elsewhere], None, None, &rules, &mut journal).is_err());
    assert!(exists(&a_trashed) && !exists(&elsewhere));

    // 3. An item swapped in the Trash for another file is not put back.
    let real = format!("{trash}/bundle_1/a-real.txt");
    std::fs::rename(&a_trashed, &real).unwrap();
    write(&a_trashed, "impostor");
    let result = run(&[&a_trashed], &[&a], None, None, &rules, &mut journal);
    assert!(result.unwrap_err().contains("replaced") && !exists(&a));
    std::fs::remove_file(&a_trashed).unwrap();
    std::fs::rename(&real, &a_trashed).unwrap();

    // 4. The real item goes back to its place, and the emptied folder is removed.
    let result = run(&[&a_trashed], &[&a], None, Some(&format!("{trash}/bundle_1")), &rules, &mut journal);
    assert_eq!(result, Ok(()));
    assert!(exists(&a) && !exists(&format!("{trash}/bundle_1")));
    assert!(!journal.contains_key(&a_trashed), "the journal entry is gone");

    // 5. A symbolic link planted in the Trash must not lead the move outside of it.
    std::os::unix::fs::symlink(&outside, format!("{trash}/evil")).unwrap();
    let b = format!("{data}/b.txt");
    write(&b, "b");
    assert!(run(&[&b], &[&format!("{trash}/evil/b.txt")], None, None, &rules, &mut journal).is_err());
    assert!(exists(&b) && !exists(&format!("{outside}/b.txt")));

    // 6. Same for the folder to create and the folder to remove.
    let result = run(&[&b], &[&format!("{trash}/evil/new/b.txt")], Some(&format!("{trash}/evil/new")), None, &rules, &mut journal);
    assert!(result.is_err() && !exists(&format!("{outside}/new")), "no folder is created outside the Trash");
    std::fs::create_dir_all(format!("{outside}/victim")).unwrap();
    let result = run(&[&b], &[&format!("{trash}/bundle_2/b.txt")], Some(&format!("{trash}/bundle_2")),
                     Some(&format!("{trash}/evil/victim")), &rules, &mut journal);
    assert!(result.is_err() && exists(&format!("{outside}/victim")), "no folder is removed outside the Trash");
    assert!(exists(&b) && !exists(&format!("{trash}/bundle_2")), "nothing moved, the created folder was removed again");

    // 7. The whole Trash replaced by a link.
    let fake_trash = format!("{root}/trash-link");
    std::os::unix::fs::symlink(&outside, &fake_trash).unwrap();
    let link_rules = trash_rules(&fake_trash);
    assert!(run(&[&b], &[&format!("{fake_trash}/b.txt")], None, None, &link_rules, &mut journal).is_err());
    assert!(exists(&b) && !exists(&format!("{outside}/b.txt")));

    // 8. A source reached through a link is recorded under its real path.
    std::os::unix::fs::symlink(&data, format!("{root}/data-link")).unwrap();
    let c = format!("{data}/c.txt");
    write(&c, "c");
    let c_trashed = format!("{trash}/bundle_3/c.txt");
    let result = run(&[&format!("{root}/data-link/c.txt")], &[&c_trashed], Some(&format!("{trash}/bundle_3")), None, &rules, &mut journal);
    assert_eq!(result, Ok(()));
    assert_eq!(journal[&c_trashed].original, c, "the journal holds the real place of the source");

    // 9. An item that is a symbolic link is moved itself, its target stays.
    write(&format!("{data}/target.txt"), "target");
    std::os::unix::fs::symlink(format!("{data}/target.txt"), format!("{data}/shortcut")).unwrap();
    let result = run(&[&format!("{data}/shortcut")], &[&format!("{trash}/bundle_3/shortcut")], None, None, &rules, &mut journal);
    assert_eq!(result, Ok(()));
    assert!(exists(&format!("{trash}/bundle_3/shortcut")) && exists(&format!("{data}/target.txt")) && !exists(&format!("{data}/shortcut")));

    // 10. An existing destination is never overwritten.
    write(&c, "new");
    assert!(run(&[&c], &[&c_trashed], None, None, &rules, &mut journal).is_err());
    assert_eq!(std::fs::read_to_string(&c_trashed).unwrap(), "c");
    assert!(exists(&c));

    // 11. Malformed requests.
    assert!(run(&[&c], &[], None, None, &rules, &mut journal).is_err(), "different lengths");
    assert!(run(&[], &[], None, None, &rules, &mut journal).is_err(), "nothing to move");
    assert!(run(&["data/c.txt"], &[&format!("{trash}/x")], None, None, &rules, &mut journal).is_err(), "a relative path");
    assert!(run(&[&c], &[&format!("{outside}/c.txt")], None, None, &rules, &mut journal).is_err(), "no Trash at either end");
    assert!(exists(&c));

    // Every refusal names the path it is about: the app shows the message as it is.
    let plain = format!("{data}/plain.txt");
    write(&plain, "x");
    let not_in_trash = format!("{outside}/not-in-trash");
    let message = run(&[&plain], &[&format!("{trash}/plain.txt")], Some(&not_in_trash), None, &rules, &mut journal).unwrap_err();
    assert!(message.contains(&not_in_trash), "{message}");
    let message = run(&[&plain], &[&format!("{trash}/plain.txt")], None, Some(&not_in_trash), &rules, &mut journal).unwrap_err();
    assert!(message.contains(&not_in_trash), "{message}");
    assert!(exists(&plain), "nothing was moved");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn receipts_must_be_plain_files_where_they_really_are() {
    let Area { root, trash, outside, .. } = area("receipts");
    let receipts = format!("{root}/receipts");
    std::fs::create_dir_all(&receipts).unwrap();
    let mut rules = trash_rules(&trash);
    let prefix = format!("{receipts}/");
    rules.must_be_plain_file = Box::new(move |p| p.starts_with(&prefix));
    let mut journal = Journal::new();

    write(&format!("{receipts}/com.example.pkg.bom"), "bom");
    write(&format!("{outside}/target.plist"), "target");
    std::os::unix::fs::symlink(format!("{outside}/target.plist"), format!("{receipts}/com.example.link.plist")).unwrap();
    std::fs::create_dir_all(format!("{receipts}/com.example.folder.bom")).unwrap();

    let result = run(&[&format!("{receipts}/com.example.link.plist")], &[&format!("{trash}/link.plist")], None, None, &rules, &mut journal);
    assert!(result.is_err() && exists(&format!("{receipts}/com.example.link.plist")) && !exists(&format!("{trash}/link.plist")));
    let result = run(&[&format!("{receipts}/com.example.folder.bom")], &[&format!("{trash}/folder.bom")], None, None, &rules, &mut journal);
    assert!(result.is_err() && exists(&format!("{receipts}/com.example.folder.bom")));
    let (bom, bom_trashed) = (format!("{receipts}/com.example.pkg.bom"), format!("{trash}/com.example.pkg.bom"));
    assert_eq!(run(&[&bom], &[&bom_trashed], None, None, &rules, &mut journal), Ok(()));
    assert!(exists(&bom_trashed) && !exists(&bom));
    assert_eq!(run(&[&bom_trashed], &[&bom], None, None, &rules, &mut journal), Ok(()), "it can be put back");
    assert!(exists(&bom));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_place_protected_since_takes_back_only_what_the_journal_attests() {
    let Area { root, trash, data, .. } = area("protected");
    let protected = format!("{data}/now-protected");
    let mut rules = trash_rules(&trash);
    let (prefix, guarded) = (format!("{trash}/"), protected.clone());
    let p2 = prefix.clone();
    rules.validate_move = Box::new(move |s, d| {
        if s == guarded || d == guarded {
            return Some("a protected place".into());
        }
        (!s.starts_with(&prefix) && !d.starts_with(&prefix)).then(|| "neither source nor destination is inside the Trash".into())
    });
    rules.validate_restore = Some(Box::new(move |s, d| (!(s.starts_with(&p2) && !d.starts_with(&p2))).then(|| "not a restore".into())));
    let mut journal = Journal::new();
    let trashed = format!("{trash}/old_1/now-protected");
    std::fs::create_dir_all(&trashed).unwrap();

    assert!(run(&[&trashed], &[&protected], None, None, &rules, &mut journal).is_err(), "without a journal entry nothing goes there");
    assert!(exists(&trashed));

    journal.insert(trashed.clone(), Entry { original: protected.clone(), file_id: crate::dirs::file_id(&trashed).unwrap() });
    std::fs::create_dir_all(&protected).unwrap();
    let message = run(&[&trashed], &[&protected], None, None, &rules, &mut journal).unwrap_err();
    assert!(exists(&trashed) && message.contains(&protected), "nothing goes back over what took its place: {message}");
    std::fs::remove_dir(&protected).unwrap();

    assert_eq!(run(&[&trashed], &[&protected], None, Some(&format!("{trash}/old_1")), &rules, &mut journal), Ok(()));
    assert!(exists(&protected) && !exists(&trashed));
    assert!(run(&[&protected], &[&format!("{trash}/again")], None, None, &rules, &mut journal).is_err(), "still cannot be moved to the Trash");
    assert!(exists(&protected));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_former_journal_is_taken_in() {
    let root = scratch("journal");
    let (current, former) = (format!("{root}/journal-current.plist"), format!("{root}/journal-former.plist"));
    let entry = |original: &str, id: &str| {
        let mut d = plist::Dictionary::new();
        d.insert("original".into(), original.into());
        d.insert("fileID".into(), id.into());
        plist::Value::Dictionary(d)
    };
    let mut raw = plist::Dictionary::new();
    raw.insert("/Users/a/.Trash/x".into(), entry("/Applications/X.app", "1:2"));
    raw.insert("/Users/a/.Trash/damaged".into(), plist::Value::String("not an entry".into()));
    plist::Value::Dictionary(raw).to_file_binary(&former).unwrap();
    let taken = journal::load(&current, &former);
    assert_eq!(taken.len(), 1, "a damaged entry is skipped, not the whole journal");
    assert_eq!(taken["/Users/a/.Trash/x"], Entry { original: "/Applications/X.app".into(), file_id: "1:2".into() });

    let mut raw = plist::Dictionary::new();
    raw.insert("/Users/a/.Trash/y".into(), entry("/Applications/Y.app", "3:4"));
    plist::Value::Dictionary(raw).to_file_binary(&current).unwrap();
    let both = journal::load(&current, &former);
    assert!(both.len() == 2 && both.contains_key("/Users/a/.Trash/x") && both.contains_key("/Users/a/.Trash/y"), "the former entries are added to this journal's");
    journal::forget_former(&root, &former);
    assert!(!exists(&former), "the former journal is removed");
    assert!(journal::load(&format!("{root}/none1"), &format!("{root}/none2")).is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_journal_is_saved_readable_by_its_owner_only_and_keeps_what_is_still_in_the_trash() {
    use std::os::unix::fs::PermissionsExt;
    let root = scratch("journal-save");
    let (dir, file) = (format!("{root}/Helper"), format!("{root}/Helper/trash-journal.plist"));
    let present = format!("{root}/present");
    write(&present, "x");
    let mut journal = Journal::new();
    journal.insert(present.clone(), Entry { original: "/Applications/P.app".into(), file_id: crate::dirs::file_id(&present).unwrap() });
    journal.insert(format!("{root}/emptied"), Entry { original: "/Applications/E.app".into(), file_id: "1:1".into() });
    journal::save(&journal, &dir, &file).unwrap();
    let read = journal::load(&file, "/none");
    assert_eq!(read.len(), 1, "an item no longer in the Trash is forgotten");
    assert_eq!(read[&present].original, "/Applications/P.app");
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
    // Saved again over the first one.
    journal::save(&journal, &dir, &file).unwrap();
    assert_eq!(journal::load(&file, "/none").len(), 1);
    assert!(!exists(&format!("{file}.new")));
    // Once the last item has left the Trash, nothing is left behind.
    std::fs::remove_file(&present).unwrap();
    journal::save(&journal, &dir, &file).unwrap();
    assert!(!exists(&file) && !exists(&dir), "no empty journal is kept");
    journal::save(&Journal::new(), &dir, &file).unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn real_paths() {
    let home = std::env::var("HOME").unwrap();
    let home_real = std::fs::canonicalize(&home).unwrap().to_str().unwrap().to_string();
    assert_eq!(OpenDirectory::open(&home, Access::Search, false).unwrap().path, home_real);
    assert!(OpenDirectory::open("/", Access::List, false).unwrap().entry_names().unwrap().iter().any(|n| n == "usr"));

    let root = scratch("case");
    std::fs::create_dir_all(format!("{root}/CaseFolder")).unwrap();
    let volume_ignores_case = exists(&format!("{root}/casefolder"));
    let opened = OpenDirectory::open(&format!("{root}/casefolder"), Access::Search, false);
    if volume_ignores_case {
        assert_eq!(opened.unwrap().path, format!("{root}/CaseFolder"), "reported in the case it is stored in");
    } else {
        assert!(opened.is_none(), "on a volume that tells cases apart there is no such folder");
    }
    std::os::unix::fs::symlink(format!("{root}/CaseFolder"), format!("{root}/link")).unwrap();
    assert!(OpenDirectory::open(&format!("{root}/link"), Access::Search, true).is_none(), "a link as last component can be refused");
    assert_eq!(OpenDirectory::open(&format!("{root}/link"), Access::Search, false).unwrap().path, format!("{root}/CaseFolder"));
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "macos")]
#[test]
fn real_paths_on_macos() {
    assert_eq!(OpenDirectory::open("/Applications", Access::List, false).unwrap().path, "/Applications");
    assert_eq!(OpenDirectory::open("/var", Access::Search, false).unwrap().path, "/private/var");
    assert!(OpenDirectory::open("/var", Access::Search, true).is_none());
    // The last part of a path keeps the case it was given: the policy must not depend on it.
    assert_eq!(crate::dirs::LocatedItem::locate("/private/ETC").unwrap().path(), "/private/ETC");
}

#[test]
fn the_helper_rules_send_a_move_out_of_the_trash_to_the_journal() {
    let rules = MoveRules::helper();
    assert!(rules.policy_error("/Users/a/.Trash/Logs_1/DiagnosticReports", "/Library/Logs/DiagnosticReports").is_none());
    assert!(rules.policy_error("/Library/Logs/DiagnosticReports", "/Users/a/.Trash/x").is_some());
    assert!((rules.must_be_plain_file)("/private/var/db/receipts/com.example.pkg.bom"));
    assert!(!(rules.must_be_plain_file)("/Library/LaunchDaemons/com.example.plist"));
}
