//! The macOS calls (CoreServices, Security, CoreFoundation).

use std::ffi::{c_void, CStr};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use core_foundation::array::CFArray;
use core_foundation::base::{CFType, CFTypeRef, TCFType};
use core_foundation::date::CFDate;
use core_foundation::dictionary::CFDictionary;
use core_foundation::number::CFNumber;
use core_foundation::string::{CFString, CFStringRef};
use core_foundation::url::{CFURLRef, CFURL};
use core_foundation_sys::base::{kCFAllocatorDefault, Boolean, CFAllocatorRef, CFIndex, CFOptionFlags, OSStatus};
use core_foundation_sys::date::kCFAbsoluteTimeIntervalSince1970;
use core_foundation_sys::error::CFErrorRef;

use pware_core::app_list::{AppSystem, Metadata, Signing};

type MDItemRef = *const c_void;
type MDQueryRef = *const c_void;

#[link(name = "CoreServices", kind = "framework")]
extern "C" {
    fn MDItemCreate(allocator: CFAllocatorRef, path: CFStringRef) -> MDItemRef;
    fn MDItemCopyAttribute(item: MDItemRef, name: CFStringRef) -> CFTypeRef;
    fn MDQueryCreate(allocator: CFAllocatorRef, query: CFStringRef, value_list: CFTypeRef, sorting: CFTypeRef) -> MDQueryRef;
    fn MDQuerySetSearchScope(query: MDQueryRef, scope_directories: CFTypeRef, scope_options: u32);
    fn MDQueryExecute(query: MDQueryRef, option_flags: CFOptionFlags) -> Boolean;
    fn MDQueryGetResultCount(query: MDQueryRef) -> CFIndex;
    fn MDQueryGetResultAtIndex(query: MDQueryRef, index: CFIndex) -> *const c_void;
    static kMDQueryScopeHome: CFStringRef;
    fn LSCopyApplicationURLsForBundleIdentifier(identifier: CFStringRef, error: *mut CFErrorRef) -> CFTypeRef;
}

#[link(name = "Security", kind = "framework")]
extern "C" {
    fn SecStaticCodeCreateWithPath(path: CFURLRef, flags: u32, code: *mut CFTypeRef) -> OSStatus;
    fn SecCodeCopySigningInformation(code: CFTypeRef, flags: u32, information: *mut CFTypeRef) -> OSStatus;
    static kSecCodeInfoTeamIdentifier: CFStringRef;
    static kSecCodeInfoEntitlementsDict: CFStringRef;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFURLCopyResourcePropertyForKey(url: CFURLRef, key: CFStringRef, value: *mut CFTypeRef, error: *mut CFErrorRef) -> Boolean;
    static kCFURLLocalizedNameKey: CFStringRef;
}

const K_SEC_CS_SIGNING_INFORMATION: u32 = 1 << 1;
const K_SEC_CS_REQUIREMENT_INFORMATION: u32 = 1 << 2;
const K_MD_QUERY_SYNCHRONOUS: CFOptionFlags = 1;

/// Takes ownership of a CF object returned by a Create or Copy call.
fn owned(object: CFTypeRef) -> Option<CFType> {
    (!object.is_null()).then(|| unsafe { CFType::wrap_under_create_rule(object) })
}

fn system_time(date: &CFDate) -> SystemTime {
    let seconds = date.abs_time() + unsafe { kCFAbsoluteTimeIntervalSince1970 };
    if seconds >= 0.0 {
        UNIX_EPOCH + Duration::from_secs_f64(seconds)
    } else {
        UNIX_EPOCH - Duration::from_secs_f64(-seconds)
    }
}

fn attribute(item: MDItemRef, name: &'static str) -> Option<CFType> {
    owned(unsafe { MDItemCopyAttribute(item, CFString::from_static_string(name).as_concrete_TypeRef()) })
}

/// Spotlight's attributes of the item at `path`; None when Spotlight has no item there.
pub fn spotlight_metadata(path: &str) -> Option<Metadata> {
    let item = owned(unsafe { MDItemCreate(kCFAllocatorDefault, CFString::new(path).as_concrete_TypeRef()) })?;
    let item = item.as_CFTypeRef();
    let text = |name| attribute(item, name).and_then(|v| v.downcast::<CFString>()).map(|s| s.to_string());
    let date = |name| attribute(item, name).and_then(|v| v.downcast::<CFDate>()).map(|d| system_time(&d));
    Some(Metadata {
        display_name: text("kMDItemDisplayName"),
        bundle_identifier: text("kMDItemCFBundleIdentifier"),
        fs_name: text("kMDItemFSName"),
        logical_size: attribute(item, "kMDItemLogicalSize").and_then(|v| v.downcast::<CFNumber>()).and_then(|n| n.to_i64()),
        creation_date: date("kMDItemFSCreationDate"),
        content_change_date: date("kMDItemFSContentChangeDate"),
        last_used_date: date("kMDItemLastUsedDate"),
        date_added: date("kMDItemDateAdded"),
    })
}

