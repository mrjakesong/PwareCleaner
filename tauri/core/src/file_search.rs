//! The search of the File Search page (port of Logic/FileSearch/FileSearchLogic.swift and of
//! the filters of FileSearchModels.swift).
//!
//! What macOS alone knows (whether a folder is a package, the extended attributes holding tags,
//! Finder comment and Finder flags) is asked of an [`Inspector`], so that the search can be
//! tested anywhere.
//!
//! Changes from the Swift search, each one a defect of the Swift page:
//! - "Exclude system folders" left out a `dev`, `bin`, `etc`… folder at the top of ANY folder
//!   searched (a `~/dev` of projects was never searched); it applies now to the top of a macOS
//!   disk only, the only place where those folders are macOS's.
//! - On the startup disk, the folders at the top (Applications, Library…) were never results,
//!   and hidden ones (opt, private…) were searched with "Include hidden files" off. The disk is
//!   now searched like any folder.
//! - On the startup disk, the other disks (/Volumes, offered on their own in the disk menu) and
//!   the data volume seen a second time through /System/Volumes/Data were searched too.
//! - Size filters compared a folder's size as 0: "Size less than 1 MB" listed every folder,
//!   however big. A folder (its size is not known while searching) matches no size filter.
//! - A date filter compared with the time of day the filter was added: "Modified after 18/12"
//!   left out what was modified on the 19th before that time, "between" cut the last day. The
//!   page now sends whole days (see [`Filter::Date`]).
//! - An extension written with its dot (".jpg") matched nothing.
//! - An invalid regular expression matched nothing, silently; it is refused when added.
//! - Names compared as Swift compares strings (é written in one or two characters are the same
//!   letter): both are put in the same Unicode form (NFC) first.
//! - A folder that could not be read was passed over in silence, "No results" included; the
//!   page now says how many there were, and which (see [`Unread`]).

use std::cell::RefCell;
use std::fs::Metadata;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use icu_normalizer::ComposingNormalizerBorrowed;
use regex::{Regex, RegexBuilder};

