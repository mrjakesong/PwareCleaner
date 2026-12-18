//! macOS-only part: libxpc and Security.framework.

use std::ffi::{c_char, c_int, c_void, CStr, CString};

use block2::{Block, RcBlock};
use core_foundation::base::{CFType, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::CFDictionary;
use core_foundation::string::{CFString, CFStringRef};

pub type XpcObject = *mut c_void;
pub type XpcType = *const c_void;

pub const MACH_SERVICE_LISTENER: u64 = 1 << 0;
pub const MACH_SERVICE_PRIVILEGED: u64 = 1 << 1;

#[link(name = "System", kind = "dylib")]
extern "C" {
    static _xpc_type_connection: c_void;
    static _xpc_type_dictionary: c_void;
    static _xpc_type_error: c_void;
    static _xpc_type_array: c_void;
    static _xpc_error_connection_invalid: c_void;
    static _xpc_error_connection_interrupted: c_void;

    fn xpc_connection_create_mach_service(
        name: *const c_char,
        targetq: *mut c_void,
        flags: u64,
    ) -> XpcObject;
    fn xpc_connection_set_event_handler(connection: XpcObject, handler: &Block<dyn Fn(XpcObject)>);
    fn xpc_connection_resume(connection: XpcObject);
    fn xpc_connection_cancel(connection: XpcObject);
    fn xpc_connection_set_peer_code_signing_requirement(
        connection: XpcObject,
        requirement: *const c_char,
    ) -> c_int;
    fn xpc_connection_send_message(connection: XpcObject, message: XpcObject);
    fn xpc_connection_send_message_with_reply_sync(connection: XpcObject, message: XpcObject) -> XpcObject;
    fn xpc_connection_get_euid(connection: XpcObject) -> libc::uid_t;
    fn xpc_connection_get_pid(connection: XpcObject) -> libc::pid_t;

    fn xpc_get_type(object: XpcObject) -> XpcType;
    fn xpc_retain(object: XpcObject) -> XpcObject;
    fn xpc_release(object: XpcObject);

    fn xpc_dictionary_create(keys: *const *const c_char, values: *const XpcObject, count: usize) -> XpcObject;
    fn xpc_dictionary_create_reply(original: XpcObject) -> XpcObject;
    fn xpc_dictionary_get_remote_connection(dictionary: XpcObject) -> XpcObject;
    fn xpc_dictionary_set_string(dictionary: XpcObject, key: *const c_char, value: *const c_char);
    fn xpc_dictionary_get_string(dictionary: XpcObject, key: *const c_char) -> *const c_char;
    fn xpc_dictionary_set_int64(dictionary: XpcObject, key: *const c_char, value: i64);
    fn xpc_dictionary_get_int64(dictionary: XpcObject, key: *const c_char) -> i64;
    fn xpc_dictionary_set_bool(dictionary: XpcObject, key: *const c_char, value: bool);
    fn xpc_dictionary_get_bool(dictionary: XpcObject, key: *const c_char) -> bool;

    fn xpc_dictionary_set_value(dictionary: XpcObject, key: *const c_char, value: XpcObject);
    fn xpc_dictionary_get_value(dictionary: XpcObject, key: *const c_char) -> XpcObject;
    fn xpc_array_create(objects: *const XpcObject, count: usize) -> XpcObject;
    fn xpc_array_set_string(array: XpcObject, index: usize, value: *const c_char);
    fn xpc_array_get_count(array: XpcObject) -> usize;
    fn xpc_array_get_string(array: XpcObject, index: usize) -> *const c_char;

    fn dispatch_main() -> !;
}

#[link(name = "Security", kind = "framework")]
extern "C" {
    static kSecCodeInfoTeamIdentifier: CFStringRef;
    static kSecCodeInfoIdentifier: CFStringRef;
    static kSecCodeInfoEntitlementsDict: CFStringRef;

    fn SecCodeCopySelf(flags: u32, code: *mut *const c_void) -> i32;
    fn SecCodeCopyStaticCode(code: *const c_void, flags: u32, static_code: *mut *const c_void) -> i32;
    fn SecCodeCopySigningInformation(code: *const c_void, flags: u32, information: *mut *const c_void) -> i32;
    fn SecStaticCodeCreateWithPath(path: *const c_void, flags: u32, static_code: *mut *const c_void) -> i32;
    fn SecRequirementCreateWithString(text: CFStringRef, flags: u32, requirement: *mut *const c_void) -> i32;
    fn SecStaticCodeCheckValidity(static_code: *const c_void, flags: u32, requirement: *const c_void) -> i32;
}

/// `XPC_ARRAY_APPEND` in <xpc/xpc.h>: `((size_t)(-1))`.
const XPC_ARRAY_APPEND: usize = usize::MAX;
/// kSecCSCheckAllArchitectures | kSecCSStrictValidate (<Security/CSCommon.h>).
const K_SEC_CS_CHECK_ALL_ARCHITECTURES: u32 = 1 << 0;
const K_SEC_CS_STRICT_VALIDATE: u32 = 1 << 4;
const K_SEC_CS_CHECK_NESTED_CODE: u32 = 1 << 3;

const K_SEC_CS_SIGNING_INFORMATION: u32 = 1 << 1;

fn cstring(text: &str) -> CString {
    // Keys and values built by this crate never contain NUL; a stray one is cut off.
    CString::new(text.split('\0').next().unwrap_or_default()).unwrap_or_default()
}

/// An owned XPC object (released on drop).
pub struct Object(XpcObject);

// XPC objects are reference counted and thread safe.
unsafe impl Send for Object {}
unsafe impl Sync for Object {}

impl Object {
    /// Takes ownership of an object returned by a `create`/`copy` call.
    ///
    /// # Safety
    /// `raw` must be a valid XPC object the caller owns, or null.
    pub unsafe fn from_owned(raw: XpcObject) -> Option<Self> {
        (!raw.is_null()).then_some(Self(raw))
    }

    /// Retains an object borrowed from a callback.
    ///
    /// # Safety
    /// `raw` must be a valid XPC object.
    pub unsafe fn from_borrowed(raw: XpcObject) -> Self {
        Self(xpc_retain(raw))
    }

    pub fn raw(&self) -> XpcObject {
        self.0
    }

    pub fn kind(&self) -> Kind {
        unsafe {
            let t = xpc_get_type(self.0);
            if std::ptr::eq(t, &_xpc_type_dictionary) {
                Kind::Dictionary
            } else if std::ptr::eq(t, &_xpc_type_connection) {
                Kind::Connection
            } else if std::ptr::eq(t, &_xpc_type_error) {
                if std::ptr::eq(self.0 as *const c_void, &_xpc_error_connection_invalid) {
                    Kind::ConnectionInvalid
                } else if std::ptr::eq(self.0 as *const c_void, &_xpc_error_connection_interrupted) {
                    Kind::ConnectionInterrupted
                } else {
                    Kind::OtherError
                }
            } else {
                Kind::Other
            }
        }
    }
}

impl Drop for Object {
    fn drop(&mut self) {
        unsafe { xpc_release(self.0) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Dictionary,
    Connection,
    ConnectionInvalid,
    ConnectionInterrupted,
    OtherError,
    Other,
}

/// A dictionary message.
pub struct Message(Object);

impl Message {
    pub fn new() -> Self {
        Message(unsafe { Object::from_owned(xpc_dictionary_create(std::ptr::null(), std::ptr::null(), 0)) }
            .expect("xpc_dictionary_create returned null"))
    }

    /// The reply dictionary for a received message, if the sender expects one.
    pub fn reply_to(received: &Object) -> Option<Self> {
        unsafe { Object::from_owned(xpc_dictionary_create_reply(received.raw())) }.map(Message)
    }

    pub fn from_object(object: Object) -> Option<Self> {
        (object.kind() == Kind::Dictionary).then_some(Message(object))
    }

    pub fn object(&self) -> &Object {
        &self.0
    }

    pub fn set_string(&self, key: &str, value: &str) {
        let (k, v) = (cstring(key), cstring(value));
        unsafe { xpc_dictionary_set_string(self.0.raw(), k.as_ptr(), v.as_ptr()) }
    }

    pub fn string(&self, key: &str) -> Option<String> {
        let k = cstring(key);
        let p = unsafe { xpc_dictionary_get_string(self.0.raw(), k.as_ptr()) };
        (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
    }

    pub fn set_i64(&self, key: &str, value: i64) {
        let k = cstring(key);
        unsafe { xpc_dictionary_set_int64(self.0.raw(), k.as_ptr(), value) }
    }

    pub fn i64(&self, key: &str) -> i64 {
        let k = cstring(key);
        unsafe { xpc_dictionary_get_int64(self.0.raw(), k.as_ptr()) }
    }

    pub fn set_bool(&self, key: &str, value: bool) {
        let k = cstring(key);
        unsafe { xpc_dictionary_set_bool(self.0.raw(), k.as_ptr(), value) }
    }

    pub fn bool(&self, key: &str) -> bool {
        let k = cstring(key);
        unsafe { xpc_dictionary_get_bool(self.0.raw(), k.as_ptr()) }
    }

    /// Stores a list of texts under `key`.
    pub fn set_strings(&self, key: &str, values: &[String]) {
        let k = cstring(key);
        unsafe {
            let Some(array) = Object::from_owned(xpc_array_create(std::ptr::null(), 0)) else { return };
            for value in values {
                let v = cstring(value);
                xpc_array_set_string(array.raw(), XPC_ARRAY_APPEND, v.as_ptr());
            }
            xpc_dictionary_set_value(self.0.raw(), k.as_ptr(), array.raw());
        }
    }

    /// The list of texts under `key`. `None` when there is none, or when it holds anything
    /// else than texts.
    pub fn strings(&self, key: &str) -> Option<Vec<String>> {
        let k = cstring(key);
        unsafe {
            let array = xpc_dictionary_get_value(self.0.raw(), k.as_ptr());
            if array.is_null() || !std::ptr::eq(xpc_get_type(array), &_xpc_type_array) {
                return None;
            }
            (0..xpc_array_get_count(array))
                .map(|i| {
                    let p = xpc_array_get_string(array, i);
                    (!p.is_null()).then(|| CStr::from_ptr(p).to_string_lossy().into_owned())
                })
                .collect()
        }
    }

    /// Sends `reply` back on the connection this message came from.
    pub fn answer(&self, reply: &Message) {
        let connection = unsafe { xpc_dictionary_get_remote_connection(self.0.raw()) };
        if !connection.is_null() {
            unsafe { xpc_connection_send_message(connection, reply.object().raw()) }
        }
    }

    /// Effective user ID of the process that sent this message.
    pub fn sender_euid(&self) -> Option<libc::uid_t> {
        let connection = unsafe { xpc_dictionary_get_remote_connection(self.0.raw()) };
        (!connection.is_null()).then(|| unsafe { xpc_connection_get_euid(connection) })
    }
}

impl Default for Message {
    fn default() -> Self {
        Self::new()
    }
}

/// A connection (listener, accepted peer, or client).
pub struct Connection(Object);

impl Connection {
    /// Listener for a Mach service declared in the launchd plist (`MachServices`).
    pub fn listener(service: &str) -> Self {
        let name = cstring(service);
        let raw = unsafe { xpc_connection_create_mach_service(name.as_ptr(), std::ptr::null_mut(), MACH_SERVICE_LISTENER) };
        Connection(unsafe { Object::from_owned(raw) }.expect("xpc listener"))
    }

    /// Client connection to a Mach service; `privileged` for a service in the system domain.
    pub fn client(service: &str, privileged: bool) -> Self {
        let name = cstring(service);
        let flags = if privileged { MACH_SERVICE_PRIVILEGED } else { 0 };
        let raw = unsafe { xpc_connection_create_mach_service(name.as_ptr(), std::ptr::null_mut(), flags) };
        Connection(unsafe { Object::from_owned(raw) }.expect("xpc client"))
    }

    /// Wraps a peer connection handed to the listener's event handler.
    pub fn from_object(object: Object) -> Option<Self> {
        (object.kind() == Kind::Connection).then_some(Connection(object))
    }

    /// Only a peer whose signature satisfies `requirement` may exchange messages;
    /// the system checks it with the peer's audit token on every message.
    pub fn require_peer(&self, requirement: &str) -> Result<(), String> {
        let req = cstring(requirement);
        match unsafe { xpc_connection_set_peer_code_signing_requirement(self.0.raw(), req.as_ptr()) } {
            0 => Ok(()),
            code => Err(format!("xpc_connection_set_peer_code_signing_requirement failed ({code})")),
        }
    }

    pub fn set_event_handler(&self, handler: impl Fn(Object) + 'static) {
        let block = RcBlock::new(move |raw: XpcObject| {
            if !raw.is_null() {
                handler(unsafe { Object::from_borrowed(raw) });
            }
        });
        // libxpc copies the block; ours can be dropped afterwards.
        unsafe { xpc_connection_set_event_handler(self.0.raw(), &block) }
    }

    pub fn resume(&self) {
        unsafe { xpc_connection_resume(self.0.raw()) }
    }

    pub fn cancel(&self) {
        unsafe { xpc_connection_cancel(self.0.raw()) }
    }

    pub fn send(&self, message: &Message) {
        unsafe { xpc_connection_send_message(self.0.raw(), message.object().raw()) }
    }

    /// Sends and waits for the reply. Errors (peer refused, service missing) come back as `Err`.
    pub fn send_with_reply(&self, message: &Message) -> Result<Message, Kind> {
        let raw = unsafe { xpc_connection_send_message_with_reply_sync(self.0.raw(), message.object().raw()) };
        let object = unsafe { Object::from_owned(raw) }.ok_or(Kind::OtherError)?;
        match object.kind() {
            Kind::Dictionary => Ok(Message(object)),
            other => Err(other),
        }
    }

    pub fn peer_pid(&self) -> libc::pid_t {
        unsafe { xpc_connection_get_pid(self.0.raw()) }
    }
}

/// Checks the code signature of the bundle or executable at `path` against `requirement`,
/// for every architecture and with the strict checks of macOS.
pub fn check_static_code(path: &str, requirement: &str) -> Result<(), String> {
    check_code(path, requirement, K_SEC_CS_CHECK_ALL_ARCHITECTURES | K_SEC_CS_STRICT_VALIDATE)
}

/// As `check_static_code`, and every nested piece of code of the bundle too (frameworks,
/// helpers, extensions): for an update of the app.
pub fn check_bundle_code(path: &str, requirement: &str) -> Result<(), String> {
    check_code(path, requirement, K_SEC_CS_CHECK_ALL_ARCHITECTURES | K_SEC_CS_STRICT_VALIDATE | K_SEC_CS_CHECK_NESTED_CODE)
}

fn check_code(path: &str, requirement: &str, flags: u32) -> Result<(), String> {
    use core_foundation::url::CFURL;
    let url = CFURL::from_path(path, std::path::Path::new(path).is_dir()).ok_or("cannot read code signature")?;
    unsafe {
        let mut code: *const c_void = std::ptr::null();
        if SecStaticCodeCreateWithPath(url.as_CFTypeRef(), 0, &mut code) != 0 || code.is_null() {
            return Err("cannot read code signature".into());
        }
        let code = CFType::wrap_under_create_rule(code as _);
        let text = CFString::new(requirement);
        let mut compiled: *const c_void = std::ptr::null();
        if SecRequirementCreateWithString(text.as_concrete_TypeRef(), 0, &mut compiled) != 0 || compiled.is_null() {
            return Err("invalid requirement".into());
        }
        let compiled = CFType::wrap_under_create_rule(compiled as _);
        match SecStaticCodeCheckValidity(code.as_CFTypeRef(), flags, compiled.as_CFTypeRef()) {
            0 => Ok(()),
            status => Err(format!("signature check failed ({status})")),
        }
    }
}

/// Parks the main thread and serves XPC events forever.
pub fn serve_forever() -> ! {
    unsafe { dispatch_main() }
}

/// What this process's own signature says.
#[derive(Debug, Clone)]
pub struct OwnSignature {
    pub identifier: String,
    pub team_id: String,
    /// Carries `com.apple.security.get-task-allow` (a debuggable build).
    pub debuggable: bool,
}

/// Reads this process's own code signature. `None` when unsigned, ad hoc, or without a team.
///
/// The Security calls are made on a thread of their own: on the main thread macOS logs
/// "This method should not be called on the main thread as it may lead to UI
/// unresponsiveness" (seen in the helper's log on macOS 27.3), and the app's window
/// commands run there.
pub fn own_signature() -> Option<OwnSignature> {
    std::thread::spawn(read_own_signature).join().ok().flatten()
}

fn read_own_signature() -> Option<OwnSignature> {
    unsafe {
        let mut code: *const c_void = std::ptr::null();
        if SecCodeCopySelf(0, &mut code) != 0 || code.is_null() {
            return None;
        }
        let code = CFType::wrap_under_create_rule(code as _);
        let mut static_code: *const c_void = std::ptr::null();
        if SecCodeCopyStaticCode(code.as_CFTypeRef(), 0, &mut static_code) != 0 || static_code.is_null() {
            return None;
        }
        let static_code = CFType::wrap_under_create_rule(static_code as _);
        let mut info: *const c_void = std::ptr::null();
        if SecCodeCopySigningInformation(static_code.as_CFTypeRef(), K_SEC_CS_SIGNING_INFORMATION, &mut info) != 0
            || info.is_null()
        {
            return None;
        }
        let info: CFDictionary<CFString, CFType> = CFDictionary::wrap_under_create_rule(info as _);
        let string_value = |key: CFStringRef| -> Option<String> {
            info.find(CFString::wrap_under_get_rule(key))
                .and_then(|v| v.downcast::<CFString>())
                .map(|s| s.to_string())
        };
        let team_id = string_value(kSecCodeInfoTeamIdentifier).filter(|t| !t.is_empty())?;
        let identifier = string_value(kSecCodeInfoIdentifier)?;
        let debuggable = info
            .find(CFString::wrap_under_get_rule(kSecCodeInfoEntitlementsDict))
            .and_then(|v| v.downcast::<CFDictionary>())
            .and_then(|ents| {
                let ents: CFDictionary<CFString, CFType> = CFDictionary::wrap_under_get_rule(ents.as_concrete_TypeRef());
                ents.find(CFString::from_static_string("com.apple.security.get-task-allow"))
                    .and_then(|v| v.downcast::<CFBoolean>())
                    .map(bool::from)
            })
            .unwrap_or(false);
        Some(OwnSignature { identifier, team_id, debuggable })
    }
}

