//! Moves to and from the Trash, through open folders (port of `SecureMover` in
//! PwareCleanerHelper/SecureFileOps.swift).

use std::collections::HashMap;

use crate::dirs::{errno, file_type, LocatedItem};
use crate::journal::Entry;
use crate::policy;

/// The journal of the helper: trash path -> where the item came from.
pub type Journal = HashMap<String, Entry>;

type PathPairCheck = Box<dyn Fn(&str, &str) -> Option<String> + Send + Sync>;
type PathCheck = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;
type PathTest = Box<dyn Fn(&str) -> bool + Send + Sync>;

/// The policy applied to the real paths of a move request.
pub struct MoveRules {
    /// `None` if moving `source` to `destination` is acceptable, otherwise the reason.
    pub validate_move: PathPairCheck,
    /// `None` if a folder may be created or removed at this path, otherwise the reason.
    pub validate_trash_path: PathCheck,
    pub is_inside_trash: PathTest,
    /// True for a source that is only moved when it is a plain file where it really is (not
    /// a symbolic link, not a folder): what the policy accepts on its name alone.
    pub must_be_plain_file: PathTest,
    /// Applied instead of `validate_move` to a move out of the Trash, when set: such a move
    /// is then judged by the journal alone (see `policy::validate_restore`).
    pub validate_restore: Option<PathPairCheck>,
}

impl MoveRules {
    /// The helper's rules: system locations are off limits, and one end of every move is in
    /// a user's Trash.
    pub fn helper() -> MoveRules {
        MoveRules {
            validate_move: Box::new(policy::validate_move),
            validate_trash_path: Box::new(policy::validate_trash_path),
            is_inside_trash: Box::new(policy::is_inside_user_trash),
            must_be_plain_file: Box::new(policy::is_package_receipt),
            validate_restore: Some(Box::new(policy::validate_restore)),
        }
    }

    /// The policy for one move: a move out of the Trash is a restore, judged by the journal
    /// when the rules say so; any other move by the lists.
    fn policy_error(&self, source: &str, destination: &str) -> Option<String> {
        if let Some(validate_restore) = &self.validate_restore {
            if (self.is_inside_trash)(source) && !(self.is_inside_trash)(destination) {
                return validate_restore(source, destination);
            }
        }
        (self.validate_move)(source, destination)
    }
}

/// What a move request asks for.
pub struct MoveRequest<'a> {
    pub sources: &'a [String],
    pub destinations: &'a [String],
    pub create_directory: Option<&'a str>,
    pub remove_empty_directory: Option<&'a str>,
}

