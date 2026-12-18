//! What the Browse section of the Homebrew page asks for (port of `loadAvailablePackages` of
//! Logic/Brew/HomebrewManager.swift, of `getOutdatedPackagesHybrid`, `calculateFormulaSize`,
//! `calculateCaskSize`, `getPackageDetailsTyped` and `getAnalytics` of
//! HomebrewController.swift): the packages Homebrew offers, the outdated ones, the size and app
//! of an installed package, and the details of a package.
//!
//! The API of formulae.brew.sh is read with curl, all packages in one run (the Swift app made
//! one request per package).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use pware_core::app_list::logical_size;
use pware_core::brew::{compare_pkg_versions, strip_revision, BrewError};
use pware_core::brew_browse::{self as browse, AppVersion, Available, Details};
use serde_json::Value;

use crate::brew::{prefix, run};
use crate::searches::home;

type BrewResult<T> = Result<T, BrewError>;

fn failed(message: impl Into<String>) -> BrewError {
    BrewError::Failed { message: message.into().trim().to_string() }
}

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> BrewResult<T> + Send + 'static) -> BrewResult<T> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| failed(e.to_string()))?
}

/// The major version of this macOS (kern.osproductversion "27.3" is 27).
fn macos_major() -> u64 {
    let mut buffer = [0u8; 32];
    let mut length = buffer.len();
    let read = unsafe { libc::sysctlbyname(c"kern.osproductversion".as_ptr(), buffer.as_mut_ptr().cast(), &mut length, std::ptr::null_mut(), 0) };
    if read != 0 {
        return 0;
    }
    let text = String::from_utf8_lossy(&buffer[..length.saturating_sub(1).min(buffer.len())]).into_owned();
    text.split('.').next().and_then(|m| m.trim_matches(char::from(0)).parse().ok()).unwrap_or(0)
}

/// Homebrew's name of this macOS, from Homebrew's own table.
pub(crate) fn codename() -> String {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        let table = std::fs::read_to_string(Path::new(prefix()).join("Library/Homebrew/macos_version.rb")).ok();
        browse::macos_codename(macos_major(), table.as_deref())
    })
    .clone()
}

pub(crate) const ARM: bool = cfg!(target_arch = "aarch64");

pub(crate) fn api_cache() -> PathBuf {
    Path::new(&home()).join("Library/Caches/Homebrew/api")
}

/// The JWS file of Homebrew's catalogue: from Homebrew 7, api/internal/packages.<bottle
/// tag>.jws.json, for this Mac's tag ("arm64_golden_gate") or else the first one there;
/// before, formula.jws.json or cask.jws.json (an old copy left there is not read when the
/// newer file exists).
pub(crate) fn jws_file(cask: bool) -> Option<PathBuf> {
    let internal = api_cache().join("internal");
    let tag = if ARM { format!("arm64_{}", codename()) } else { codename() };
    let own = internal.join(format!("packages.{tag}.jws.json"));
    if own.is_file() {
        return Some(own);
    }
    let mut others: Vec<PathBuf> = std::fs::read_dir(&internal)
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    others.retain(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("packages.") && n.ends_with(".jws.json")));
    others.sort();
    let older = api_cache().join(if cask { "cask.jws.json" } else { "formula.jws.json" });
    others.into_iter().next().or_else(|| older.is_file().then_some(older))
}

fn official(tap: Option<&str>) -> bool {
    matches!(tap, None | Some("homebrew/core") | Some("homebrew/cask"))
}

/// A package name in a URL ("python@3.13", "c++filt").
fn url_name(name: &str) -> String {
    name.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-._@".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn api_url(name: &str, cask: bool) -> String {
    format!("https://formulae.brew.sh/api/{}/{}.json", if cask { "cask" } else { "formula" }, url_name(name))
}

