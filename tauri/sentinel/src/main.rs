//! Sentinel (launch agent registered by the app with SMAppService), port of
//! PwareCleanerSentinel: it watches the user's Trash and, when an app lands there, opens the
//! app on it (`pwarecleaner://openApp?path=…`), so that its files can be removed with it.
//!
//! The app stops and starts the watching around its own deletions with two distributed
//! notifications (`pware_core::sentinel::STOP_NOTIFICATION` / `START_NOTIFICATION`).

#[cfg(target_os = "macos")]
mod watch {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::mpsc::Sender;
    use std::sync::Mutex;

    use notify::{RecursiveMode, Watcher};
    use pware_core::sentinel::{bundle_identifier, is_app_to_show, RecentlyShown};

    pub const OWN_IDENTIFIER: &str = "com.mrjakesong.PwareCleaner";
    const SCHEME: &str = "pwarecleaner";

    pub type Change = (u64, notify::Result<notify::Event>);

    /// The watcher, started and stopped on the main thread; the changes are handled on
    /// another one.
    pub struct Sentinel {
        pub trash: PathBuf,
        sender: Sender<Change>,
        watcher: Mutex<Option<notify::RecommendedWatcher>>,
        /// The watcher whose changes are handled; 0 while stopped. A change still on its way
        /// from a stopped watcher is dropped, as the Swift Sentinel dropped the pending
        /// events of the stream it invalidated.
        current: AtomicU64,
        next: AtomicU64,
        /// When the current watcher started.
        started: Mutex<std::time::SystemTime>,
    }

    /// The item reached the Trash while this watcher ran: a move (rename) sets the moved
    /// item's status change time (checked on the Mac's APFS volume). An app moved before the
    /// watcher started, whose change FSEvents delivers late, is not shown.
    fn arrived_since(path: &Path, started: std::time::SystemTime) -> bool {
        use std::os::unix::fs::MetadataExt;
        let Ok(metadata) = std::fs::symlink_metadata(path) else { return false };
        let changed = std::time::UNIX_EPOCH
            + std::time::Duration::new(metadata.ctime().max(0) as u64, metadata.ctime_nsec().clamp(0, 999_999_999) as u32);
        changed >= started
    }

    impl Sentinel {
        pub fn new(trash: PathBuf, sender: Sender<Change>) -> Self {
            Sentinel {
                trash,
                sender,
                watcher: Mutex::new(None),
                current: AtomicU64::new(0),
                next: AtomicU64::new(1),
                started: Mutex::new(std::time::SystemTime::now()),
            }
        }

        pub fn start(&self) {
            let mut watcher = self.watcher.lock().unwrap_or_else(|p| p.into_inner());
            // Already watching: a second watcher would report every app twice.
            if watcher.is_some() {
                return;
            }
            let generation = self.next.fetch_add(1, Ordering::SeqCst);
            let sender = self.sender.clone();
            let created = notify::recommended_watcher(move |change| {
                let _ = sender.send((generation, change));
            });
            let mut new = match created {
                Ok(w) => w,
                Err(error) => return super::log(&format!("cannot create watcher: {error}")),
            };
            // FSEvents watches a folder with everything in it, as the Swift Sentinel did.
            if let Err(error) = new.watch(&self.trash, RecursiveMode::Recursive) {
                return super::log(&format!("cannot watch {}: {error}", self.trash.display()));
            }
            *self.started.lock().unwrap_or_else(|p| p.into_inner()) = std::time::SystemTime::now();
            self.current.store(generation, Ordering::SeqCst);
            *watcher = Some(new);
            super::log(&format!("watching {}", self.trash.display()));
        }

        pub fn stop(&self) {
            let mut watcher = self.watcher.lock().unwrap_or_else(|p| p.into_inner());
            self.current.store(0, Ordering::SeqCst);
            *watcher = None; // stops the stream
        }

        /// Handles the changes as they come, until the watchers are gone.
        pub fn handle(&self, changes: std::sync::mpsc::Receiver<Change>) {
            let mut shown = RecentlyShown::default();
            for (generation, change) in changes {
                if generation != self.current.load(Ordering::SeqCst) {
                    continue;
                }
                let Ok(event) = change else { continue };
                for path in event.paths {
                    let started = *self.started.lock().unwrap_or_else(|p| p.into_inner());
                    if is_app_to_show(&path, &self.trash, OWN_IDENTIFIER, &bundle_identifier)
                        && arrived_since(&path, started)
                        && shown.first_time(&path, std::time::Instant::now())
                    {
                        open_in_app(&path);
                    }
                }
            }
        }
    }

    fn open_in_app(app: &Path) {
        let Some(path) = app.to_str() else { return };
        let link = pware_core::deep_link::open_app_link(SCHEME, "openApp", path);
        super::log(&format!("showing {path}"));
        // No shell: the link is one argument.
        if let Err(error) = std::process::Command::new("/usr/bin/open").arg(&link).status() {
            super::log(&format!("cannot open {link}: {error}"));
        }
    }
}

#[cfg(target_os = "macos")]
fn main() {
    use core_foundation_sys::notification_center::*;
    use core_foundation_sys::string::CFStringRef;
    use std::ffi::c_void;
    use std::sync::OnceLock;

    static SENTINEL: OnceLock<watch::Sentinel> = OnceLock::new();

    let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else {
        log("no HOME, nothing to watch");
        std::process::exit(78);
    };
    let (sender, changes) = std::sync::mpsc::channel();
    let sentinel = SENTINEL.get_or_init(|| watch::Sentinel::new(home.join(".Trash"), sender));
    std::thread::spawn(move || sentinel.handle(changes));

    extern "C" fn received(
        _center: CFNotificationCenterRef,
        _observer: *mut c_void,
        name: CFStringRef,
        _object: *const c_void,
        _info: core_foundation_sys::dictionary::CFDictionaryRef,
    ) {
        use core_foundation::base::TCFType;
        let Some(sentinel) = SENTINEL.get() else { return };
        if name.is_null() {
            return;
        }
        let name = unsafe { core_foundation::string::CFString::wrap_under_get_rule(name) }.to_string();
        if name == pware_core::sentinel::STOP_NOTIFICATION {
            log("received stop notification");
            sentinel.stop();
        } else if name == pware_core::sentinel::START_NOTIFICATION {
            log("received start notification");
            sentinel.start();
        }
    }

    // Delivered on the main thread's run loop, where the watcher is started and stopped.
    unsafe {
        let center = CFNotificationCenterGetDistributedCenter();
        let observer = (sentinel as *const watch::Sentinel).cast::<c_void>();
        for name in [pware_core::sentinel::STOP_NOTIFICATION, pware_core::sentinel::START_NOTIFICATION] {
            let name = core_foundation::string::CFString::new(name);
            use core_foundation::base::TCFType;
            CFNotificationCenterAddObserver(
                center,
                observer,
                received,
                name.as_concrete_TypeRef(),
                std::ptr::null(),
                CFNotificationSuspensionBehaviorDeliverImmediately,
            );
        }
    }
    sentinel.start();
    unsafe { core_foundation_sys::runloop::CFRunLoopRun() };
}

#[cfg(target_os = "macos")]
fn log(text: &str) {
    let text = std::ffi::CString::new(text.replace('\0', "")).unwrap_or_default();
    unsafe { libc::syslog(libc::LOG_NOTICE, c"%s".as_ptr(), text.as_ptr()) };
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("The Sentinel only runs on macOS.");
    std::process::exit(1);
}
