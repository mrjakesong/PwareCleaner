//! The Developer page without the system (port of the logic of Views/DevelopmentView.swift):
//! the folders where development tools keep their caches (`PathLibrary`), the wildcard paths
//! made concrete, the workspace storage of VS Code and Cursor whose project is gone, and the
//! rules of the pip list.

use std::collections::BTreeMap;

/// What a folder holds, as its row says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// The tool makes or downloads its content again when it needs it.
    Cache,
    Logs,
    /// Settings, programs, or data: some of its content would not come back by itself. So is a
    /// folder that also holds caches, and a folder nothing says is only a cache.
    Data,
}

use Kind::{Cache, Data, Logs};

/// `PathLibrary.getPaths()`: the tools and their folders ("~" for the home folder, "*" for any
/// name or the rest of a name), with what each holds, from the documentation of the tools. Some
/// are not the caches their name says: the JetBrains IDEs and Android Studio keep their Local
/// History in ~/Library/Caches, Poetry its virtual environments, Deno the localStorage of the
/// programs and the history of its console; the store of pnpm holds the programs of
/// "pnpm add -g", and the repos of CocoaPods those added by hand.
pub const LIBRARY: &[(&str, &[(Kind, &str)])] = &[
    (
        "Android Studio",
        &[
            (Data, "~/.android/"),
            (Data, "~/Library/Application Support/Google/AndroidStudio*/"),
            (Logs, "~/Library/Logs/AndroidStudio/"),
            (Logs, "~/Library/Logs/Google/AndroidStudio*/"),
            (Data, "~/Library/Caches/Google/AndroidStudio*/"),
        ],
    ),
    ("Cargo", &[(Data, "~/.cargo/"), (Cache, "~/.cargo/git/"), (Cache, "~/.cargo/registry/")]),
    ("Carthage", &[(Data, "~/Carthage/"), (Cache, "~/Library/Caches/org.carthage.CarthageKit/")]),
    ("CocoaPods", &[(Cache, "~/Library/Caches/CocoaPods/"), (Data, "~/.cocoapods/repos/")]),
    ("Composer", &[(Cache, "~/.composer/cache/"), (Cache, "~/Library/Caches/composer/")]),
    ("Conda", &[(Data, "~/.conda/"), (Data, "~/anaconda3/"), (Data, "~/miniconda3/")]),
    (
        "Cursor",
        &[
            (Data, "~/Library/Application Support/Cursor/"),
            (Cache, "~/Library/Application Support/Cursor/Cache"),
            (Cache, "~/Library/Application Support/Cursor/GPUCache"),
            (Cache, "~/Library/Application Support/Cursor/CachedConfigurations"),
            (Cache, "~/Library/Application Support/Cursor/CachedData"),
            (Cache, "~/Library/Application Support/Cursor/CachedExtensionVSIXs"),
            (Cache, "~/Library/Application Support/Cursor/CachedExtensions"),
            (Cache, "~/Library/Application Support/Cursor/CachedProfilesData"),
            (Cache, "~/Library/Application Support/Cursor/Code Cache"),
            (Data, "~/Library/Application Support/Cursor/User"),
            (Data, "~/.cursor/"),
            (Data, "~/.cursor/extensions/"),
        ],
    ),
    ("Deno", &[(Data, "~/Library/Caches/deno")]),
    ("Go Modules", &[(Data, "~/go/bin/"), (Cache, "~/go/pkg/mod/"), (Cache, "~/Library/Caches/go-build/")]),
    ("Gradle", &[(Cache, "~/.gradle/caches/"), (Cache, "~/.gradle/wrapper/")]),
    ("Haskell Stack", &[(Data, "~/.stack/"), (Data, "~/.stack/global-project/"), (Cache, "~/.stack/snapshots/")]),
    (
        "IntelliJ IDEA",
        &[
            (Data, "~/Library/Application Support/JetBrains/"),
            (Data, "~/Library/Caches/JetBrains/"),
            (Logs, "~/Library/Logs/JetBrains/"),
        ],
    ),
    ("Maven", &[(Data, "~/.m2/")]),
    ("Nix", &[(Data, "/nix/store/"), (Cache, "~/.cache/nix/")]),
    (
        "Npm",
        &[
            (Data, "/usr/local/lib/node_modules/"),
            (Data, "~/.nvm/versions/node/*/"),
            (Cache, "~/.npm/"),
            (Data, "~/.nvm/"),
            (Data, "~/Library/pnpm/store"),
            (Cache, "~/Library/Caches/pnpm/"),
            (Cache, "~/.bun/install/cache"),
        ],
    ),
    ("Pip", &[(Cache, "~/Library/Caches/pip/")]),
    ("Poetry", &[(Data, "~/Library/Caches/pypoetry/"), (Data, "~/Library/Application Support/pypoetry/")]),
    ("Pub", &[(Data, "~/.pub-cache/"), (Cache, "~/Library/Caches/flutter_engine/")]),
    ("Pyenv", &[(Data, "~/.pyenv/"), (Cache, "~/.pyenv/cache/")]),
    ("Ruby Gems", &[(Data, "~/.gem/"), (Data, "~/.gem/ruby/*/")]),
    ("Swift", &[(Data, "~/.swiftpm/"), (Cache, "~/Library/Caches/org.swift.swiftpm/")]),
    ("Uv", &[(Cache, "~/.cache/uv/"), (Data, "~/.config/uv/"), (Data, "~/.local/share/uv/")]),
    (
        "VS Code",
        &[
            (Data, "~/Library/Application Support/Code/"),
            (Cache, "~/Library/Application Support/Code/Cache"),
            (Cache, "~/Library/Application Support/Code/GPUCache"),
            (Cache, "~/Library/Application Support/Code/CachedConfigurations"),
            (Cache, "~/Library/Application Support/Code/CachedData"),
            (Cache, "~/Library/Application Support/Code/CachedExtensionVSIXs"),
            (Cache, "~/Library/Application Support/Code/CachedExtensions"),
            (Cache, "~/Library/Application Support/Code/CachedProfilesData"),
            (Cache, "~/Library/Application Support/Code/Code Cache"),
            (Data, "~/Library/Application Support/Code/User"),
            (Data, "~/.vscode/"),
            (Data, "~/.vscode/extensions/"),
            (Data, "~/.vscode/cli/"),
        ],
    ),
    (
        "Xcode",
        &[
            (Cache, "~/Library/Caches/com.apple.dt.xcodebuild/"),
            (Cache, "~/Library/Caches/com.apple.dt.Xcode.sourcecontrol.Git/"),
            (Data, "~/Library/Developer/CoreSimulator/Devices/"),
            (Data, "~/Library/Developer/DeveloperDiskImages/"),
            (Data, "~/Library/Developer/Xcode/Archives/"),
            (Cache, "~/Library/Developer/Xcode/DerivedData/"),
            (Cache, "~/Library/Developer/Xcode/DocumentationCache/"),
            (Data, "~/Library/Developer/Xcode/iOS DeviceSupport/"),
            (Data, "~/Library/Developer/Xcode/tvOS DeviceSupport/"),
            (Data, "~/Library/Developer/Xcode/watchOS DeviceSupport/"),
            (Data, "~/Library/Developer/Xcode/macOS DeviceSupport/"),
            (Data, "~/Library/Developer/Xcode/UserData/"),
        ],
    ),
    (
        "Yarn",
        &[
            (Cache, "~/.cache/yarn/"),
            (Cache, "~/.yarn-cache/"),
            (Data, "~/.yarn/global/"),
            (Cache, "~/.yarn/berry/cache/"),
            (Cache, "~/Library/Caches/Yarn/"),
        ],
    ),
    (
        "Zed",
        &[
            (Data, "~/.config/zed/"),
            (Cache, "~/Library/Caches/Zed/"),
            (Logs, "~/Library/Logs/Zed/"),
            (Data, "~/Library/Application Support/Zed/"),
            (Cache, "~/Library/Application Support/Zed/node/cache/"),
        ],
    ),
];