/// `SearchType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SearchType {
    FilesAndFolders,
    FilesOnly,
    FoldersOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NameMode {
    Contains,
    DoesntContain,
    StartsWith,
    EndsWith,
    Equals,
    Regex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExtensionMode {
    Includes,
    Excludes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SizeMode {
    GreaterThan,
    LessThan,
    Between,
    Equals,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DateMode {
    CreatedBefore,
    CreatedAfter,
    CreatedBetween,
    ModifiedBefore,
    ModifiedAfter,
    ModifiedBetween,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum KindMode {
    File,
    Folder,
    Package,
    Alias,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TagMode {
    HasTag,
    HasAnyOfTags,
    HasAllOfTags,
    DoesntHaveTag,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CommentMode {
    Contains,
    DoesntContain,
    Equals,
    IsEmpty,
}

/// `FilterType`.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Filter {
    Name { mode: NameMode, value: String },
    /// Extensions separated by commas.
    Extension { mode: ExtensionMode, value: String },
    /// Bytes; `max` for "between".
    Size { mode: SizeMode, value: i64, max: Option<i64> },
    /// Seconds since 1970: `start` is the beginning of the day chosen, `end` the beginning of
    /// the day after it (after the end day for "between"). Before = earlier than `start`;
    /// after = from `end` on; between = from `start` to before `end`.
    Date { mode: DateMode, start: f64, end: f64 },
    Kind { mode: KindMode },
    /// Tags separated by commas for "any of" and "all of".
    Tags { mode: TagMode, value: String },
    Comment { mode: CommentMode, value: String },
}

/// The options of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub include_subfolders: bool,
    pub include_hidden_files: bool,
    pub case_sensitive: bool,
    pub search_type: SearchType,
    pub exclude_system_folders: bool,
}

/// What macOS knows of an item beyond its `lstat`.
pub trait Inspector {
    /// `isPackage`: a folder the Finder shows as one item (an app, a bundle…).
    fn is_package(&self, path: &str) -> bool;
    /// An extended attribute, if the item has it.
    fn xattr(&self, path: &str, name: &str) -> Option<Vec<u8>>;
}

const TAGS_ATTRIBUTE: &str = "com.apple.metadata:_kMDItemUserTags";
const COMMENT_ATTRIBUTE: &str = "com.apple.metadata:kMDItemFinderComment";
const FINDER_INFO_ATTRIBUTE: &str = "com.apple.FinderInfo";

/// Folder names at the top of a macOS disk left out by "Exclude system folders".
pub const SYSTEM_FOLDERS: [&str; 8] = ["System", "private", "usr", "bin", "sbin", "cores", "dev", "etc"];

/// `UF_HIDDEN`: the flag that hides an item in the Finder.
const UF_HIDDEN: u32 = 0x8000;

fn nfc(text: &str) -> String {
    ComposingNormalizerBorrowed::new_nfc().normalize(text).into_owned()
}

/// A text ready to be compared: in one Unicode form, and in lower case unless the search is
/// case sensitive.
fn comparable(text: &str, case_sensitive: bool) -> String {
    if case_sensitive {
        nfc(text)
    } else {
        nfc(&text.to_lowercase())
    }
}

fn split_list(value: &str) -> Vec<String> {
    value.split(',').map(|v| v.trim().to_lowercase()).collect()
}

/// `URL.pathExtension`: what follows the last dot of a name, none for a name that starts with
/// its only dot (".zshrc") or ends with it.
pub fn extension(name: &str) -> &str {
    match name.rfind('.') {
        Some(0) | None => "",
        Some(dot) => &name[dot + 1..],
    }
}

/// The names of the tags of an item (`tagNames`), from the property list of its attribute:
/// "Name" or "Name\n<colour number>".
pub fn parse_tags(data: &[u8]) -> Vec<String> {
    let Ok(plist::Value::Array(values)) = plist::from_bytes::<plist::Value>(data) else { return Vec::new() };
    values
        .iter()
        .filter_map(|v| v.as_string())
        .map(|tag| tag.split('\n').next().unwrap_or_default().to_string())
        .collect()
}

/// The Finder comment of an item, from the property list of its attribute.
pub fn parse_comment(data: &[u8]) -> String {
    match plist::from_bytes::<plist::Value>(data) {
        Ok(plist::Value::String(comment)) => comment,
        _ => String::new(),
    }
}

/// Whether the Finder information marks a file as an alias (`kIsAlias` in its Finder flags).
pub fn finder_info_is_alias(data: &[u8]) -> bool {
    data.len() >= 10 && u16::from_be_bytes([data[8], data[9]]) & 0x8000 != 0
}

/// An item that matches every filter.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub path: String,
    pub name: String,
    pub is_directory: bool,
    /// The size of a file; 0 for a folder (measured by the page when shown).
    pub size: i64,
    /// Seconds since 1970.
    pub modified: Option<f64>,
}

/// A filter ready to be applied: texts compared already in their form, regular expression
/// compiled.
#[derive(Debug)]
enum Compiled {
    Name(NameMode, String, Option<Regex>),
    Extension(ExtensionMode, Vec<String>),
    Size(SizeMode, i64, Option<i64>),
    Date(DateMode, f64, f64),
    Kind(KindMode),
    Tags(TagMode, Vec<String>),
    Comment(CommentMode, String),
}

/// The filters of a search, checked once.
#[derive(Debug)]
pub struct Matcher {
    filters: Vec<Compiled>,
    case_sensitive: bool,
}

/// What a filter needs to know of an item, read only when a filter asks for it.
struct Facts<'a> {
    path: &'a str,
    name: &'a str,
    is_directory: bool,
    is_symlink: bool,
    size: i64,
    modified: Option<f64>,
    created: Option<f64>,
}

impl Matcher {
    /// Fails on an invalid regular expression, with the reason.
    pub fn new(filters: &[Filter], case_sensitive: bool) -> Result<Matcher, String> {
        let mut compiled = Vec::new();
        for filter in filters {
            compiled.push(match filter {
                Filter::Name { mode: NameMode::Regex, value } => {
                    let regex = RegexBuilder::new(value).case_insensitive(!case_sensitive).build().map_err(|e| e.to_string())?;
                    Compiled::Name(NameMode::Regex, String::new(), Some(regex))
                }
                Filter::Name { mode, value } => Compiled::Name(*mode, comparable(value, case_sensitive), None),
                Filter::Extension { mode, value } => {
                    Compiled::Extension(*mode, split_list(value).into_iter().map(|e| e.trim_start_matches('.').to_string()).collect())
                }
                Filter::Size { mode, value, max } => Compiled::Size(*mode, *value, *max),
                Filter::Date { mode, start, end } => Compiled::Date(*mode, *start, *end),
                Filter::Kind { mode } => Compiled::Kind(*mode),
                Filter::Tags { mode: mode @ (TagMode::HasAnyOfTags | TagMode::HasAllOfTags), value } => Compiled::Tags(*mode, split_list(value)),
                Filter::Tags { mode, value } => Compiled::Tags(*mode, vec![value.to_lowercase()]),
                Filter::Comment { mode, value } => Compiled::Comment(*mode, comparable(value, case_sensitive)),
            });
        }
        Ok(Matcher { filters: compiled, case_sensitive })
    }

    fn matches(&self, item: &Facts, inspector: &dyn Inspector) -> bool {
        // Read at most once, and only when a filter asks.
        let mut tags: Option<Vec<String>> = None;
        let mut comment: Option<String> = None;
        let name = || comparable(item.name, self.case_sensitive);
        for filter in &self.filters {
            let ok = match filter {
                Compiled::Name(NameMode::Regex, _, Some(regex)) => regex.is_match(&nfc(item.name)),
                Compiled::Name(mode, value, _) => {
                    let name = name();
                    match mode {
                        NameMode::Contains => name.contains(value.as_str()),
                        NameMode::DoesntContain => !name.contains(value.as_str()),
                        NameMode::StartsWith => name.starts_with(value.as_str()),
                        NameMode::EndsWith => name.ends_with(value.as_str()),
                        NameMode::Equals | NameMode::Regex => name == *value,
                    }
                }
                Compiled::Extension(mode, list) => {
                    let found = list.iter().any(|e| *e == extension(item.name).to_lowercase());
                    (*mode == ExtensionMode::Includes) == found
                }
                Compiled::Size(mode, value, max) => {
                    !item.is_directory
                        && match mode {
                            SizeMode::GreaterThan => item.size > *value,
                            SizeMode::LessThan => item.size < *value,
                            SizeMode::Between => max.is_some_and(|max| item.size >= *value && item.size <= max),
                            SizeMode::Equals => item.size == *value,
                        }
                }
                Compiled::Date(mode, start, end) => {
                    let date = match mode {
                        DateMode::CreatedBefore | DateMode::CreatedAfter | DateMode::CreatedBetween => item.created,
                        _ => item.modified,
                    };
                    date.is_some_and(|date| match mode {
                        DateMode::CreatedBefore | DateMode::ModifiedBefore => date < *start,
                        DateMode::CreatedAfter | DateMode::ModifiedAfter => date >= *end,
                        DateMode::CreatedBetween | DateMode::ModifiedBetween => date >= *start && date < *end,
                    })
                }
                Compiled::Kind(mode) => {
                    let is_package = || inspector.is_package(item.path);
                    match mode {
                        KindMode::File => !item.is_directory,
                        KindMode::Folder => item.is_directory && !is_package(),
                        KindMode::Package => item.is_directory && is_package(),
                        // `isAliasFile`: a Finder alias or a symbolic link.
                        KindMode::Alias => {
                            item.is_symlink
                                || (!item.is_directory && inspector.xattr(item.path, FINDER_INFO_ATTRIBUTE).is_some_and(|d| finder_info_is_alias(&d)))
                        }
                    }
                }
                Compiled::Tags(mode, wanted) => {
                    let tags = tags.get_or_insert_with(|| {
                        let names = inspector.xattr(item.path, TAGS_ATTRIBUTE).map(|d| parse_tags(&d)).unwrap_or_default();
                        names.iter().map(|t| t.to_lowercase()).collect()
                    });
                    match mode {
                        TagMode::HasTag | TagMode::HasAnyOfTags => wanted.iter().any(|w| tags.contains(w)),
                        TagMode::HasAllOfTags => wanted.iter().all(|w| tags.contains(w)),
                        TagMode::DoesntHaveTag => !wanted.iter().any(|w| tags.contains(w)),
                    }
                }
                Compiled::Comment(mode, value) => {
                    let comment = comment.get_or_insert_with(|| inspector.xattr(item.path, COMMENT_ATTRIBUTE).map(|d| parse_comment(&d)).unwrap_or_default());
                    let text = comparable(comment, self.case_sensitive);
                    match mode {
                        CommentMode::Contains => text.contains(value.as_str()),
                        CommentMode::DoesntContain => !text.contains(value.as_str()),
                        CommentMode::Equals => text == *value,
                        CommentMode::IsEmpty => comment.is_empty(),
                    }
                }
            };
            if !ok {
                return false;
            }
        }
        true
    }
}

fn seconds(time: std::io::Result<SystemTime>) -> Option<f64> {
    time.ok()?.duration_since(SystemTime::UNIX_EPOCH).ok().map(|d| d.as_secs_f64())
}

#[cfg(target_os = "macos")]
fn flags(metadata: &Metadata) -> u32 {
    use std::os::macos::fs::MetadataExt;
    metadata.st_flags()
}

#[cfg(not(target_os = "macos"))]
fn flags(_: &Metadata) -> u32 {
    0
}

/// `skipsHiddenFiles`: a name starting with a dot, or the hidden flag of the Finder.
pub fn is_hidden(name: &str, flags: u32) -> bool {
    name.starts_with('.') || flags & UF_HIDDEN != 0
}

fn is_folder(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

/// `isMacOSRootStructure`: a disk with macOS on it (System, Users and Library folders).
pub fn is_macos_root(path: &str) -> bool {
    let root = Path::new(path);
    ["System", "Users", "Library"].iter().all(|f| is_folder(&root.join(f)))
}

fn join(folder: &str, name: &str) -> String {
    if folder.ends_with('/') {
        format!("{folder}{name}")
    } else {
        format!("{folder}/{name}")
    }
}

/// The folders a search could not read, or not entirely: what they hold is missing from the
/// results. macOS refuses some of them to an app without Full Disk Access, and those of root
/// to every app.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Unread {
    pub count: usize,
    /// The first ones met, `Unread::LISTED` at most.
    pub paths: Vec<String>,
    /// The last one noted: a folder whose items are all refused counts once.
    last: String,
}

impl Unread {
    pub const LISTED: usize = 200;

    /// A folder removed, or replaced by a file, since its own folder was read is not told: there
    /// is nothing in it to miss.
    fn add(&mut self, folder: &str, error: &std::io::Error) {
        if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) || self.last == folder {
            return;
        }
        self.last = folder.to_string();
        self.count += 1;
        if self.paths.len() < Self::LISTED {
            self.paths.push(folder.to_string());
        }
    }
}

/// One search; [`run`](Search::run) calls `found` for each item that matches.
pub struct Search<'a> {
    matcher: &'a Matcher,
    options: Options,
    inspector: &'a dyn Inspector,
    stop: &'a AtomicBool,
    unread: RefCell<Unread>,
}