/// Moves each source to its destination. Everything is checked before anything is moved; a
/// request that is refused moves nothing and its message starts with "moveItems:".
///
/// `journal` records, for each item moved into the Trash, where it came from; an item leaves
/// the Trash only for that place and only if it is still the same file.
pub fn move_items(request: &MoveRequest, rules: &MoveRules, journal: &mut Journal) -> Result<(), String> {
    let MoveRequest { sources, destinations, create_directory, remove_empty_directory } = *request;
    if sources.len() != destinations.len() || sources.is_empty() {
        return Err("moveItems: sources and destinations must be non-empty and the same length".into());
    }

    // 1. The paths as given: shape and policy, before the disk is touched.
    let given = sources.iter().chain(destinations).map(String::as_str).chain(create_directory).chain(remove_empty_directory);
    for path in given {
        if !policy::is_normalized_absolute(path) {
            return Err(format!("moveItems: rejected {path}: not a normalized absolute path"));
        }
    }
    if let Some(dir) = create_directory {
        if let Some(error) = (rules.validate_trash_path)(dir) {
            return Err(format!("moveItems: createDirectory rejected {dir}: {error}"));
        }
    }
    if let Some(dir) = remove_empty_directory {
        if let Some(error) = (rules.validate_trash_path)(dir) {
            return Err(format!("moveItems: removeEmptyDirectory rejected {dir}: {error}"));
        }
    }
    for (source, destination) in sources.iter().zip(destinations) {
        if let Some(error) = rules.policy_error(source, destination) {
            return Err(format!("moveItems: rejected {source} -> {destination}: {error}"));
        }
    }

    // 2. The folder to create, at its real place.
    let mut created: Option<LocatedItem> = None;
    if let Some(dir) = create_directory {
        let Some(item) = LocatedItem::locate(dir) else {
            return Err(format!("moveItems: createDirectory rejected {dir}: its parent folder cannot be opened"));
        };
        if let Some(error) = (rules.validate_trash_path)(&item.path()) {
            return Err(format!("moveItems: createDirectory rejected {dir}: {error} (real path {})", item.path()));
        }
        let name = item.c_name();
        if unsafe { libc::mkdirat(item.directory.fd, name.as_ptr(), 0o755) } == 0 {
            // Give the new folder to the owner of the Trash, so the user can empty it normally.
            if let Some(parent) = item.directory.status() {
                unsafe { libc::fchownat(item.directory.fd, name.as_ptr(), parent.st_uid, parent.st_gid, libc::AT_SYMLINK_NOFOLLOW) };
            }
            created = Some(item);
        } else {
            let error = errno();
            let is_folder = item.status().is_some_and(|s| file_type(&s) == libc::S_IFDIR);
            if !(error == libc::EEXIST && is_folder) {
                return Err(format!("moveItems: could not create {dir} (errno {error})"));
            }
            // Already there, as a real folder: nothing to create.
        }
    }

    // Undoes step 2 when the request is refused afterwards (the folder is still empty).
    let refuse = |message: String| -> Result<(), String> {
        if let Some(item) = &created {
            unsafe { libc::unlinkat(item.directory.fd, item.c_name().as_ptr(), libc::AT_REMOVEDIR) };
        }
        Err(message)
    };

    // 3. Every item at its real place: policy, journal, same volume.
    let mut folder_to_remove: Option<LocatedItem> = None;
    if let Some(dir) = remove_empty_directory {
        let Some(item) = LocatedItem::locate(dir) else {
            return refuse(format!("moveItems: removeEmptyDirectory rejected {dir}: its parent folder cannot be opened"));
        };
        if let Some(error) = (rules.validate_trash_path)(&item.path()) {
            return refuse(format!("moveItems: removeEmptyDirectory rejected {dir}: {error} (real path {})", item.path()));
        }
        folder_to_remove = Some(item);
    }

    let mut moves: Vec<(LocatedItem, LocatedItem)> = Vec::new();
    for (given_source, given_destination) in sources.iter().zip(destinations) {
        let label = format!("{given_source} -> {given_destination}");
        let Some(source) = LocatedItem::locate(given_source) else {
            return refuse(format!("moveItems: rejected {label}: the folder of the source cannot be opened"));
        };
        let Some(destination) = LocatedItem::locate(given_destination) else {
            return refuse(format!("moveItems: rejected {label}: the folder of the destination cannot be opened"));
        };
        let (source_path, destination_path) = (source.path(), destination.path());
        if let Some(error) = rules.policy_error(&source_path, &destination_path) {
            return refuse(format!("moveItems: rejected {label}: {error} (real paths {source_path} -> {destination_path})"));
        }
        let Some(source_status) = source.status() else {
            return refuse(format!("moveItems: rejected {label}: source does not exist"));
        };
        if (rules.must_be_plain_file)(&source_path) && file_type(&source_status) != libc::S_IFREG {
            return refuse(format!("moveItems: rejected {label}: not a plain file (a link or a folder is not accepted here)"));
        }
        match (source.directory.device(), destination.directory.device()) {
            (Some(a), Some(b)) if a == b => {}
            _ => return refuse(format!("moveItems: rejected {label}: source and destination are on different volumes")),
        }
        // A move out of the Trash is only allowed back to the exact place this helper moved
        // the item from. Otherwise a Trash item could be dropped anywhere as root (e.g.
        // /Library/LaunchDaemons or /etc).
        if (rules.is_inside_trash)(&source_path) && !(rules.is_inside_trash)(&destination_path) {
            if journal.get(&source_path).is_none_or(|entry| entry.original != destination_path) {
                return refuse(format!("moveItems: rejected {label}: not where this item was moved from"));
            }
            // The user owns their Trash and could swap the item for another one with the same
            // name: only the very same file (same volume + inode) may go back.
            if source.file_id().is_none_or(|id| id != journal[&source_path].file_id) {
                return refuse(format!("moveItems: rejected {label}: item in the Trash was replaced"));
            }
            // Nothing is put back over what has taken the place since (the rename refuses it
            // as well; said here with the path).
            if destination.status().is_some() {
                return refuse(format!("moveItems: rejected {label}: something is already at {destination_path}"));
            }
        }
        moves.push((source, destination));
    }

    // 4. The moves themselves, relative to the open folders.
    let mut failures = Vec::new();
    for (source, destination) in &moves {
        let (source_path, destination_path) = (source.path(), destination.path());
        // rename(2) semantics: a symbolic link is moved itself, never followed, and an
        // existing destination is never replaced.
        match rename_without_replacing(source, destination) {
            Ok(()) => {
                let from_trash = (rules.is_inside_trash)(&source_path);
                if (rules.is_inside_trash)(&destination_path) && !from_trash {
                    if let Some(id) = destination.file_id() {
                        journal.insert(destination_path, Entry { original: source_path, file_id: id });
                    }
                } else if from_trash {
                    journal.remove(&source_path);
                }
            }
            Err(error) => failures.push(format!("{source_path}: {}", std::io::Error::from_raw_os_error(error))),
        }
    }

    if let Some(folder) = &folder_to_remove {
        // rmdir semantics: the folder is only removed if it is empty.
        if unsafe { libc::unlinkat(folder.directory.fd, folder.c_name().as_ptr(), libc::AT_REMOVEDIR) } != 0 && errno() != libc::ENOENT {
            failures.push(format!("{}: could not remove folder (errno {})", folder.path(), errno()));
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

/// Renames within one volume; fails with EEXIST if the destination exists.
fn rename_without_replacing(source: &LocatedItem, destination: &LocatedItem) -> Result<(), i32> {
    let (from, to) = (source.c_name(), destination.c_name());
    #[cfg(target_os = "macos")]
    let done = unsafe {
        libc::renameatx_np(source.directory.fd, from.as_ptr(), destination.directory.fd, to.as_ptr(), libc::RENAME_EXCL)
    } == 0;
    #[cfg(not(target_os = "macos"))]
    let done = unsafe {
        libc::renameat2(source.directory.fd, from.as_ptr(), destination.directory.fd, to.as_ptr(), libc::RENAME_NOREPLACE)
    } == 0;
    if done {
        return Ok(());
    }
    let error = errno();
    // Without support for the exclusive rename, macOS answers ENOTSUP and Linux EINVAL.
    let unsupported = if cfg!(target_os = "macos") { libc::ENOTSUP } else { libc::EINVAL };
    if error != unsupported {
        return Err(error);
    }
    // File systems without an exclusive rename: check, then rename.
    if destination.status().is_some() {
        return Err(libc::EEXIST);
    }
    if unsafe { libc::renameat(source.directory.fd, from.as_ptr(), destination.directory.fd, to.as_ptr()) } == 0 {
        Ok(())
    } else {
        Err(errno())
    }
}

#[cfg(test)]
#[path = "mover_tests.rs"]
mod tests;
