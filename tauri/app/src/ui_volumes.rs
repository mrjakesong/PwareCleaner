//! The disks shown when no app is open, and the greeting (port of `loadVolumeInfo`,
//! `getVolumeInfo` and `isTimeMachineVolume` in Logic/AppState.swift, and of `getUserProfile`
//! in Logic/Utilities.swift).

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{
    NSArray, NSNumber, NSString, NSURLVolumeAvailableCapacityForImportantUsageKey, NSURLVolumeAvailableCapacityKey,
    NSURLVolumeIsBrowsableKey, NSURLVolumeIsEjectableKey, NSURLVolumeIsRemovableKey, NSURLVolumeNameKey,
    NSURLVolumeTotalCapacityKey, NSURL,
};

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Volume {
    pub name: String,
    pub path: String,
    pub total_space: i64,
    pub used_space: i64,
    pub real_available_space: i64,
    pub purgeable_space: i64,
    pub is_external: bool,
    pub total_text: String,
    pub used_text: String,
    pub available_text: String,
    pub purgeable_text: String,
}

fn volume(path: &str, display_name: Option<&str>) -> Option<Volume> {
    let url = NSURL::fileURLWithPath(&NSString::from_str(path));
    let keys = unsafe {
        NSArray::from_slice(&[
            NSURLVolumeNameKey,
            NSURLVolumeAvailableCapacityKey,
            NSURLVolumeAvailableCapacityForImportantUsageKey,
            NSURLVolumeTotalCapacityKey,
            NSURLVolumeIsRemovableKey,
            NSURLVolumeIsEjectableKey,
        ])
    };
    let values = url.resourceValuesForKeys_error(&keys).ok()?;
    let number = |key: &NSString| -> Option<Retained<NSNumber>> {
        values.objectForKey(key).and_then(|v: Retained<AnyObject>| v.downcast::<NSNumber>().ok())
    };
    unsafe {
        let total = number(NSURLVolumeTotalCapacityKey)?.longLongValue();
        let available_with_purgeable = number(NSURLVolumeAvailableCapacityKey)?.longLongValue();
        let real_available = number(NSURLVolumeAvailableCapacityForImportantUsageKey)?.longLongValue();
        // Disk images often give 0 for the "important usage" capacity.
        let finder_total_available = if real_available > 0 { real_available } else { available_with_purgeable };
        let real_available_space = available_with_purgeable;
        let purgeable_space = (finder_total_available - real_available_space).max(0);
        let used_space = total - finder_total_available;
        let volume_name = values
            .objectForKey(NSURLVolumeNameKey)
            .and_then(|v| v.downcast::<NSString>().ok())
            .map(|s| s.to_string());
        let name = display_name
            .map(String::from)
            .or(volume_name)
            .unwrap_or_else(|| path.rsplit('/').next().unwrap_or(path).to_string());
        let flag = |key: &NSString| number(key).is_some_and(|n| n.boolValue());
        let is_external = flag(NSURLVolumeIsRemovableKey) || flag(NSURLVolumeIsEjectableKey);
        let text = crate::ui_apps::format_bytes;
        Some(Volume {
            name,
            path: path.to_string(),
            total_space: total,
            used_space,
            real_available_space,
            purgeable_space,
            is_external,
            total_text: text(total),
            used_text: text(used_space),
            available_text: text(real_available_space),
            purgeable_text: text(purgeable_space),
        })
    }
}

/// The volume is one the Finder shows. A volume mounted with `nobrowse` is not: macOS mounts
/// some of its own that way under /Volumes (seen on a Mac: Recovery), and offering to eject
/// them here would be a trap. A volume that does not say is shown, as before.
fn is_browsable(path: &str) -> bool {
    let url = NSURL::fileURLWithPath(&NSString::from_str(path));
    let keys = unsafe { NSArray::from_slice(&[NSURLVolumeIsBrowsableKey]) };
    let Ok(values) = url.resourceValuesForKeys_error(&keys) else { return true };
    let browsable = unsafe { values.objectForKey(NSURLVolumeIsBrowsableKey) };
    browsable.and_then(|v: Retained<AnyObject>| v.downcast::<NSNumber>().ok()).is_none_or(|n| n.boolValue())
}

