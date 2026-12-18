//! Privileged helper (launch daemon registered by the app with SMAppService).
//!
//! It answers the requests of `pware_helper::protocol`: the same precise operations as the
//! Swift helper, no shell. Only the app, identified by its code signature, may talk to it;
//! macOS checks the signature of the client on every message.
//!
//! `--probe` runs this same executable as a client of the helper: its own identifier is not
//! the app's, so the helper must refuse it. That checks the refusal path on a real Mac.

#[cfg(target_os = "macos")]
const SERVICE: &str = "com.mrjakesong.PwareCleaner.Helper";
#[cfg(target_os = "macos")]
const ALLOWED_CLIENT: &str = "com.mrjakesong.PwareCleaner";

#[cfg(target_os = "macos")]
fn main() {
    use pware_xpc::{Connection, Kind, Message};

    if std::env::args().nth(1).as_deref() == Some("--probe") {
        let client = Connection::client(SERVICE, true);
        client.set_event_handler(|_| {});
        client.resume();
        let request = Message::new();
        request.set_string("op", "whoami");
        match client.send_with_reply(&request) {
            Ok(reply) => {
                println!("NOT REFUSED: helper answered uid={}", reply.i64("uid"));
                std::process::exit(1);
            }
            Err(kind) => {
                println!("refused as expected ({kind:?})");
                std::process::exit(0);
            }
        }
    }

    let Some(own) = pware_xpc::own_signature() else {
        // Unsigned or without a team: nobody can be verified, so nobody is served.
        log("refusing to start: no team signature");
        std::process::exit(78); // EX_CONFIG
    };
    // Kept for the life of the process: every connection checks it.
    let requirement: &'static str = Box::leak(pware_xpc::requirement(ALLOWED_CLIENT, &own.team_id, !own.debuggable).into_boxed_str());

    static OPEN: pware_helper::connections::OpenConnections = pware_helper::connections::OpenConnections::new();

    let listener = Connection::listener(SERVICE);
    listener.set_event_handler(move |event| {
        let Some(peer) = Connection::from_object(event) else { return };
        if let Err(error) = peer.require_peer(requirement) {
            log(&error);
            peer.cancel();
            return;
        }
        OPEN.add();
        peer.set_event_handler(move |event| match event.kind() {
            Kind::Dictionary => {
                let Some(request) = Message::from_object(event) else { return };
                if let Some(reply) = handle(&request, requirement) {
                    request.answer(&reply);
                }
            }
            // Last client gone: quit once idle for a while; launchd starts the helper again
            // on demand.
            Kind::ConnectionInvalid => {
                if let Some(mark) = OPEN.remove() {
                    std::thread::spawn(move || {
                        std::thread::sleep(pware_helper::connections::IDLE);
                        OPEN.quit_if_still_idle(mark, || std::process::exit(0));
                    });
                }
            }
            _ => {}
        });
        peer.resume();
        // libxpc keeps the peer alive while it is open; our handle can go.
    });
    listener.resume();
    pware_xpc::serve_forever();
}

/// Answers one request. Unknown operations get an error reply, never a default action.
#[cfg(target_os = "macos")]
fn handle(request: &pware_xpc::Message, requirement: &str) -> Option<pware_xpc::Message> {
    use pware_helper::protocol::*;

    let reply = pware_xpc::Message::reply_to(request.object())?;
    let outcome: Result<(), String> = match request.string(OP).as_deref() {
        Some(WHOAMI) => {
            let euid = unsafe { libc::geteuid() };
            reply.set_string("name", &user_name(euid).unwrap_or_default());
            reply.set_i64("uid", unsafe { libc::getuid() } as i64);
            reply.set_i64("euid", euid as i64);
            reply.set_i64("client_euid", request.sender_euid().map_or(-1, |u| u as i64));
            Ok(())
        }
        Some(LIST_SYSTEM_SERVICES) => {
            let (ok, output) = pware_helper::policy::run_tool("/bin/launchctl", &["list".into()]);
            reply.set_string("output", &output);
            if ok { Ok(()) } else { Err(output) }
        }
        Some(THIN_BUNDLE) => match request.string("path") {
            None => Err("thin_bundle: no path".into()),
            Some(path) => pware_helper::thinner::thin_bundle(&path, &pware_helper::policy::validate_app_bundle, true)
                .map(|done| {
                    reply.set_i64("thinned", done.thinned as i64);
                    reply.set_i64("pre", done.pre as i64);
                    reply.set_i64("post", done.post as i64);
                })
                .map_err(|e| format!("Bundle thinning rejected: {e}")),
        },
        Some(MOVE_ITEMS) => move_items(request),
        Some(LAUNCHCTL) => {
            let text = |k: &str| request.string(k).unwrap_or_default();
            let plist = request.string("plist");
            pware_helper::policy::launchctl_arguments(&text("action"), &text("domain"), &text("label"), plist.as_deref())
                .and_then(|arguments| {
                    let (ok, output) = pware_helper::policy::run_tool("/bin/launchctl", &arguments);
                    reply.set_string("output", &output);
                    if ok { Ok(()) } else { Err(output) }
                })
        }
        Some(INSTALL_CLI_LINK) => install_cli_link(&request.string("target").unwrap_or_default(), requirement),
        other => Err(format!("unknown operation {:?}", other.unwrap_or(""))),
    };
    reply.set_bool(OK, outcome.is_ok());
    if let Err(error) = outcome {
        reply.set_string(ERROR, &error);
    }
    Some(reply)
}

