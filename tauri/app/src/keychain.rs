//! The administrator password kept for Homebrew in the keychain (port of
//! Logic/KeychainPasswordManager.swift): saved with its expiry beside it, given back only
//! before that time, removed at launch and at quit once its time is over.

use core_foundation::base::{CFType, CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::data::CFData;
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::string::{CFString, CFStringRef};

use crate::ui_settings::PASSWORD_SERVICE;

#[link(name = "Security", kind = "framework")]
extern "C" {
    static kSecClass: CFStringRef;
    static kSecClassGenericPassword: CFStringRef;
    static kSecAttrService: CFStringRef;
    static kSecAttrAccount: CFStringRef;
    static kSecAttrGeneric: CFStringRef;
    static kSecAttrAccessible: CFStringRef;
    static kSecAttrAccessibleWhenUnlocked: CFStringRef;
    static kSecValueData: CFStringRef;
    static kSecReturnData: CFStringRef;
    static kSecReturnAttributes: CFStringRef;
    static kSecMatchLimit: CFStringRef;
    static kSecMatchLimitOne: CFStringRef;
    fn SecItemAdd(attributes: CFDictionaryRef, result: *mut CFTypeRef) -> i32;
    fn SecItemCopyMatching(query: CFDictionaryRef, result: *mut CFTypeRef) -> i32;
    fn SecItemDelete(query: CFDictionaryRef) -> i32;
}

fn key(name: CFStringRef) -> CFString {
    unsafe { CFString::wrap_under_get_rule(name) }
}

fn account() -> String {
    std::env::var("USER").unwrap_or_default()
}

/// The entry of this app and this user, with what else the call needs.
fn query(extra: Vec<(CFString, CFType)>) -> CFDictionary<CFString, CFType> {
    let mut pairs = unsafe {
        vec![
            (key(kSecClass), key(kSecClassGenericPassword).as_CFType()),
            (key(kSecAttrService), CFString::new(PASSWORD_SERVICE).as_CFType()),
            (key(kSecAttrAccount), CFString::new(&account()).as_CFType()),
        ]
    };
    pairs.extend(extra);
    CFDictionary::from_CFType_pairs(&pairs)
}

/// `getCacheTimeout`: Settings › General, 5 minutes unless set.
fn cache_seconds() -> f64 {
    let bytes: Option<Vec<u8>> = crate::prefs::get("settings.general.sudoCacheTimeout").and_then(|v| {
        v.as_array().map(|items| items.iter().filter_map(|b| b.as_u64().map(|b| b as u8)).collect())
    });
    pware_core::brew::password_cache_seconds(bytes.as_deref())
}

fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// `savePassword`: replaces the entry, with its expiry.
pub fn save(password: &str) {
    delete();
    let expiry = format!("{}", now() + cache_seconds());
    let attributes = unsafe {
        query(vec![
            (key(kSecValueData), CFData::from_buffer(password.as_bytes()).as_CFType()),
            (key(kSecAttrGeneric), CFData::from_buffer(expiry.as_bytes()).as_CFType()),
            (key(kSecAttrAccessible), key(kSecAttrAccessibleWhenUnlocked).as_CFType()),
        ])
    };
    unsafe { SecItemAdd(attributes.as_concrete_TypeRef(), std::ptr::null_mut()) };
}

fn attributes(with_password: bool) -> Option<CFDictionary<CFString, CFType>> {
    let mut extra = unsafe {
        vec![
            (key(kSecReturnAttributes), CFBoolean::true_value().as_CFType()),
            (key(kSecMatchLimit), key(kSecMatchLimitOne).as_CFType()),
        ]
    };
    if with_password {
        extra.push((unsafe { key(kSecReturnData) }, CFBoolean::true_value().as_CFType()));
    }
    let request = query(extra);
    let mut result: CFTypeRef = std::ptr::null();
    if unsafe { SecItemCopyMatching(request.as_concrete_TypeRef(), &mut result) } != 0 || result.is_null() {
        return None;
    }
    Some(unsafe { CFDictionary::wrap_under_create_rule(result as CFDictionaryRef) })
}

fn data(dictionary: &CFDictionary<CFString, CFType>, name: CFStringRef) -> Option<Vec<u8>> {
    dictionary.find(key(name)).and_then(|v| v.downcast::<CFData>()).map(|d| d.bytes().to_vec())
}

/// `retrievePassword`: the password while its time lasts; an expired one is removed.
pub fn retrieve() -> Option<String> {
    let found = attributes(true)?;
    if pware_core::brew::password_expired(data(&found, unsafe { kSecAttrGeneric }).as_deref(), now()) {
        delete();
        return None;
    }
    String::from_utf8(data(&found, unsafe { kSecValueData })?).ok()
}

/// `removeExpiredPassword`: looks at the expiry only, never at the password.
pub fn remove_expired() {
    if let Some(found) = attributes(false) {
        if pware_core::brew::password_expired(data(&found, unsafe { kSecAttrGeneric }).as_deref(), now()) {
            delete();
        }
    }
}

/// `invalidateCache`.
pub fn delete() {
    unsafe { SecItemDelete(query(Vec::new()).as_concrete_TypeRef()) };
}
