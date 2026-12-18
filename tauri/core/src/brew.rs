//! Homebrew without running it (port of the parts of Logic/Brew/HomebrewController.swift,
//! HomebrewUninstaller.swift, KeychainPasswordManager.swift and AskPassCaller.swift that only
//! read files and text): installed packages, taps, the cleanup, errors and warnings of
//! `brew`, and the checks around the administrator password.
//!
//! Changes from Swift, each one a defect of the Swift app:
//! - The installed version of a formula was the last folder name in text order ("1.9" after
//!   "1.10"), and the version of a cask the first match of a file search: the newest version
//!   now, compared as Homebrew compares them.
//! - A tap's formulae were only those at the top of its Formula folder: the folders Homebrew
//!   reads (Formula with its sub-folders, HomebrewFormula, or the top of the tap) now.

use std::cmp::Ordering;
use std::path::Path;

use crate::version::compare_text;

/// `stripBrewRevisionSuffix`: the version without what follows the first character that is
/// not a letter, a digit or a dot ("2.14.1_1" → "2.14.1", "0.14.1,fc796f5b" → "0.14.1").
pub fn strip_revision(version: &str) -> String {
    let end = version.find(|c: char| !c.is_alphanumeric() && c != '.').unwrap_or(version.len());
    version[..end].trim_end_matches(|c: char| !c.is_alphanumeric()).to_string()
}

/// `PkgVersion`: a version and its revision ("12.2.0_1" is 12.2.0, revision 1).
pub fn pkg_version(text: &str) -> (&str, u64) {
    match text.rsplit_once('_') {
        Some((version, revision)) if !version.is_empty() && !revision.is_empty() && revision.bytes().all(|b| b.is_ascii_digit()) => {
            (version, revision.parse().unwrap_or(0))
        }
        _ => (text, 0),
    }
}

/// Homebrew's order of package versions: the version, then the revision.
pub fn compare_pkg_versions(a: &str, b: &str) -> Ordering {
    let (va, ra) = pkg_version(a);
    let (vb, rb) = pkg_version(b);
    compare_text(va, vb).then(ra.cmp(&rb))
}

/// The newest of the version folders of a package (hidden entries left out).
pub fn newest_version<'a>(names: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    names.into_iter().filter(|n| !n.starts_with('.')).max_by(|a, b| compare_pkg_versions(a, b).then_with(|| a.cmp(b)))
}

/// `compareSemanticVersions`: whether `latest` (a tag such as "4.6.19") is newer than
/// `current`; both need three numbers.
pub fn brew_update_available(current: &str, latest: &str) -> bool {
    let numbers = |v: &str| v.split('.').filter_map(|p| p.parse::<u64>().ok()).collect::<Vec<_>>();
    let (c, l) = (numbers(current), numbers(latest));
    if c.len() < 3 || l.len() < 3 {
        return false;
    }
    l > c
}

/// The first `desc "…"` of a formula or cask file.
pub fn description(ruby: &str) -> Option<String> {
    quoted_after(ruby, "desc \"")
}

/// The first `name "…"` of a cask file (its display name).
pub fn cask_display_name(ruby: &str) -> Option<String> {
    quoted_after(ruby, "name \"")
}

fn quoted_after(text: &str, marker: &str) -> Option<String> {
    let mut rest = text;
    while let Some(at) = rest.find(marker) {
        // `name "x"` but not `basename "x"`: what comes before is not part of a word.
        let before = rest[..at].chars().last();
        let value = &rest[at + marker.len()..];
        if !before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
            if let Some(end) = value.find('"') {
                if end > 0 && !value[..end].contains('\n') {
                    return Some(value[..end].to_string());
                }
            }
        }
        rest = value;
    }
    None
}

/// What the install receipt of a formula says.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FormulaReceipt {
    pub installed_on_request: bool,
    pub runtime_dependencies: Vec<String>,
}

