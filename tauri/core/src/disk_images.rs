//! Mounted disk images, from the output of `hdiutil info -plist` (port of
//! PwareCleaner/Logic/DiskImages.swift; running hdiutil is left to the macOS layer).

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MountedDiskImage {
    pub image_path: String,
    pub mount_points: Vec<String>,
    /// `/dev/diskN` of the image, when hdiutil lists it.
    pub whole_disk: Option<String>,
}

/// The images the user mounted: those of macOS itself (under /System) and those without a
/// volume are left out. An unreadable output gives none.
pub fn parse_mounted_disk_images(hdiutil_info_plist: &[u8]) -> Vec<MountedDiskImage> {
    let Ok(plist::Value::Dictionary(root)) = plist::Value::from_reader(std::io::Cursor::new(hdiutil_info_plist)) else {
        return Vec::new();
    };
    let Some(images) = root.get("images").and_then(plist::Value::as_array) else { return Vec::new() };
    images
        .iter()
        .filter_map(|image| {
            let image = image.as_dictionary()?;
            let image_path = image.get("image-path")?.as_string()?;
            if image_path.is_empty() || image_path == "/System" || image_path.starts_with("/System/") {
                return None;
            }
            let entities: Vec<&plist::Dictionary> = image
                .get("system-entities")
                .and_then(plist::Value::as_array)
                .map(|a| a.iter().filter_map(plist::Value::as_dictionary).collect())
                .unwrap_or_default();
            let text = |e: &plist::Dictionary, key: &str| e.get(key).and_then(plist::Value::as_string).map(String::from);
            let mount_points: Vec<String> =
                entities.iter().filter_map(|e| text(e, "mount-point")).filter(|m| !m.is_empty()).collect();
            if mount_points.is_empty() {
                return None;
            }
            let whole_disk = entities.iter().filter_map(|e| text(e, "dev-entry")).find(|d| is_whole_disk(d));
            Some(MountedDiskImage { image_path: image_path.to_string(), mount_points, whole_disk })
        })
        .collect()
}

/// Only `/dev/diskN` is a whole disk (`/dev/diskNsM` is a volume of it).
pub fn is_whole_disk(dev_entry: &str) -> bool {
    dev_entry.strip_prefix("/dev/disk").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The image, and its mount point, that `path` lies on; with nested mounts the deepest one.
pub fn disk_image_containing<'a>(path: &str, images: &'a [MountedDiskImage]) -> Option<(&'a MountedDiskImage, String)> {
    let mut best: Option<(&MountedDiskImage, String)> = None;
    for image in images {
        for mount_point in &image.mount_points {
            let root = mount_point.strip_suffix('/').unwrap_or(mount_point);
            if root.is_empty() || !(path == root || path.starts_with(&format!("{root}/"))) {
                continue;
            }
            if best.as_ref().is_none_or(|(_, b)| root.chars().count() > b.chars().count()) {
                best = Some((image, root.to_string()));
            }
        }
    }
    best
}