/// One move request at a time: the journal is read, updated and saved around the moves.
#[cfg(target_os = "macos")]
fn move_items(request: &pware_xpc::Message) -> Result<(), String> {
    use pware_helper::{journal, mover};
    static MOVES: std::sync::Mutex<()> = std::sync::Mutex::new(());

    let (Some(sources), Some(destinations)) = (request.strings("sources"), request.strings("destinations")) else {
        return Err("moveItems: sources and destinations must be lists of paths".into());
    };
    let create = request.string("create_directory");
    let remove = request.string("remove_empty_directory");
    let _one_at_a_time = MOVES.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut journal = journal::load(journal::FILE, journal::FORMER_FILE);
    let moved = mover::move_items(
        &mover::MoveRequest {
            sources: &sources,
            destinations: &destinations,
            create_directory: create.as_deref(),
            remove_empty_directory: remove.as_deref(),
        },
        &mover::MoveRules::helper(),
        &mut journal,
    );
    match journal::save(&journal, journal::DIRECTORY, journal::FILE) {
        Ok(()) => journal::forget_former(journal::FORMER_DIRECTORY, journal::FORMER_FILE),
        Err(error) => log(&format!("journal not saved: {error}")),
    }
    moved
}

/// Creates the command line link to `target`, the executable of an app bundle signed like
/// the allowed client (same identifier and team).
#[cfg(target_os = "macos")]
fn install_cli_link(target: &str, requirement: &str) -> Result<(), String> {
    use pware_helper::{policy, protocol::CLI_LINK};
    let bundle = policy::bundle_of_app_executable(target).map_err(|e| format!("symlink: target rejected: {e}"))?;
    match std::fs::symlink_metadata(target) {
        Ok(m) if m.file_type().is_file() && std::os::unix::fs::PermissionsExt::mode(&m.permissions()) & 0o111 != 0 => {}
        _ => return Err("symlink: target rejected: not an executable file".into()),
    }
    pware_xpc::check_static_code(&bundle, requirement).map_err(|e| format!("symlink: target rejected: {e}"))?;
    if std::fs::symlink_metadata(CLI_LINK).is_ok() {
        return Err(format!("symlink: {CLI_LINK} already exists"));
    }
    let folder = std::path::Path::new(CLI_LINK).parent().unwrap_or(std::path::Path::new("/usr/local/bin"));
    if !folder.exists() {
        std::fs::DirBuilder::new().recursive(true).mode(0o755).create(folder).map_err(|e| format!("symlink: {e}"))?;
    }
    std::os::unix::fs::symlink(target, CLI_LINK).map_err(|e| format!("symlink: {e}"))
}

#[cfg(target_os = "macos")]
use std::os::unix::fs::DirBuilderExt;

/// The account name of `uid`.
#[cfg(target_os = "macos")]
fn user_name(uid: libc::uid_t) -> Option<String> {
    let entry = unsafe { libc::getpwuid(uid) };
    (!entry.is_null()).then(|| unsafe { std::ffi::CStr::from_ptr((*entry).pw_name) }.to_string_lossy().into_owned())
}

#[cfg(target_os = "macos")]
fn log(text: &str) {
    // Goes to the unified log (Console.app, `log show --predicate 'process == "PwareCleanerHelper"'`).
    pware_helper::log(text);
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("The helper only runs on macOS.");
    std::process::exit(1);
}
