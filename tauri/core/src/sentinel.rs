//! What Sentinel does with a change in the Trash (port of PwareCleanerSentinel/main.swift,
//! without the watching itself): an app that lands in the Trash is shown in the app, so that
//! its files can be removed with it.

use std::path::{Component, Path};
use std::time::{Duration, Instant};

/// Posted by the app around its own deletions, so that Sentinel does not show the apps the
/// app itself has just put in the Trash (DistributedNotificationCenter names).
pub const STOP_NOTIFICATION: &str = "PwareCleaner.StopFileWatcher";
pub const START_NOTIFICATION: &str = "PwareCleaner.StartFileWatcher";

/// The same app is shown once, however many events the move into the Trash makes.
pub const SAME_APP_DELAY: Duration = Duration::from_secs(3);

/// True when `path`, reported by a change in `trash`, is an app to show: a folder whose name
/// ends in ".app", inside the Trash (at any depth, as the Swift Sentinel judged it), not
/// inside another app bundle, and not this app itself. `identifier` reads the bundle
/// identifier of a bundle; an app whose identifier cannot be read is still shown, as the
/// Swift Sentinel did.
pub fn is_app_to_show(path: &Path, trash: &Path, own_identifier: &str, identifier: &dyn Fn(&Path) -> Option<String>) -> bool {
    if path.extension().and_then(|e| e.to_str()) != Some("app") {
        return false;
    }
    let Ok(inside) = path.strip_prefix(trash) else { return false };
    let parts: Vec<&std::ffi::OsStr> = inside.components().filter_map(|c| match c {
        Component::Normal(name) => Some(name),
        _ => None,
    }).collect();
    if parts.is_empty() || parts.len() != inside.components().count() {
        return false;
    }
    // An app inside another bundle (a helper app of the one being deleted) is not shown
    // on its own. (The Swift Sentinel showed it when an event reached it.)
    if parts[..parts.len() - 1].iter().any(|p| Path::new(p).extension().and_then(|e| e.to_str()) == Some("app")) {
        return false;
    }
    if !std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir()) {
        return false;
    }
    identifier(path).as_deref() != Some(own_identifier)
}

/// The bundle identifier written in `<bundle>/Contents/Info.plist`.
pub fn bundle_identifier(bundle: &Path) -> Option<String> {
    let info = plist::Value::from_file(bundle.join("Contents/Info.plist")).ok()?;
    info.as_dictionary()?.get("CFBundleIdentifier")?.as_string().map(String::from)
}

/// The apps shown lately, so that each is shown once.
#[derive(Default)]
pub struct RecentlyShown(Vec<(std::path::PathBuf, Instant)>);

impl RecentlyShown {
    /// True the first time `path` is seen within `SAME_APP_DELAY` of `now`.
    pub fn first_time(&mut self, path: &Path, now: Instant) -> bool {
        self.0.retain(|(_, at)| now.saturating_duration_since(*at) < SAME_APP_DELAY);
        if self.0.iter().any(|(p, _)| p == path) {
            return false;
        }
        self.0.push((path.to_path_buf(), now));
        true
    }
}

/// The name of Sentinel's executable (and of its process, `pbi_name`: `p_comm` keeps only
/// its first 16 characters, "PwareCleanerSent").
pub const EXECUTABLE_NAME: &str = "PwareCleanerSentinel";

/// A Sentinel process of the user (`SentinelProcess` of SentinelRefresh.swift): its
/// executable (None once deleted) and when it started, in seconds since 1970.
#[derive(Debug, Clone, PartialEq)]
pub struct SentinelProcess {
    pub pid: i32,
    pub path: Option<String>,
    pub start: f64,
}

