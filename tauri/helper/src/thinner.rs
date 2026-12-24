//! Thinning of universal binaries to the architecture of this Mac (port of `thinFatBinary`
//! in PwareCleaner/Logic/Lipo.swift and of `SecureThinner` in
//! PwareCleanerHelper/SecureFileOps.swift).

use std::os::raw::c_int;

use crate::dirs::{file_type, Access, OpenDirectory};
use crate::policy;

/// Folders nested deeper than this are not entered.
pub const MAX_DEPTH: usize = 64;

const FAT_MAGIC: u32 = 0xcafe_babe;
const HEADER_SIZE: u64 = 8;
const ARCH_ENTRY_SIZE: usize = 20;
/// A Java class file starts with the same four bytes, followed by its version (45 or more)
/// where a universal binary has its number of slices.
const MAX_SLICES: u32 = 32;
pub const CPU_TYPE_X86_64: u32 = 0x0100_0007;
pub const CPU_TYPE_ARM64: u32 = 0x0100_000C;
#[cfg(target_arch = "aarch64")]
pub const NATIVE_CPU_TYPE: u32 = CPU_TYPE_ARM64;
#[cfg(not(target_arch = "aarch64"))]
pub const NATIVE_CPU_TYPE: u32 = CPU_TYPE_X86_64;
const MACH_O_MAGICS: [u32; 4] = [0xfeed_face, 0xfeed_facf, 0xcefa_edfe, 0xcffa_edfe];

fn big_endian(bytes: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes([bytes[offset], bytes[offset + 1], bytes[offset + 2], bytes[offset + 3]])
}

fn read_fully(fd: c_int, buffer: &mut [u8], offset: u64) -> bool {
    let mut done = 0;
    while done < buffer.len() {
        let rest = &mut buffer[done..];
        let count = unsafe { libc::pread(fd, rest.as_mut_ptr().cast(), rest.len(), (offset + done as u64) as libc::off_t) };
        if count < 0 && crate::dirs::errno() == libc::EINTR {
            continue;
        }
        if count <= 0 {
            return false;
        }
        done += count as usize;
    }
    true
}

fn write_fully(fd: c_int, buffer: &[u8], offset: u64) -> bool {
    let mut done = 0;
    while done < buffer.len() {
        let rest = &buffer[done..];
        let count = unsafe { libc::pwrite(fd, rest.as_ptr().cast(), rest.len(), (offset + done as u64) as libc::off_t) };
        if count < 0 && crate::dirs::errno() == libc::EINTR {
            continue;
        }
        if count <= 0 {
            return false;
        }
        done += count as usize;
    }
    true
}

const CPU_SUBTYPE_MASK: u32 = 0x00ff_ffff;
const CPU_SUBTYPE_ARM64E: u32 = 2;

/// Where the slice to keep lies in the universal binary open on `fd`, and the file's size:
/// the slice of this Mac's architecture (on Apple silicon plain arm64, not arm64e, which
/// code of other vendors than Apple does not run), when another architecture is there to
/// remove and the table fits the file. The Swift app kept the first arm64 slice, arm64e if it
/// came first, and "thinned" binaries holding only arm64 and arm64e.
fn kept_slice(fd: c_int) -> Option<(u64, u64, u64)> {
    let mut info: libc::stat = unsafe { std::mem::zeroed() };
    if unsafe { libc::fstat(fd, &mut info) } != 0 || file_type(&info) != libc::S_IFREG || info.st_size <= 0 {
        return None;
    }
    let file_size = info.st_size as u64;

    let mut header = [0u8; HEADER_SIZE as usize];
    if file_size < HEADER_SIZE || !read_fully(fd, &mut header, 0) || big_endian(&header, 0) != FAT_MAGIC {
        return None;
    }
    let slice_count = big_endian(&header, 4);
    if slice_count == 0 || slice_count > MAX_SLICES {
        return None;
    }
    let table_size = slice_count as usize * ARCH_ENTRY_SIZE;
    let slices_start = HEADER_SIZE + table_size as u64;
    let mut table = vec![0u8; table_size];
    if slices_start > file_size || !read_fully(fd, &mut table, HEADER_SIZE) {
        return None;
    }
    let entries: Vec<usize> = (0..slice_count as usize).map(|i| i * ARCH_ENTRY_SIZE).collect();
    if entries.iter().all(|&e| big_endian(&table, e) == NATIVE_CPU_TYPE) {
        return None;
    }
    let runnable = |e: usize| NATIVE_CPU_TYPE != CPU_TYPE_ARM64 || big_endian(&table, e + 4) & CPU_SUBTYPE_MASK != CPU_SUBTYPE_ARM64E;
    let entry = entries.into_iter().find(|&e| big_endian(&table, e) == NATIVE_CPU_TYPE && runnable(e))?;
    let (offset, size) = (u64::from(big_endian(&table, entry + 8)), u64::from(big_endian(&table, entry + 12)));
    // The slice must lie entirely inside the file, after the table (64-bit sums: the two
    // 32-bit fields cannot overflow).
    if size < 4 || offset < slices_start || offset + size > file_size {
        return None;
    }
    Some((offset, size, file_size))
}

