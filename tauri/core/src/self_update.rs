//! The updates of PwareCleaner itself (port of AlinFoundation's Updater.swift,
//! UpdaterService.swift, UpdaterModels.swift and UpdateInstallScript.swift): the releases of
//! the GitHub repository, the frequency of the checks, the announcements and the command that
//! swaps in an update when only root may replace the installed app.
//!
//! Trust: an update is installed only when its code signature carries the identifier of the
//! running app and a certificate issued by Apple to the same team (`update_requirement`), and
//! when its version is not older than the running one. There is no other key to keep: the
//! signing identity of the developer is the key. A running app without a team (an unsigned or
//! ad hoc build) refuses to update itself.
//!
//! Differences with the Swift app:
//! - only the assets of this app are taken (`PwareCleaner.zip`, `-arm`, `-intel`); the
//!   Swift app fell back on the first .zip of the release, which could be another app's;
//! - releases without such an asset are not offered, so the releases of the Swift app in the
//!   same repository are not seen as updates of this one;
//! - after a scheduled check the next one is planned: the Swift app planned it only when the
//!   frequency changed, so once the date had passed a weekly check ran at every launch.

use serde::{Deserialize, Serialize};

use crate::version::Version;

pub const OWNER: &str = "mrjakesong";
pub const REPO: &str = "PwareCleaner";
/// The start of the names of this app's assets in a release.
pub const ASSET_BASE: &str = "PwareCleaner";
/// The Swift app showed the last 3 releases.
pub const SHOWN_RELEASES: usize = 3;

/// `Date.distantFuture`, in seconds since 1 January 2001 (the "Never" frequency).
pub const DISTANT_FUTURE: f64 = 63_113_904_000.0;
/// Seconds between 1 January 1970 and 1 January 2001.
pub const REFERENCE_DATE_OFFSET: f64 = 978_307_200.0;

pub const KEY_NEXT_UPDATE_DATE: &str = "alinfoundation.updater.nextUpdateDate";
pub const KEY_LAST_VIEWED_VERSION: &str = "alinfoundation.updater.lastViewedVersion";
pub const KEY_UPDATE_FREQUENCY: &str = "alinfoundation.updater.updateFrequency";

pub fn releases_url() -> String {
    format!("https://api.github.com/repos/{OWNER}/{REPO}/releases")
}

pub fn announcements_url() -> String {
    format!("https://api.github.com/repos/{OWNER}/{REPO}/contents/announcements.json")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asset {
    pub name: String,
    /// The API address of the asset (downloaded with `Accept: application/octet-stream`).
    pub url: String,
    #[serde(default)]
    pub browser_download_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub id: u64,
    pub tag_name: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub assets: Vec<Asset>,
    #[serde(default)]
    pub draft: bool,
}

impl Release {
    /// A release named "ignore" is a test release: shown, never installed.
    pub fn is_ignored(&self) -> bool {
        self.name.as_deref().is_some_and(|n| n.to_lowercase() == "ignore")
    }
}

/// The releases of the API answer, newest first as GitHub gives them.
pub fn parse_releases(json: &str) -> Option<Vec<Release>> {
    serde_json::from_str(json).ok()
}

/// `selectAppropriateAsset`: the archive for this Mac's architecture, else the universal one.
pub fn select_asset(assets: &[Asset], arm: bool) -> Option<&Asset> {
    let arch = if arm { "arm" } else { "intel" };
    let specific = format!("{ASSET_BASE}-{arch}.zip");
    let generic = format!("{ASSET_BASE}.zip");
    assets.iter().find(|a| a.name == specific).or_else(|| assets.iter().find(|a| a.name == generic))
}

/// The releases of this app (not drafts, with an archive for this Mac), the newest first.
pub fn own_releases(releases: Vec<Release>, arm: bool) -> Vec<Release> {
    releases
        .into_iter()
        .filter(|r| !r.draft && select_asset(&r.assets, arm).is_some())
        .take(SHOWN_RELEASES)
        .collect()
}

/// A tag or a version without spaces and without its leading "v".
pub fn clean_version(text: &str) -> &str {
    text.trim().trim_start_matches(['v', 'V'])
}

/// `isVersion(_:newerThan:)`.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    Version::of(clean_version(candidate)).is_newer_than(&Version::of(clean_version(current)))
}