/// What the listing needs to know of the disk.
pub struct Disk<'a> {
    /// None when the path does not exist; Some(None) for a file, Some(Some(names)) for a folder.
    pub entries: &'a dyn Fn(&str) -> Option<Option<Vec<String>>>,
}

/// `expandingTildeInPath`: "~" made the home folder, and the trailing "/" taken off.
pub fn expand(path: &str, home: &str) -> String {
    let expanded = match path.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("{home}{rest}"),
        _ => path.to_string(),
    };
    match expanded.trim_end_matches('/') {
        "" => "/".to_string(),
        trimmed => trimmed.to_string(),
    }
}

fn names(disk: &Disk, folder: &str) -> Vec<String> {
    match (disk.entries)(folder) {
        Some(Some(names)) => names.into_iter().filter(|n| n != ".DS_Store").collect(),
        _ => Vec::new(),
    }
}

/// The paths a library path stands for (`checkPath`): itself, or for a wildcard each name of
/// its folder that fits. The Swift page tested whether the wildcard path itself existed before
/// it looked at the names, so Android Studio, Node versions and Ruby gems were never shown.
pub fn matches(pattern: &str, home: &str, disk: &Disk) -> Vec<String> {
    let expanded = expand(pattern, home);
    let Some(star) = expanded.find('*') else {
        return if (disk.entries)(&expanded).is_some() { vec![expanded] } else { Vec::new() };
    };
    let (before, after) = (&expanded[..star], &expanded[star + 1..]);
    let (folder, prefix) = match before.rfind('/') {
        Some(slash) => (if slash == 0 { "/" } else { &before[..slash] }, &before[slash + 1..]),
        None => return Vec::new(),
    };
    let join = |name: &str| if folder == "/" { format!("/{name}") } else { format!("{folder}/{name}") };
    names(disk, folder)
        .into_iter()
        .filter(|name| name.starts_with(prefix))
        .map(|name| format!("{}{}", join(&name), after))
        .filter(|path| (disk.entries)(path).is_some())
        .collect()
}

