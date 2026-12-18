//! The Services menu entry "Uninstall with PwareCleaner" (port of
//! `handleServiceRequest` in PwareCleanerApp.swift). Info.plist declares the entry
//! (NSServices, applications only); macOS calls the method below with the selected files on
//! a pasteboard. Each application is handled as an app opened with the app, which the Swift
//! app did by opening a link to itself.

use std::sync::OnceLock;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{define_class, msg_send, AllocAnyThread, MainThreadMarker};
use objc2::ClassType;
use objc2_app_kit::{NSApplication, NSPasteboard, NSPasteboardURLReadingFileURLsOnlyKey};
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString, NSURL};

static APP: OnceLock<tauri::AppHandle> = OnceLock::new();

define_class!(
    // SAFETY: NSObject has no subclassing requirements; the class implements no Drop.
    #[unsafe(super(NSObject))]
    #[name = "PwareCleanerServicesProvider"]
    struct ServicesProvider;

    impl ServicesProvider {
        /// NSMessage "handleServiceRequest" of Info.plist.
        #[unsafe(method(handleServiceRequest:userData:error:))]
        fn handle_service_request(&self, pasteboard: &NSPasteboard, _user_data: *mut NSString, _error: *mut *mut NSString) {
            // As the Swift app: every form of file the pasteboard holds (file URLs, and the
            // list of paths of older senders), read as NSURL, files only.
            let classes = NSArray::from_slice(&[NSURL::class()]);
            let files_only = NSNumber::new_bool(true);
            let options = NSDictionary::from_slices(&[unsafe { NSPasteboardURLReadingFileURLsOnlyKey }], &[&*files_only as &AnyObject]);
            let objects = unsafe { pasteboard.readObjectsForClasses_options(&classes, Some(&options)) };
            let urls: Vec<String> = objects
                .map(|objects| {
                    objects
                        .iter()
                        .filter_map(|object| object.downcast::<NSURL>().ok())
                        .filter_map(|url| url.absoluteString())
                        .map(|url| url.to_string())
                        .collect()
                })
                .unwrap_or_default();
            if urls.is_empty() {
                pware_helper::log("Service: No valid file URLs found in pasteboard");
                return;
            }
            if let Some(app) = APP.get() {
                // Anything that is not an application is left out, with the reason in the log.
                crate::links::opened(app, urls);
            }
        }
    }
);

/// Makes the app the provider of its Services menu entry; called once the app is running
/// (RunEvent::Ready), on the main thread.
pub fn register(app: &tauri::AppHandle) {
    let Some(main_thread) = MainThreadMarker::new() else { return };
    if APP.set(app.clone()).is_err() {
        return;
    }
    let provider: Retained<ServicesProvider> = unsafe { msg_send![ServicesProvider::alloc(), init] };
    let application = NSApplication::sharedApplication(main_thread);
    // NSApplication keeps no strong reference to its services provider: it lives as long as
    // the app.
    let provider: &'static ServicesProvider = Box::leak(Box::new(provider));
    unsafe { application.setServicesProvider(Some(provider as &AnyObject)) };
}
