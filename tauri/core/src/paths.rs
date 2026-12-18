//! Path helpers that behave like the Foundation calls the Swift app used
//! (`NSString.pathComponents`, `deletingPathExtension`, `lastPathComponent`).

/// Components as `NSString.pathComponents` gives them: `"/a/b"` → `["/", "a", "b"]`.
/// Repeated slashes count as one; a trailing slash adds nothing.
pub fn components(path: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    if path.starts_with('/') {
        parts.push("/");
    }
    parts.extend(path.split('/').filter(|p| !p.is_empty()));
    parts
}

/// Last component, without a trailing slash (`"/a/b.app/"` → `"b.app"`).
pub fn last_component(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or("")
}

/// Extension of the last component, without the dot (`"Foo.app"` → `Some("app")`).
/// A name that starts with its only dot (".Trash") has no extension.
pub fn extension(path: &str) -> Option<&str> {
    let name = last_component(path);
    match name.rfind('.') {
        Some(0) | None => None,
        Some(i) => Some(&name[i + 1..]),
    }
}

/// The path without the extension of its last component.
pub fn deleting_extension(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    match extension(trimmed) {
        Some(ext) => &trimmed[..trimmed.len() - ext.len() - 1],
        None => trimmed,
    }
}

/// The path as `URL(fileURLWithPath:).standardizedFileURL.path` gives it: `.` and `..` removed,
/// repeated and trailing slashes dropped. Links are not resolved. A relative path is taken
/// from the current directory, as Foundation does.
pub fn standardized(path: &str) -> String {
    let absolute = if path.starts_with('/') {
        path.to_string()
    } else {
        let cwd = std::env::current_dir().map(|d| d.to_string_lossy().into_owned()).unwrap_or_else(|_| "/".into());
        format!("{cwd}/{path}")
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in absolute.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    format!("/{}", parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standardizing() {
        assert_eq!(standardized("/Users/a/"), "/Users/a");
        assert_eq!(standardized("/Users/a/./b/../c"), "/Users/a/c");
        assert_eq!(standardized("//x//y"), "/x/y");
        assert_eq!(standardized("/"), "/");
    }

    #[test]
    fn components_match_foundation() {
        assert_eq!(components("/Volumes/Games/x.app"), ["/", "Volumes", "Games", "x.app"]);
        assert_eq!(components("/a//b/"), ["/", "a", "b"]);
        assert_eq!(components("a/b"), ["a", "b"]);
        assert_eq!(components("/"), ["/"]);
    }

    #[test]
    fn extensions() {
        assert_eq!(extension("/Applications/Foo.app"), Some("app"));
        assert_eq!(extension("/Users/x/.Trash"), None);
        assert_eq!(extension("/a/b"), None);
        assert_eq!(deleting_extension("/Downloads/Install Foo.app"), "/Downloads/Install Foo");
        assert_eq!(deleting_extension("/a/b"), "/a/b");
        assert_eq!(last_component("/a/b.app/"), "b.app");
    }
}
