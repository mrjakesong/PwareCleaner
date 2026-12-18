//! Minimal bindings to libxpc and to the code signing APIs of Security.framework.
//!
//! The app and its privileged helper talk over a Mach service with XPC dictionaries.
//! Each side pins the other with a code signing requirement that the system enforces
//! on every message (`xpc_connection_set_peer_code_signing_requirement`, macOS 12+),
//! using the peer's audit token rather than its PID.

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
pub use mac::*;

/// Requirement text for a peer: exact identifier, Apple-issued certificate of `team_id`.
/// With `reject_debuggable`, a peer carrying get-task-allow is refused too (any process of
/// the same user could take control of it and reach the other side through it).
pub fn requirement(identifier: &str, team_id: &str, reject_debuggable: bool) -> String {
    let mut text = format!(
        "identifier \"{identifier}\" and anchor apple generic and certificate leaf[subject.OU] = \"{team_id}\""
    );
    if reject_debuggable {
        text.push_str(" and !(entitlement[\"com.apple.security.get-task-allow\"] exists)");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::requirement;

    #[test]
    fn requirement_pins_identifier_and_team() {
        assert_eq!(
            requirement("com.example.App", "ABCDE12345", false),
            "identifier \"com.example.App\" and anchor apple generic and certificate leaf[subject.OU] = \"ABCDE12345\""
        );
    }

    #[test]
    fn requirement_can_refuse_debuggable_peers() {
        assert!(requirement("a", "b", true).ends_with("!(entitlement[\"com.apple.security.get-task-allow\"] exists)"));
    }
}
