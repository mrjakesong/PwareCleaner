//! How a removal is laid out in the Trash and put back (port of the planning part of
//! PwareCleaner/Logic/UndoManager.swift). The moves themselves are made by the app, through
//! the helper or in its own process.
//!
//! Every removal goes to one folder of the Trash, `<name>_<yyyy-MM-dd_HH-mm-ss>`, so that it
//! can be undone and listed in the history.

use std::collections::HashSet;
use std::time::SystemTime;

use crate::app_protection::is_protected_folder;
use crate::history::FilePair;
use crate::paths;

/// A removal, ready to be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The folder of the Trash created for this removal.
    pub bundle_folder: String,
    /// Name of the removal in the history.
    pub name: String,
    pub pairs: Vec<FilePair>,
    /// Paths refused: what is never moved to the Trash (see `is_protected_folder`).
    pub blocked: Vec<String>,
}

/// `yyyy-MM-dd_HH-mm-ss` in local time, as the Swift app named its Trash folders.
pub fn timestamp(time: SystemTime) -> String {
    let seconds = time.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs() as libc::time_t).unwrap_or(0);
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&seconds, &mut tm) }.is_null() {
        return "1970-01-01_00-00-00".into();
    }
    format!(
        "{:04}-{:02}-{:02}_{:02}-{:02}-{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec
    )
}

/// A name usable as one folder name: a "/" would make a folder in a folder (the Swift app
/// did, and the helper then refused the folder it could not create), and a leading "." a
/// hidden folder.
pub fn folder_safe(name: &str) -> String {
    let cleaned: String = name.chars().map(|c| if c == '/' || c == '\0' { '-' } else { c }).collect();
    let cleaned = cleaned.trim().trim_start_matches('.').to_string();
    if cleaned.is_empty() { "Mixed Files".into() } else { cleaned }
}

/// The name of a removal: the app's name when one app is removed, otherwise the name of the
/// first item without its extension (plugins, orphaned files), as the Swift app did.
pub fn removal_name(app_name: Option<&str>, paths: &[String]) -> String {
    if let Some(name) = app_name.filter(|n| !n.is_empty()) {
        return folder_safe(name);
    }
    let first = paths.first().map(|p| {
        let name = p.rsplit('/').next().unwrap_or(p);
        match name.rsplit_once('.') {
            Some((stem, _)) if !stem.is_empty() => stem.to_string(),
            _ => name.to_string(),
        }
    });
    folder_safe(&first.unwrap_or_default())
}

/// The paths to move: each once, without those inside another one of the list, which go to
/// the Trash with it (a folder and what it holds ticked together in File Search: the folder
/// was moved, then what it held was no longer found and the removal counted as failed). The
/// order is kept: the first item names the removal.
pub fn without_nested(paths: Vec<&String>) -> Vec<&String> {
    let whole = |p: &str| p.trim_end_matches('/').to_string();
    let all: HashSet<String> = paths.iter().map(|p| whole(p)).collect();
    let mut seen = HashSet::new();
    paths
        .into_iter()
        .filter(|path| {
            let path = whole(path);
            let nested = path.match_indices('/').any(|(end, _)| end > 0 && all.contains(&path[..end]));
            !nested && seen.insert(path)
        })
        .collect()
}

/// Lays out the removal of `paths` in `trash`. `exists` tells whether a path is taken.
///
/// Two items with the same name get `name`, `name-1`, `name-2`… Every name given is
/// remembered, whatever item it was given to: the Swift app only counted per original name,
/// so "a", "a" and "a-1" were all sent to "a-1" and the third move failed.
pub fn plan_removal(
    paths: &[String],
    name: &str,
    trash: &str,
    now: SystemTime,
    home: &str,
    app_folders: &[String],
    exists: &dyn Fn(&str) -> bool,
) -> Plan {
    let (valid, blocked): (Vec<&String>, Vec<&String>) =
        paths.iter().partition(|p| !p.trim().is_empty() && !is_protected_folder(&paths::standardized(p), home, app_folders));
    let bundle_folder = format!("{trash}/{name}_{}", timestamp(now));
    let mut taken: HashSet<String> = HashSet::new();
    let mut pairs = Vec::new();
    for original in without_nested(valid) {
        let base = original.trim_end_matches('/').rsplit('/').next().unwrap_or(original).to_string();
        let mut candidate = base.clone();
        let mut count = 0;
        while taken.contains(&candidate) || exists(&format!("{bundle_folder}/{candidate}")) {
            count += 1;
            candidate = format!("{base}-{count}");
        }
        taken.insert(candidate.clone());
        pairs.push(FilePair { original: original.clone(), trashed: format!("{bundle_folder}/{candidate}") });
    }
    Plan { bundle_folder, name: name.into(), pairs, blocked: blocked.into_iter().cloned().collect() }
}

