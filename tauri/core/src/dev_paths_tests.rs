use std::collections::{BTreeMap, BTreeSet};

use super::*;

fn s(items: &[&str]) -> Vec<String> {
    items.iter().map(|i| i.to_string()).collect()
}

/// A fake disk: folders with their names, files with None.
fn with_disk<R>(items: &[(&str, Option<&[&str]>)], body: impl FnOnce(&Disk) -> R) -> R {
    let map: BTreeMap<String, Option<Vec<String>>> = items.iter().map(|(p, n)| (p.to_string(), n.map(s))).collect();
    let entries = |p: &str| map.get(p).cloned();
    body(&Disk { entries: &entries })
}

#[test]
fn tilde_and_trailing_slash() {
    assert_eq!(expand("~/.cargo/", "/Users/n"), "/Users/n/.cargo");
    assert_eq!(expand("~", "/Users/n"), "/Users/n");
    assert_eq!(expand("~other/x", "/Users/n"), "~other/x");
    assert_eq!(expand("/nix/store/", "/Users/n"), "/nix/store");
}

#[test]
fn wildcards_are_made_concrete() {
    let disk = [
        ("/Users/n/Library/Caches/Google", Some(&["AndroidStudio2025.1", "AndroidStudio2026.2", "Chrome", ".DS_Store"][..])),
        ("/Users/n/Library/Caches/Google/AndroidStudio2025.1", Some(&["a"][..])),
        ("/Users/n/Library/Caches/Google/AndroidStudio2026.2", Some(&[][..])),
        ("/Users/n/.gem/ruby", Some(&["3.3.0", "3.4.0"][..])),
        ("/Users/n/.gem/ruby/3.3.0", Some(&["gems"][..])),
        ("/Users/n/.gem/ruby/3.4.0", Some(&[".DS_Store"][..])),
        ("/Users/n/.cargo", Some(&["bin", "registry"][..])),
        ("/Users/n/.cargo/registry", Some(&["cache"][..])),
    ];
    with_disk(&disk, |disk| {
        assert_eq!(
            matches("~/Library/Caches/Google/AndroidStudio*/", "/Users/n", disk),
            s(&["/Users/n/Library/Caches/Google/AndroidStudio2025.1", "/Users/n/Library/Caches/Google/AndroidStudio2026.2"])
        );
        assert_eq!(matches("~/.gem/ruby/*/", "/Users/n", disk), s(&["/Users/n/.gem/ruby/3.3.0", "/Users/n/.gem/ruby/3.4.0"]));
        assert_eq!(matches("~/.cargo/", "/Users/n", disk), s(&["/Users/n/.cargo"]));
        assert!(matches("~/.npm/", "/Users/n", disk).is_empty());
        // Empty folders (only .DS_Store) are not listed.
        let all = environments("/Users/n", disk);
        assert_eq!(all["Android Studio"], [("/Users/n/Library/Caches/Google/AndroidStudio2025.1".to_string(), Data)]);
        assert_eq!(all["Ruby Gems"], [("/Users/n/.gem/ruby/3.3.0".to_string(), Data)]);
        assert_eq!(all["Cargo"], [("/Users/n/.cargo".to_string(), Data), ("/Users/n/.cargo/registry".to_string(), Cache)]);
        assert!(all["Npm"].is_empty());
        assert_eq!(all.len(), LIBRARY.len());
    });
}