/// The API JSON of packages, all fetched by one curl in parallel; the missing ones are left
/// out.
fn fetch_api(packages: &[(String, bool)]) -> HashMap<(String, bool), Value> {
    let mut found = HashMap::new();
    if packages.is_empty() {
        return found;
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let folder = std::env::temp_dir().join(format!("pwarecleaner-brew-api-{}-{stamp}", std::process::id()));
    if std::fs::create_dir_all(&folder).is_err() {
        return found;
    }
    let mut command = std::process::Command::new("/usr/bin/curl");
    // No cache: an answer older than an upgrade would show the package outdated again.
    command.args(["-sSL", "--fail", "--max-time", "30", "--parallel", "--parallel-max", "12", "-H", "Cache-Control: no-cache"]);
    for (index, (name, cask)) in packages.iter().enumerate() {
        command.arg(api_url(name, *cask)).arg("-o").arg(folder.join(format!("{index}.json")));
    }
    let limit = Duration::from_secs(60 + packages.len() as u64 / 4);
    let _ = crate::user_env::run(command, limit);
    for (index, package) in packages.iter().enumerate() {
        let file = folder.join(format!("{index}.json"));
        if let Some(json) = std::fs::read(&file).ok().and_then(|data| serde_json::from_slice::<Value>(&data).ok()) {
            found.insert(package.clone(), json);
        }
    }
    let _ = std::fs::remove_dir_all(&folder);
    found
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct AvailablePackages {
    formulae: Vec<Available>,
    casks: Vec<Available>,
}

/// The packages Homebrew offers (its formula.jws.json and cask.jws.json); with `update`,
/// after `brew update` (Refresh).
#[tauri::command]
pub async fn brew_available(app: tauri::AppHandle, update: bool) -> BrewResult<AvailablePackages> {
    blocking(move || {
        if update {
            // The files are read even when the update fails: they are what Homebrew has.
            let _ = run(Some(&app), &["update"]);
        }
        let read = |cask: bool| -> BrewResult<Vec<Available>> {
            let missing = if cask { "cask.jws.json" } else { "formula.jws.json" };
            let path = jws_file(cask).ok_or_else(|| failed(format!("JWS file not found: {missing}. Run 'brew update' first.")))?;
            let file = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let content = std::fs::read_to_string(&path).map_err(|_| failed(format!("JWS file not found: {file}. Run 'brew update' first.")))?;
            browse::parse_jws(&content, cask, &codename(), ARM).ok_or_else(|| failed(format!("Failed to parse {file}")))
        };
        Ok(AvailablePackages { formulae: read(false)?, casks: read(true)? })
    })
    .await
}

/// The cask's file in its Caskroom (.metadata/<version>/<time>/Casks/<name>.json or .rb),
/// newest first.
fn cask_file(name: &str) -> Option<PathBuf> {
    let metadata = Path::new(prefix()).join("Caskroom").join(name).join(".metadata");
    let names = |folder: &Path| -> Vec<String> {
        std::fs::read_dir(folder).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('.')).collect()).unwrap_or_default()
    };
    let mut versions = names(&metadata);
    versions.sort_by(|a, b| compare_pkg_versions(b, a).then_with(|| b.cmp(a)));
    versions.iter().find_map(|version| {
        let mut times = names(&metadata.join(version));
        times.sort();
        times.iter().rev().find_map(|time| {
            let casks = metadata.join(version).join(time).join("Casks");
            ["json", "rb"].iter().map(|ext| casks.join(format!("{name}.{ext}"))).find(|f| f.is_file())
        })
    })
}

fn cask_json(name: &str) -> Option<Value> {
    let file = cask_file(name)?;
    let content = std::fs::read_to_string(&file).ok()?;
    if file.extension().is_some_and(|e| e == "json") {
        serde_json::from_str(&content).ok()
    } else {
        None
    }
}

