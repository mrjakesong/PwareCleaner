//! The requests the helper answers, as the app sends them: XPC dictionaries whose "op" key
//! names the operation. Every reply has "ok" (bool) and, when it failed, "error" (text).

pub const OP: &str = "op";
pub const OK: &str = "ok";
pub const ERROR: &str = "error";

/// Who the helper runs as: "name", "uid", "euid", "client_euid".
pub const WHOAMI: &str = "whoami";
/// Output of `launchctl list` run as root (services of the system domain): "output".
pub const LIST_SYSTEM_SERVICES: &str = "list_system_services";
/// Thins an app bundle: "path" -> "thinned", "pre", "post".
pub const THIN_BUNDLE: &str = "thin_bundle";
/// Moves items to or from a user's Trash: "sources", "destinations" (arrays of text),
/// optional "create_directory" and "remove_empty_directory".
pub const MOVE_ITEMS: &str = "move_items";
/// /bin/launchctl with a fixed action: "action", "domain", "label", optional "plist".
pub const LAUNCHCTL: &str = "launchctl";
/// Creates the command line link to the app's executable: "target".
pub const INSTALL_CLI_LINK: &str = "install_cli_link";

/// Where the command line link is created.
pub const CLI_LINK: &str = "/usr/local/bin/pwarecleaner";
