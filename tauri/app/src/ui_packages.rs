//! What the Packages page asks for (port of Views/PackageView.swift and of
//! Logic/PKG/PKGManager.swift): the receipts of the packages installed by the macOS Installer,
//! read through PackageKit (private: looked up at run time, as the Swift app checked
//! `PrivateFrameworks.hasPackageKit`), their files, Forget and Uninstall.
//!
//! The files removed are always among those this side lists for the package: the paths the
//! window sends are checked against them.

use pware_core::packages::{self, Disk};

use crate::searches::home;

/// A package, as a row of the page shows it.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageRow {
    pub id: String,
    pub file_name: String,
    pub display_name: String,
    pub version: String,
    /// Seconds since 1970.
    pub install_date: Option<f64>,
    /// The date and time as the Mac writes them (medium date, short time, 12 or 24 hours as set).
    pub install_date_text: String,
    /// As PackageKit gives it (may lack the leading "/").
    pub install_location: String,
    pub install_process_name: String,
    pub groups: Vec<String>,
    pub additional_info: String,
    pub is_secure: bool,
    pub receipt_paths: Vec<String>,
    /// The receipt's .plist (`receiptPath`).
    pub receipt_path: String,
    pub total_size: i64,
    pub file_count: i64,
}

mod pk {
    use objc2::rc::{autoreleasepool, Retained};
    use objc2::runtime::{AnyClass, AnyObject, Bool};
    use objc2::msg_send;
    use objc2_foundation::{NSArray, NSDate, NSDateFormatter, NSDateFormatterStyle, NSEnumerator, NSString};

    use super::PackageRow;

    /// PackageKit, loaded once; false when this macOS has no PKReceipt or PKBOM.
    fn available() -> bool {
        static LOADED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *LOADED.get_or_init(|| unsafe {
            libc::dlopen(c"/System/Library/PrivateFrameworks/PackageKit.framework/PackageKit".as_ptr(), libc::RTLD_LAZY);
            AnyClass::get(c"PKReceipt").is_some() && AnyClass::get(c"PKBOM").is_some()
        })
    }

    fn text(object: Option<Retained<AnyObject>>) -> String {
        object.and_then(|o| o.downcast::<NSString>().ok()).map(|s| s.to_string()).unwrap_or_default()
    }

    fn texts(object: Option<Retained<AnyObject>>) -> Vec<String> {
        let Some(array) = object.and_then(|o| o.downcast::<NSArray>().ok()) else { return Vec::new() };
        array.iter().filter_map(|o| o.downcast::<NSString>().ok()).map(|s| s.to_string()).collect()
    }

    /// The receipts on the start-up volume, all or of one package.
    pub fn receipts(identifier: Option<&str>) -> Vec<Retained<AnyObject>> {
        if !available() {
            return Vec::new();
        }
        let Some(class) = AnyClass::get(c"PKReceipt") else { return Vec::new() };
        let volume = NSString::from_str("/");
        let found: Option<Retained<AnyObject>> = unsafe {
            match identifier {
                Some(id) => msg_send![class, receiptsOnVolumeAtPath: &*volume, matchingPackageIdentifier: &*NSString::from_str(id)],
                None => msg_send![class, receiptsOnVolumeAtPath: &*volume],
            }
        };
        let Some(array) = found.and_then(|o| o.downcast::<NSArray>().ok()) else { return Vec::new() };
        array.iter().collect()
    }