/// The app a cask installed: the apps its file names, in /Applications or ~/Applications,
/// else an app left in its Caskroom folder.
fn cask_app(name: &str) -> Option<String> {
    let file = cask_file(name);
    let content = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    let apps = if file.as_ref().is_some_and(|f| f.extension().is_some_and(|e| e == "json")) {
        serde_json::from_str::<Value>(&content).map(|json| browse::cask_app_names(&json)).unwrap_or_default()
    } else {
        browse::cask_app_names_rb(&content)
    };
    let home = home();
    for app in &apps {
        for folder in ["/Applications".to_string(), format!("{home}/Applications")] {
            let path = format!("{folder}/{app}");
            if Path::new(&path).join("Contents").is_dir() {
                return Some(path);
            }
        }
    }
    // Caskroom/<name>/<version>/<App>.app (a link to the app, or the app itself).
    let room = Path::new(prefix()).join("Caskroom").join(name);
    for version in std::fs::read_dir(&room).into_iter().flatten().flatten() {
        for entry in std::fs::read_dir(version.path()).into_iter().flatten().flatten() {
            if entry.file_name().to_string_lossy().ends_with(".app") {
                if let Ok(real) = std::fs::canonicalize(entry.path()) {
                    return Some(real.to_string_lossy().into_owned());
                }
            }
        }
    }
    None
}