pub fn formula_receipt(json: &str) -> FormulaReceipt {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else { return FormulaReceipt::default() };
    FormulaReceipt {
        installed_on_request: value["installed_on_request"].as_bool().unwrap_or(false),
        runtime_dependencies: value["runtime_dependencies"]
            .as_array()
            .map(|deps| deps.iter().filter_map(|d| d["full_name"].as_str().map(str::to_string)).collect())
            .unwrap_or_default(),
    }
}

/// The tap and the file a package was installed from (its receipt: `source`, or `tap` in
/// older receipts).
pub fn receipt_source(json: &str) -> (Option<String>, Option<String>) {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else { return (None, None) };
    let text = |v: &serde_json::Value| v.as_str().map(str::to_string);
    if value["source"].is_object() {
        (text(&value["source"]["tap"]), text(&value["source"]["path"]))
    } else {
        (text(&value["tap"]), None)
    }
}

/// An installed package, as the Cellar or the Caskroom shows it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    pub name: String,
    pub display_name: Option<String>,
    pub description: Option<String>,
    pub version: String,
    pub is_cask: bool,
    pub is_pinned: bool,
    pub tap: Option<String>,
    pub tap_rb_path: Option<String>,
    pub installed_on_request: bool,
}

fn names_in(folder: &Path) -> Vec<String> {
    std::fs::read_dir(folder).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default()
}

/// `getFormulaNameDescVersionPin`: a formula of the Cellar.
pub fn installed_formula(prefix: &str, name: &str) -> Option<Installed> {
    let cellar = Path::new(prefix).join("Cellar").join(name);
    let versions = names_in(&cellar);
    let version = newest_version(versions.iter().map(String::as_str))?.to_string();
    let folder = cellar.join(&version);
    let receipt_json = std::fs::read_to_string(folder.join("INSTALL_RECEIPT.json")).unwrap_or_default();
    let receipt = formula_receipt(&receipt_json);
    // The Swift app left the tap of a formula unknown: a formula of another tap was then
    // checked against homebrew/core's formula of the same name.
    let (tap, tap_rb_path) = receipt_source(&receipt_json);
    let ruby = std::fs::read_to_string(folder.join(".brew").join(format!("{name}.rb"))).unwrap_or_default();
    Some(Installed {
        name: name.to_string(),
        display_name: None,
        description: description(&ruby),
        version,
        is_cask: false,
        is_pinned: Path::new(prefix).join("var/homebrew/pinned").join(name).exists(),
        tap,
        tap_rb_path,
        installed_on_request: receipt.installed_on_request,
    })
}

/// `getCaskNameDescVersionPin`: a cask of the Caskroom (a link there, such as an old name,
/// is not a cask of its own).
pub fn installed_cask(prefix: &str, name: &str) -> Option<Installed> {
    let room = Path::new(prefix).join("Caskroom").join(name);
    if std::fs::symlink_metadata(&room).ok()?.file_type().is_symlink() {
        return None;
    }
    // .metadata/<version>/<time>/Casks/<name>.rb or .json, newest version first.
    let metadata = room.join(".metadata");
    let mut versions = names_in(&metadata);
    versions.retain(|v| !v.starts_with('.') && metadata.join(v).is_dir());
    versions.sort_by(|a, b| compare_pkg_versions(b, a).then_with(|| b.cmp(a)));
    let (version, file) = versions.iter().find_map(|version| {
        let mut times = names_in(&metadata.join(version));
        times.sort();
        times.iter().rev().find_map(|time| {
            let casks = metadata.join(version).join(time).join("Casks");
            ["rb", "json"].iter().map(|ext| casks.join(format!("{name}.{ext}"))).find(|f| f.is_file()).map(|f| (version.clone(), f))
        })
    })?;
    let content = std::fs::read_to_string(&file).unwrap_or_default();
    let (tap, tap_rb_path) = std::fs::read_to_string(metadata.join("INSTALL_RECEIPT.json")).map(|j| receipt_source(&j)).unwrap_or_default();
    Some(Installed {
        name: name.to_string(),
        display_name: cask_display_name(&content),
        description: description(&content),
        version: strip_revision(&version),
        is_cask: true,
        is_pinned: false,
        tap,
        tap_rb_path,
        installed_on_request: true,
    })
}

