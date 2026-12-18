//! Commands the window may call (listed one by one in build.rs and capabilities/main.json).

use serde::Serialize;

#[cfg(target_os = "macos")]
use pware_helper::protocol;

pub const HELPER_PLIST: &str = "com.mrjakesong.PwareCleaner.Helper.plist";
pub const HELPER_SERVICE: &str = "com.mrjakesong.PwareCleaner.Helper";
pub const SENTINEL_PLIST: &str = "com.mrjakesong.PwareCleaner.Sentinel.plist";
pub const OWN_IDENTIFIER: &str = "com.mrjakesong.PwareCleaner";
pub const FINDER_EXTENSION_ID: &str = "com.mrjakesong.PwareCleaner.FinderOpen";

#[derive(Serialize)]
pub struct ServicesStatus {
    helper: &'static str,
    sentinel: &'static str,
}

impl ServicesStatus {
    pub fn helper_enabled(&self) -> bool {
        self.helper == "enabled"
    }

    pub fn sentinel_enabled(&self) -> bool {
        self.sentinel == "enabled"
    }

    pub fn sentinel_awaits_approval(&self) -> bool {
        self.sentinel == "requiresApproval"
    }
}

#[derive(Serialize)]
pub struct WhoAmI {
    name: String,
    uid: i64,
    euid: i64,
    client_euid: i64,
}

impl WhoAmI {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The helper works as root.
    pub fn is_root(&self) -> bool {
        self.euid == 0
    }
}

#[derive(Serialize)]
pub struct Signature {
    identifier: String,
    team_id: String,
    debuggable: bool,
}

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Which {
    Helper,
    Sentinel,
}

#[cfg(target_os = "macos")]
pub(crate) mod mac {
    use super::*;
    use objc2::rc::Retained;
    use objc2_foundation::NSString;
    use objc2_service_management::{SMAppService, SMAppServiceStatus};

    pub fn service(which: Which) -> Retained<SMAppService> {
        unsafe {
            match which {
                Which::Helper => SMAppService::daemonServiceWithPlistName(&NSString::from_str(HELPER_PLIST)),
                Which::Sentinel => SMAppService::agentServiceWithPlistName(&NSString::from_str(SENTINEL_PLIST)),
            }
        }
    }

