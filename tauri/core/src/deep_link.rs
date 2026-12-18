//! The links that Sentinel, the Finder extension and the Services menu send to the app to
//! show one application (port of Shared/DeepLinkURL.swift and of the reading of the link in
//! PwareCleaner/Logic/DeepLink.swift).

use crate::paths;

/// `<scheme>://<host>?path=<path>`, the path encoded as one query value, so that a name with
/// `&`, `#`, `%` or `+` reaches the app unchanged.
pub fn open_app_link(scheme: &str, host: &str, path: &str) -> String {
    format!("{scheme}://{host}?path={}", percent_encode(path))
}

/// A link read back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub scheme: String,
    pub host: String,
    /// Query items, decoded, in order.
    pub query: Vec<(String, String)>,
}

impl Link {
    pub fn parse(link: &str) -> Option<Link> {
        let (scheme, rest) = link.split_once("://")?;
        // A fragment ends the link (an encoded path never holds a raw '#').
        let rest = rest.split_once('#').map_or(rest, |(before, _)| before);
        let (authority, query) = rest.split_once('?').unwrap_or((rest, ""));
        let host = authority.split_once('/').map_or(authority, |(h, _)| h);
        let query = query
            .split('&')
            .filter(|item| !item.is_empty())
            .map(|item| {
                let (name, value) = item.split_once('=').unwrap_or((item, ""));
                Some((percent_decode(name)?, percent_decode(value)?))
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Link { scheme: scheme.to_lowercase(), host: percent_decode(host)?, query })
    }

    /// The first value of the query item `name`.
    pub fn value(&self, name: &str) -> Option<&str> {
        self.query.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }
}

/// True when `path`, read from a link, is the absolute path of an application (".app").
///
/// Any web page or program can open such a link. Sentinel, the Finder extension and the
/// Services menu only send an application, like a drop on the window. A link that names
/// anything else (a folder, a plug-in, a system extension…) is not followed: it would be
/// shown, with its related files already selected, as an app to remove.
pub fn is_app_path(path: &str) -> bool {
    path.starts_with('/') && paths::extension(path) == Some("app")
}

/// Letters, digits, `-._~` and `/` stay; every other byte is written `%XX`.
fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// `%XX` decoded; '+' stays '+', as URLComponents reads it. None for a broken escape or
/// bytes that are not UTF-8.
fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = text.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// What a link asks the app to do (port of the dispatch of `DeeplinkManager.manage`). The
/// app carries it out; the checks that need the disk (does the path exist, is it a folder)
/// are made then.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum Request {
    /// Show these applications, one after the other.
    ShowApps(Vec<String>),
    /// Show the installed app whose name matches (`contains`, or `exact` by default).
    #[serde(rename_all = "camelCase")]
    ShowAppNamed { name: String, contains: bool },
    OpenMainWindow,
    OpenSettings { page: Option<String> },
    OpenPermissions,
    CheckOrphanedFiles,
    CheckDevEnv { name: Option<String> },
    AppLipo,
    CheckUpdates,
    /// Add or remove a folder of applications (settings change: asked first).
    AppsFolder { add: bool, path: String },
    /// Add or remove an exception of the orphaned files search (settings change: asked first).
    OrphanException { add: bool, path: String },
    RefreshAppsList,
    /// Back to the default settings (asked first).
    ResetSettings,
    /// Nothing to do; the reason is written to the log.
    Ignored(String),
}

impl Request {
    /// True for the requests that change the settings: any app or web page can open a
    /// link, so the app asks before carrying them out.
    pub fn needs_confirmation(&self) -> bool {
        matches!(self, Request::AppsFolder { .. } | Request::OrphanException { .. } | Request::ResetSettings)
    }
}

/// One spelling per application: "/Applications/A.app/" (a file URL of a folder) is
/// "/Applications/A.app", as in the app list.
fn without_trailing_slash(path: String) -> String {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() { path } else { trimmed.to_string() }
}