/// `UpdateFrequency`, saved under its English name as the Swift app saved it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Frequency {
    Never,
    Daily,
    Weekly,
    Monthly,
}

impl Frequency {
    pub const ALL: [Frequency; 4] = [Frequency::Never, Frequency::Daily, Frequency::Weekly, Frequency::Monthly];

    pub fn raw(self) -> &'static str {
        match self {
            Frequency::Never => "Never",
            Frequency::Daily => "Daily",
            Frequency::Weekly => "Weekly",
            Frequency::Monthly => "Monthly",
        }
    }

    /// Daily unless a known name was saved.
    pub fn from_raw(raw: Option<&str>) -> Frequency {
        Frequency::ALL.into_iter().find(|f| Some(f.raw()) == raw).unwrap_or(Frequency::Daily)
    }
}

/// `setNextUpdateDate`, in seconds since 1 January 2001: daily checks at every launch, weekly
/// 7 days later, monthly one calendar month later (counted in UTC, the day kept or brought
/// back to the last day of a shorter month, as Foundation does), never in the distant future.
pub fn next_update_date(frequency: Frequency, now: f64) -> f64 {
    let next = match frequency {
        Frequency::Never => return DISTANT_FUTURE,
        Frequency::Daily => now + 1.0,
        Frequency::Weekly => now + 7.0 * 86_400.0,
        Frequency::Monthly => add_month(now),
    };
    if next <= now {
        now + 1.0
    } else {
        next
    }
}

/// `checkAndUpdateIfNeeded`: whether the launch check is due.
pub fn check_due(frequency: Frequency, now: f64, next: Option<f64>) -> bool {
    frequency != Frequency::Never && next.is_none_or(|next| now >= next)
}

fn add_month(reference: f64) -> f64 {
    let unix = reference + REFERENCE_DATE_OFFSET;
    let days = (unix / 86_400.0).floor();
    let seconds = unix - days * 86_400.0;
    let (y, m, d) = civil_from_days(days as i64);
    let (y, m) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    let d = d.min(days_in_month(y, m));
    (days_from_civil(y, m, d) as f64) * 86_400.0 + seconds - REFERENCE_DATE_OFFSET
}

fn days_in_month(y: i64, m: u32) -> u32 {
    match m {
        4 | 6 | 9 | 11 => 30,
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        _ => 31,
    }
}

// Howard Hinnant's algorithms (days since 1970-01-01 <-> proleptic Gregorian date).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = i64::from(if m > 2 { m - 3 } else { m + 9 });
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `AnnouncementEntry`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Announcement {
    pub features: Vec<String>,
    #[serde(default)]
    pub caveats: Option<Vec<String>>,
}

/// The text shown when the file has nothing for this version.
pub const NO_ANNOUNCEMENT: &str = "No announcement available for this version.";

/// `parseAnnouncement`: the entry of `version` (and true), or the "nothing for this version"
/// entry (and false); `None` when the file is not a map of versions to entries.
pub fn parse_announcement(json: &str, version: &str) -> Option<(Announcement, bool)> {
    let entries: std::collections::HashMap<String, Announcement> = serde_json::from_str(json).ok()?;
    Some(match entries.get(version) {
        Some(entry) => (entry.clone(), true),
        None => (Announcement { features: vec![NO_ANNOUNCEMENT.to_string()], caveats: None }, false),
    })
}

/// What an update must be: the identifier of the running app, a certificate issued by Apple
/// to the same team.
pub fn update_requirement(identifier: &str, team: &str) -> String {
    format!("identifier \"{identifier}\" and anchor apple generic and certificate leaf[subject.OU] = \"{team}\"")
}

