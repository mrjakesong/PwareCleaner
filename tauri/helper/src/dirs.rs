//! Folders held open and the items in them (port of the first part of
//! PwareCleanerHelper/SecureFileOps.swift).
//!
//! The helper runs as root on paths chosen by its client, in folders the user can write
//! (the Trash, app bundles). A check made on a path string says nothing about where the
//! path leads once a symbolic link stands in it, and the user can swap a folder for a link
//! between a check and the operation. So every operation:
//!   1. opens the folder that holds the item,
//!   2. asks the kernel where that open folder really is and applies the policy to that
//!      real path, whatever links the given path went through,
//!   3. acts relative to the open descriptor (renameat, mkdirat, unlinkat, openat), which
//!      keeps designating the same folder whatever happens to the path afterwards.

use std::ffi::{CStr, CString};
use std::os::raw::c_int;

/// A folder held open, with the path the kernel reports for it.
pub struct OpenDirectory {
    pub fd: c_int,
    /// Real path of the folder: no symbolic link in it, whatever path was asked for.
    pub path: String,
}

impl Drop for OpenDirectory {
    fn drop(&mut self) {
        unsafe { libc::close(self.fd) };
    }
}

/// How a folder is opened.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// To reach the items in it by name (rename, create, remove, examine). Its content
    /// cannot be listed, which also asks less of the system's privacy protection of folders
    /// such as the Trash.
    Search,
    /// To list its content as well.
    List,
}

#[cfg(target_os = "macos")]
const SEARCH_FLAGS: c_int = libc::O_SEARCH;
// Linux (the tests of the cloud build): a descriptor that only designates the folder.
#[cfg(not(target_os = "macos"))]
const SEARCH_FLAGS: c_int = libc::O_PATH | libc::O_DIRECTORY;

fn c_path(text: &str) -> Option<CString> {
    CString::new(text).ok()
}

/// A plain name: one component, not "." or "..".
pub fn is_plain_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains('/') && !name.contains('\0')
}

/// The real path of an open descriptor, as the kernel reports it.
#[cfg(target_os = "macos")]
fn real_path(fd: c_int) -> Option<String> {
    let mut buffer = vec![0u8; libc::PATH_MAX as usize];
    if unsafe { libc::fcntl(fd, libc::F_GETPATH, buffer.as_mut_ptr()) } == -1 {
        return None;
    }
    CStr::from_bytes_until_nul(&buffer).ok().map(|s| s.to_string_lossy().into_owned())
}

#[cfg(not(target_os = "macos"))]
fn real_path(fd: c_int) -> Option<String> {
    std::fs::read_link(format!("/proc/self/fd/{fd}")).ok()?.to_str().map(String::from)
}

impl OpenDirectory {
    /// Opens the folder at `path`. Symbolic links on the way are followed; `path` of the
    /// result says where the folder really is. With `refusing_link_as_last_component`, a
    /// path whose last component is a symbolic link is not opened at all.
    pub fn open(path: &str, access: Access, refusing_link_as_last_component: bool) -> Option<OpenDirectory> {
        let mut flags = match access {
            Access::Search => SEARCH_FLAGS,
            Access::List => libc::O_RDONLY | libc::O_DIRECTORY,
        } | libc::O_CLOEXEC;
        if refusing_link_as_last_component {
            flags |= libc::O_NOFOLLOW;
        }
        let path = c_path(path)?;
        Self::wrap(unsafe { libc::open(path.as_ptr(), flags) })
    }

    /// Opens a direct subfolder for listing, refusing a symbolic link.
    pub fn open_subdirectory(&self, name: &str) -> Option<OpenDirectory> {
        if !is_plain_name(name) {
            return None;
        }
        let name = c_path(name)?;
        let flags = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
        Self::wrap(unsafe { libc::openat(self.fd, name.as_ptr(), flags) })
    }

    fn wrap(fd: c_int) -> Option<OpenDirectory> {
        if fd < 0 {
            return None;
        }
        match real_path(fd) {
            Some(path) => Some(OpenDirectory { fd, path }),
            None => {
                unsafe { libc::close(fd) };
                None
            }
        }
    }