    /// `getPackageInfo`.
    pub fn info(receipt: &AnyObject) -> Option<PackageRow> {
        autoreleasepool(|_| unsafe {
            let id = text(msg_send![receipt, packageIdentifier]);
            if id.is_empty() {
                return None;
            }
            let file_name = text(msg_send![receipt, _packageName]);
            let date: Option<Retained<AnyObject>> = msg_send![receipt, installDate];
            let date = date.and_then(|d| d.downcast::<NSDate>().ok());
            let install_date = date.as_ref().map(|d| d.timeIntervalSince1970());
            let install_date_text = date.map(|d| date_text(&d)).unwrap_or_default();
            let location = text(msg_send![receipt, installPrefixPath]);
            let secure: Bool = msg_send![receipt, _isSecure];
            let receipt_paths = texts(msg_send![receipt, receiptStoragePaths]);
            let receipt_path = receipt_paths.iter().find(|p| p.ends_with(".plist")).cloned().unwrap_or_else(|| format!("/var/db/receipts/{id}.plist"));
            let (total_size, file_count) = receipt_paths.iter().find(|p| p.ends_with(".bom")).and_then(|bom| bom_counts(bom)).unwrap_or((0, 0));
            Some(PackageRow {
                display_name: pware_core::packages::display_name(&file_name, &id),
                version: text(msg_send![receipt, packageVersion]),
                install_location: if location.is_empty() { "/".into() } else { location },
                install_process_name: text(msg_send![receipt, installProcessName]),
                groups: texts(msg_send![receipt, packageGroups]),
                additional_info: text(msg_send![receipt, additionalInfo]),
                is_secure: secure.as_bool(),
                receipt_paths,
                receipt_path,
                total_size,
                file_count,
                install_date,
                install_date_text,
                file_name,
                id,
            })
        })
    }

    /// `formatInstallDate`: medium date, short time.
    fn date_text(date: &NSDate) -> String {
        let formatter = NSDateFormatter::new();
        formatter.setDateStyle(NSDateFormatterStyle::MediumStyle);
        formatter.setTimeStyle(NSDateFormatterStyle::ShortStyle);
        formatter.stringFromDate(date).to_string()
    }

    /// Size and number of files of a BOM (`getBOMInfo`).
    fn bom_counts(path: &str) -> Option<(i64, i64)> {
        let class = AnyClass::get(c"PKBOM")?;
        unsafe {
            let allocated: objc2::rc::Allocated<AnyObject> = msg_send![class, alloc];
            let bom: Option<Retained<AnyObject>> = msg_send![allocated, initWithBOMPath: &*NSString::from_str(path)];
            let bom = bom?;
            let size: u64 = msg_send![&*bom, totalSize];
            let count: u64 = msg_send![&*bom, fileCount];
            Some((size as i64, count as i64))
        }
    }

    /// The entries of the package's BOM (`_directoryEnumerator`), relative to its install location.
    pub fn entries(receipt: &AnyObject) -> Vec<String> {
        autoreleasepool(|_| unsafe {
            let enumerator: Option<Retained<AnyObject>> = msg_send![receipt, _directoryEnumerator];
            let Some(enumerator) = enumerator.and_then(|e| e.downcast::<NSEnumerator>().ok()) else { return Vec::new() };
            let mut entries = Vec::new();
            while let Some(item) = enumerator.nextObject() {
                if let Ok(path) = item.downcast::<NSString>() {
                    entries.push(path.to_string());
                }
            }
            entries
        })
    }
}

/// The packages of other vendors than Apple, as the page lists them.
/// What the files of an installed package weigh (its BOM), 0 when it is not installed.
pub fn package_total_size(id: &str) -> i64 {
    pk::receipts(Some(id)).iter().filter_map(|r| pk::info(r)).map(|p| p.total_size).max().unwrap_or(0)
}

#[tauri::command]
pub async fn list_packages() -> Result<Vec<PackageRow>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let rows: Vec<PackageRow> = pk::receipts(None).iter().filter_map(|r| pk::info(r)).filter(|p| !p.id.starts_with("com.apple.")).collect();
        pware_helper::log(&format!("Packages: {} packages loaded", rows.len()));
        rows
    })
    .await
    .map_err(|e| e.to_string())
}

/// The package and its BOM files (absolute, app insides left out).
fn package(id: &str) -> Option<(PackageRow, Vec<String>)> {
    let receipt = pk::receipts(Some(id)).into_iter().next()?;
    let row = pk::info(&receipt)?;
    let files = packages::without_app_insides(&packages::absolute_files(&pk::entries(&receipt), &packages::install_location_path(&row.install_location)));
    Some((row, files))
}

