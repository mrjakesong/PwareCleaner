//! The history of deletions (port of PwareCleaner/Logic/UndoHistoryManager.swift): the last
//! ten removals, kept in ~/Library/Application Support/PwareCleaner/UndoHistory.json in the
//! format the Swift app wrote, so that each app reads the other's file.
//!
//! The restore itself goes through the helper (macOS layer); this module keeps the list.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// At most this many removals are kept, the most recent first.
pub const MAX_RECORDS: usize = 10;

/// One removal: where each file was, and where it is in the Trash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    /// A UUID in capitals, as Foundation writes it.
    pub id: String,
    #[serde(with = "iso8601")]
    pub timestamp: SystemTime,
    pub app_name: String,
    /// The folder of the Trash that holds the files of this removal.
    pub bundle_folder_path: String,
    pub file_count: usize,
    #[serde(with = "pairs")]
    pub file_pairs: Vec<FilePair>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilePair {
    pub original: String,
    pub trashed: String,
}

/// The pairs are written `[original, trashed]`; a pair that does not hold two paths makes
/// its record unreadable.
mod pairs {
    use super::FilePair;
    use serde::{de::Error, Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(pairs: &[FilePair], s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(pairs.iter().map(|p| [&p.original, &p.trashed]))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<FilePair>, D::Error> {
        Vec::<Vec<String>>::deserialize(d)?
            .into_iter()
            .map(|pair| match <[String; 2]>::try_from(pair) {
                Ok([original, trashed]) => Ok(FilePair { original, trashed }),
                Err(_) => Err(D::Error::custom("a file pair does not hold two paths")),
            })
            .collect()
    }
}

/// Dates as `JSONEncoder.DateEncodingStrategy.iso8601` writes them ("2026-12-13T10:00:00Z");
/// an offset ("+01:00") and fractions of a second are also read.
pub mod iso8601 {
    use super::*;
    use serde::{de::Error, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(time: &SystemTime, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format(*time))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<SystemTime, D::Error> {
        let text = String::deserialize(d)?;
        parse(&text).ok_or_else(|| D::Error::custom(format!("not an ISO 8601 date: {text}")))
    }

    pub fn format(time: SystemTime) -> String {
        let seconds = match time.duration_since(UNIX_EPOCH) {
            Ok(d) => d.as_secs() as i64,
            Err(e) => -(e.duration().as_secs_f64().ceil() as i64),
        };
        let (days, rest) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
        let (y, m, d) = civil_from_days(days);
        format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest / 60 % 60, rest % 60)
    }

    pub fn parse(text: &str) -> Option<SystemTime> {
        let b = text.as_bytes();
        if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' {
            return None;
        }
        let num = |range: std::ops::Range<usize>| -> Option<i64> {
            let part = text.get(range)?;
            part.bytes().all(|c| c.is_ascii_digit()).then(|| part.parse().ok())?
        };
        let (y, mo, d, h, mi, s) = (num(0..4)?, num(5..7)?, num(8..10)?, num(11..13)?, num(14..16)?, num(17..19)?);
        if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || s > 60 {
            return None;
        }
        let mut rest = &text[19..];
        let mut nanos = 0u32;
        if let Some(fraction) = rest.strip_prefix('.') {
            let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();
            if digits == 0 {
                return None;
            }
            let padded = format!("{:0<9}", &fraction[..digits.min(9)]);
            nanos = padded.parse().ok()?;
            rest = &fraction[digits..];
        }
        let offset = match rest {
            "Z" => 0,
            _ if rest.len() == 6 && (rest.starts_with('+') || rest.starts_with('-')) && &rest[3..4] == ":" => {
                let sign = if rest.starts_with('-') { -1 } else { 1 };
                let (oh, om) = (rest.get(1..3)?.parse::<i64>().ok()?, rest.get(4..6)?.parse::<i64>().ok()?);
                sign * (oh * 3600 + om * 60)
            }
            _ => return None,
        };
        let seconds = days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + s - offset;
        let time = if seconds >= 0 {
            UNIX_EPOCH + Duration::from_secs(seconds as u64)
        } else {
            UNIX_EPOCH - Duration::from_secs(seconds.unsigned_abs())
        };
        Some(time + Duration::from_nanos(nanos as u64))
    }

    // Howard Hinnant's algorithms for the proleptic Gregorian calendar.
    fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
        let y = if m <= 2 { y - 1 } else { y };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    fn civil_from_days(z: i64) -> (i64, i64, i64) {
        let z = z + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        (if m <= 2 { yoe + era * 400 + 1 } else { yoe + era * 400 }, m, d)
    }
}

/// The history file and its records.
#[derive(Debug)]
pub struct History {
    file: PathBuf,
    records: Vec<Record>,
}

impl History {
    /// The history of `file` (UndoHistory.json), without the removals whose Trash folder is
    /// gone. A damaged record is left out and the others are kept (the Swift app dropped the
    /// whole history, and its next save wrote over it).
    pub fn load(file: impl Into<PathBuf>, exists: &dyn Fn(&str) -> bool) -> Self {
        let file = file.into();
        let records = std::fs::read(&file)
            .ok()
            .and_then(|data| serde_json::from_slice::<Vec<serde_json::Value>>(&data).ok())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|value| serde_json::from_value::<Record>(value).ok())
            .collect();
        let mut history = History { file, records };
        history.remove_stale(exists);
        history
    }