    pub fn status_text(which: Which) -> &'static str {
        match unsafe { service(which).status() } {
            SMAppServiceStatus::NotRegistered => "notRegistered",
            SMAppServiceStatus::Enabled => "enabled",
            SMAppServiceStatus::RequiresApproval => "requiresApproval",
            SMAppServiceStatus::NotFound => "notFound",
            _ => "unknown",
        }
    }

    /// Registering and unregistering run on a thread of their own: on the main thread macOS
    /// logs "should not be called on the main thread" (seen on the Mac with
    /// `--test register sentinel`).
    fn off_main_thread(work: impl FnOnce() -> Result<(), String> + Send + 'static) -> Result<(), String> {
        std::thread::spawn(work).join().unwrap_or_else(|_| Err("the service request failed".into()))
    }

    pub fn register(which: Which) -> Result<(), String> {
        off_main_thread(move || register_here(which))
    }

    pub fn unregister(which: Which) -> Result<(), String> {
        off_main_thread(move || unregister_here(which))
    }

    fn register_here(which: Which) -> Result<(), String> {
        unsafe { service(which).registerAndReturnError() }
            .map_err(|e| format!("{} (code {})", e.localizedDescription(), e.code()))
    }

    /// A service that is not registered has nothing to undo: macOS answers "Operation not
    /// permitted" to its unregistering (seen on the Mac with Uninstall PwareCleaner).
    fn unregister_here(which: Which) -> Result<(), String> {
        let service = service(which);
        if matches!(unsafe { service.status() }, SMAppServiceStatus::NotRegistered | SMAppServiceStatus::NotFound) {
            return Ok(());
        }
        unsafe { service.unregisterAndReturnError() }
            .map_err(|e| format!("{} (code {})", e.localizedDescription(), e.code()))
    }

    pub fn open_login_items() {
        unsafe { SMAppService::openSystemSettingsLoginItems() }
    }

    /// Sends one request to the helper and waits for its reply. The app also checks who
    /// answers: only our helper, signed by the same team.
    ///
    /// Done on a thread of its own: the Security calls behind the signature checks log
    /// "should not be called on the main thread" there (seen on the Mac with `--test helper`).
    pub fn helper_request(fill: impl FnOnce(&pware_xpc::Message) + Send) -> Result<pware_xpc::Message, String> {
        std::thread::scope(|scope| scope.spawn(|| request_on_this_thread(fill)).join())
            .unwrap_or_else(|_| Err("the request to the helper failed".into()))
    }

    fn request_on_this_thread(fill: impl FnOnce(&pware_xpc::Message)) -> Result<pware_xpc::Message, String> {
        let own = pware_xpc::own_signature().ok_or("this app has no team signature")?;
        let connection = pware_xpc::Connection::client(HELPER_SERVICE, true);
        connection.require_peer(&pware_xpc::requirement(HELPER_SERVICE, &own.team_id, true))?;
        connection.set_event_handler(|_| {});
        connection.resume();
        let request = pware_xpc::Message::new();
        fill(&request);
        let reply = connection.send_with_reply(&request).map_err(|kind| format!("no answer from the helper ({kind:?})"));
        connection.cancel();
        let reply = reply?;
        if !reply.bool(protocol::OK) {
            return Err(reply.string(protocol::ERROR).unwrap_or_else(|| "refused".into()));
        }
        Ok(reply)
    }

    pub fn whoami() -> Result<WhoAmI, String> {
        let reply = helper_request(|r| r.set_string(protocol::OP, protocol::WHOAMI))?;
        Ok(WhoAmI {
            name: reply.string("name").unwrap_or_default(),
            uid: reply.i64("uid"),
            euid: reply.i64("euid"),
            client_euid: reply.i64("client_euid"),
        })
    }

    /// Posts a distributed notification (to Sentinel).
    pub fn post_notification(name: &str) {
        use core_foundation::base::TCFType;
        use core_foundation_sys::notification_center::*;
        let name = core_foundation::string::CFString::new(name);
        unsafe {
            CFNotificationCenterPostNotification(
                CFNotificationCenterGetDistributedCenter(),
                name.as_concrete_TypeRef(),
                std::ptr::null(),
                std::ptr::null(),
                1, // deliver immediately
            )
        }
    }

    /// Moves `sources` to `destinations` through the helper.
    pub fn move_items(sources: &[String], destinations: &[String], create: Option<&str>, remove: Option<&str>) -> Result<(), String> {
        helper_request(|r| {
            r.set_string(protocol::OP, protocol::MOVE_ITEMS);
            r.set_strings("sources", sources);
            r.set_strings("destinations", destinations);
            if let Some(dir) = create {
                r.set_string("create_directory", dir);
            }
            if let Some(dir) = remove {
                r.set_string("remove_empty_directory", dir);
            }
        })
        .map(|_| ())
    }
}

#[tauri::command]
pub fn services_status() -> ServicesStatus {
    #[cfg(target_os = "macos")]
    return ServicesStatus { helper: mac::status_text(Which::Helper), sentinel: mac::status_text(Which::Sentinel) };
    #[cfg(not(target_os = "macos"))]
    ServicesStatus { helper: "unsupported", sentinel: "unsupported" }
}

#[tauri::command]
pub fn register_service(which: Which) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let result = mac::register(which);
        // Sentinel waits for the approval in Login Items: it is started once given.
        if matches!(which, Which::Sentinel) && services_status().sentinel_awaits_approval() {
            std::thread::spawn(crate::sentinel_refresh::start_once_approved);
        }
        result
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = which;
        Err("macOS only".into())
    }
}

#[tauri::command]
pub fn unregister_service(which: Which) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    return mac::unregister(which);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = which;
        Err("macOS only".into())
    }
}

#[tauri::command]
pub fn open_login_items() {
    #[cfg(target_os = "macos")]
    mac::open_login_items();
}

/// Runs off the main thread: the XPC call waits for the helper.
#[tauri::command]
pub async fn helper_whoami() -> Result<WhoAmI, String> {
    #[cfg(target_os = "macos")]
    return tauri::async_runtime::spawn_blocking(mac::whoami).await.map_err(|e| e.to_string())?;
    #[cfg(not(target_os = "macos"))]
    Err("macOS only".into())
}