/// A path is listed when it is a file or a folder with something in it (`refreshPathsAsync`).
pub fn has_content(path: &str, disk: &Disk) -> bool {
    match (disk.entries)(path) {
        Some(None) => true,
        Some(Some(entries)) => entries.iter().any(|n| n != ".DS_Store"),
        None => false,
    }
}

/// The tools with something on the disk and their paths (sorted, as the Swift page sorted
/// them) with what each holds, by tool name.
pub fn environments(home: &str, disk: &Disk) -> BTreeMap<String, Vec<(String, Kind)>> {
    LIBRARY
        .iter()
        .map(|(name, patterns)| {
            let paths: BTreeMap<String, Kind> = patterns
                .iter()
                .flat_map(|(kind, pattern)| matches(pattern, home, disk).into_iter().map(|path| (path, *kind)))
                .filter(|(path, _)| has_content(path, disk))
                .collect();
            (name.to_string(), paths.into_iter().collect())
        })
        .collect()
}

/// The paths to move, without those inside another one of the list (VS Code's folder and its
/// Cache ticked together: the Swift app moved the folder, then failed on the Cache).
pub fn outermost(paths: &[String]) -> Vec<String> {
    let mut sorted: Vec<&String> = paths.iter().collect();
    sorted.sort();
    sorted.dedup();
    let mut kept: Vec<String> = Vec::new();
    for path in sorted {
        if !kept.iter().any(|k| path.starts_with(&format!("{k}/"))) {
            kept.push(path.clone());
        }
    }
    kept
}