/// The App Store identifier Spotlight keeps for an app bought there (kMDItemAppStoreAdamID).
pub fn app_store_adam_id(path: &str) -> Option<u64> {
    let item = owned(unsafe { MDItemCreate(kCFAllocatorDefault, CFString::new(path).as_concrete_TypeRef()) })?;
    let number = attribute(item.as_CFTypeRef(), "kMDItemAppStoreAdamID")?.downcast::<CFNumber>()?;
    number.to_i64().and_then(|n| u64::try_from(n).ok()).filter(|n| *n > 0)
}

/// The team and the entitlements of the code signature of the bundle at `path`.
pub fn code_signing(path: &str) -> Signing {
    let read = || -> Option<Signing> {
        let url = CFURL::from_path(path, true)?;
        let mut code: CFTypeRef = std::ptr::null();
        if unsafe { SecStaticCodeCreateWithPath(url.as_concrete_TypeRef(), 0, &mut code) } != 0 {
            return None;
        }
        let code = owned(code)?;
        let mut info: CFTypeRef = std::ptr::null();
        let flags = K_SEC_CS_SIGNING_INFORMATION | K_SEC_CS_REQUIREMENT_INFORMATION;
        if unsafe { SecCodeCopySigningInformation(code.as_CFTypeRef(), flags, &mut info) } != 0 {
            return None;
        }
        let info = owned(info)?.downcast::<CFDictionary>()?;
        let info: CFDictionary<CFString, CFType> = unsafe { CFDictionary::wrap_under_get_rule(info.as_concrete_TypeRef()) };
        let team_identifier = info
            .find(unsafe { CFString::wrap_under_get_rule(kSecCodeInfoTeamIdentifier) })
            .and_then(|v| v.downcast::<CFString>())
            .map(|s| s.to_string());
        let entitlements = info
            .find(unsafe { CFString::wrap_under_get_rule(kSecCodeInfoEntitlementsDict) })
            .and_then(|v| {
                let data = core_foundation::propertylist::create_data(
                    v.as_CFTypeRef(),
                    core_foundation_sys::propertylist::kCFPropertyListBinaryFormat_v1_0,
                )
                .ok()?;
                plist::Value::from_reader(std::io::Cursor::new(data.bytes())).ok()?.into_dictionary()
            });
        Some(Signing { team_identifier, entitlements })
    };
    // Off the main thread: see pware_xpc::own_signature.
    std::thread::scope(|s| s.spawn(read).join().ok().flatten()).unwrap_or_default()
}

/// The name the Finder shows for the item at `path`.
pub fn localized_name(path: &str) -> Option<String> {
    let url = CFURL::from_path(path, false)?;
    let mut value: CFTypeRef = std::ptr::null();
    let ok = unsafe {
        CFURLCopyResourcePropertyForKey(url.as_concrete_TypeRef(), kCFURLLocalizedNameKey, &mut value, std::ptr::null_mut())
    };
    if ok == 0 {
        return None;
    }
    owned(value)?.downcast::<CFString>().map(|s| s.to_string())
}

/// The apps of the list, as macOS describes them.
#[derive(Debug, Default, Clone, Copy)]
pub struct MacSystem;

impl AppSystem for MacSystem {
    fn metadata(&self, path: &str) -> Option<Metadata> {
        spotlight_metadata(path)
    }
    fn signing(&self, path: &str) -> Signing {
        code_signing(path)
    }
    fn localized_name(&self, path: &str) -> Option<String> {
        localized_name(path)
    }
    fn size_on_disk(&self, path: &str) -> i64 {
        pware_core::app_list::logical_size(path)
    }
}

