//! Images of the interface served to the window by the `pware:` scheme, drawn by AppKit so
//! that they look as in the Swift app:
//! - `pware://localhost/symbol/<SF Symbol name>?size=<points>&weight=<light|regular|medium|semibold|bold>`:
//!   the symbol as a template (black on transparent), tinted by the page with a CSS mask;
//! - `pware://localhost/icon?path=<file>&size=<points>`: the Finder icon of a file;
//! - `pware://localhost/folder-icon?size=<points>`: the icon of a folder;
//! - `pware://localhost/profile-photo`: the photo of the user's account (the greeting).
//!
//! Drawn at three times the asked size, so they stay sharp on a Retina screen.

use objc2::rc::Retained;
use objc2::AllocAnyThread;
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSFontWeight, NSFontWeightBold, NSFontWeightLight, NSFontWeightMedium,
    NSFontWeightRegular, NSFontWeightSemibold, NSImage, NSImageSymbolConfiguration, NSWorkspace,
};
use objc2_foundation::{NSDictionary, NSRect, NSSize, NSString};
use pware_core::deep_link::Link;

/// Pixels drawn per point.
const SCALE: f64 = 3.0;

pub const SCHEME: &str = "pware";

/// The protocol handler: the drawing is done on the main thread (AppKit), the answer sent
/// from there.
pub fn handle(app: &tauri::AppHandle, request: tauri::http::Request<Vec<u8>>, responder: tauri::UriSchemeResponder) {
    let uri = request.uri().clone();
    if uri.path() == "/profile-photo" {
        // The account's photo (the greeting), read from the directory: no drawing.
        std::thread::spawn(move || {
            let response = match crate::ui_volumes::profile_photo() {
                Some(bytes) => tauri::http::Response::builder().header("Content-Type", "image/jpeg").body(bytes),
                None => tauri::http::Response::builder().status(404).body(Vec::new()),
            };
            if let Ok(response) = response {
                responder.respond(response);
            }
        });
        return;
    }
    let _ = app.run_on_main_thread(move || {
        let png = draw(uri.path(), &uri.to_string());
        let response = match png {
            Some(bytes) => tauri::http::Response::builder()
                .header("Content-Type", "image/png")
                // CSS masks (the symbols) are loaded in CORS mode: without this header WebKit
                // drops them; the images are the same for any page.
                .header("Access-Control-Allow-Origin", "*")
                .header("Cache-Control", "max-age=31536000")
                .body(bytes),
            None => tauri::http::Response::builder().status(404).body(Vec::new()),
        };
        if let Ok(response) = response {
            responder.respond(response);
        }
    });
}

fn draw(path: &str, uri: &str) -> Option<Vec<u8>> {
    let link = Link::parse(uri)?;
    let size: f64 = link.value("size").and_then(|s| s.parse().ok()).filter(|s| *s > 0.0 && *s <= 512.0)?;
    if let Some(name) = path.strip_prefix("/symbol/") {
        let name = pware_core::deep_link::Link::parse(&format!("x://h?n={name}"))?.value("n")?.to_string();
        symbol(&name, size, link.value("weight").unwrap_or("regular"))
    } else if path == "/icon" {
        icon(link.value("path")?, size)
    } else if path == "/folder-icon" {
        let image = NSImage::imageNamed(&NSString::from_str("NSFolder"))?;
        png(&image, NSSize::new(size * SCALE, size * SCALE))
    } else {
        None
    }
}

fn weight(name: &str) -> NSFontWeight {
    unsafe {
        match name {
            "light" => NSFontWeightLight,
            "medium" => NSFontWeightMedium,
            "semibold" => NSFontWeightSemibold,
            "bold" => NSFontWeightBold,
            _ => NSFontWeightRegular,
        }
    }
}

fn symbol(name: &str, size: f64, weight_name: &str) -> Option<Vec<u8>> {
    let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(name), None)?;
    let configuration = NSImageSymbolConfiguration::configurationWithPointSize_weight(size * SCALE, weight(weight_name));
    let image = image.imageWithSymbolConfiguration(&configuration)?;
    png(&image, image.size())
}

fn icon(path: &str, size: f64) -> Option<Vec<u8>> {
    let image = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(path));
    png(&image, NSSize::new(size * SCALE, size * SCALE))
}

/// The image drawn at `size` pixels (the representation that fits best), as PNG.
fn png(image: &NSImage, size: NSSize) -> Option<Vec<u8>> {
    let mut rect = NSRect::new(objc2_foundation::NSPoint::new(0.0, 0.0), size);
    let cg_image = unsafe { image.CGImageForProposedRect_context_hints(&mut rect, None, None) }?;
    let bitmap: Retained<NSBitmapImageRep> = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &cg_image);
    let data = unsafe { bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }?;
    Some(data.to_vec())
}

/// Keeps the window's size and place between launches, as AppKit does for the Swift app's
/// window (`NSWindow` frame autosave in the app's settings).
pub fn remember_frame(window: &tauri::WebviewWindow) {
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    let Ok(pointer) = window.ns_window() else { return };
    let ns_window = pointer as *mut AnyObject;
    if ns_window.is_null() {
        return;
    }
    let name = NSString::from_str("PwareCleaner Main Window");
    unsafe {
        let _: bool = msg_send![ns_window, setFrameUsingName: &*name];
        let _: bool = msg_send![ns_window, setFrameAutosaveName: &*name];
    }
}
