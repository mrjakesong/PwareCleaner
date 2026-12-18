//! What only macOS can tell PwareCleaner: Spotlight metadata and queries, code signatures,
//! the Finder's names, LaunchServices, mounted disk images and the user's Darwin folders.
//! The rules that use them are in `pware-core`.

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
pub use mac::*;

use pware_core::disk_images::{parse_mounted_disk_images, MountedDiskImage};

/// The disk images the user mounted (`hdiutil info -plist`). None when hdiutil fails.
pub fn mounted_disk_images() -> Vec<MountedDiskImage> {
    let Ok(output) = std::process::Command::new("/usr/bin/hdiutil")
        .args(["info", "-plist"])
        .stderr(std::process::Stdio::null())
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    parse_mounted_disk_images(&output.stdout)
}
