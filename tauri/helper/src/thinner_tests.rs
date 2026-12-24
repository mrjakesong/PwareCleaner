//! Port of Tests/unit/LipoTests and of the thinning part of Tests/unit/HelperTests.

use super::*;
use crate::test_support::*;

fn write_bytes(path: &str, bytes: &[u8]) {
    std::fs::write(path, bytes).unwrap();
}

fn read(path: &str) -> Vec<u8> {
    std::fs::read(path).unwrap()
}

#[test]
fn one_binary() {
    let root = scratch("lipo");
    let good = format!("{root}/good");
    write_bytes(&good, &standard_fat_binary());
    assert!(thin_file(&good), "a universal binary is thinned");
    assert_eq!(read(&good), native_slice(), "it holds exactly the native slice");

    let thin = format!("{root}/thin");
    write_bytes(&thin, &native_slice());
    assert!(!thin_file(&thin) && read(&thin) == native_slice(), "a thin binary is not touched");

    let (target, link) = (format!("{root}/outside-target"), format!("{root}/link"));
    write_bytes(&target, &standard_fat_binary());
    std::os::unix::fs::symlink(&target, &link).unwrap();
    assert!(!thin_file(&link) && read(&target) == standard_fat_binary(), "a symbolic link is refused");

    let native = NATIVE_CPU_TYPE;
    let slices = [(other_cpu_type(), other_slice()), (native, native_slice())];
    let java = {
        let mut b = 0xcafe_babe_u32.to_be_bytes().to_vec();
        b.extend(52u32.to_be_bytes());
        b.extend([0u8; 64]);
        b
    };
    let cases = [
        ("slice size beyond the end of the file", fake_fat_binary(&slices, None, Some(10_000))),
        ("slice offset beyond the end of the file", fake_fat_binary(&slices, Some(50_000), None)),
        ("offset + size overflowing 32 bits", fake_fat_binary(&slices, Some(0xFFFF_FFF0), Some(0x40))),
        ("slice overlapping the header", fake_fat_binary(&slices, Some(4), None)),
        ("no slice for this Mac", fake_fat_binary(&[(other_cpu_type(), other_slice())], None, None)),
        ("a slice that is not Mach-O", fake_fat_binary(&[(other_cpu_type(), other_slice()), (native, vec![0x11; 64])], None, None)),
        ("a Java class file", java),
        ("an empty file", Vec::new()),
    ];
    for (index, (label, bytes)) in cases.iter().enumerate() {
        let path = format!("{root}/malformed-{index}");
        write_bytes(&path, bytes);
        assert!(!thin_file(&path), "refused: {label}");
        assert_eq!(&read(&path), bytes, "file unchanged: {label}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn bundles() {
    let root = scratch("bundle");
    let outside = format!("{root}/outside");
    let app = format!("{root}/Fake.app");
    for dir in ["Contents/MacOS", "Contents/Frameworks", "Contents/Resources"] {
        std::fs::create_dir_all(format!("{app}/{dir}")).unwrap();
    }
    std::fs::create_dir_all(format!("{outside}/dir")).unwrap();
    let fat = standard_fat_binary();
    write_bytes(&format!("{app}/Contents/MacOS/tool"), &fat);
    write_bytes(&format!("{app}/Contents/Frameworks/lib.dylib"), &fat);
    write_bytes(&format!("{app}/Contents/Frameworks/.hidden"), &fat);
    write(&format!("{app}/Contents/Resources/readme.txt"), "plain text");
    // Ways out of the bundle that must not be taken as root:
    write_bytes(&format!("{outside}/linked-tool"), &fat);
    std::os::unix::fs::symlink(format!("{outside}/linked-tool"), format!("{app}/Contents/MacOS/symlinked")).unwrap();
    write_bytes(&format!("{outside}/hardlinked-tool"), &fat);
    std::fs::hard_link(format!("{outside}/hardlinked-tool"), format!("{app}/Contents/MacOS/hardlinked")).unwrap();
    write_bytes(&format!("{outside}/dir/tool"), &fat);
    std::os::unix::fs::symlink(format!("{outside}/dir"), format!("{app}/Contents/PlugIns")).unwrap();

    let prefix = format!("{root}/");
    let policy = move |p: &str| -> Option<String> {
        (!(p.ends_with(".app") && p.starts_with(&prefix))).then(|| "not an app of the scratch folder".into())
    };

    let result = thin_bundle(&app, &policy, true).unwrap();
    assert_eq!(result.thinned, 2, "the two universal binaries of the bundle are thinned");
    assert_eq!(read(&format!("{app}/Contents/MacOS/tool")), native_slice());
    assert_eq!(read(&format!("{app}/Contents/Frameworks/lib.dylib")), native_slice());
    assert_eq!(read(&format!("{app}/Contents/Frameworks/.hidden")), fat, "hidden entries are skipped");
    assert_eq!(std::fs::read_to_string(format!("{app}/Contents/Resources/readme.txt")).unwrap(), "plain text");
    assert_eq!(read(&format!("{outside}/linked-tool")), fat, "a file behind a symbolic link is untouched");
    assert_eq!(read(&format!("{outside}/hardlinked-tool")), fat, "a file with a second hard link is untouched");
    assert_eq!(read(&format!("{outside}/dir/tool")), fat, "a folder behind a symbolic link is not entered");
    assert!(result.pre > result.post && result.post > 0, "smaller once thinned ({} -> {})", result.pre, result.post);
    // Measured without following the links: the files of `outside` are not counted.
    let inside = |n: usize| (n * fat.len()) as u64;
    assert_eq!(result.pre, inside(3) + "plain text".len() as u64 + fat.len() as u64, "tool, lib, .hidden, readme, hardlinked");

    write_bytes(&format!("{app}/Contents/MacOS/tool"), &fat);
    std::os::unix::fs::symlink(&app, format!("{root}/Link.app")).unwrap();
    assert!(thin_bundle(&format!("{root}/Link.app"), &policy, true).is_err(), "a bundle path that is a link is refused");
    assert_eq!(read(&format!("{app}/Contents/MacOS/tool")), fat);
    assert!(thin_bundle(&format!("{root}/outside"), &policy, true).is_err(), "a path refused by the policy");
    assert!(thin_bundle(&format!("{root}/./Fake.app"), &policy, true).is_err(), "a path that is not normalized");
    // Reached through a link in its path: accepted as given, refused where it really is.
    std::os::unix::fs::symlink(&root, format!("{outside}/scratch-link")).unwrap();
    let app_real = app.clone();
    let refuse_real = move |p: &str| (p == app_real).then(|| "refused".to_string());
    let error = thin_bundle(&format!("{outside}/scratch-link/Fake.app"), &refuse_real, true).unwrap_err();
    assert!(error.contains("real path"), "{error}");
    assert_eq!(read(&format!("{app}/Contents/MacOS/tool")), fat, "nothing thinned");
    let _ = std::fs::remove_dir_all(&root);
}

/// A universal binary whose table gives each slice a subtype.
fn fat_with_subtypes(slices: &[(u32, u32, Vec<u8>)]) -> Vec<u8> {
    let mut bytes = 0xcafe_babe_u32.to_be_bytes().to_vec();
    bytes.extend((slices.len() as u32).to_be_bytes());
    let mut offset = (8 + 20 * slices.len()) as u32;
    let mut body: Vec<u8> = Vec::new();
    for (cpu, subtype, content) in slices {
        for field in [*cpu, *subtype, offset, content.len() as u32, 0] {
            bytes.extend(field.to_be_bytes());
        }
        body.extend(content);
        offset += content.len() as u32;
    }
    bytes.extend(body);
    bytes
}

#[test]
fn slice_choice_and_savings() {
    let root = scratch("lipo-choice");
    let measure = |path: &str| {
        let c = std::ffi::CString::new(path).unwrap();
        let fd = unsafe { libc::open(c.as_ptr(), libc::O_RDONLY) };
        let saved = savings_of_binary(fd);
        unsafe { libc::close(fd) };
        saved
    };

    // The estimate is what thinning takes off.
    let standard = format!("{root}/standard");
    write_bytes(&standard, &standard_fat_binary());
    let before = read(&standard).len() as u64;
    assert_eq!(measure(&standard), before - native_slice().len() as u64);
    assert!(thin_file(&standard) && read(&standard) == native_slice());
    assert_eq!(measure(&standard), 0, "nothing left to save");

    // Only this Mac's architecture (arm64 and arm64e): nothing to remove, not touched.
    let same = fat_with_subtypes(&[(NATIVE_CPU_TYPE, 0, native_slice()), (NATIVE_CPU_TYPE, 2, other_slice())]);
    let path = format!("{root}/same");
    write_bytes(&path, &same);
    assert_eq!(measure(&path), 0);
    assert!(!thin_file(&path) && read(&path) == same);

    if NATIVE_CPU_TYPE == CPU_TYPE_ARM64 {
        // arm64e listed first: plain arm64 is kept.
        let mixed = fat_with_subtypes(&[(CPU_TYPE_X86_64, 3, fake_slice(0x11, 80)), (CPU_TYPE_ARM64, 2, other_slice()), (CPU_TYPE_ARM64, 0, native_slice())]);
        let path = format!("{root}/mixed");
        write_bytes(&path, &mixed);
        assert!(thin_file(&path) && read(&path) == native_slice());
        // arm64e alone next to Intel: not thinned (it could not run).
        let only_e = fat_with_subtypes(&[(CPU_TYPE_X86_64, 3, fake_slice(0x11, 80)), (CPU_TYPE_ARM64, 2, native_slice())]);
        let path = format!("{root}/only-e");
        write_bytes(&path, &only_e);
        assert_eq!(measure(&path), 0);
        assert!(!thin_file(&path) && read(&path) == only_e);
    }

    // A bundle: the estimate and the size, nothing changed.
    let app = format!("{root}/Some.app");
    std::fs::create_dir_all(format!("{app}/Contents/MacOS")).unwrap();
    write_bytes(&format!("{app}/Contents/MacOS/tool"), &standard_fat_binary());
    write_bytes(&format!("{app}/Contents/Info.plist"), b"plist");
    let (size, saved) = bundle_savings(&app).unwrap();
    assert_eq!(size, standard_fat_binary().len() as u64 + 5);
    assert_eq!(saved, (standard_fat_binary().len() - native_slice().len()) as u64);
    assert_eq!(read(&format!("{app}/Contents/MacOS/tool")), standard_fat_binary());
    let _ = std::fs::remove_dir_all(&root);
}

/// Apple's "Updating Mac Software": signed code rewritten in place can be killed the next time
/// it runs, so a thinned binary is a new file that takes the place of the old one, with its
/// permissions.
#[test]
fn a_thinned_binary_is_a_new_file_with_the_same_permissions() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let root = scratch("lipo-new-file");
    let path = format!("{root}/tool");
    write_bytes(&path, &standard_fat_binary());
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o750)).unwrap();
    let before = std::fs::metadata(&path).unwrap();
    // Held open, as a running program holds its binary: what it reads does not change.
    let held = std::fs::File::open(&path).unwrap();

    assert!(thin_file(&path));
    let after = std::fs::metadata(&path).unwrap();
    assert_ne!(after.ino(), before.ino(), "the binary is replaced, not rewritten");
    assert_eq!(after.permissions().mode() & 0o7777, 0o750);
    assert_eq!((after.uid(), after.gid()), (before.uid(), before.gid()));
    assert_eq!(read(&path), native_slice());
    let mut old = Vec::new();
    std::io::Read::read_to_end(&mut &held, &mut old).unwrap();
    assert_eq!(old, standard_fat_binary(), "the file a program still holds is untouched");
    let names: Vec<String> = std::fs::read_dir(&root).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["tool"], "nothing is left beside it");
    let _ = std::fs::remove_dir_all(&root);
}

/// What an interrupted thinning left behind is removed by the next one; a binary with a
/// second name (a hard link) is refused by the open file itself.
#[test]
fn leftovers_are_removed_and_hard_links_refused() {
    let root = scratch("lipo-leftovers");
    std::fs::create_dir_all(format!("{root}/App.app/Contents/MacOS")).unwrap();
    let binary = format!("{root}/App.app/Contents/MacOS/App");
    let stale = format!("{root}/App.app/Contents/MacOS/.pware-thin-1-0");
    write_bytes(&binary, &standard_fat_binary());
    write_bytes(&stale, b"half");
    let done = thin_bundle(&format!("{root}/App.app"), &|_| None, false).unwrap();
    assert_eq!(done.thinned, 1);
    assert!(!std::path::Path::new(&stale).exists());

    let linked = format!("{root}/linked");
    write_bytes(&linked, &standard_fat_binary());
    std::fs::hard_link(&linked, format!("{root}/other-name")).unwrap();
    assert!(!thin_file(&linked) && read(&linked) == standard_fat_binary());
    let _ = std::fs::remove_dir_all(&root);
}