/// The names in the Cellar or the Caskroom.
pub fn installed_names(prefix: &str, cask: bool) -> Vec<String> {
    let mut names = names_in(&Path::new(prefix).join(if cask { "Caskroom" } else { "Cellar" }));
    names.retain(|n| !n.starts_with('.'));
    names.sort();
    names
}

/// A tap's name from its folders: "user/homebrew-repo" is "user/repo".
pub fn tap_name(user: &str, repository: &str) -> String {
    format!("{user}/{}", repository.strip_prefix("homebrew-").unwrap_or(repository))
}

/// The folder of a tap ("user/repo" is in Library/Taps/user/homebrew-repo).
pub fn tap_folder(prefix: &str, name: &str) -> String {
    format!("{prefix}/Library/Taps/{}", name.replacen('/', "/homebrew-", 1))
}

/// `loadTaps`: the git repositories of Library/Taps.
pub fn taps(prefix: &str) -> Vec<String> {
    let root = Path::new(prefix).join("Library/Taps");
    let mut found = Vec::new();
    for user in names_in(&root).into_iter().filter(|n| !n.starts_with('.')) {
        for repository in names_in(&root.join(&user)).into_iter().filter(|n| !n.starts_with('.')) {
            if root.join(&user).join(&repository).join(".git").exists() {
                found.push(tap_name(&user, &repository));
            }
        }
    }
    found.sort();
    found
}

fn ruby_files(folder: &Path, recursive: bool, into: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() && recursive && !name.starts_with('.') {
            ruby_files(&entry.path(), true, into);
        } else if let Some(stem) = name.strip_suffix(".rb") {
            into.push(stem.to_string());
        }
    }
}

/// `getPackagesFromTap`: the formulae and casks of a tap, sorted.
pub fn tap_packages(prefix: &str, name: &str) -> (Vec<String>, Vec<String>) {
    let folder = Path::new(&tap_folder(prefix, name)).to_path_buf();
    let mut formulae = Vec::new();
    if folder.join("Formula").is_dir() {
        ruby_files(&folder.join("Formula"), true, &mut formulae);
    } else if folder.join("HomebrewFormula").is_dir() {
        ruby_files(&folder.join("HomebrewFormula"), true, &mut formulae);
    } else {
        ruby_files(&folder, false, &mut formulae);
    }
    let mut casks = Vec::new();
    ruby_files(&folder.join("Casks"), true, &mut casks);
    formulae.sort();
    formulae.dedup();
    casks.sort();
    casks.dedup();
    (formulae, casks)
}

/// The subfolders of the cache that `brew cleanup --prune=all` empties.
pub const CACHE_SUBFOLDERS: [&str; 11] =
    ["Cask", "api-source", "gh-actions-artifact", "cargo_cache", "go_cache", "go_mod_cache", "glide_home", "java_cache", "npm_cache", "pip_cache", "gclient_cache"];

/// `runCleanup`: what the cleanup moves to the Trash: the downloads, the caches above, the
/// files at the top of the cache (not `.cleaned`) and its "name--version" folders, and the
/// logs.
pub fn cleanup_items(home: &str) -> Vec<String> {
    let cache = Path::new(home).join("Library/Caches/Homebrew");
    let logs = Path::new(home).join("Library/Logs/Homebrew");
    let mut items = Vec::new();
    let inside = |folder: &Path| names_in(folder).into_iter().map(|n| folder.join(n).to_string_lossy().into_owned()).collect::<Vec<_>>();
    items.extend(inside(&cache.join("downloads")));
    for sub in CACHE_SUBFOLDERS {
        if cache.join(sub).exists() {
            items.push(cache.join(sub).to_string_lossy().into_owned());
        }
    }
    for name in names_in(&cache) {
        let path = cache.join(&name);
        let is_dir = std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir());
        if (!is_dir && name != ".cleaned") || (is_dir && name.contains("--")) {
            items.push(path.to_string_lossy().into_owned());
        }
    }
    items.extend(inside(&logs));
    items
}