#[test]
fn what_the_folders_hold() {
    let all: Vec<(Kind, &str)> = LIBRARY.iter().flat_map(|(_, folders)| folders.iter().copied()).collect();
    let kind = |path: &str| all.iter().find(|(_, p)| *p == path).map(|(k, _)| *k);
    // A folder with settings, programs or data in it is never shown as a cache.
    for (holder, folder) in &all {
        let inside = format!("{}/", folder.trim_end_matches('/'));
        for (held, path) in all.iter().filter(|(_, p)| p.len() > inside.len() && p.starts_with(&inside)) {
            assert!(*holder == Data || *held != Data, "{folder} holds {path}");
        }
    }
    // Each folder is listed once: its kind does not depend on the order of the list.
    let once: BTreeSet<&str> = all.iter().map(|(_, p)| p.trim_end_matches('/')).collect();
    assert_eq!(once.len(), all.len());
    assert_eq!(kind("~/Library/Developer/Xcode/DerivedData/"), Some(Cache));
    assert_eq!(kind("~/Library/Caches/org.swift.swiftpm/"), Some(Cache));
    for kept in ["~/Library/Developer/Xcode/Archives/", "~/Library/Application Support/Code/User", "~/.cargo/", "/nix/store/", "~/.config/uv/"] {
        assert_eq!(kind(kept), Some(Data), "{kept}");
    }
    // In ~/Library/Caches, yet not only caches: the Local History of the JetBrains IDEs, the
    // virtual environments of Poetry, the localStorage of Deno.
    for kept in ["~/Library/Caches/JetBrains/", "~/Library/Caches/Google/AndroidStudio*/", "~/Library/Caches/pypoetry/", "~/Library/Caches/deno"] {
        assert_eq!(kind(kept), Some(Data), "{kept}");
    }
}

#[test]
fn middle_wildcard() {
    let disk = [("/a", Some(&["x", "y"][..])), ("/a/x", Some(&["cache"][..])), ("/a/x/cache", Some(&["f"][..])), ("/a/y", Some(&[][..]))];
    with_disk(&disk, |disk| assert_eq!(matches("/a/*/cache/", "/h", disk), s(&["/a/x/cache"])));
}

#[test]
fn nested_paths_are_moved_once() {
    let paths = s(&["/C/Code/Cache", "/C/Code", "/C/CodeX", "/C/Code"]);
    assert_eq!(outermost(&paths), s(&["/C/Code", "/C/CodeX"]));
}

#[test]
fn workspace_folders() {
    assert_eq!(workspace_storage("VS Code"), Some("Code"));
    assert_eq!(workspace_storage("Zed"), None);
    assert_eq!(workspace_folder(r#"{"folder":"file:///Users/n/My%20Project"}"#).as_deref(), Some("/Users/n/My Project"));
    assert_eq!(workspace_folder(r#"{"folder":"file:///Users/n/C++"}"#).as_deref(), Some("/Users/n/C++"));
    assert_eq!(workspace_folder(r#"{"folder":"file:///Users/n/%C3%A9t%C3%A9"}"#).as_deref(), Some("/Users/n/été"));
    assert_eq!(workspace_folder(r#"{"folder":"vscode-remote://ssh-remote%2Bhost/home/x"}"#), None);
    assert_eq!(workspace_folder(r#"{"workspace":"file:///Users/n/a.code-workspace"}"#), None);
    assert_eq!(workspace_folder("not json"), None);

    let exists = |p: &str| ["/Volumes/Data", "/Users/n/here"].contains(&p);
    assert!(!project_gone("/Users/n/here", &exists));
    assert!(project_gone("/Users/n/gone", &exists));
    assert!(project_gone("/Volumes/Data/gone", &exists));
    assert!(!project_gone("/Volumes/Unplugged/project", &exists));
}

#[test]
fn pip_output() {
    let list = "WARNING: something\n[{\"name\": \"PyYAML\", \"version\": \"6.0.2\"}, {\"name\": \"pip\", \"version\": \"25.3\"}]";
    assert_eq!(
        parse_pip_list(list),
        Some(vec![PipPackage { name: "PyYAML".into(), version: "6.0.2".into() }, PipPackage { name: "pip".into(), version: "25.3".into() }])
    );
    assert_eq!(parse_pip_list("error"), None);
    assert_eq!(normalized_name("Py_YAML..x"), "py-yaml-x");
    assert_eq!(normalized_name("zope.interface"), "zope-interface");
    let sizes = parse_pip_sizes("noise\n{\"pyyaml\": 4096, \"pip\": 12288}\n");
    assert_eq!(sizes.get("pyyaml"), Some(&4096));
    assert!(parse_pip_sizes("").is_empty());
}