/// Reads a link opened with the app. `scheme` is the app's own (`pwarecleaner`); a
/// `file://` URL (an app dropped on the Dock icon) shows that app.
pub fn request(link: &str, scheme: &str) -> Request {
    let Some(parsed) = Link::parse(link) else { return Request::Ignored(format!("unreadable link: {link}")) };
    if parsed.scheme == "file" {
        // A file opened with the app (dropped on the Dock icon, "Open With").
        let path = link.split_once("://").map_or("", |(_, rest)| rest);
        let path = path.split(['?', '#']).next().unwrap_or("");
        let path = path.split_once('/').map_or("", |(_, p)| p);
        let path = without_trailing_slash(percent_decode(&format!("/{path}")).unwrap_or_default());
        return if is_app_path(&path) { Request::ShowApps(vec![path]) } else { Request::Ignored(format!("not an application: {path}")) };
    }
    if parsed.scheme != scheme {
        return Request::Ignored(format!("not a link of this app: {link}"));
    }
    let change = |add_remove: &Link| -> Option<(bool, String)> {
        let action = add_remove.query.iter().find(|(n, _)| n == "add" || n == "remove")?;
        Some((action.0 == "add", add_remove.value("path")?.to_string()))
    };
    match parsed.host.as_str() {
        "openPwareCleaner" => Request::OpenMainWindow,
        "openSettings" => Request::OpenSettings { page: parsed.value("name").map(String::from) },
        "openPermissions" => Request::OpenPermissions,
        "checkOrphanedFiles" => Request::CheckOrphanedFiles,
        "checkDevEnv" => Request::CheckDevEnv { name: parsed.value("name").map(String::from) },
        "appLipo" => Request::AppLipo,
        "checkUpdates" => Request::CheckUpdates,
        "refreshAppsList" => Request::RefreshAppsList,
        "resetSettings" => Request::ResetSettings,
        "appsPaths" => match change(&parsed) {
            Some((add, path)) => Request::AppsFolder { add, path },
            None => Request::Ignored("Missing 'add' or 'remove' action, or 'path' query item for appsPaths.".into()),
        },
        "orphanedPaths" => match change(&parsed) {
            Some((add, path)) => Request::OrphanException { add, path },
            None => Request::Ignored("Missing 'add' or 'remove' action, or 'path' query item for orphanedPaths.".into()),
        },
        // uninstallApp, and any other host (Sentinel, the Finder extension, the Services menu
        // send "openApp" or the app's identifier): an application by its path or its name.
        _ => {
            if let Some(path) = parsed.value("path") {
                if is_app_path(path) {
                    Request::ShowApps(vec![without_trailing_slash(path.to_string())])
                } else {
                    Request::Ignored(format!("sent path is not an application: {path}"))
                }
            } else if let Some(name) = parsed.value("name") {
                match parsed.value("matchType").map(str::to_lowercase).as_deref().unwrap_or("exact") {
                    "exact" => Request::ShowAppNamed { name: name.to_lowercase(), contains: false },
                    "contains" => Request::ShowAppNamed { name: name.to_lowercase(), contains: true },
                    other => Request::Ignored(format!("No app found matching the name '{name}' with matchType: {other}")),
                }
            } else {
                Request::Ignored("No valid query items for 'path' or 'name' found in the URL.".into())
            }
        }
    }
}

