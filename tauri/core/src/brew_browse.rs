//! What the Browse section of the Homebrew page reads (port of `loadMinimalPackageMetadata`,
//! `getOutdatedPackagesHybrid`, `getPackageDetailsTyped` and `getAnalytics` of
//! Logic/Brew/HomebrewController.swift): the packages Homebrew offers, which installed ones
//! have a newer version, and the details of one package.
//!
//! Changes from Swift, each one a defect of the Swift app:
//! - The name Homebrew gives the running macOS came from a table written in the app (every
//!   macOS after 26 was "tahoe"): it is read from Homebrew's own table when there is one.
//! - A package of another tap was first looked up in Homebrew's public API, which answers
//!   for the homebrew/core or homebrew/cask package of the same name: it is read from its
//!   tap's file only.
//! - Every formula was "Bottled (pre-built binary)" (the test was the stable version); the
//!   bottles of the formula are read now, for this Mac.
//! - The requirements of a formula, the conflicts of a cask and its architectures were read in
//!   a shape the API does not use, so never shown.

use std::cmp::Ordering;

use serde_json::Value;

use crate::brew::{compare_pkg_versions, strip_revision};
use crate::version::Version;

/// The names Homebrew gives macOS versions, newest first, for when its table cannot be read.
const KNOWN_CODENAMES: [(&str, u64); 4] = [("tahoe", 26), ("sequoia", 15), ("sonoma", 14), ("ventura", 13)];

/// The `SYMBOLS` of Homebrew's macos_version.rb (`tahoe: "26",`), versions of 11 and later.
fn homebrew_codenames(macos_version_rb: &str) -> Vec<(String, u64)> {
    let Some(start) = macos_version_rb.find("SYMBOLS") else { return Vec::new() };
    let mut found = Vec::new();
    for line in macos_version_rb[start..].lines().skip(1) {
        let line = line.trim();
        if line.starts_with('}') {
            break;
        }
        let Some((name, rest)) = line.split_once(':') else { continue };
        let version = rest.trim().trim_end_matches(',').trim_matches('"');
        if !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {
            if let Ok(major) = version.parse::<u64>() {
                found.push((name.to_string(), major));
            }
        }
    }
    found
}

/// `getCurrentOSCodename`: the name Homebrew gives this macOS ("sequoia"), from Homebrew's own
/// table when given; a macOS newer than every known one gets the newest name, as in Swift.
pub fn macos_codename(major: u64, macos_version_rb: Option<&str>) -> String {
    let mut table = macos_version_rb.map(homebrew_codenames).unwrap_or_default();
    if table.is_empty() {
        table = KNOWN_CODENAMES.iter().map(|(n, v)| (n.to_string(), *v)).collect();
    }
    table.sort_by_key(|entry| std::cmp::Reverse(entry.1));
    table.iter().find(|(_, v)| *v <= major).or(table.last()).map(|(n, _)| n.clone()).unwrap_or_else(|| "ventura".to_string())
}

/// `extractVersionFromVariations`: the version of a cask for this Mac ("arm64_sequoia", then
/// "sequoia", then the base version).
pub fn variation_version(json: &Value, codename: &str, arm: bool) -> Option<String> {
    let variations = &json["variations"];
    let from = |key: &str| variations[key]["version"].as_str().map(str::to_string);
    if arm {
        if let Some(version) = from(&format!("arm64_{codename}")) {
            return Some(version);
        }
    }
    from(codename).or_else(|| json["version"].as_str().map(str::to_string))
}

/// A package Homebrew offers.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Available {
    pub name: String,
    pub display_name: Option<String>,
    pub description: Option<String>,
    pub version: Option<String>,
}

