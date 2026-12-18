//! The sound of the Dock after a removal or its undoing (port of `playTrashSound` in
//! Logic/Utilities.swift): a user interface sound, silent when "Play user interface sound
//! effects" is off in System Settings > Sound.

use core_foundation::base::TCFType;
use core_foundation::url::CFURL;
use core_foundation_sys::url::CFURLRef;

type SystemSoundID = u32;
type OSStatus = i32;
type CompletionProc = extern "C" fn(SystemSoundID, *mut std::ffi::c_void);

/// `kAudioServicesPropertyIsUISound` ('isui').
const IS_UI_SOUND: u32 = u32::from_be_bytes(*b"isui");

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AudioServicesCreateSystemSoundID(url: CFURLRef, sound: *mut SystemSoundID) -> OSStatus;
    fn AudioServicesSetProperty(
        property: u32,
        specifier_size: u32,
        specifier: *const std::ffi::c_void,
        data_size: u32,
        data: *const std::ffi::c_void,
    ) -> OSStatus;
    fn AudioServicesAddSystemSoundCompletion(
        sound: SystemSoundID,
        run_loop: *const std::ffi::c_void,
        run_loop_mode: *const std::ffi::c_void,
        completion: CompletionProc,
        client_data: *mut std::ffi::c_void,
    ) -> OSStatus;
    fn AudioServicesPlaySystemSound(sound: SystemSoundID);
    fn AudioServicesDisposeSystemSoundID(sound: SystemSoundID) -> OSStatus;
}

/// One sound object per call: released once played.
extern "C" fn played(sound: SystemSoundID, _: *mut std::ffi::c_void) {
    unsafe {
        AudioServicesDisposeSystemSoundID(sound);
    }
}

/// "drag to trash" after a removal, "poof item off dock" after an undo.
pub fn play_trash_sound(undo: bool) {
    let name = if undo { "poof item off dock.aif" } else { "drag to trash.aif" };
    let path = format!("/System/Library/Components/CoreAudio.component/Contents/SharedSupport/SystemSounds/dock/{name}");
    let Some(url) = CFURL::from_path(&path, false) else { return };
    let mut sound: SystemSoundID = 0;
    // SAFETY: plain C calls on a valid URL and sound identifier; the completion routine is
    // called on the main run loop (null run loop), which the app runs.
    unsafe {
        if AudioServicesCreateSystemSoundID(url.as_concrete_TypeRef(), &mut sound) != 0 {
            return;
        }
        let is_ui: u32 = 1;
        AudioServicesSetProperty(
            IS_UI_SOUND,
            std::mem::size_of::<SystemSoundID>() as u32,
            (&sound as *const SystemSoundID).cast(),
            std::mem::size_of::<u32>() as u32,
            (&is_ui as *const u32).cast(),
        );
        AudioServicesAddSystemSoundCompletion(sound, std::ptr::null(), std::ptr::null(), played, std::ptr::null_mut());
        AudioServicesPlaySystemSound(sound);
    }
}