impl<'a> Search<'a> {
    pub fn new(matcher: &'a Matcher, options: Options, inspector: &'a dyn Inspector, stop: &'a AtomicBool) -> Self {
        Search { matcher, options, inspector, stop, unread: RefCell::default() }
    }

    /// The names in a folder; empty, and the folder noted, when it cannot be read.
    fn names(&self, folder: &str) -> Vec<String> {
        let mut names = Vec::new();
        let read = std::fs::read_dir(folder).and_then(|entries| {
            for entry in entries {
                names.push(entry?.file_name().to_string_lossy().into_owned());
            }
            Ok(())
        });
        if let Err(error) = read {
            self.unread.borrow_mut().add(folder, &error);
        }
        names
    }

    /// What an item of `folder` is; `None`, and the folder noted, when macOS refuses to say.
    fn metadata(&self, folder: &str, path: &str) -> Option<Metadata> {
        std::fs::symlink_metadata(path).map_err(|error| self.unread.borrow_mut().add(folder, &error)).ok()
    }

    /// Searches `root` (its content, not the folder itself), and returns the folders that could
    /// not be read. On a macOS disk the Users folder comes first, for faster results, as in
    /// Swift.
    pub fn run(self, root: &str, found: &mut dyn FnMut(Found)) -> Unread {
        self.search(root, found);
        self.unread.into_inner()
    }