/// The items of a package still on the disk that can be removed.
fn removable(row: &PackageRow, files: &[String]) -> Vec<String> {
    // The link itself: a broken link the package installed is still its file (the Swift app
    // followed links, so an uninstall left them behind).
    let exists = |p: &str| std::fs::symlink_metadata(p).is_ok();
    let folder_names = |p: &str| -> Option<Vec<String>> {
        let metadata = std::fs::symlink_metadata(p).ok()?;
        metadata.is_dir().then(|| std::fs::read_dir(p).map(|d| d.flatten().filter_map(|e| e.file_name().into_string().ok()).collect()).unwrap_or_default())
    };
    packages::removable_items(files, &row.install_location, &Disk { exists: &exists, folder_names: &folder_names })
}

/// The files of a package that are still there (the "Bill of Materials" of a row, and the
/// list of the Uninstall sheet).
#[tauri::command]
pub async fn package_files(id: String) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (row, files) = package(&id).ok_or("package not found")?;
        Ok(removable(&row, &files))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageRemoval {
    /// Forget refused: the app the package installed is still there (name, path).
    app_still_exists: Option<(String, String)>,
    /// The receipts are gone: the package leaves the list.
    forgotten: bool,
    /// Items of the package that left their place.
    gone: Vec<String>,
    error: Option<String>,
}

fn move_to_trash(app: &tauri::AppHandle, items: &[String], name: &str) -> Option<String> {
    if items.is_empty() {
        return None;
    }
    let done = crate::removal::remove(items, Some(name), &[], false);
    crate::ui_history::removed(app, &done);
    if let Some(error) = &done.error {
        pware_helper::log(&format!("Packages: {error}"));
    }
    done.error
}

fn receipts_gone(row: &PackageRow) -> bool {
    row.receipt_paths.iter().all(|p| std::fs::symlink_metadata(packages::receipt_path(p)).is_err())
}

/// Forget: the package's receipts to the Trash, its files left where they are. Refused while
/// the app it installed is still in /Applications, /System/Applications or ~/Applications.
#[tauri::command]
pub async fn forget_package(app: tauri::AppHandle, id: String) -> Result<PackageRemoval, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (row, files) = package(&id).ok_or("package not found")?;
        if let Some((bundle, own_place)) = packages::app_bundle(&files) {
            let places = [own_place, format!("/Applications/{bundle}"), format!("/System/Applications/{bundle}"), format!("{}/Applications/{bundle}", home())];
            if let Some(place) = places.into_iter().find(|p| std::path::Path::new(p).exists()) {
                return Ok(PackageRemoval { app_still_exists: Some((bundle, place)), forgotten: false, gone: Vec::new(), error: None });
            }
        }
        let receipts: Vec<String> = row.receipt_paths.iter().map(|p| packages::receipt_path(p)).collect();
        if receipts.is_empty() {
            return Ok(PackageRemoval { app_still_exists: None, forgotten: false, gone: Vec::new(), error: Some("no receipt".into()) });
        }
        // The Swift app named the Trash folder after `packageName`, which was always empty ("PKG-").
        let error = move_to_trash(&app, &receipts, &format!("PKG-{}", row.id));
        Ok(PackageRemoval { app_still_exists: None, forgotten: receipts_gone(&row), gone: Vec::new(), error })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Removes files of a package (a row's Remove and Remove All, or the Uninstall sheet, which
/// also forgets the package). Only files this side lists for the package are moved.
#[tauri::command]
pub async fn remove_package_files(app: tauri::AppHandle, id: String, files: Vec<String>, uninstall: bool) -> Result<PackageRemoval, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (row, bom) = package(&id).ok_or("package not found")?;
        let allowed = removable(&row, &bom);
        let items: Vec<String> = files.into_iter().filter(|f| allowed.contains(f)).collect();
        let mut moved = items.clone();
        let name = if uninstall {
            moved.extend(row.receipt_paths.iter().map(|p| packages::receipt_path(p)));
            format!("Package - {}", row.display_name)
        } else {
            format!("PKG-{}", row.id)
        };
        let error = move_to_trash(&app, &moved, &name);
        let gone = items.into_iter().filter(|f| std::fs::symlink_metadata(f).is_err()).collect();
        Ok(PackageRemoval { app_still_exists: None, forgotten: uninstall && receipts_gone(&row), gone, error })
    })
    .await
    .map_err(|e| e.to_string())?
}