/// Hidden files this module makes beside a binary while it thins it.
const WORK_PREFIX: &str = ".pware-thin-";

fn work_name() -> std::ffi::CString {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let number = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::ffi::CString::new(format!("{WORK_PREFIX}{}-{number}", std::process::id())).unwrap_or_default()
}

/// Gives the new file what the binary it replaces had: on macOS its flags, dates, access
/// control list and extended attributes, then its owner and its permissions.
fn copy_attributes(from: c_int, to: c_int, info: &libc::stat) -> bool {
    #[cfg(target_os = "macos")]
    {
        // SAFETY: both descriptors are open; no state object is used.
        if unsafe { libc::fcopyfile(from, to, std::ptr::null_mut(), libc::COPYFILE_METADATA) } != 0 {
            return false;
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = from;
    // The owner first: changing it takes the set-user-ID bits off. Without root, the group
    // may stay the folder's; the owner must be the same.
    if unsafe { libc::fchown(to, info.st_uid, info.st_gid) } != 0 {
        let mut made: libc::stat = unsafe { std::mem::zeroed() };
        if unsafe { libc::fstat(to, &mut made) } != 0 || made.st_uid != info.st_uid {
            return false;
        }
    }
    unsafe { libc::fchmod(to, info.st_mode & 0o7777) == 0 }
}

/// Thins the universal binary `name` of the folder open on `directory_fd` to the architecture
/// of this Mac. Returns false, without touching anything, if it is not a regular file with a
/// single name, not a universal binary, has no slice for this Mac or nothing else, or if its
/// table does not fit the file.
///
/// The slice kept is written to a new file that takes the place of the binary: macOS keeps
/// what it knows of a file's code signature, and a binary rewritten in place can be killed
/// ("Code Signature Invalid") the next time it runs, as Apple's "Updating Mac Software"
/// explains. The Swift app and the first version of this one rewrote the file in place. A
/// binary cut halfway by a crash is no longer possible either: the new file takes the place
/// of the old one in one step, once it is complete.
pub fn thin_in(directory_fd: c_int, name: &str) -> bool {
    let Ok(c_name) = std::ffi::CString::new(name) else { return false };
    let fd = unsafe { libc::openat(directory_fd, c_name.as_ptr(), libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC) };
    if fd < 0 {
        return false;
    }
    let done = replace_with_kept_slice(directory_fd, &c_name, fd);
    unsafe { libc::close(fd) };
    done
}

fn replace_with_kept_slice(directory_fd: c_int, name: &std::ffi::CStr, fd: c_int) -> bool {
    // Asked of the open file itself: its other name could be a file outside the bundle.
    let mut info: libc::stat = unsafe { std::mem::zeroed() };
    if unsafe { libc::fstat(fd, &mut info) } != 0 || file_type(&info) != libc::S_IFREG || info.st_nlink != 1 {
        return false;
    }
    // A locked file is left alone (and its lock would pass to the new file, which could then
    // neither take its place nor be removed).
    #[cfg(target_os = "macos")]
    if info.st_flags & (libc::UF_IMMUTABLE | libc::SF_IMMUTABLE | libc::UF_APPEND | libc::SF_APPEND) != 0 {
        return false;
    }
    let Some((offset, size, _)) = kept_slice(fd) else { return false };
    let mut slice = vec![0u8; size as usize];
    if !read_fully(fd, &mut slice, offset) {
        return false;
    }
    // What is kept must itself be a Mach-O file.
    if !MACH_O_MAGICS.contains(&big_endian(&slice, 0)) {
        return false;
    }
    let work = work_name();
    let flags = libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC;
    let new = unsafe { libc::openat(directory_fd, work.as_ptr(), flags, 0o600 as libc::c_uint) };
    if new < 0 {
        crate::log(&format!("thinning: could not create the thinned binary (errno {})", crate::dirs::errno()));
        return false;
    }
    let written = write_fully(new, &slice, 0) && copy_attributes(fd, new, &info) && unsafe { libc::fsync(new) } == 0;
    let failed_with = crate::dirs::errno();
    unsafe { libc::close(new) };
    if !written {
        crate::log(&format!("thinning: could not write the thinned binary (errno {failed_with})"));
        unsafe { libc::unlinkat(directory_fd, work.as_ptr(), 0) };
        return false;
    }
    if unsafe { libc::renameat(directory_fd, work.as_ptr(), directory_fd, name.as_ptr()) } != 0 {
        crate::log(&format!("thinning: could not put the thinned binary in place (errno {})", crate::dirs::errno()));
        unsafe { libc::unlinkat(directory_fd, work.as_ptr(), 0) };
        return false;
    }
    true
}

/// The bytes thinning would take off the binary open on `fd` (0 when it would not be thinned).
pub fn savings_of_binary(fd: c_int) -> u64 {
    let Some((offset, size, file_size)) = kept_slice(fd) else { return 0 };
    let mut magic = [0u8; 4];
    if !read_fully(fd, &mut magic, offset) || !MACH_O_MAGICS.contains(&big_endian(&magic, 0)) {
        return 0;
    }
    file_size - size
}

/// Thins the file at `path` (a symbolic link is refused, never followed).
pub fn thin_file(path: &str) -> bool {
    let Some((folder, name)) = path.rsplit_once('/') else { return false };
    let Ok(c) = std::ffi::CString::new(if folder.is_empty() { "/" } else { folder }) else { return false };
    let directory = unsafe { libc::open(c.as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC) };
    if directory < 0 {
        return false;
    }
    let done = thin_in(directory, name);
    unsafe { libc::close(directory) };
    done
}

/// A path check: `None` when accepted, otherwise the reason.
pub type Validate<'a> = &'a dyn Fn(&str) -> Option<String>;

/// The size and the thinned files of one bundle.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Thinning {
    pub thinned: usize,
    /// Logical size of the bundle before and after, when it was measured.
    pub pre: u64,
    pub post: u64,
}

/// Thins every universal binary of the bundle at `path` to the architecture of this Mac.
/// `validate` is applied to the path as given and to the real path of the open bundle.
///
/// The bundle is walked through descriptors: a symbolic link is neither followed nor
/// entered, and a file with more than one hard link is skipped (its other name could be a
/// file outside the bundle). Hidden entries are skipped, as the app does.
///
/// With `measure`, the size of the bundle is taken before and after, through the same open
/// folder: a bundle that is refused is never measured, and the walk that measures follows
/// no link either. (The Swift helper measured by path, as root, and could be led through a
/// folder swapped for a link between two steps.)
pub fn thin_bundle(path: &str, validate: Validate, measure: bool) -> Result<Thinning, String> {
    if !policy::is_normalized_absolute(path) {
        return Err("not a normalized absolute path".into());
    }
    if let Some(error) = validate(path) {
        return Err(error);
    }
    let Some(bundle) = OpenDirectory::open(path, Access::List, true) else {
        return Err("cannot be opened as a folder (a symbolic link is not accepted)".into());
    };
    if let Some(error) = validate(&bundle.path) {
        return Err(format!("{error} (real path {})", bundle.path));
    }
    let mut result = Thinning::default();
    if measure {
        result.pre = size_of(&bundle, 0);
    }
    walk(&bundle, 0, &mut Walk::Thin(&mut result.thinned));
    if result.thinned > 0 {
        // Refresh the bundle's date so Finder shows the new size right away.
        unsafe { libc::futimens(bundle.fd, std::ptr::null()) };
    }
    if measure {
        result.post = size_of(&bundle, 0);
    }
    Ok(result)
}

/// What a walk does to each binary: thin it, or add up what thinning would save.
enum Walk<'a> {
    Thin(&'a mut usize),
    Measure(&'a mut u64),
}

fn walk(directory: &OpenDirectory, depth: usize, action: &mut Walk) {
    let Some(names) = (depth <= MAX_DEPTH).then(|| directory.entry_names()).flatten() else { return };
    // A file left by a thinning that was interrupted before it could take its binary's place.
    if matches!(action, Walk::Thin(_)) {
        for name in names.iter().filter(|n| n.starts_with(WORK_PREFIX)) {
            if directory.status_of(name).is_some_and(|info| file_type(&info) == libc::S_IFREG) {
                if let Ok(c) = std::ffi::CString::new(name.as_str()) {
                    unsafe { libc::unlinkat(directory.fd, c.as_ptr(), 0) };
                }
            }
        }
    }
    for name in names.iter().filter(|n| !n.starts_with('.')) {
        let Some(info) = directory.status_of(name) else { continue };
        match file_type(&info) {
            libc::S_IFDIR => {
                if let Some(sub) = directory.open_subdirectory(name) {
                    walk(&sub, depth + 1, action);
                }
            }
            libc::S_IFREG if info.st_nlink == 1 => match action {
                Walk::Thin(thinned) => {
                    if thin_in(directory.fd, name) {
                        **thinned += 1;
                    }
                }
                Walk::Measure(savings) => {
                    let Ok(c) = std::ffi::CString::new(name.as_str()) else { continue };
                    let fd = unsafe { libc::openat(directory.fd, c.as_ptr(), libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC) };
                    if fd < 0 {
                        continue;
                    }
                    **savings += savings_of_binary(fd);
                    unsafe { libc::close(fd) };
                }
            },
            _ => {} // symbolic links and special files are left alone
        }
    }
}

/// What thinning the bundle at `path` would save, without changing anything: its logical size
/// and the bytes the same walk as `thin_bundle` would take off (the Swift page estimated with
/// another walk, which followed links and counted binaries thinning would refuse).
pub fn bundle_savings(path: &str) -> Result<(u64, u64), String> {
    if !policy::is_normalized_absolute(path) {
        return Err("not a normalized absolute path".into());
    }
    let Some(bundle) = OpenDirectory::open(path, Access::List, true) else {
        return Err("cannot be opened as a folder (a symbolic link is not accepted)".into());
    };
    let mut savings = 0;
    walk(&bundle, 0, &mut Walk::Measure(&mut savings));
    Ok((size_of(&bundle, 0), savings))
}

/// Logical size of the files in an open folder, hidden ones included, links not followed.
fn size_of(directory: &OpenDirectory, depth: usize) -> u64 {
    let Some(names) = (depth <= MAX_DEPTH).then(|| directory.entry_names()).flatten() else { return 0 };
    names
        .iter()
        .filter_map(|name| {
            let info = directory.status_of(name)?;
            match file_type(&info) {
                libc::S_IFDIR => directory.open_subdirectory(name).map(|sub| size_of(&sub, depth + 1)),
                libc::S_IFREG => Some(info.st_size as u64),
                _ => None,
            }
        })
        .sum()
}

#[cfg(test)]
#[path = "thinner_tests.rs"]
mod tests;