/// What pluginkit knows about the embedded Finder extension (`+` = enabled, `-` = disabled).
#[tauri::command]
pub async fn finder_extension_status() -> Result<String, String> {
    let output = tauri::async_runtime::spawn_blocking(|| {
        std::process::Command::new("/usr/bin/pluginkit").args(["-m", "-v", "-i", FINDER_EXTENSION_ID]).output()
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok(if text.is_empty() { "not found".into() } else { text })
}

#[tauri::command]
pub fn app_signature() -> Option<Signature> {
    #[cfg(target_os = "macos")]
    return pware_xpc::own_signature().map(|s| Signature { identifier: s.identifier, team_id: s.team_id, debuggable: s.debuggable });
    #[cfg(not(target_os = "macos"))]
    None
}

/// `--test status | register <helper|sentinel> | unregister <helper|sentinel> | whoami | helper | sentinel | removal | finder | signature | apps | orphans | files <app> | link <url>`.
/// Prints JSON on standard output; the exit code is 0 on success.
pub fn run_test_command(args: &[String]) -> i32 {
    let which = |name: Option<&String>| match name.map(String::as_str) {
        Some("helper") => Some(Which::Helper),
        Some("sentinel") => Some(Which::Sentinel),
        _ => None,
    };
    let print = |value: serde_json::Value| println!("{value}");
    match args.first().map(String::as_str) {
        Some("status") => print(serde_json::json!(services_status())),
        Some(action @ ("register" | "unregister")) => {
            let Some(target) = which(args.get(1)) else {
                eprintln!("usage: --test {action} helper|sentinel");
                return 64;
            };
            let result = if action == "register" { register_service(target) } else { unregister_service(target) };
            match result {
                Ok(()) => print(serde_json::json!({ "ok": true, "status": services_status() })),
                Err(error) => {
                    print(serde_json::json!({ "ok": false, "error": error }));
                    return 1;
                }
            }
        }
        Some("whoami") => {
            #[cfg(target_os = "macos")]
            match mac::whoami() {
                Ok(who) => print(serde_json::json!(who)),
                Err(error) => {
                    print(serde_json::json!({ "ok": false, "error": error }));
                    return 1;
                }
            }
        }
        Some("finder") => {
            let output = std::process::Command::new("/usr/bin/pluginkit").args(["-m", "-v", "-i", FINDER_EXTENSION_ID]).output();
            match output {
                Ok(o) => print(serde_json::json!(String::from_utf8_lossy(&o.stdout).trim())),
                Err(error) => {
                    eprintln!("{error}");
                    return 1;
                }
            }
        }
        Some("signature") => print(serde_json::json!(app_signature())),
        #[cfg(target_os = "macos")]
        Some("apps") if args.get(1).map(String::as_str) == Some("--macos") => {
            let rows = tauri::async_runtime::block_on(crate::ui_apps::list_apps(true));
            let macos: Vec<_> = rows.iter().filter(|r| r.protection == "macOS").collect();
            print(serde_json::json!({ "all": rows.len(), "macOS": macos.len(), "first": macos.iter().take(5).map(|r| &r.path).collect::<Vec<_>>() }));
        }
        #[cfg(target_os = "macos")]
        Some("apps") => print(crate::searches::apps()),
        #[cfg(target_os = "macos")]
        Some("orphans") => match crate::searches::orphans() {
            Ok(paths) => print(serde_json::json!(paths)),
            Err(error) => {
                print(serde_json::json!({ "ok": false, "error": error }));
                return 1;
            }
        },
        #[cfg(target_os = "macos")]
        Some("helper") => {
            let report = crate::helper_selftest::run();
            let passed = report["passed"].as_bool() == Some(true);
            print(report);
            return if passed { 0 } else { 1 };
        }
        #[cfg(target_os = "macos")]
        Some("sentinel") => {
            let report = crate::helper_selftest::run_sentinel();
            let passed = report["passed"].as_bool() == Some(true);
            print(report);
            return if passed { 0 } else { 1 };
        }
        #[cfg(target_os = "macos")]
        Some("removal") => {
            let report = crate::helper_selftest::run_removal();
            let passed = report["passed"].as_bool() == Some(true);
            print(report);
            return if passed { 0 } else { 1 };
        }
        #[cfg(target_os = "macos")]
        Some("link") => {
            let Some(link) = args.get(1) else {
                eprintln!("usage: --test link <url>");
                return 64;
            };
            let request = crate::links::resolve(link);
            print(serde_json::json!({ "request": request, "needsConfirmation": request.needs_confirmation() }));
        }
        #[cfg(target_os = "macos")]
        Some("files") => {
            let Some(path) = args.get(1) else {
                eprintln!("usage: --test files <app path>");
                return 64;
            };
            match crate::searches::files(path) {
                Ok(found) => print(found),
                Err(error) => {
                    print(serde_json::json!({ "ok": false, "error": error }));
                    return 1;
                }
            }
        }
        _ => {
            eprintln!("usage: --test status|register|unregister|whoami|helper|sentinel|removal|finder|signature|apps|orphans|files <app>|link <url>");
            return 64;
        }
    }
    0
}