    /// Information on the folder itself.
    pub fn status(&self) -> Option<libc::stat> {
        let mut info: libc::stat = unsafe { std::mem::zeroed() };
        (unsafe { libc::fstat(self.fd, &mut info) } == 0).then_some(info)
    }

    /// Volume of the folder.
    pub fn device(&self) -> Option<libc::dev_t> {
        self.status().map(|s| s.st_dev)
    }

    /// Names in the folder, without "." and "..". Needs a folder opened with `Access::List`.
    pub fn entry_names(&self) -> Option<Vec<String>> {
        let copy = unsafe { libc::dup(self.fd) };
        if copy < 0 {
            return None;
        }
        let stream = unsafe { libc::fdopendir(copy) };
        if stream.is_null() {
            unsafe { libc::close(copy) };
            return None;
        }
        unsafe { libc::rewinddir(stream) };
        let mut names = Vec::new();
        loop {
            let entry = unsafe { libc::readdir(stream) };
            if entry.is_null() {
                break;
            }
            let name = unsafe { CStr::from_ptr((*entry).d_name.as_ptr()) }.to_string_lossy().into_owned();
            if name != "." && name != ".." {
                names.push(name);
            }
        }
        unsafe { libc::closedir(stream) };
        Some(names)
    }

    /// Information on an item of the folder, a symbolic link not followed.
    pub fn status_of(&self, name: &str) -> Option<libc::stat> {
        let name = c_path(name)?;
        let mut info: libc::stat = unsafe { std::mem::zeroed() };
        (unsafe { libc::fstatat(self.fd, name.as_ptr(), &mut info, libc::AT_SYMLINK_NOFOLLOW) } == 0).then_some(info)
    }
}

/// The type bits of a `stat`.
pub fn file_type(info: &libc::stat) -> libc::mode_t {
    info.st_mode & libc::S_IFMT
}

/// An item designated by the open folder that holds it and its name in that folder.
pub struct LocatedItem {
    pub directory: OpenDirectory,
    pub name: String,
}

impl LocatedItem {
    /// Real path of the item (the item itself may be a symbolic link: it is never followed).
    pub fn path(&self) -> String {
        if self.directory.path == "/" {
            format!("/{}", self.name)
        } else {
            format!("{}/{}", self.directory.path, self.name)
        }
    }

    /// Opens the folder that holds `path`. `None` if it cannot be opened or if `path` has no
    /// usable last component. Links in the folder's path are followed: `path()` of the
    /// result is where the item really is, and that is what the policy must judge.
    pub fn locate(path: &str) -> Option<LocatedItem> {
        let (parent, name) = path.rsplit_once('/')?;
        let parent = if parent.is_empty() { "/" } else { parent };
        if !path.starts_with('/') || !is_plain_name(name) {
            return None;
        }
        let directory = OpenDirectory::open(parent, Access::Search, false)?;
        Some(LocatedItem { directory, name: name.into() })
    }

    /// Information on the item itself (a symbolic link is not followed).
    pub fn status(&self) -> Option<libc::stat> {
        self.directory.status_of(&self.name)
    }

    /// Volume + inode of the item, unchanged by a rename on the same volume. Written as
    /// the Swift helper wrote it, so that its journal stays readable.
    pub fn file_id(&self) -> Option<String> {
        self.status().map(|s| format!("{}:{}", s.st_dev, s.st_ino))
    }

    pub(crate) fn c_name(&self) -> CString {
        // `is_plain_name` refused a NUL when the item was located.
        CString::new(self.name.as_str()).unwrap_or_default()
    }
}

/// Volume + inode of the item at `path` (a symbolic link is not followed).
pub fn file_id(path: &str) -> Option<String> {
    let path = c_path(path)?;
    let mut info: libc::stat = unsafe { std::mem::zeroed() };
    (unsafe { libc::lstat(path.as_ptr(), &mut info) } == 0).then(|| format!("{}:{}", info.st_dev, info.st_ino))
}

/// The last error number of this thread.
pub fn errno() -> c_int {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
}