/// `locateSingleApp`: the one app of the extracted archive, named as the installed one.
/// `entries` are the names in the folder, each with whether it is a symbolic link.
pub fn locate_single_app(entries: &[(String, bool)], expected: &str) -> Result<String, String> {
    let apps: Vec<&(String, bool)> = entries
        .iter()
        .filter(|(name, _)| !name.starts_with('.') && name != "__MACOSX" && name.ends_with(".app"))
        .collect();
    let [(name, is_link)] = apps.as_slice() else {
        return Err(format!("expected exactly one .app, found {}", apps.len()));
    };
    if name != expected {
        return Err(format!("app is named {name}, expected {expected}"));
    }
    if *is_link {
        return Err("app bundle is a symbolic link".into());
    }
    Ok(name.clone())
}

/// `refuseDowngrade`.
pub fn check_not_older(new_version: Option<&str>, current: &str) -> Result<(), String> {
    let new_version = new_version.ok_or("downloaded app has no version")?;
    if is_newer(current, new_version) {
        return Err(format!("downloaded version {new_version} is older than installed {current}"));
    }
    Ok(())
}

/// `ensureAppIsInApplicationsFolder`: the folder of the app is /Applications or
/// ~/Applications, or a folder inside them.
pub fn in_applications_folder(app_folder: &str, home: &str) -> bool {
    let user = format!("{}/Applications", home.trim_end_matches('/'));
    [String::from("/Applications"), user]
        .iter()
        .any(|root| app_folder == root || app_folder.starts_with(&format!("{root}/")))
}

/// `text` as one word for /bin/sh.
pub fn shell_quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// Where root makes its working folder (see `admin_install_command`).
pub const ROOT_WORK_TEMPLATE: &str = "/private/tmp/pwarecleaner-update.XXXXXXXX";

/// The command run as root when the installed app cannot be replaced otherwise
/// (`UpdateInstallScript.adminInstallCommand`).
///
/// The staging folder belongs to the user, so its content can change after the app checked
/// it: the script copies the bundle into a folder only root can enter (made by `mktemp -d` in
/// /private/tmp, where an account cannot rename what another made, and on the volume of
/// /Applications, so the swap stays a rename), gives the copy to root, checks the signature of
/// that copy against the same requirement, and only then swaps it in, with the owner and group
/// of the app it replaces. The working folder is removed however the script ends.
///
/// `staging_owner` is root ("0:0"); the checks, which do not run as root, pass their own user.
pub fn admin_install_command(staged_app: &str, installed_app: &str, requirement: &str, staging_owner: &str, work_template: &str) -> String {
    let name = installed_app.rsplit('/').next().unwrap_or(installed_app);
    let src = shell_quoted(staged_app);
    let dst = shell_quoted(installed_app);
    let copy = format!("\"$WORK\"/{}", shell_quoted(name));
    let req = shell_quoted(requirement);
    format!(
        "WORK= ; trap '[ -z \"$WORK\" ] || /bin/rm -rf \"$WORK\"' EXIT ; trap \"\" HUP INT TERM \
         ; OWNER=$(/usr/bin/stat -f %u:%g {dst}) && WORK=$(/usr/bin/mktemp -d {template}) \
         ; MADE=$? ; trap 'trap \"\" HUP INT TERM ; exit 1' HUP INT TERM ; [ \"$MADE\" -eq 0 ] \
         && /usr/bin/ditto {src} {copy} \
         && /usr/sbin/chown -R {owner} \"$WORK\" \
         && /usr/bin/codesign --verify --deep --strict -R={req} {copy} \
         && /bin/rm -rf {dst} && /bin/mv {copy} {dst} && /usr/sbin/chown -R \"$OWNER\" {dst}",
        template = shell_quoted(work_template),
        owner = shell_quoted(staging_owner),
    )
}

/// `RelaunchCommand.shellArguments`: arguments for /bin/sh that reopen the app after `delay`
/// seconds; the delay and the path are arguments of the script, never text of it.
pub fn relaunch_arguments(bundle_path: &str, delay: f64) -> Vec<String> {
    vec![
        "-c".into(),
        "/bin/sleep \"$1\"; exec \"$2\" \"$3\"".into(),
        "relaunch".into(),
        delay.to_string(),
        "/usr/bin/open".into(),
        bundle_path.into(),
    ]
}

#[cfg(test)]
#[path = "self_update_tests.rs"]
mod tests;