/// The packages of a JWS file of Homebrew's API, as `(name, package)` pairs: formula.jws.json
/// or cask.jws.json (`{"payload": "<JSON array as text>"}`, each package with its `name` or
/// `token`), or, from Homebrew 7, api/internal/packages.<bottle tag>.jws.json (one payload,
/// an object whose `formulae` and `casks` map each name to its package).
pub fn jws_packages(content: &str, cask: bool) -> Option<Vec<(String, Value)>> {
    let outer: Value = serde_json::from_str(content).ok()?;
    let payload: Value = serde_json::from_str(outer["payload"].as_str()?).ok()?;
    if let Some(list) = payload.as_array() {
        let key = if cask { "token" } else { "name" };
        return Some(list.iter().filter_map(|p| Some((p[key].as_str()?.to_string(), p.clone()))).collect());
    }
    let map = payload[if cask { "casks" } else { "formulae" }].as_object()?;
    Some(map.iter().map(|(name, package)| (name.clone(), package.clone())).collect())
}

/// The display names of a cask: `name` in the older files, `names` in the newer one.
pub fn cask_names(package: &Value) -> Vec<String> {
    let names = if package["names"].is_array() { &package["names"] } else { &package["name"] };
    names.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
}

/// The stable version of a formula: `versions.stable` in the older files, `stable_version`
/// in the newer one.
pub fn formula_stable(package: &Value) -> Option<&str> {
    package["versions"]["stable"].as_str().or_else(|| package["stable_version"].as_str())
}

/// The packages of a JWS file (see `jws_packages`), sorted by name as shown.
pub fn parse_jws(content: &str, cask: bool, codename: &str, arm: bool) -> Option<Vec<Available>> {
    let text = |v: &Value| v.as_str().map(str::to_string);
    let mut found: Vec<Available> = jws_packages(content, cask)?
        .into_iter()
        .map(|(name, package)| {
            if cask {
                Available {
                    name,
                    display_name: cask_names(&package).into_iter().next(),
                    description: text(&package["desc"]),
                    version: variation_version(&package, codename, arm),
                }
            } else {
                Available { name, display_name: None, description: text(&package["desc"]), version: formula_stable(&package).map(str::to_string) }
            }
        })
        .collect();
    found.sort_by_cached_key(|p| crate::app_list::sort_key(p.display_name.as_deref().unwrap_or(&p.name)));
    Some(found)
}

/// The newest version of a package, from the API: a formula's with its revision
/// ("1.2_1"), a cask's for this Mac without what follows a comma, and the cask's bundle
/// version.
#[derive(Debug, Clone, PartialEq)]
pub struct Latest {
    pub version: String,
    pub bundle_version: Option<String>,
}

pub fn latest_from_api(json: &Value, cask: bool, codename: &str, arm: bool) -> Option<Latest> {
    if cask {
        let version = strip_revision(&variation_version(json, codename, arm)?);
        Some(Latest { version, bundle_version: json["bundle_version"].as_str().map(str::to_string) })
    } else {
        let stable = formula_stable(json)?;
        let revision = json["revision"].as_u64().unwrap_or(0);
        let version = if revision > 0 { format!("{stable}_{revision}") } else { stable.to_string() };
        Some(Latest { version, bundle_version: None })
    }
}

/// The version and build of the app a cask installed, when it was found.
#[derive(Debug, Clone, PartialEq)]
pub struct AppVersion {
    pub version: String,
    pub build: Option<String>,
}

/// Whether a cask is outdated, and the installed version to show. The app may have updated
/// itself past Homebrew's record, or show fewer numbers than it ("116.0" for "116.0.6"):
/// the higher of the two is the installed version; equal versions are told apart by the
/// bundle version.
pub fn cask_outdated(installed: &str, app: Option<&AppVersion>, latest: &Latest) -> Option<String> {
    let (actual, build) = match app {
        Some(app) if Version::of(&app.version).is_newer_than(&Version::of(installed)) => (app.version.clone(), app.build.clone()),
        Some(app) => (installed.to_string(), app.build.clone()),
        None => (installed.to_string(), None),
    };
    let installed_version = Version::of(&strip_revision(&actual));
    let available = Version::of(&strip_revision(&latest.version));
    if installed_version.is_empty() || available.is_empty() {
        return None;
    }
    let outdated = match available.compare(&installed_version) {
        Some(Ordering::Greater) => true,
        Some(Ordering::Equal) => match (build, &latest.bundle_version) {
            (Some(build), Some(bundle)) => Version::of(bundle).is_newer_than(&Version::of(&build)),
            _ => false,
        },
        _ => false,
    };
    outdated.then_some(actual)
}

