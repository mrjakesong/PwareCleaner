//! The last activity of an orphaned item and the "Safe to delete" badge (port of
//! `ActivityInfo`, `volumeRecordsEveryRead`, `sizeAndActivity` and `isSafeOrphan` in
//! PwareCleaner/Logic/Utilities.swift).
//!
//! Nothing here is a guess: if a date cannot be read, the item is reported as incomplete and
//! is never marked safe.

use std::time::{Duration, SystemTime};

/// Facts gathered from file system dates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Activity {
    /// Most recent creation, modification (or read, see `includes_reads`) date found in the item.
    pub last_activity: Option<SystemTime>,
    /// True when every file and folder inside the item could be examined.
    pub complete: bool,
    /// True when last-read dates were taken into account (the volume records every read).
    pub includes_reads: bool,
}

/// Setting of the "safe to delete" threshold, in days, its default and its choices.
pub const SAFE_DAYS_KEY: &str = "settings.orphans.safeAfterDays";
pub const SAFE_DAYS_DEFAULT: u32 = 90;
pub const SAFE_DAY_CHOICES: [u32; 4] = [30, 90, 180, 365];

/// `MNT_NOATIME` and `MNT_STRICTATIME` of <sys/mount.h> (xnu bsd/sys/mount.h); the second is
/// not in the libc crate.
const MNT_NOATIME: u32 = 0x1000_0000;
const MNT_STRICTATIME: u32 = 0x8000_0000;

/// Whether mount flags say that the volume updates the last-read date on every read (APFS
/// "strictatime"). Without it, macOS only updates that date when it is older than the last
/// modification, so most reads leave no trace and cannot be relied on.
pub fn records_every_read(mount_flags: u32) -> bool {
    mount_flags & MNT_NOATIME == 0 && mount_flags & MNT_STRICTATIME != 0
}

/// `records_every_read` for the volume holding `path`; false when it cannot be told.
pub fn volume_records_every_read(path: &str) -> bool {
    #[cfg(target_os = "macos")]
    {
        let Ok(c_path) = std::ffi::CString::new(path) else { return false };
        let mut info: libc::statfs = unsafe { std::mem::zeroed() };
        // SAFETY: `c_path` is a valid C string and `info` a writable statfs.
        if unsafe { libc::statfs(c_path.as_ptr(), &mut info) } != 0 {
            return false;
        }
        records_every_read(info.f_flags)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        false
    }
}

/// Size (the files inside, as `app_list::logical_size` counts them) and last activity of an
/// item, in a single pass. Symbolic links are not followed. Folder last-read dates are
/// ignored: listing a folder, as this does, counts as a read.
pub fn size_and_activity(path: &str, use_reads: bool) -> (i64, Activity) {
    let mut walk = Walk { use_reads, size: 0, latest: None, complete: true };
    match std::fs::symlink_metadata(path) {
        Ok(metadata) => {
            walk.note(&metadata);
            if metadata.is_dir() {
                walk.folder(std::path::Path::new(path));
            } else if metadata.is_file() {
                walk.size = metadata.len() as i64;
            }
        }
        Err(_) => return (0, Activity { last_activity: None, complete: false, includes_reads: use_reads }),
    }
    (walk.size, Activity { last_activity: walk.latest, complete: walk.complete, includes_reads: use_reads })
}

struct Walk {
    use_reads: bool,
    size: i64,
    latest: Option<SystemTime>,
    complete: bool,
}

impl Walk {
    fn note(&mut self, metadata: &std::fs::Metadata) {
        let modified = metadata.modified().ok();
        if modified.is_none() {
            self.complete = false;
        }
        let read = (self.use_reads && !metadata.is_dir()).then(|| metadata.accessed().ok()).flatten();
        for date in [modified, metadata.created().ok(), read].into_iter().flatten() {
            if self.latest.is_none_or(|latest| date > latest) {
                self.latest = Some(date);
            }
        }
    }

    fn folder(&mut self, folder: &std::path::Path) {
        let Ok(entries) = std::fs::read_dir(folder) else {
            self.complete = false;
            return;
        };
        for entry in entries {
            let Ok(entry) = entry else {
                self.complete = false;
                continue;
            };
            let path = entry.path();
            let Ok(metadata) = std::fs::symlink_metadata(&path) else {
                self.complete = false;
                continue;
            };
            self.note(&metadata);
            if metadata.is_dir() {
                self.folder(&path);
            } else if metadata.is_file() {
                self.size += metadata.len() as i64;
            }
        }
    }
}