    fn search(&self, root: &str, found: &mut dyn FnMut(Found)) {
        let macos_root = is_macos_root(root);
        let startup_disk = root == "/";
        let mut top = self.names(root);
        if macos_root {
            if let Some(users) = top.iter().position(|n| n == "Users") {
                let users = top.remove(users);
                top.insert(0, users);
            }
        }
        for name in top {
            if self.stop.load(Ordering::Relaxed) {
                return;
            }
            if macos_root && self.options.exclude_system_folders && SYSTEM_FOLDERS.contains(&name.as_str()) {
                continue;
            }
            if startup_disk && name == "Volumes" {
                continue;
            }
            let path = join(root, &name);
            let descend = self.options.include_subfolders && !(startup_disk && name == "System");
            let shown = self.visit(&path, &name, descend, found);
            if shown && startup_disk && name == "System" && self.options.include_subfolders {
                // The System folder without /System/Volumes/Data (the files of /Users,
                // /Applications… seen a second time).
                self.walk_system(&path, found);
            }
        }
    }

    fn walk_system(&self, system: &str, found: &mut dyn FnMut(Found)) {
        for name in self.names(system) {
            if self.stop.load(Ordering::Relaxed) {
                return;
            }
            let path = join(system, &name);
            if name == "Volumes" {
                // Its volumes, without Data.
                if !self.visit(&path, &name, false, found) {
                    continue;
                }
                for volume_name in self.names(&path) {
                    if volume_name != "Data" {
                        self.visit(&join(&path, &volume_name), &volume_name, true, found);
                    }
                }
            } else {
                self.visit(&path, &name, true, found);
            }
        }
    }