/// Every app LaunchServices has a record of, links resolved (deleted apps included: the
/// caller checks that each still exists). `_LSCopyAllApplicationURLs` is not public: it is
/// looked up at run time, and a macOS without it only gives none.
pub fn launch_services_app_paths() -> Vec<String> {
    type CopyAll = unsafe extern "C" fn(*mut CFTypeRef) -> OSStatus;
    unsafe {
        let library = libc::dlopen(c"/System/Library/Frameworks/CoreServices.framework/CoreServices".as_ptr(), libc::RTLD_LAZY);
        if library.is_null() {
            return Vec::new();
        }
        let symbol = libc::dlsym(library, c"_LSCopyAllApplicationURLs".as_ptr());
        let mut result: CFTypeRef = std::ptr::null();
        let status = if symbol.is_null() { -1 } else { std::mem::transmute::<*mut c_void, CopyAll>(symbol)(&mut result) };
        let paths = if status == 0 {
            owned(result)
                .and_then(|array| array.downcast::<CFArray>())
                .map(|array| {
                    let array: CFArray<CFURL> = CFArray::wrap_under_get_rule(array.as_concrete_TypeRef());
                    array
                        .iter()
                        .filter_map(|url| url.to_path())
                        .map(|p| std::fs::canonicalize(&p).unwrap_or(p))
                        .filter_map(|p| p.to_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        libc::dlclose(library);
        paths
    }
}

/// The apps LaunchServices knows under a bundle identifier (`urlsForApplications(withBundleIdentifier:)`),
/// deleted ones included: the caller checks that each still exists.
pub fn app_paths_for_bundle_identifier(identifier: &str) -> Vec<String> {
    let identifier = CFString::new(identifier);
    let result = unsafe { LSCopyApplicationURLsForBundleIdentifier(identifier.as_concrete_TypeRef(), std::ptr::null_mut()) };
    owned(result)
        .and_then(|array| array.downcast::<CFArray>())
        .map(|array| {
            let array: CFArray<CFURL> = unsafe { CFArray::wrap_under_get_rule(array.as_concrete_TypeRef()) };
            array.iter().filter_map(|url| url.to_path()).filter_map(|p| p.to_str().map(String::from)).collect()
        })
        .unwrap_or_default()
}

/// The user's Darwin cache and temporary folders (`getconf DARWIN_USER_CACHE_DIR` and
/// `DARWIN_USER_TEMP_DIR`); empty texts when macOS gives none.
pub fn darwin_user_folders() -> (String, String) {
    let read = |name: libc::c_int| -> String {
        let mut buffer = vec![0u8; libc::PATH_MAX as usize];
        let length = unsafe { libc::confstr(name, buffer.as_mut_ptr().cast(), buffer.len()) };
        if length == 0 || length > buffer.len() {
            return String::new();
        }
        unsafe { CStr::from_ptr(buffer.as_ptr().cast()) }.to_string_lossy().into_owned()
    };
    (read(libc::_CS_DARWIN_USER_CACHE_DIR), read(libc::_CS_DARWIN_USER_TEMP_DIR))
}

/// Paths of the items of the user's home folder that match the Spotlight `query`
/// (see `pware_core::app_files::spotlight_query_text`). The search is given `timeout`, as
/// the Swift app gave it 5 seconds; what it has not found by then is not waited for.
pub fn spotlight_search(query: &str, timeout: Duration) -> Vec<String> {
    let query = query.to_string();
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(run_query(&query));
    });
    receiver.recv_timeout(timeout).unwrap_or_default()
}

fn run_query(query: &str) -> Vec<String> {
    unsafe {
        let Some(md_query) = owned(MDQueryCreate(
            kCFAllocatorDefault,
            CFString::new(query).as_concrete_TypeRef(),
            std::ptr::null(),
            std::ptr::null(),
        )) else {
            return Vec::new();
        };
        let md_query = md_query.as_CFTypeRef();
        let scope = CFArray::from_CFTypes(&[CFString::wrap_under_get_rule(kMDQueryScopeHome)]);
        MDQuerySetSearchScope(md_query, scope.as_CFTypeRef(), 0);
        if MDQueryExecute(md_query, K_MD_QUERY_SYNCHRONOUS) == 0 {
            return Vec::new();
        }
        (0..MDQueryGetResultCount(md_query))
            .filter_map(|i| {
                let item = MDQueryGetResultAtIndex(md_query, i);
                if item.is_null() {
                    return None;
                }
                attribute(item, "kMDItemPath").and_then(|v| v.downcast::<CFString>()).map(|s| s.to_string())
            })
            .collect()
    }
}

/// The account name and the full name of the user running the app.
pub fn user_names() -> Vec<String> {
    unsafe {
        let entry = libc::getpwuid(libc::getuid());
        if entry.is_null() {
            return Vec::new();
        }
        let text = |p: *const libc::c_char| (!p.is_null()).then(|| CStr::from_ptr(p).to_string_lossy().into_owned());
        // The full name is the first field of pw_gecos.
        let full = text((*entry).pw_gecos).map(|g| g.split(',').next().unwrap_or("").to_string());
        [text((*entry).pw_name), full].into_iter().flatten().filter(|n| !n.is_empty()).collect()
    }
}