/// `brew doctor` found nothing.
pub fn doctor_is_healthy(output: &str) -> bool {
    output.contains("Your system is ready to brew")
}

/// `homebrew.analyticsdisabled` of the git configuration: analytics are on unless it is
/// "true".
pub fn analytics_enabled(config_value: &str) -> bool {
    config_value.trim().to_lowercase() != "true"
}

/// What `brew` printed for a wrong or missing password (`isAuthenticationFailure`).
pub fn is_authentication_failure(output: &str) -> bool {
    const SIGNS: [&str; 6] = [
        "sorry, try again",
        "incorrect password",
        "authentication failure",
        "sudo: 3 incorrect password attempts",
        "sudo: no password was provided",
        "sudo: a password is required",
    ];
    let lower = output.to_lowercase();
    SIGNS.iter().any(|s| lower.contains(s))
}

/// A refusal of `brew`, read for the user.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum BrewError {
    /// "Cannot uninstall %@ because it is required by: %@"
    DependencyConflict { package: String, dependents: Vec<String> },
    /// "Cannot install %@ because an app already exists at: %@"
    AppAlreadyExists { package: String, path: String },
    /// "Cannot install %@ because of conflicts with: %@"
    FormulaConflict { package: String, conflicts: String },
    /// Homebrew's own message.
    Failed { message: String },
}

/// `parseDependencyConflict`.
pub fn dependency_conflict(error: &str, package: &str) -> Option<BrewError> {
    if !error.contains("Refusing to uninstall") || !error.contains("because it is required by") {
        return None;
    }
    let after = &error[error.find("required by ")? + "required by ".len()..];
    // "…by a, which is" or "…by a and b, which are" (the Swift app read only "which is").
    let end = after.find(", which").or_else(|| after.find('\n')).unwrap_or(after.len());
    let dependents = after[..end]
        .split(',')
        .flat_map(|d| d.split(" and "))
        .map(|d| d.trim().to_string())
        .filter(|d| !d.is_empty())
        .collect();
    Some(BrewError::DependencyConflict { package: package.to_string(), dependents })
}

/// `parseAppAlreadyExists`: the path between the first quotes.
pub fn app_already_exists(error: &str, package: &str) -> Option<BrewError> {
    if !error.contains("already an App at") && !error.contains("already a") {
        return None;
    }
    let start = error.find('\'')? + 1;
    let end = start + error[start..].find('\'')?;
    Some(BrewError::AppAlreadyExists { package: package.to_string(), path: error[start..end].to_string() })
}

/// `parseFormulaConflict`. (The Swift app named the conflicts "other installed formulae"
/// whatever they were; Homebrew lists them on the lines after.)
pub fn formula_conflict(error: &str, package: &str) -> Option<BrewError> {
    if !error.contains("Cannot install") || !error.contains("conflicting formulae") {
        return None;
    }
    let listed: Vec<&str> = error
        .lines()
        .skip_while(|l| !l.contains("conflicting formulae"))
        .skip(1)
        .map(str::trim)
        .take_while(|l| !l.is_empty() && !l.starts_with("Please"))
        .filter_map(|l| l.split(':').next())
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let conflicts = if listed.is_empty() { "other installed formulae".to_string() } else { listed.join(", ") };
    Some(BrewError::FormulaConflict { package: package.to_string(), conflicts })
}

/// The "Warning:" lines of `brew`'s standard error, each with the lines after it up to an
/// empty or "==>" line.
pub fn warnings(stderr: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut inside = false;
    for line in stderr.split('\n') {
        let trimmed = line.trim();
        if line.contains("Warning:") {
            inside = true;
            found.push(line.to_string());
        } else if inside && !trimmed.is_empty() && !trimmed.starts_with("==>") {
            found.push(line.to_string());
        } else {
            inside = false;
        }
    }
    found
}