/// The installed app a `ShowAppNamed` request names: the first whose name matches, in the
/// order of the list.
pub fn app_named<'a>(names_and_paths: &'a [(String, String)], name: &str, contains: bool) -> Option<&'a str> {
    names_and_paths
        .iter()
        .find(|(n, _)| {
            let n = n.to_lowercase();
            if contains { n.contains(name) } else { n == name }
        })
        .map(|(_, p)| p.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    const AWKWARD_PATHS: &[&str] = &[
        "/Applications/Plain.app",
        "/Applications/With Space.app",
        "/Applications/Tom & Jerry.app",
        "/Applications/Issue #1.app",
        "/Applications/Why?.app",
        "/Applications/a=b+c.app",
        "/Applications/100%.app",
        "/Applications/Café ☕️.app",
        "/Users/me/.Trash/A & B #2?.app",
    ];

    // The checks of DeepLinkTests.
    #[test]
    fn the_app_reads_back_the_path() {
        for path in AWKWARD_PATHS {
            let link = Link::parse(&open_app_link("pwarecleaner", "openApp", path)).unwrap();
            assert_eq!(link.value("path"), Some(*path));
        }
        let link = Link::parse(&open_app_link("pwarecleaner", "com.example.App", "/Applications/Tom & Jerry.app")).unwrap();
        assert_eq!(link.scheme, "pwarecleaner");
        assert_eq!(link.host, "com.example.App");
        assert_eq!(link.query.len(), 1, "a single query item even when the path contains &");
    }

    #[test]
    fn links_written_by_url_components_are_read() {
        // URLComponents leaves '+', '&' in the value encoded as %26, and spaces as %20.
        let link = Link::parse("pwarecleaner://openApp?path=/Applications/a%3Db+c%20%26%20d.app").unwrap();
        assert_eq!(link.value("path"), Some("/Applications/a=b+c & d.app"));
        assert!(Link::parse("pwarecleaner://openApp?path=%E9").is_none(), "not UTF-8");
        assert!(Link::parse("pwarecleaner://openApp?path=%4").is_none(), "broken escape");
        assert!(Link::parse("not a link").is_none());
    }

    #[test]
    fn only_applications_are_followed() {
        for path in AWKWARD_PATHS {
            assert!(is_app_path(path), "{path}");
        }
        assert!(is_app_path("/Applications/Some.app/"), "an application written with a trailing slash");
        for path in [
            "/Users/me/Documents",
            "/Library/Extensions/Some.kext",
            "/Library/Frameworks/Some.framework",
            "/Library/PreferencePanes/Some.prefPane",
            "/Users/me/Library/Application Support/Thing.bundle",
            "/Applications/Some.app/Contents/Info.plist",
            "/Applications/Some.app/../../Users/me/Documents",
            "/Applications/Some.application",
            "Applications/Relative.app",
            "",
        ] {
            assert!(!is_app_path(path), "{path:?}");
        }
    }

    #[test]
    fn requests_read_from_links() {
        use super::{request, Request::*};
        let s = "pwarecleaner";
        assert_eq!(request("pwarecleaner://openApp?path=/Applications/A%20B.app", s), ShowApps(vec!["/Applications/A B.app".into()]));
        assert_eq!(request("pwarecleaner://uninstallApp?path=/Applications/A.app", s), ShowApps(vec!["/Applications/A.app".into()]));
        assert!(matches!(request("pwarecleaner://openApp?path=/Library/LaunchDaemons", s), Ignored(_)), "only applications");
        assert_eq!(request("pwarecleaner://uninstallApp?name=Some%20App", s), ShowAppNamed { name: "some app".into(), contains: false });
        assert_eq!(request("pwarecleaner://x?name=app&matchType=Contains", s), ShowAppNamed { name: "app".into(), contains: true });
        assert!(matches!(request("pwarecleaner://x?name=app&matchType=regex", s), Ignored(_)));
        assert!(matches!(request("pwarecleaner://uninstallApp", s), Ignored(_)));
        assert_eq!(request("pwarecleaner://openSettings?name=Folders", s), OpenSettings { page: Some("Folders".into()) });
        assert_eq!(request("pwarecleaner://openSettings", s), OpenSettings { page: None });
        assert_eq!(request("pwarecleaner://checkOrphanedFiles", s), CheckOrphanedFiles);
        assert_eq!(request("pwarecleaner://appsPaths?add&path=/Volumes/Apps", s), AppsFolder { add: true, path: "/Volumes/Apps".into() });
        assert_eq!(request("pwarecleaner://orphanedPaths?remove=1&path=/x", s), OrphanException { add: false, path: "/x".into() });
        assert!(matches!(request("pwarecleaner://appsPaths?path=/x", s), Ignored(_)), "add or remove is required");
        assert!(request("pwarecleaner://resetSettings", s).needs_confirmation());
        assert!(request("pwarecleaner://appsPaths?add&path=/x", s).needs_confirmation());
        assert!(!request("pwarecleaner://checkUpdates", s).needs_confirmation());
        assert_eq!(request("file:///Applications/Some%20App.app/", s), ShowApps(vec!["/Applications/Some App.app".into()]));
        assert_eq!(request("pwarecleaner://openApp?path=/Applications/A.app//", s), ShowApps(vec!["/Applications/A.app".into()]));
        assert!(matches!(request("file:///Users/a/Documents/x.pdf", s), Ignored(_)));
        assert!(matches!(request("otherapp://openApp?path=/Applications/A.app", s), Ignored(_)), "another app's links");
        assert!(matches!(request("https://example.com/Some.app", s), Ignored(_)));
        assert_eq!(request("file://localhost/Applications/A.app?x#y", s), ShowApps(vec!["/Applications/A.app".into()]));
    }

    #[test]
    fn apps_found_by_name() {
        let apps = vec![("Some App".to_string(), "/Applications/Some App.app".to_string()), ("Other".into(), "/Applications/Other.app".into())];
        assert_eq!(super::app_named(&apps, "some app", false), Some("/Applications/Some App.app"));
        assert_eq!(super::app_named(&apps, "some", false), None);
        assert_eq!(super::app_named(&apps, "the", true), Some("/Applications/Other.app"));
    }
}