/// `staleSentinelProcesses`: those to restart, running from another path, from a deleted
/// executable, or started before this copy's executable was put in place.
pub fn stale_processes(processes: &[SentinelProcess], expected_path: &str, expected_time: Option<f64>) -> Vec<SentinelProcess> {
    processes
        .iter()
        .filter(|p| match &p.path {
            Some(path) if path == expected_path => expected_time.is_some_and(|t| p.start < t),
            _ => true,
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(test: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("pware-sentinel-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn apps_landing_in_the_trash() {
        let trash = scratch("trash");
        let make = |rel: &str| {
            let p = trash.join(rel);
            std::fs::create_dir_all(&p).unwrap();
            p
        };
        let other = make("Other.app");
        let own = make("PwareCleaner.app");
        let nested = make("bundle_1/Grouped.app");
        let helper = make("Big.app/Contents/Library/LoginItems/Helper.app");
        let upper = make("Upper.APP");
        let folder = make("Folder");
        std::fs::write(trash.join("file.app"), "not a folder").unwrap();
        let id = |p: &Path| (p.file_name().unwrap() == "PwareCleaner.app").then(|| "com.mrjakesong.PwareCleaner".to_string());
        let show = |p: &Path| is_app_to_show(p, &trash, "com.mrjakesong.PwareCleaner", &id);

        assert!(show(&other), "an app put in the Trash is shown");
        assert!(show(&nested), "also one level down, as the app groups an app with its files");
        assert!(!show(&own), "this app itself is not");
        assert!(!show(&helper), "an app inside another bundle is not shown on its own");
        assert!(!show(&upper), "the extension is compared as the Swift Sentinel did (\"app\")");
        assert!(!show(&folder));
        assert!(!show(&trash.join("file.app")), "a file named like an app");
        assert!(!show(&trash.join("Gone.app")), "an app emptied from the Trash");
        assert!(!show(&trash), "the Trash itself");
        assert!(!show(Path::new("/Applications/Other.app")), "outside the Trash");
        assert!(!show(&trash.join("../Other.app")), "a path that leaves the Trash");
        let _ = std::fs::remove_dir_all(&trash);
    }

    #[test]
    fn identifiers_are_read_from_the_bundle() {
        let dir = scratch("id").join("Id.app");
        std::fs::create_dir_all(dir.join("Contents")).unwrap();
        assert_eq!(bundle_identifier(&dir), None);
        let mut info = plist::Dictionary::new();
        info.insert("CFBundleIdentifier".into(), "com.example.id".into());
        plist::Value::Dictionary(info).to_file_xml(dir.join("Contents/Info.plist")).unwrap();
        assert_eq!(bundle_identifier(&dir).as_deref(), Some("com.example.id"));
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn each_app_is_shown_once() {
        let mut shown = RecentlyShown::default();
        let start = Instant::now();
        let a = Path::new("/Users/a/.Trash/A.app");
        assert!(shown.first_time(a, start));
        assert!(!shown.first_time(a, start + Duration::from_millis(500)), "the other events of the same move");
        assert!(shown.first_time(Path::new("/Users/a/.Trash/B.app"), start + Duration::from_millis(600)));
        assert!(shown.first_time(a, start + SAME_APP_DELAY + Duration::from_millis(1)), "put in the Trash again later");
    }

    #[test]
    fn stale_sentinels_are_the_other_copies_and_the_older_ones() {
        let here = "/Applications/PwareCleaner.app/Contents/MacOS/PwareCleanerSentinel";
        let process = |pid, path: Option<&str>, start| SentinelProcess { pid, path: path.map(str::to_string), start };
        let list = vec![
            process(1, Some(here), 200.0),
            process(2, Some("/Users/n/.Trash/PwareCleaner.app/Contents/MacOS/PwareCleanerSentinel"), 200.0),
            process(3, None, 200.0),
            process(4, Some(here), 50.0),
        ];
        let stale: Vec<i32> = stale_processes(&list, here, Some(100.0)).iter().map(|p| p.pid).collect();
        assert_eq!(stale, vec![2, 3, 4]);
        let without_date: Vec<i32> = stale_processes(&list, here, None).iter().map(|p| p.pid).collect();
        assert_eq!(without_date, vec![2, 3]);
    }
}