fn is_time_machine_volume(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or_default().to_lowercase();
    std::path::Path::new(&format!("{path}/Backups.backupdb")).exists()
        || std::path::Path::new(&format!("{path}/.com.apple.timemachine")).exists()
        || name.contains("timemachine")
        || name.contains("time machine")
        || name.contains("time_machine")
}

/// The start-up disk, then the volumes of /Volumes (not hidden ones, not those the Finder
/// hides, not the start-up disk again, not Time Machine backups).
#[tauri::command]
pub async fn volumes() -> Vec<Volume> {
    let mut found: Vec<Volume> = volume("/", None).into_iter().collect();
    // In the order of the folder, as `contentsOfDirectory` gave them to the Swift app.
    let names: Vec<String> = std::fs::read_dir("/Volumes")
        .map(|d| d.flatten().filter_map(|e| e.file_name().into_string().ok()).collect())
        .unwrap_or_default();
    for name in names.iter().filter(|n| !n.starts_with('.')) {
        let path = format!("/Volumes/{name}");
        let resolved = std::fs::canonicalize(&path).map(|p| p.to_string_lossy().into_owned()).unwrap_or(path);
        if resolved == "/" || is_time_machine_volume(&resolved) || !is_browsable(&resolved) {
            continue;
        }
        if let Some(v) = volume(&resolved, Some(name)) {
            found.push(v);
        }
    }
    found
}

/// Unmounts and ejects an external volume.
#[tauri::command]
pub fn eject_volume(path: String) -> bool {
    use objc2::msg_send;
    use objc2_app_kit::NSWorkspace;
    let workspace = NSWorkspace::sharedWorkspace();
    let path = NSString::from_str(&path);
    unsafe { msg_send![&*workspace, unmountAndEjectDeviceAtPath: &*path] }
}

/// Opens System Settings > General > Storage (the volume name is a link to it).
#[tauri::command]
pub fn open_storage_settings() {
    let _ = std::process::Command::new("/usr/bin/open").arg("x-apple.systempreferences:com.apple.settings.Storage").status();
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserProfile {
    pub first_name: Option<String>,
    pub has_photo: bool,
}

/// The local account's record: `RealName` and `JPEGPhoto`, as dscl prints them (the photo as
/// hexadecimal bytes).
fn account_record() -> Option<String> {
    let user = std::env::var("USER").ok()?;
    let output = std::process::Command::new("/usr/bin/dscl")
        .args([".", "-read", &format!("/Users/{user}"), "RealName", "JPEGPhoto"])
        .output()
        .ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The values of one attribute of a dscl record (on the same line or on the lines below).
fn attribute(record: &str, name: &str) -> Option<String> {
    let mut lines = record.lines();
    let prefix = format!("{name}:");
    while let Some(line) = lines.next() {
        if let Some(rest) = line.strip_prefix(&prefix) {
            if !rest.trim().is_empty() {
                return Some(rest.trim().to_string());
            }
            let mut value = String::new();
            for next in lines.by_ref() {
                if !next.starts_with(' ') {
                    break;
                }
                value.push_str(next.trim());
                value.push(' ');
            }
            return Some(value.trim().to_string());
        }
    }
    None
}

/// The photo of the account, as JPEG bytes.
pub fn profile_photo() -> Option<Vec<u8>> {
    let hex: String = attribute(&account_record()?, "JPEGPhoto")?.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()).collect()
}

#[tauri::command]
pub async fn user_profile() -> UserProfile {
    let record = account_record().unwrap_or_default();
    let first_name = attribute(&record, "RealName").and_then(|n| n.split(' ').next().map(String::from)).filter(|n| !n.is_empty());
    UserProfile { first_name, has_photo: attribute(&record, "JPEGPhoto").is_some_and(|p| !p.is_empty()) }
}

#[cfg(test)]
mod tests {
    use super::attribute;

    #[test]
    fn dscl_attributes() {
        let record = "JPEGPhoto:\n ffd8ffe0 00104a46\n 4946\nRealName:\n Ann Example\n";
        assert_eq!(attribute(record, "RealName").as_deref(), Some("Ann Example"));
        assert_eq!(attribute(record, "JPEGPhoto").as_deref(), Some("ffd8ffe0 00104a46 4946"));
        assert_eq!(attribute("RealName: Ann\n", "RealName").as_deref(), Some("Ann"));
        assert_eq!(attribute("RealName: Ann\n", "JPEGPhoto"), None);
    }
}

// MARK: - Apps on a disk image (`handleAppOnDiskImage` of AppProtectionAlerts.swift)

/// The mounted disk image an app was opened from.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppDiskImage {
    image_path: String,
    /// What `diskutil eject` is given: the whole disk of the image, else the mount point.
    eject_target: String,
    mount_points: Vec<String>,
}