/// The IDEs with a workspace storage cleaner, and their folder under Application Support. The
/// Swift page also showed it for Zed, which has no such folder, and then looked in Cursor's.
pub fn workspace_storage(ide: &str) -> Option<&'static str> {
    match ide {
        "VS Code" => Some("Code"),
        "Cursor" => Some("Cursor"),
        _ => None,
    }
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let hex = std::str::from_utf8(bytes.get(index + 1..index + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The project folder of a workspace.json (`extractFolderPath`), for a local folder only. The
/// Swift page took any URI ("vscode-remote://…" of an SSH or container project never exists on
/// the Mac, so its storage was always "orphaned") and turned "+" into a space (a project named
/// "C++" was then gone too).
pub fn workspace_folder(json: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let uri = value.get("folder")?.as_str()?;
    let path = uri.strip_prefix("file://")?;
    let path = percent_decode(path)?;
    path.starts_with('/').then_some(path)
}

/// A project is gone when its folder is not there, unless it was on a disk that is not
/// mounted now (/Volumes/<disk> missing): its storage is kept then.
pub fn project_gone(folder: &str, exists: &dyn Fn(&str) -> bool) -> bool {
    if exists(folder) {
        return false;
    }
    if let Some(rest) = folder.strip_prefix("/Volumes/") {
        let disk = rest.split('/').next().unwrap_or_default();
        return !disk.is_empty() && exists(&format!("/Volumes/{disk}"));
    }
    true
}

/// A package of `pip list --format=json`.
#[derive(Debug, Clone, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct PipPackage {
    pub name: String,
    pub version: String,
}

/// The JSON array of `pip list --format=json` (warnings pip may print before it ignored).
pub fn parse_pip_list(output: &str) -> Option<Vec<PipPackage>> {
    let start = output.find('[')?;
    serde_json::from_str(&output[start..]).ok()
}

/// A package name as pip compares them (PEP 503): lower case, runs of "-", "_" and "." as "-".
pub fn normalized_name(name: &str) -> String {
    let mut out = String::new();
    let mut separator = false;
    for c in name.chars() {
        if c == '-' || c == '_' || c == '.' {
            separator = true;
        } else {
            if separator && !out.is_empty() {
                out.push('-');
            }
            separator = false;
            out.extend(c.to_lowercase());
        }
    }
    out
}

/// The Python program that gives the size on disk of each installed package from the files
/// its metadata lists (RECORD), links followed. The Swift page summed only the folders named
/// after the package in its Location, so a package whose module has another name (PyYAML: yaml, Pillow: PIL,
/// beautifulsoup4: bs4) showed only the size of its metadata.
pub const PIP_SIZES_SCRIPT: &str = r#"
import json, os, re, stat
from importlib import metadata
def norm(n): return re.sub(r"[-_.]+", "-", n).lower()
def disk(path, seen):
    real = os.path.realpath(path)
    if real in seen: return 0
    seen.add(real)
    try: info = os.stat(real)
    except OSError: return 0
    total = info.st_blocks * 512
    if stat.S_ISDIR(info.st_mode):
        try: names = os.listdir(real)
        except OSError: names = []
        for name in names: total += disk(os.path.join(real, name), seen)
    return total
sizes = {}
for dist in metadata.distributions():
    name = dist.metadata["Name"]
    if not name or norm(name) in sizes: continue
    total, seen = 0, set()
    if dist.files:
        for f in dist.files: total += disk(str(f.locate()), seen)
    else:
        # No RECORD (Homebrew links its packages): the folders of its modules (top_level.txt)
        # and those named after the package in its location, links followed.
        location = str(dist.locate_file(""))
        wanted = name.replace("-", "_").lower()
        modules = {m.strip().lower() for m in (dist.read_text("top_level.txt") or "").split()}
        try: names = os.listdir(location)
        except OSError: names = []
        for item in names:
            low = item.lower()
            stem = low[:-3] if low.endswith(".py") else low
            if stem == wanted or stem in modules or low.startswith(wanted + "-") or low.startswith(name.lower() + "-"):
                total += disk(os.path.join(location, item), seen)
    sizes[norm(name)] = total
print(json.dumps(sizes))
"#;

/// The sizes the program printed, by normalized name.
pub fn parse_pip_sizes(output: &str) -> BTreeMap<String, i64> {
    output.lines().rev().find_map(|line| serde_json::from_str(line.trim()).ok()).unwrap_or_default()
}

#[cfg(test)]
#[path = "dev_paths_tests.rs"]
mod tests;