    /// The most recent first.
    pub fn records(&self) -> &[Record] {
        &self.records
    }

    /// Adds a removal, keeps the last `MAX_RECORDS` and saves.
    pub fn add(&mut self, app_name: &str, bundle_folder_path: &str, file_pairs: Vec<FilePair>, now: SystemTime) -> std::io::Result<()> {
        self.records.insert(
            0,
            Record {
                id: uuid::Uuid::new_v4().to_string().to_uppercase(),
                timestamp: now,
                app_name: app_name.to_string(),
                bundle_folder_path: bundle_folder_path.to_string(),
                file_count: file_pairs.len(),
                file_pairs,
            },
        );
        self.records.truncate(MAX_RECORDS);
        self.save()
    }

    /// Takes in the removals of another history (of another copy of the app): those
    /// not already here, the most recent first, the last `MAX_RECORDS` kept. Saved only when
    /// something was added.
    pub fn merge(&mut self, other: History) -> std::io::Result<usize> {
        let before = self.records.len();
        for record in other.records {
            if !self.records.iter().any(|r| r.id == record.id || r.bundle_folder_path == record.bundle_folder_path) {
                self.records.push(record);
            }
        }
        let added = self.records.len() - before;
        if added == 0 {
            return Ok(0);
        }
        self.records.sort_by_key(|record| std::cmp::Reverse(record.timestamp));
        self.records.truncate(MAX_RECORDS);
        self.save()?;
        Ok(added)
    }

    /// Forgets the removal of this Trash folder (undone with ⌘Z).
    pub fn remove_bundle_folder(&mut self, bundle_folder_path: &str) -> std::io::Result<()> {
        match self.records.iter().position(|r| r.bundle_folder_path == bundle_folder_path) {
            Some(index) => {
                self.records.remove(index);
                self.save()
            }
            None => Ok(()),
        }
    }

    /// After a restore of this Trash folder that put back only some items (a place taken
    /// again in the meantime, an item the helper refused): the removal keeps only the items
    /// still in the Trash, so that it lists what is left; forgotten when none is.
    pub fn keep_still_trashed(&mut self, bundle_folder_path: &str, exists: &dyn Fn(&str) -> bool) -> std::io::Result<()> {
        let Some(index) = self.records.iter().position(|r| r.bundle_folder_path == bundle_folder_path) else { return Ok(()) };
        let record = &mut self.records[index];
        let before = record.file_pairs.len();
        record.file_pairs.retain(|pair| exists(&pair.trashed));
        if record.file_pairs.is_empty() {
            self.records.remove(index);
        } else if record.file_pairs.len() == before {
            return Ok(());
        } else {
            record.file_count = record.file_pairs.len();
        }
        self.save()
    }

    /// Forgets the removals restored.
    pub fn remove_ids(&mut self, ids: &[String]) -> std::io::Result<()> {
        let before = self.records.len();
        self.records.retain(|r| !ids.contains(&r.id));
        if self.records.len() < before { self.save() } else { Ok(()) }
    }

    /// Forgets the removals whose Trash folder is gone (the Trash was emptied).
    pub fn remove_stale(&mut self, exists: &dyn Fn(&str) -> bool) {
        let before = self.records.len();
        self.records.retain(|r| exists(&r.bundle_folder_path));
        if self.records.len() < before {
            let _ = self.save();
        }
    }

    /// Writes the file whole (a temporary file renamed over it), as `.atomic` did.
    fn save(&self) -> std::io::Result<()> {
        if let Some(folder) = self.file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let data = serde_json::to_vec_pretty(&self.records).map_err(std::io::Error::other)?;
        let temporary = temporary_path(&self.file);
        std::fs::write(&temporary, data)?;
        std::fs::rename(&temporary, &self.file)
    }
}

fn temporary_path(file: &Path) -> PathBuf {
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    file.with_file_name(format!(".{name}.{}.tmp", std::process::id()))
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