fn image_of(path: &str) -> Option<AppDiskImage> {
    let resolved = std::fs::canonicalize(path).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| path.to_string());
    let images = pware_mac::mounted_disk_images();
    let (image, mount_point) = pware_core::disk_images::disk_image_containing(&resolved, &images)?;
    if !std::path::Path::new(&image.image_path).exists() {
        return None;
    }
    Some(AppDiskImage {
        image_path: image.image_path.clone(),
        eject_target: image.whole_disk.clone().unwrap_or(mount_point),
        mount_points: image.mount_points.clone(),
    })
}

/// An app sent to the files view that lies on a mounted disk image: it is not installed.
#[tauri::command]
pub async fn app_disk_image(path: String) -> Option<AppDiskImage> {
    tauri::async_runtime::spawn_blocking(move || image_of(&path)).await.ok().flatten()
}

/// What "Move Image to Trash" did.
#[derive(Debug, Clone, serde::Serialize)]
pub struct DiskImageRemoval {
    ejected: bool,
    trashed: bool,
}

/// "Move Image to Trash" (`removeDiskImage`): the image ejected (`diskutil eject`, every volume
/// of it), then its file moved to the Trash, undone like any removal. Only an image mounted
/// now, and only from the app on it: the window names the app, not what to eject.
#[tauri::command]
pub async fn remove_disk_image(app: tauri::AppHandle, app_path: String) -> DiskImageRemoval {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(image) = image_of(&app_path) else {
            return DiskImageRemoval { ejected: false, trashed: false };
        };
        let output = std::process::Command::new("/usr/sbin/diskutil").args(["eject", &image.eject_target]).stdout(std::process::Stdio::null()).output();
        let ejected = match output {
            Ok(output) if output.status.success() => true,
            Ok(output) => {
                pware_helper::log(&format!("diskutil eject {} failed: {}", image.eject_target, String::from_utf8_lossy(&output.stderr)));
                false
            }
            Err(error) => {
                pware_helper::log(&format!("diskutil eject {} could not run: {error}", image.eject_target));
                false
            }
        };
        if !ejected {
            return DiskImageRemoval { ejected, trashed: false };
        }
        let name = std::path::Path::new(&image.image_path).file_stem().map(|s| s.to_string_lossy().into_owned());
        let done = crate::removal::remove(std::slice::from_ref(&image.image_path), name.as_deref(), &[], false);
        crate::ui_history::removed(&app, &done);
        let trashed = done.error.is_none() && !done.moved.is_empty();
        if trashed {
            pware_helper::log(&format!("Disk image ejected and moved to the Trash: {}", image.image_path));
        }
        DiskImageRemoval { ejected, trashed }
    })
    .await
    .unwrap_or(DiskImageRemoval { ejected: false, trashed: false })
}