fn app_version(path: &str) -> Option<AppVersion> {
    let info = plist::Value::from_file(format!("{path}/Contents/Info.plist")).ok()?.into_dictionary()?;
    let text = |key: &str| info.get(key).and_then(plist::Value::as_string).map(str::to_string);
    let version = text("CFBundleShortVersionString").or_else(|| text("CFBundleVersion"))?;
    Some(AppVersion { version, build: text("CFBundleVersion") })
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutdatedQuery {
    pub name: String,
    pub is_cask: bool,
    pub version: String,
    pub tap: Option<String>,
    pub tap_rb_path: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outdated {
    pub name: String,
    pub is_cask: bool,
    pub installed: String,
    pub available: String,
}

/// The installed packages with a newer version (`getOutdatedPackagesHybrid`): packages of
/// homebrew/core and homebrew/cask from the API, the others from their tap's file.
#[tauri::command]
pub async fn brew_outdated(packages: Vec<OutdatedQuery>) -> BrewResult<Vec<Outdated>> {
    blocking(move || {
        crate::ui_brew::say(&format!("Checking for outdated packages ({} total)...", packages.len()));
        let found = outdated(&packages);
        crate::ui_brew::say(&format!("Found {} outdated packages", found.len()));
        Ok(found)
    })
    .await
}

/// `getOutdatedPackagesHybrid` (also the Updates page's Homebrew check).
pub fn outdated(packages: &[OutdatedQuery]) -> Vec<Outdated> {
    {
        let wanted: Vec<(String, bool)> = packages.iter().filter(|p| official(p.tap.as_deref())).map(|p| (p.name.clone(), p.is_cask)).collect();
        let answers = fetch_api(&wanted);
        let codename = codename();
        let mut found = Vec::new();
        for package in packages {
            // PwareCleaner is updated by its own updater.
            if package.name == "pwarecleaner" {
                continue;
            }
            let api = official(package.tap.as_deref()).then(|| answers.get(&(package.name.clone(), package.is_cask))).flatten();
            let result = match api.and_then(|json| browse::latest_from_api(json, package.is_cask, &codename, ARM)) {
                Some(latest) if package.is_cask => {
                    let app = cask_app(&package.name).and_then(|path| app_version(&path));
                    browse::cask_outdated(&package.version, app.as_ref(), &latest).map(|installed| (installed, latest.version))
                }
                Some(latest) => browse::formula_outdated(&package.version, &latest.version).then(|| (package.version.clone(), latest.version)),
                // A tap's package, or one the API does not know: its tap's file.
                None => {
                    let rb = package.tap_rb_path.as_ref().and_then(|p| std::fs::read_to_string(p).ok());
                    rb.and_then(|content| browse::rb_version(&content, package.is_cask))
                        .filter(|available| compare_pkg_versions(available, &package.version) == std::cmp::Ordering::Greater)
                        .map(|available| (package.version.clone(), available))
                }
            };
            if let Some((installed, available)) = result {
                // As shown: a cask without what follows a comma, a formula with its revision.
                let (installed, available) = if package.is_cask { (strip_revision(&installed), strip_revision(&available)) } else { (installed, available) };
                found.push(Outdated { name: package.name.clone(), is_cask: package.is_cask, installed, available });
            }
        }
        found
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InfoQuery {
    name: String,
    is_cask: bool,
    version: String,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageInfo {
    size: i64,
    app_path: Option<String>,
}

/// The pkgutil identifiers a cask's uninstall names.
fn cask_pkg_ids(json: &Value) -> Vec<String> {
    let mut ids = Vec::new();
    for artifact in json["artifacts"].as_array().into_iter().flatten() {
        for uninstall in artifact["uninstall"].as_array().into_iter().flatten() {
            match &uninstall["pkgutil"] {
                Value::String(id) => ids.push(id.clone()),
                Value::Array(list) => ids.extend(list.iter().filter_map(Value::as_str).map(str::to_string)),
                _ => {}
            }
        }
    }
    ids
}

/// The size of an installed package and the app of a cask (`calculateFormulaSize`,
/// `calculateCaskSize`): a formula's folder in the Cellar; a cask's app, else what its
/// installer packages put in place, else its Caskroom folder.
#[tauri::command]
pub async fn brew_package_info(packages: Vec<InfoQuery>) -> BrewResult<Vec<PackageInfo>> {
    blocking(move || {
        Ok(packages
            .iter()
            .map(|package| {
                if !package.is_cask {
                    let folder = Path::new(prefix()).join("Cellar").join(&package.name).join(&package.version);
                    return PackageInfo { size: logical_size(&folder.to_string_lossy()), app_path: None };
                }
                if let Some(app) = cask_app(&package.name) {
                    return PackageInfo { size: logical_size(&app), app_path: Some(app) };
                }
                let from_packages: i64 =
                    cask_json(&package.name).map(|json| cask_pkg_ids(&json).iter().map(|id| crate::ui_packages::package_total_size(id)).sum()).unwrap_or(0);
                let size = if from_packages > 0 {
                    from_packages
                } else {
                    logical_size(&Path::new(prefix()).join("Caskroom").join(&package.name).to_string_lossy())
                };
                PackageInfo { size, app_path: None }
            })
            .collect())
    })
    .await
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Installation {
    files: i64,
    size: i64,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetailsResult {
    details: Details,
    /// For an installed formula: the files of its Cellar folder.
    installation: Option<Installation>,
}

fn count_files(path: &Path) -> (i64, i64) {
    let mut found = (0, 0);
    for entry in std::fs::read_dir(path).into_iter().flatten().flatten() {
        found.0 += 1;
        let Ok(metadata) = entry.path().symlink_metadata() else { continue };
        if metadata.is_dir() {
            let (files, size) = count_files(&entry.path());
            found.0 += files;
            found.1 += size;
        } else if metadata.is_file() {
            found.1 += metadata.len() as i64;
        }
    }
    found
}

/// The details of a package: Homebrew's cached copy of its API JSON, else the API.
#[tauri::command]
pub async fn brew_details(name: String, cask: bool, installed_version: Option<String>) -> BrewResult<DetailsResult> {
    blocking(move || {
        let short = name.rsplit('/').next().unwrap_or(&name).to_string();
        let cached = api_cache().join(if cask { "cask" } else { "formula" }).join(format!("{short}.json"));
        let json = match std::fs::read(&cached).ok().and_then(|data| serde_json::from_slice::<Value>(&data).ok()) {
            Some(json) => json,
            None => fetch_api(&[(short.clone(), cask)])
                .remove(&(short.clone(), cask))
                .ok_or_else(|| failed(format!("Failed to load the details of {short}")))?,
        };
        let details = browse::details(&json, &short, cask, &codename(), ARM);
        let installation = installed_version.filter(|_| !cask).and_then(|version| {
            let folder = Path::new(prefix()).join("Cellar").join(&short).join(version);
            folder.is_dir().then(|| {
                let (files, size) = count_files(&folder);
                Installation { files, size }
            })
        });
        Ok(DetailsResult { details, installation })
    })
    .await
}

/// Whether a formula is pinned.
pub fn is_pinned(name: &str) -> bool {
    Path::new(prefix()).join("var/homebrew/pinned").join(name).exists()
}

#[cfg(test)]
mod tests {
    use super::url_name;

    #[test]
    fn names_in_urls() {
        assert_eq!(url_name("python@3.13"), "python@3.13");
        assert_eq!(url_name("c++filt"), "c%2B%2Bfilt");
    }
}