/// Whether a formula is outdated (versions with their revisions).
pub fn formula_outdated(installed: &str, latest: &str) -> bool {
    compare_pkg_versions(latest, installed) == Ordering::Greater
}

/// The version a tap's .rb file declares on a line of its own (`version "1.2"`, the last one),
/// with its `revision`; None without such a line.
pub fn rb_version(content: &str, cask: bool) -> Option<String> {
    static PATTERNS: std::sync::OnceLock<(regex::Regex, regex::Regex)> = std::sync::OnceLock::new();
    let (version_line, revision_line) = PATTERNS.get_or_init(|| {
        (regex::Regex::new(r#"^version\s+"([^"]+)"$"#).expect("pattern"), regex::Regex::new(r"^revision\s+(\d+)$").expect("pattern"))
    });
    let mut version = None;
    let mut revision = 0u64;
    for line in content.lines().map(str::trim) {
        if let Some(found) = version_line.captures(line) {
            let text = &found[1];
            version = Some(if cask { strip_revision(text) } else { text.to_string() });
        } else if let Some(found) = revision_line.captures(line) {
            revision = found[1].parse().unwrap_or(0);
        }
    }
    let version = version?;
    Some(if revision > 0 { format!("{version}_{revision}") } else { version })
}

/// The apps a cask puts in place, from its JSON (`app` with a name or a `target`), as file
/// names.
pub fn cask_app_names(json: &Value) -> Vec<String> {
    let mut names = Vec::new();
    // Older files: [{"app": ["A.app", {"target": "B.app"}]}]; from Homebrew 7, `raw_artifacts`:
    // [[":app", ["A.app", {":target": "B.app"}]]].
    let older = json["artifacts"].as_array().into_iter().flatten().map(|a| &a["app"]);
    let newer = json["raw_artifacts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| a[0].as_str() == Some(":app"))
        .map(|a| &a[1]);
    for apps in older.chain(newer) {
        for app in apps.as_array().into_iter().flatten() {
            let name = app.as_str().or_else(|| app["target"].as_str()).or_else(|| app[":target"].as_str());
            if let Some(name) = name.and_then(|n| n.rsplit('/').next()) {
                if name.ends_with(".app") && !names.iter().any(|n| n == name) {
                    names.push(name.to_string());
                }
            }
        }
    }
    names
}

/// The same from a cask's .rb file (`app "Name.app"`, or its `target:`).
pub fn cask_app_names_rb(content: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for line in content.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("app ") else { continue };
        let quoted = |text: &str| text.split('"').nth(1).map(str::to_string);
        let name = rest.split_once("target:").and_then(|(_, t)| quoted(t)).or_else(|| quoted(rest));
        if let Some(name) = name.as_deref().and_then(|n| n.rsplit('/').next()) {
            if name.ends_with(".app") && !names.iter().any(|n| n == name) {
                names.push(name.to_string());
            }
        }
    }
    names
}

/// Install counts of the last 30, 90 and 365 days.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Analytics {
    pub install30d: Option<i64>,
    pub install90d: Option<i64>,
    pub install365d: Option<i64>,
}

/// A formula's service (`brew services`).
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Service {
    pub run: Vec<String>,
    pub run_type: Option<String>,
    pub working_dir: Option<String>,
    pub keep_alive: bool,
}

/// What the details of a package show (`FormulaDetails` and `CaskDetails`).
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    pub name: String,
    pub is_cask: bool,
    /// The names of a cask.
    pub display_names: Vec<String>,
    pub description: Option<String>,
    pub homepage: Option<String>,
    pub license: Option<String>,
    pub version: Option<String>,
    pub auto_updates: bool,
    pub caveats: Option<String>,
    pub tap: Option<String>,
    pub deprecated: bool,
    pub deprecation_reason: Option<String>,
    pub deprecation_date: Option<String>,
    pub disabled: bool,
    pub disable_reason: Option<String>,
    pub disable_date: Option<String>,
    pub replacement_formula: Option<String>,
    pub replacement_cask: Option<String>,
    pub conflicts: Vec<String>,
    pub conflict_reasons: Vec<String>,
    pub dependencies: Vec<String>,
    pub build_dependencies: Vec<String>,
    pub optional_dependencies: Vec<String>,
    pub recommended_dependencies: Vec<String>,
    pub uses_from_macos: Vec<String>,
    pub aliases: Vec<String>,
    pub versioned_formulae: Vec<String>,
    pub requirements: Option<String>,
    /// A bottle (pre-built binary) for this Mac.
    pub bottled: bool,
    pub keg_only: bool,
    /// The explanation of a keg-only formula, or its reason (":provided_by_macos"…).
    pub keg_only_explanation: Option<String>,
    pub keg_only_reason: Option<String>,
    pub service: Option<Service>,
    pub artifacts: Vec<String>,
    pub url: Option<String>,
    pub appcast: Option<String>,
    pub minimum_macos: Option<String>,
    /// "universal", "intel" or "arm".
    pub architecture: Option<String>,
    pub analytics: Option<Analytics>,
}