const COULD_NOT_TRASH: &str = "could not be trashed";

/// The paths listed after "The following files could not be trashed" that are in the user's
/// home folder and still there.
pub fn paths_brew_could_not_trash(warnings: &[String], home: &str, exists: &dyn Fn(&str) -> bool) -> Vec<String> {
    let home = format!("{}/", home.trim_end_matches('/'));
    let mut paths = Vec::new();
    let mut inside = false;
    for line in warnings {
        if line.contains("Warning:") {
            inside = line.contains(COULD_NOT_TRASH);
            continue;
        }
        if !inside {
            continue;
        }
        let trimmed = line.trim();
        let path = match trimmed.strip_prefix("~/") {
            Some(rest) => format!("{home}{rest}"),
            None => trimmed.to_string(),
        };
        if path.starts_with(&home) && !path.contains("/../") && exists(&path) {
            paths.push(path);
        }
    }
    paths
}

/// The warnings without the "could not be trashed" block.
pub fn without_could_not_trash(warnings: &[String]) -> Vec<String> {
    let mut kept = Vec::new();
    let mut inside = false;
    for line in warnings {
        if line.contains("Warning:") {
            inside = line.contains(COULD_NOT_TRASH);
        }
        if !inside {
            kept.push(line.clone());
        }
    }
    kept
}

/// `shouldRemove`: a cached password goes when its time is over, or when its expiry (text of
/// seconds since 1970, stored beside it) is missing or unreadable.
pub fn password_expired(expiry: Option<&[u8]>, now: f64) -> bool {
    let Some(seconds) = expiry.and_then(|d| std::str::from_utf8(d).ok()).and_then(|t| t.trim().parse::<f64>().ok()) else { return true };
    now > seconds
}

/// `getCacheTimeout`: how long the password is kept, from the setting (JSON `{"value": 5,
/// "unit": "Minutes"}`); 5 minutes when it is missing or unreadable.
pub fn password_cache_seconds(setting: Option<&[u8]>) -> f64 {
    let parsed = setting.and_then(|d| serde_json::from_slice::<serde_json::Value>(d).ok());
    let Some(value) = parsed.as_ref().and_then(|v| v["value"].as_f64()) else { return 300.0 };
    let unit = parsed.as_ref().and_then(|v| v["unit"].as_str().map(str::to_string)).unwrap_or_default();
    value
        * match unit.as_str() {
            "Hours" => 3600.0,
            "Days" => 86_400.0,
            _ => 60.0,
        }
}

/// The path of sudo, the only program `ask-password` answers.
pub const SUDO: &str = "/usr/bin/sudo";
/// A process whose executable could not be read.
pub const UNKNOWN_PROCESS: &str = "?";

/// `AskPassCaller`: the programs above `ask-password`, nearest first.
#[derive(Debug, Clone, PartialEq)]
pub struct AskPassCaller {
    pub ancestors: Vec<String>,
}

impl AskPassCaller {
    /// sudo starts its askpass program as a direct child.
    pub fn is_sudo(&self) -> bool {
        self.ancestors.first().map(String::as_str) == Some(SUDO)
    }

    /// The programs above sudo.
    pub fn requesters(&self) -> &[String] {
        self.ancestors.get(1..).unwrap_or_default()
    }

    /// sudo was started, directly or not, by this program.
    pub fn is_started_by(&self, executable: &str) -> bool {
        self.is_sudo() && executable != UNKNOWN_PROCESS && self.requesters().iter().any(|r| r == executable)
    }

    /// The requesters as shown to the user: names, nearest first.
    pub fn description(&self) -> String {
        let names: Vec<&str> = self.requesters().iter().map(|p| p.rsplit('/').next().unwrap_or(p)).collect();
        if names.is_empty() {
            UNKNOWN_PROCESS.to_string()
        } else {
            names.join(" ← ")
        }
    }
}

#[cfg(test)]
#[path = "brew_tests.rs"]
mod tests;
