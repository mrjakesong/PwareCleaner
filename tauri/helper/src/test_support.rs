//! Fixtures shared by the tests (port of Tests/unit/Support/TestSupport.swift).

use crate::thinner::{CPU_TYPE_ARM64, CPU_TYPE_X86_64, NATIVE_CPU_TYPE};

/// A folder of a test, removed when the test ends, failed or not. What stayed held items named
/// after the app, which its own search then found on the Mac where the tests run.
pub struct Scratch(String);

impl std::ops::Deref for Scratch {
    type Target = String;
    fn deref(&self) -> &String {
        &self.0
    }
}

impl std::fmt::Display for Scratch {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A new empty folder under the system temporary directory, by its real path (on macOS the
/// temporary directory is reached through the /var symbolic link).
pub fn scratch(label: &str) -> Scratch {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let base = std::env::temp_dir()
        .join(format!("pware-helper-tests-{label}-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    Scratch(std::fs::canonicalize(&base).unwrap().to_str().unwrap().to_string())
}

pub fn other_cpu_type() -> u32 {
    if NATIVE_CPU_TYPE == CPU_TYPE_ARM64 {
        CPU_TYPE_X86_64
    } else {
        CPU_TYPE_ARM64
    }
}

/// Content of a fake 64-bit Mach-O slice: the magic, then `length - 4` copies of `filler`.
pub fn fake_slice(filler: u8, length: usize) -> Vec<u8> {
    let mut bytes = vec![0xcf, 0xfa, 0xed, 0xfe];
    bytes.resize(length, filler);
    bytes
}

pub fn native_slice() -> Vec<u8> {
    fake_slice(0xAA, 64)
}

pub fn other_slice() -> Vec<u8> {
    fake_slice(0xBB, 96)
}

/// A fake universal binary with one slice per entry, laid out one after the other.
/// `override_offset` / `override_size` replace what the table says about the native slice.
pub fn fake_fat_binary(slices: &[(u32, Vec<u8>)], override_offset: Option<u32>, override_size: Option<u32>) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend(0xcafe_babe_u32.to_be_bytes());
    bytes.extend((slices.len() as u32).to_be_bytes());
    let mut offset = (8 + 20 * slices.len()) as u32;
    let mut body: Vec<u8> = Vec::new();
    for (cpu, content) in slices {
        let native = *cpu == NATIVE_CPU_TYPE;
        bytes.extend(cpu.to_be_bytes());
        bytes.extend(0u32.to_be_bytes());
        bytes.extend((if native { override_offset.unwrap_or(offset) } else { offset }).to_be_bytes());
        let size = content.len() as u32;
        bytes.extend((if native { override_size.unwrap_or(size) } else { size }).to_be_bytes());
        bytes.extend(0u32.to_be_bytes());
        body.extend(content);
        offset += size;
    }
    bytes.extend(body);
    bytes
}

pub fn standard_fat_binary() -> Vec<u8> {
    fake_fat_binary(&[(other_cpu_type(), other_slice()), (NATIVE_CPU_TYPE, native_slice())], None, None)
}

pub fn exists(path: &str) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

pub fn write(path: &str, text: &str) {
    std::fs::write(path, text).unwrap();
}