fn texts(value: &Value) -> Vec<String> {
    value.as_array().map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default()
}

fn text(value: &Value) -> Option<String> {
    value.as_str().filter(|t| !t.is_empty()).map(str::to_string)
}

/// The install counts of the API's `analytics`: a formula's are summed over its install
/// options ("wget", "wget --HEAD"), a cask has one.
pub fn analytics(json: &Value, cask: bool) -> Option<Analytics> {
    let install = json["analytics"]["install"].as_object()?;
    let count = |period: &str| -> Option<i64> {
        let mut values = install.get(period)?.as_object()?.values().filter_map(Value::as_i64);
        if cask {
            values.next()
        } else {
            Some(values.sum())
        }
    };
    Some(Analytics { install30d: count("30d"), install90d: count("90d"), install365d: count("365d") })
}

/// The details of a package from its API JSON, for this Mac.
pub fn details(json: &Value, name: &str, cask: bool, codename: &str, arm: bool) -> Details {
    let mut details = Details {
        name: name.to_string(),
        is_cask: cask,
        description: text(&json["desc"]),
        homepage: text(&json["homepage"]),
        license: text(&json["license"]),
        caveats: text(&json["caveats"]),
        tap: text(&json["tap"]),
        deprecated: json["deprecated"].as_bool().unwrap_or(false),
        deprecation_reason: text(&json["deprecation_reason"]),
        deprecation_date: text(&json["deprecation_date"]),
        disabled: json["disabled"].as_bool().unwrap_or(false),
        disable_reason: text(&json["disable_reason"]),
        disable_date: text(&json["disable_date"]),
        replacement_formula: text(&json["deprecation_replacement_formula"]).or_else(|| text(&json["disable_replacement_formula"])),
        replacement_cask: text(&json["deprecation_replacement_cask"]).or_else(|| text(&json["disable_replacement_cask"])),
        conflict_reasons: texts(&json["conflicts_with_reasons"]),
        analytics: analytics(json, cask),
        ..Details::default()
    };
    // A formula lists its conflicts; a cask groups them ({"cask": […], "formula": […]}).
    details.conflicts = match &json["conflicts_with"] {
        Value::Array(_) => texts(&json["conflicts_with"]),
        Value::Object(groups) => groups.values().flat_map(texts).collect(),
        _ => Vec::new(),
    };
    if cask {
        details.display_names = texts(&json["name"]);
        details.version = variation_version(json, codename, arm);
        details.auto_updates = json["auto_updates"].as_bool().unwrap_or(false);
        details.dependencies = texts(&json["depends_on"]["formula"]);
        details.artifacts = json["artifacts"]
            .as_array()
            .map(|a| a.iter().filter_map(|item| item.as_object()?.keys().next().cloned()).collect())
            .unwrap_or_default();
        details.url = text(&json["url"]);
        details.appcast = text(&json["appcast"]);
        details.minimum_macos = json["depends_on"]["macos"].as_object().and_then(|macos| {
            let (operator, versions) = macos.iter().next()?;
            let version = versions.as_array().and_then(|v| v.first()).and_then(Value::as_str).or_else(|| versions.as_str()).unwrap_or("");
            Some(format!("{operator} {version}").trim().to_string())
        });
        // ["x86_64", "arm64"], or [{"type": "intel", "bits": 64}].
        let arches: Vec<String> = json["depends_on"]["arch"]
            .as_array()
            .map(|a| a.iter().filter_map(|item| item.as_str().map(str::to_string).or_else(|| text(&item["type"]))).collect())
            .unwrap_or_default();
        let intel = arches.iter().any(|a| a == "x86_64" || a == "intel");
        let apple = arches.iter().any(|a| a == "arm64" || a == "arm");
        details.architecture = match (intel, apple) {
            (true, true) => Some("universal".to_string()),
            (true, false) => Some("intel".to_string()),
            (false, true) => Some("arm".to_string()),
            _ => None,
        };
    } else {
        details.version = text(&json["versions"]["stable"]);
        details.dependencies = texts(&json["dependencies"]);
        details.build_dependencies = texts(&json["build_dependencies"]);
        details.optional_dependencies = texts(&json["optional_dependencies"]);
        details.recommended_dependencies = texts(&json["recommended_dependencies"]);
        // "zlib", or {"bison": "build"}.
        details.uses_from_macos = json["uses_from_macos"]
            .as_array()
            .map(|a| a.iter().filter_map(|item| item.as_str().map(str::to_string).or_else(|| item.as_object()?.keys().next().cloned())).collect())
            .unwrap_or_default();
        details.aliases = texts(&json["aliases"]);
        details.versioned_formulae = texts(&json["versioned_formulae"]);
        // [{"name": "xcode", "version": "15.0", …}] (strings accepted too).
        let requirements: Vec<String> = json["requirements"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|item| {
                        item.as_str().map(str::to_string).or_else(|| {
                            let name = text(&item["name"])?;
                            Some(match text(&item["version"]) {
                                Some(version) => format!("{name} ({version})"),
                                None => name,
                            })
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        details.requirements = (!requirements.is_empty()).then(|| requirements.join(", "));
        let files = &json["bottle"]["stable"]["files"];
        details.bottled = files.get("all").is_some() || files.get(if arm { format!("arm64_{codename}") } else { codename.to_string() }).is_some();
        details.keg_only = json["keg_only"].as_bool().unwrap_or(false);
        details.keg_only_explanation = text(&json["keg_only_reason"]["explanation"]);
        details.keg_only_reason = text(&json["keg_only_reason"]["reason"]);
        let service = &json["service"];
        if service.as_object().is_some_and(|s| !s.is_empty()) {
            let run = match &service["run"] {
                Value::Array(_) => texts(&service["run"]),
                Value::String(command) => vec![command.clone()],
                // {"macos": […], "linux": […]}
                Value::Object(_) => texts(&service["run"]["macos"]),
                _ => Vec::new(),
            };
            let found = Service {
                run,
                run_type: text(&service["run_type"]),
                working_dir: text(&service["working_dir"]),
                keep_alive: service["keep_alive"]["always"].as_bool().unwrap_or(false),
            };
            if found != Service::default() {
                details.service = Some(found);
            }
        }
    }
    details
}

#[cfg(test)]
#[path = "brew_browse_tests.rs"]
mod tests;