    /// Looks at one item, then inside it when it is a folder and `descend`. Returns false when
    /// the item is left out (hidden, unreadable).
    fn visit(&self, path: &str, name: &str, descend: bool, found: &mut dyn FnMut(Found)) -> bool {
        let folder = path.rsplit_once('/').map_or("/", |(folder, _)| if folder.is_empty() { "/" } else { folder });
        let Some(metadata) = self.metadata(folder, path) else { return false };
        if !self.options.include_hidden_files && is_hidden(name, flags(&metadata)) {
            return false;
        }
        self.check(path, name, &metadata, found);
        if descend && metadata.is_dir() {
            self.walk(path, found);
        }
        true
    }

    /// Everything under `folder`, depth first, links not followed.
    fn walk(&self, folder: &str, found: &mut dyn FnMut(Found)) {
        let mut stack = vec![folder.to_string()];
        while let Some(folder) = stack.pop() {
            let mut subfolders = Vec::new();
            for name in self.names(&folder) {
                if self.stop.load(Ordering::Relaxed) {
                    return;
                }
                let path = join(&folder, &name);
                let Some(metadata) = self.metadata(&folder, &path) else { continue };
                if !self.options.include_hidden_files && is_hidden(&name, flags(&metadata)) {
                    continue;
                }
                self.check(&path, &name, &metadata, found);
                if metadata.is_dir() {
                    subfolders.push(path);
                }
            }
            // Popped in the order read.
            stack.extend(subfolders.into_iter().rev());
        }
    }

    fn check(&self, path: &str, name: &str, metadata: &Metadata, found: &mut dyn FnMut(Found)) {
        let is_directory = metadata.is_dir();
        match self.options.search_type {
            SearchType::FilesOnly if is_directory => return,
            SearchType::FoldersOnly if !is_directory => return,
            _ => {}
        }
        let size = if is_directory { 0 } else { metadata.len() as i64 };
        let facts = Facts {
            path,
            name,
            is_directory,
            is_symlink: metadata.file_type().is_symlink(),
            size,
            modified: seconds(metadata.modified()),
            created: seconds(metadata.created()),
        };
        if self.matcher.matches(&facts, self.inspector) {
            found(Found { path: path.to_string(), name: name.to_string(), is_directory, size, modified: facts.modified });
        }
    }
}

#[cfg(test)]
#[path = "file_search_tests.rs"]
mod tests;