/// `SF_RESTRICTED` and `SF_NOUNLINK` of <sys/stat.h> (`ls -lO`: "restricted", "sunlnk"),
/// which the libc crate does not define for macOS.
const SF_RESTRICTED: u32 = 0x0008_0000;
const SF_NOUNLINK: u32 = 0x0010_0000;

/// An item System Integrity Protection keeps where it is: no one, root included, can move it
/// to the Trash. macOS makes such folders for the WebKit processes of an app in its temporary
/// folder (`com.apple.WebKit.GPU+<identifier>`) and empties that folder itself.
pub fn kept_by_macos(flags: u32) -> bool {
    flags & (SF_RESTRICTED | SF_NOUNLINK) != 0
}

/// The folder of the Trash to remove once `pairs` are put back: the folder they are in, when
/// it is one of the folders made for a removal (`<name>_<date>`).
pub fn restored_bundle_folder(pairs: &[FilePair]) -> Option<String> {
    let first = pairs.first()?;
    let (folder, _) = first.trashed.rsplit_once('/')?;
    let name = folder.rsplit('/').next()?;
    name.contains('_').then(|| folder.to_string())
}

/// The commands run as root, behind the administrator password, when neither the helper nor
/// the app itself can make the moves: the folder to create first, each move, the folder to
/// remove once empty. The script ends with 1 when a step failed, the other steps still run.
///
/// A move is refused when something stands at its destination: `mv -n` puts the item *inside*
/// a folder standing there (an app put back while a new copy of it is installed landed in the
/// new copy's bundle) and answers 0 without moving anything when a file stands there.
pub fn admin_move_script(moves: &[(String, String)], create: Option<&str>, remove_empty: Option<&str>) -> String {
    let quoted = crate::self_update::shell_quoted;
    let mut script = vec!["fail=0".to_string()];
    if let Some(dir) = create {
        script.push(format!("/bin/mkdir -p {} || fail=1", quoted(dir)));
    }
    for (source, destination) in moves {
        let (from, to) = (quoted(source), quoted(destination));
        let refused = quoted(&format!("{source}: {destination} already exists"));
        script.push(format!("if [ -e {to} ] || [ -L {to} ]; then echo {refused}; fail=1; else /bin/mv -n {from} {to} || fail=1; fi"));
    }
    if let Some(dir) = remove_empty {
        script.push(format!("/bin/rmdir {} || fail=1", quoted(dir)));
    }
    script.push("exit $fail".into());
    script.join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "/Users/a";
    const TRASH: &str = "/Users/a/.Trash";

    fn plan(paths: &[&str], exists: &dyn Fn(&str) -> bool) -> Plan {
        let paths: Vec<String> = paths.iter().map(|p| p.to_string()).collect();
        let folders = vec!["/Applications".to_string()];
        plan_removal(&paths, "Some App", TRASH, SystemTime::UNIX_EPOCH, HOME, &folders, exists)
    }

    #[test]
    fn one_folder_per_removal_named_after_it() {
        let p = plan(&["/Applications/Some App.app", "/Users/a/Library/Caches/com.example.some"], &|_| false);
        assert!(p.bundle_folder.starts_with("/Users/a/.Trash/Some App_"));
        assert_eq!(p.bundle_folder.len(), "/Users/a/.Trash/Some App_".len() + "yyyy-MM-dd_HH-mm-ss".len());
        assert_eq!(p.pairs[0].trashed, format!("{}/Some App.app", p.bundle_folder));
        assert_eq!(p.pairs[1].trashed, format!("{}/com.example.some", p.bundle_folder));
        assert!(p.blocked.is_empty());
    }

    #[test]
    fn same_names_get_a_number_and_never_meet() {
        let p = plan(&["/x/a", "/y/a", "/z/a-1", "/w/a"], &|_| false);
        let names: Vec<&str> = p.pairs.iter().map(|f| f.trashed.rsplit('/').next().unwrap()).collect();
        assert_eq!(names, ["a", "a-1", "a-1-1", "a-2"]);
        let taken = format!("{}/b", plan(&[], &|_| false).bundle_folder);
        let p = plan(&["/x/b"], &|path| path == taken);
        assert!(p.pairs[0].trashed.ends_with("/b-1"), "a name already in the folder is not taken");
    }

    #[test]
    fn what_a_removed_folder_holds_goes_with_it() {
        let p = plan(&["/x/folder/a", "/x/folder", "/x/folder/sub/b", "/x/folder2/c", "/x/folder", "/x/folder/"], &|_| false);
        let originals: Vec<&str> = p.pairs.iter().map(|f| f.original.as_str()).collect();
        assert_eq!(originals, ["/x/folder", "/x/folder2/c"], "each once, in the order given");
        assert!(p.blocked.is_empty());
        // A folder that is refused takes nothing with it.
        let p = plan(&["/Users/a/Library", "/Users/a/Library/Caches/x"], &|_| false);
        assert_eq!(p.blocked, ["/Users/a/Library"]);
        assert_eq!(p.pairs.len(), 1);
        assert_eq!(p.pairs[0].original, "/Users/a/Library/Caches/x");
    }

    #[test]
    fn protected_paths_are_left_out() {
        let p = plan(&["/Applications", "/Users/a/Library", "/", "", "/Users/a/Library/Caches/x"], &|_| false);
        assert_eq!(p.blocked, ["/Applications", "/Users/a/Library", "/", ""]);
        assert_eq!(p.pairs.len(), 1);
    }

    #[test]
    fn removal_names() {
        assert_eq!(removal_name(Some("Some App"), &[]), "Some App");
        assert_eq!(removal_name(Some("AC/DC"), &[]), "AC-DC");
        assert_eq!(removal_name(Some(".hidden"), &[]), "hidden");
        assert_eq!(removal_name(Some(""), &["/Library/Internet Plug-Ins/Flash.plugin".into()]), "Flash");
        assert_eq!(removal_name(None, &["/x/.profile".into()]), "profile");
        assert_eq!(removal_name(None, &[]), "Mixed Files");
    }

    #[test]
    fn local_timestamp_shape() {
        let t = timestamp(SystemTime::now());
        assert_eq!(t.len(), 19);
        assert_eq!(t.as_bytes()[10], b'_');
        assert_eq!(t.matches('-').count(), 4);
    }

    #[test]
    fn items_kept_by_macos() {
        assert!(kept_by_macos(0x0010_0000), "sunlnk");
        assert!(kept_by_macos(0x0008_0000), "restricted");
        assert!(!kept_by_macos(0), "no flag");
        assert!(!kept_by_macos(0x0000_0002 | 0x0000_8000), "uchg (the Finder's Locked, taken off) and hidden");
    }

    /// The script of the administrator password, run for real by /bin/sh (not as root).
    #[test]
    fn admin_script_never_moves_onto_or_into_what_is_there() {
        let root = std::env::temp_dir().join(format!("pware-admin-script-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let at = |name: &str| root.join(name).to_str().unwrap().to_string();
        std::fs::create_dir_all(at("from/It's an app.app")).unwrap();
        std::fs::write(at("from/file"), b"new").unwrap();
        std::fs::write(at("from/free"), b"free").unwrap();
        // Already there: a folder (a new copy of the app) and a file.
        std::fs::create_dir_all(at("to/It's an app.app")).unwrap();
        std::fs::write(at("to/file"), b"old").unwrap();
        let run = |script: &str| std::process::Command::new("/bin/sh").args(["-c", script]).output().unwrap();

        let moves = vec![
            (at("from/It's an app.app"), at("to/It's an app.app")),
            (at("from/file"), at("to/file")),
            (at("from/free"), at("new/free")),
        ];
        let done = run(&admin_move_script(&moves, Some(&at("new")), None));
        assert_eq!(done.status.code(), Some(1), "two moves are refused");
        let said = String::from_utf8_lossy(&done.stdout).to_string();
        assert!(said.contains("It's an app.app already exists") && said.contains("to/file already exists"), "{said}");
        assert!(std::path::Path::new(&at("from/It's an app.app")).exists(), "the app stays where it was");
        assert!(!std::path::Path::new(&at("to/It's an app.app/It's an app.app")).exists(), "and is not put inside the other one");
        assert_eq!(std::fs::read(at("to/file")).unwrap(), b"old");
        assert_eq!(std::fs::read(at("from/file")).unwrap(), b"new");
        assert_eq!(std::fs::read(at("new/free")).unwrap(), b"free", "the free move is made");

        // Everything free: the moves are made, the emptied folder removed, the script ends with 0.
        let back = vec![(at("new/free"), at("from/free"))];
        let done = run(&admin_move_script(&back, None, Some(&at("new"))));
        assert_eq!(done.status.code(), Some(0), "{}", String::from_utf8_lossy(&done.stderr));
        assert!(std::path::Path::new(&at("from/free")).exists() && !std::path::Path::new(&at("new")).exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn folder_removed_after_a_restore() {
        let pairs = |t: &str| vec![FilePair { original: "/x/a".into(), trashed: t.into() }];
        assert_eq!(restored_bundle_folder(&pairs("/Users/a/.Trash/App_2026-12-17_10-00-00/a")).as_deref(), Some("/Users/a/.Trash/App_2026-12-17_10-00-00"));
        assert_eq!(restored_bundle_folder(&pairs("/Users/a/.Trash/a")), None);
        assert_eq!(restored_bundle_folder(&[]), None);
    }
}