/// True when `path` lies on one of the volumes of `image`.
pub fn is_on_volumes(path: &str, image: &MountedDiskImage) -> bool {
    disk_image_containing(path, std::slice::from_ref(image)).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use plist::{Dictionary, Value};

    fn entity(pairs: &[(&str, &str)]) -> Value {
        Value::Dictionary(pairs.iter().map(|(k, v)| (k.to_string(), Value::String(v.to_string()))).collect::<Dictionary>())
    }

    fn image(path: &str, entities: Vec<Value>) -> Value {
        let mut d = Dictionary::new();
        d.insert("image-path".into(), Value::String(path.into()));
        d.insert("system-entities".into(), Value::Array(entities));
        Value::Dictionary(d)
    }

    fn plist_of(images: Vec<Value>) -> Vec<u8> {
        let mut root = Dictionary::new();
        root.insert("framework".into(), Value::String("999".into()));
        root.insert("images".into(), Value::Array(images));
        let mut out = Vec::new();
        Value::Dictionary(root).to_writer_xml(&mut out).unwrap();
        out
    }

    fn sample() -> Vec<u8> {
        plist_of(vec![
            image(
                "/Users/me/Downloads/Foo 1.2.dmg",
                vec![
                    entity(&[("dev-entry", "/dev/disk20"), ("content-hint", "GUID_partition_scheme")]),
                    entity(&[("dev-entry", "/dev/disk20s1"), ("mount-point", "/Volumes/Foo")]),
                ],
            ),
            image("/Users/me/Downloads/FooBar.dmg", vec![entity(&[("dev-entry", "/dev/disk21s1"), ("mount-point", "/Volumes/Foo Bar")])]),
            image(
                "/System/Library/AssetsV2/com_apple_MobileAsset_MetalToolchain/x/022-22476-056.dmg",
                vec![entity(&[
                    ("dev-entry", "/dev/disk8s1"),
                    ("mount-point", "/private/var/run/com.apple.security.cryptexd/mnt/com.apple.MobileAsset.MetalToolchain"),
                ])],
            ),
            image("/Users/me/raw.img", vec![entity(&[("dev-entry", "/dev/disk22")])]),
        ])
    }

    // The checks of DiskImagesTests.
    #[test]
    fn mounted_images_are_read() {
        let images = parse_mounted_disk_images(&sample());
        assert_eq!(images.len(), 2, "system and unmounted images left out");
        assert_eq!(
            images[0],
            MountedDiskImage {
                image_path: "/Users/me/Downloads/Foo 1.2.dmg".into(),
                mount_points: vec!["/Volumes/Foo".into()],
                whole_disk: Some("/dev/disk20".into()),
            }
        );
        assert_eq!(images[1].whole_disk, None);
        assert!(is_whole_disk("/dev/disk14") && !is_whole_disk("/dev/disk14s1") && !is_whole_disk("/dev/disk") && !is_whole_disk("disk14"));

        let (found, mount) = disk_image_containing("/Volumes/Foo/Foo.app", &images).unwrap();
        assert_eq!((found.image_path.as_str(), mount.as_str()), ("/Users/me/Downloads/Foo 1.2.dmg", "/Volumes/Foo"));
        assert_eq!(disk_image_containing("/Volumes/Foo Bar/Bar.app", &images).unwrap().0.image_path, "/Users/me/Downloads/FooBar.dmg");
        assert!(disk_image_containing("/Volumes/FooOther/App.app", &images).is_none());
        assert!(disk_image_containing("/Applications/Foo.app", &images).is_none());
        assert!(disk_image_containing(
            "/private/var/run/com.apple.security.cryptexd/mnt/com.apple.MobileAsset.MetalToolchain/x.app",
            &images
        )
        .is_none());
    }

    #[test]
    fn nested_mounts_and_ejected_images() {
        let nested = [
            MountedDiskImage { image_path: "/a.dmg".into(), mount_points: vec!["/Volumes/A".into()], whole_disk: None },
            MountedDiskImage { image_path: "/b.dmg".into(), mount_points: vec!["/Volumes/A/Inner/".into()], whole_disk: None },
        ];
        assert_eq!(disk_image_containing("/Volumes/A/Inner/App.app", &nested).unwrap().0.image_path, "/b.dmg");

        let ejected = MountedDiskImage {
            image_path: "/Users/me/Downloads/Foo 1.2.dmg".into(),
            mount_points: vec!["/Volumes/Foo".into(), "/Volumes/Foo Extras/".into()],
            whole_disk: None,
        };
        assert!(is_on_volumes("/Volumes/Foo/Foo.app", &ejected) && is_on_volumes("/Volumes/Foo Extras/Tool.app", &ejected));
        assert!(!is_on_volumes("/Volumes/FooOther/App.app", &ejected) && !is_on_volumes("/Applications/Foo.app", &ejected) && !is_on_volumes("", &ejected));
    }

    #[test]
    fn unreadable_or_empty_output() {
        assert!(parse_mounted_disk_images(b"not a plist").is_empty());
        assert!(parse_mounted_disk_images(&plist_of(vec![])).is_empty());
    }
}