/// An orphaned item is "safe to delete" when it was examined completely, is not personal or
/// shared data (`needs_explicit_selection`, given by the caller), and shows no activity for
/// `days` days.
pub fn is_safe_orphan(activity: Option<&Activity>, needs_explicit_selection: bool, days: u32, now: SystemTime) -> bool {
    let Some(activity) = activity else { return false };
    let Some(last) = activity.last_activity else { return false };
    if !activity.complete || needs_explicit_selection {
        return false;
    }
    let threshold = now.checked_sub(Duration::from_secs(u64::from(days) * 86_400));
    threshold.is_some_and(|threshold| last <= threshold)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: Duration = Duration::from_secs(86_400);

    fn activity(days_ago: u64, complete: bool) -> Activity {
        Activity { last_activity: Some(SystemTime::now() - DAY * days_ago as u32), complete, includes_reads: false }
    }

    #[test]
    fn strict_access_time_is_needed_and_no_access_time_wins() {
        assert!(!records_every_read(0));
        assert!(records_every_read(MNT_STRICTATIME));
        assert!(!records_every_read(MNT_STRICTATIME | MNT_NOATIME));
        assert!(!records_every_read(MNT_NOATIME));
        // Other flags (MNT_LOCAL, MNT_JOURNALED…) change nothing.
        assert!(records_every_read(MNT_STRICTATIME | 0x1000 | 0x0080_0000));
    }

    #[test]
    fn an_item_untouched_for_the_threshold_is_safe() {
        let now = SystemTime::now();
        assert!(is_safe_orphan(Some(&activity(91, true)), false, 90, now));
        assert!(!is_safe_orphan(Some(&activity(10, true)), false, 90, now));
        assert!(is_safe_orphan(Some(&activity(10, true)), false, 7, now));
    }

    #[test]
    fn an_incomplete_unknown_or_personal_item_is_never_safe() {
        let now = SystemTime::now();
        assert!(!is_safe_orphan(Some(&activity(400, false)), false, 90, now));
        assert!(!is_safe_orphan(Some(&activity(400, true)), true, 90, now));
        assert!(!is_safe_orphan(None, false, 90, now));
        let undated = Activity { last_activity: None, complete: true, includes_reads: true };
        assert!(!is_safe_orphan(Some(&undated), false, 90, now));
    }

    fn set_dates(path: &std::path::Path, days_ago: u64) {
        let time = SystemTime::now() - DAY * days_ago as u32;
        let file = std::fs::File::options().read(true).open(path).unwrap();
        file.set_times(std::fs::FileTimes::new().set_accessed(time).set_modified(time)).unwrap();
    }

    #[test]
    fn size_counts_the_files_inside_and_activity_is_the_latest_date() {
        let root = std::env::temp_dir().join(format!("pware-activity-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::write(root.join("a"), b"12345").unwrap();
        std::fs::write(root.join("sub/b"), b"123").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("/etc", root.join("link")).unwrap();
        let (size, found) = size_and_activity(root.to_str().unwrap(), false);
        assert_eq!(size, 8);
        assert!(found.complete);
        assert!(!found.includes_reads);
        // Just written: active now, whatever the creation dates the file system keeps.
        let last = found.last_activity.unwrap();
        assert!(SystemTime::now().duration_since(last).unwrap_or_default() < DAY);

        // A file on its own: its size, and its own dates.
        let (size, _) = size_and_activity(root.join("a").to_str().unwrap(), true);
        assert_eq!(size, 5);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn old_modification_dates_are_seen_as_old_unless_created_later() {
        let root = std::env::temp_dir().join(format!("pware-activity-old-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("old");
        std::fs::write(&file, b"x").unwrap();
        set_dates(&file, 200);
        let (_, found) = size_and_activity(file.to_str().unwrap(), false);
        let last = found.last_activity.unwrap();
        let created = std::fs::metadata(&file).unwrap().created().ok();
        match created {
            // The creation date is today: it is the latest activity.
            Some(created) => assert_eq!(last, created),
            None => assert!(SystemTime::now().duration_since(last).unwrap() > DAY * 199),
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_missing_item_is_incomplete() {
        let (size, found) = size_and_activity("/nonexistent/pware-activity", true);
        assert_eq!(size, 0);
        assert!(!found.complete);
        assert!(found.includes_reads);
        assert_eq!(found.last_activity, None);
    }

    #[test]
    fn read_dates_count_for_files_only_when_asked() {
        let root = std::env::temp_dir().join(format!("pware-activity-read-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("f");
        std::fs::write(&file, b"x").unwrap();
        let old = SystemTime::now() - DAY * 300;
        let recent = SystemTime::now() - DAY * 2;
        std::fs::File::options()
            .read(true)
            .open(&file)
            .unwrap()
            .set_times(std::fs::FileTimes::new().set_modified(old).set_accessed(recent))
            .unwrap();
        let created = std::fs::metadata(&file).unwrap().created().ok();
        let (_, without) = size_and_activity(file.to_str().unwrap(), false);
        let (_, with) = size_and_activity(file.to_str().unwrap(), true);
        let expected_without = created.map_or(old, |c| c.max(old));
        assert_eq!(without.last_activity, Some(expected_without));
        assert_eq!(with.last_activity, Some(expected_without.max(recent)));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
