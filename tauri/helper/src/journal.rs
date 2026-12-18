//! Root-only record of `trash path -> original path` for every item the helper moved into a
//! user's Trash, so that a later restore can only put an item back where it came from (port
//! of `TrashJournal` in PwareCleanerHelper/HelperPolicy.swift, same file format).

use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

use crate::mover::Journal;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub original: String,
    /// "<st_dev>:<st_ino>", unchanged by rename(2).
    pub file_id: String,
}

/// Folder of the journal of this helper (the Swift helper's folder, same file format).
pub const DIRECTORY: &str = "/Library/Application Support/PwareCleanerHelper";
/// File of the journal of this helper.
pub const FILE: &str = "/Library/Application Support/PwareCleanerHelper/trash-journal.plist";
/// Journal of the helper of the test builds: its entries are taken in,
/// so that items they deleted can still be restored, then it is removed.
pub const FORMER_DIRECTORY: &str = "/Library/Application Support/PwareCleanerRustHelper";
pub const FORMER_FILE: &str = "/Library/Application Support/PwareCleanerRustHelper/trash-journal.plist";
/// The most entries kept; past it, the oldest are forgotten first.
pub const MAX_ENTRIES: usize = 50_000;

/// Reads the journal: `file`, with the entries of `former_file` it does not have. An entry
/// that cannot be read is skipped, not the whole journal.
pub fn load(file: &str, former_file: &str) -> Journal {
    let mut journal = read(file);
    for (path, entry) in read(former_file) {
        journal.entry(path).or_insert(entry);
    }
    journal
}

/// Once the journal is saved with its entries: the former journal and its folder go.
pub fn forget_former(former_directory: &str, former_file: &str) {
    if std::fs::remove_file(former_file).is_ok() {
        let _ = std::fs::remove_dir(former_directory);
    }
}

fn read(source: &str) -> Journal {
    let Ok(plist::Value::Dictionary(raw)) = plist::Value::from_file(source) else { return Journal::new() };
    let mut journal = Journal::new();
    for (key, value) in raw {
        let Some(fields) = value.as_dictionary() else { continue };
        let text = |k: &str| fields.get(k).and_then(plist::Value::as_string).map(String::from);
        if let (Some(original), Some(file_id)) = (text("original"), text("fileID")) {
            journal.insert(key, Entry { original, file_id });
        }
    }
    journal
}

/// Writes the journal as a binary plist readable by root only, through a temporary file
/// renamed over the old one. Items no longer in the Trash (emptied or removed by the user)
/// are forgotten first; once none is left, the file and its folder are removed.
///
/// Past `MAX_ENTRIES`, the oldest items are dropped. (The Swift helper dropped the whole
/// journal there, so that no item at all could be restored any more.)
pub fn save(journal: &Journal, directory: &str, file: &str) -> Result<(), String> {
    let mut kept: Vec<(&String, &Entry)> = journal.iter().filter(|(path, _)| crate::dirs::file_id(path).is_some()).collect();
    kept.sort_by(|a, b| a.0.cmp(b.0));
    if kept.len() > MAX_ENTRIES {
        // No date is kept per entry. APFS gives each new item the next identifier of the
        // volume ("apfs_next_obj_id" in Apple File System Reference), so the lowest inode
        // numbers are the oldest items.
        kept.sort_by_key(|(_, e)| inode(&e.file_id));
        kept.drain(..kept.len() - MAX_ENTRIES);
        kept.sort_by(|a, b| a.0.cmp(b.0));
    }
    if kept.is_empty() {
        // Nothing to remember: no file is left behind (the folder goes too when empty).
        match std::fs::remove_file(file) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{file}: {e}")),
        }
        let _ = std::fs::remove_dir(directory);
        return Ok(());
    }
    let mut raw = plist::Dictionary::new();
    for (path, entry) in kept {
        let mut fields = plist::Dictionary::new();
        fields.insert("original".into(), entry.original.clone().into());
        fields.insert("fileID".into(), entry.file_id.clone().into());
        raw.insert(path.clone(), fields.into());
    }
    let mut data = Vec::new();
    plist::to_writer_binary(&mut data, &plist::Value::Dictionary(raw)).map_err(|e| e.to_string())?;

    std::fs::create_dir_all(directory).map_err(|e| format!("{directory}: {e}"))?;
    std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o700)).map_err(|e| format!("{directory}: {e}"))?;
    let temporary = format!("{file}.new");
    let _ = std::fs::remove_file(&temporary);
    let mut out = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&temporary)
        .map_err(|e| format!("{temporary}: {e}"))?;
    out.write_all(&data).and_then(|_| out.sync_all()).map_err(|e| format!("{temporary}: {e}"))?;
    std::fs::rename(&temporary, file).map_err(|e| format!("{file}: {e}"))
}

fn inode(file_id: &str) -> u64 {
    file_id.rsplit(':').next().and_then(|i| i.parse().ok()).unwrap_or(0)
}
