use super::*;

fn temp(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("pware-brew-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.to_string_lossy().into_owned()
}

fn write(path: &str, content: &str) {
    std::fs::create_dir_all(Path::new(path).parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

#[test]
fn versions() {
    assert_eq!(strip_revision("0.14.1,fc796f5b"), "0.14.1");
    assert_eq!(strip_revision("4.1.0+8404-main"), "4.1.0");
    assert_eq!(strip_revision("2.14.1_1"), "2.14.1");
    assert_eq!(strip_revision("141.0.7390.122-1.1"), "141.0.7390.122");
    assert_eq!(strip_revision("1.0b5"), "1.0b5");
    assert_eq!(strip_revision("v1.2.3"), "v1.2.3");
    assert_eq!(strip_revision("1.2."), "1.2");
    assert_eq!(pkg_version("12.2.0_1"), ("12.2.0", 1));
    assert_eq!(pkg_version("12.2.0"), ("12.2.0", 0));
    assert_eq!(compare_pkg_versions("2.14.1_1", "2.14.1"), Ordering::Greater);
    assert_eq!(compare_pkg_versions("2.14.0_3", "2.14.1"), Ordering::Less);
    // The Swift app took the last name in text order: 1.9 after 1.10.
    assert_eq!(newest_version(["1.9", "1.10", ".DS_Store"]), Some("1.10"));
    assert!(brew_update_available("4.6.19", "4.6.20"));
    assert!(brew_update_available("4.6.19", "5.0.0"));
    assert!(!brew_update_available("4.6.19", "4.6.19"));
    assert!(!brew_update_available("4.6", "4.7.0"));
}

#[test]
fn installed_packages_and_taps() {
    let prefix = temp("prefix");
    write(&format!("{prefix}/Cellar/wget/1.9/INSTALL_RECEIPT.json"), "{}");
    write(
        &format!("{prefix}/Cellar/wget/1.10/INSTALL_RECEIPT.json"),
        r#"{"installed_on_request":true,"runtime_dependencies":[{"full_name":"openssl@3"},{"full_name":"libidn2"}]}"#,
    );
    write(&format!("{prefix}/Cellar/wget/1.10/.brew/wget.rb"), "class Wget < Formula\n  desc \"Internet file retriever\"\n  homepage \"x\"\n");
    write(&format!("{prefix}/var/homebrew/pinned/wget"), "");
    let wget = installed_formula(&prefix, "wget").unwrap();
    assert_eq!(wget.version, "1.10");
    assert_eq!(wget.description.as_deref(), Some("Internet file retriever"));
    assert!(wget.is_pinned && wget.installed_on_request && !wget.is_cask);
    assert_eq!(formula_receipt(r#"{"runtime_dependencies":[{"full_name":"a"}]}"#).runtime_dependencies, ["a"]);

    let meta = format!("{prefix}/Caskroom/firefox/.metadata");
    write(&format!("{meta}/146.0/20261201/Casks/firefox.rb"), "cask \"firefox\" do\n  name \"Old\"\nend");
    write(&format!("{meta}/147.0.1_1/20261215/Casks/firefox.json"), "{\"name\": [\"x\"]}\n  name \"Mozilla Firefox\"\n  desc \"Web browser\"");
    write(&format!("{meta}/INSTALL_RECEIPT.json"), r#"{"source":{"tap":"homebrew/cask","path":"/x/firefox.rb"}}"#);
    let firefox = installed_cask(&prefix, "firefox").unwrap();
    assert_eq!(firefox.version, "147.0.1");
    assert_eq!(firefox.display_name.as_deref(), Some("Mozilla Firefox"));
    assert_eq!(firefox.tap.as_deref(), Some("homebrew/cask"));
    assert_eq!(receipt_source(r#"{"tap":"user/tap"}"#), (Some("user/tap".into()), None));
    #[cfg(unix)]
    std::os::unix::fs::symlink(format!("{prefix}/Caskroom/firefox"), format!("{prefix}/Caskroom/firefox-old")).unwrap();
    assert!(installed_cask(&prefix, "firefox-old").is_none());
    assert_eq!(installed_names(&prefix, false), ["wget"]);

    for tap in ["homebrew/homebrew-core", "user/homebrew-tools", "user/plain", "user/notgit"] {
        std::fs::create_dir_all(format!("{prefix}/Library/Taps/{tap}")).unwrap();
        if !tap.ends_with("notgit") {
            std::fs::create_dir_all(format!("{prefix}/Library/Taps/{tap}/.git")).unwrap();
        }
    }
    assert_eq!(taps(&prefix), ["homebrew/core", "user/plain", "user/tools"]);
    assert_eq!(tap_folder("/opt/homebrew", "user/tools"), "/opt/homebrew/Library/Taps/user/homebrew-tools");
    let tools = tap_folder(&prefix, "user/tools");
    write(&format!("{tools}/Formula/a/alpha.rb"), "");
    write(&format!("{tools}/Formula/beta.rb"), "");
    write(&format!("{tools}/Casks/g/gamma.rb"), "");
    write(&format!("{tools}/README.md"), "");
    assert_eq!(tap_packages(&prefix, "user/tools"), (vec!["alpha".into(), "beta".into()], vec!["gamma".into()]));
    // A tap with its formulae at its top.
    write(&format!("{}/delta.rb", tap_folder(&prefix, "user/plain")), "");
    assert_eq!(tap_packages(&prefix, "user/plain").0, ["delta"]);
    let _ = std::fs::remove_dir_all(&prefix);
}

#[test]
fn cleanup() {
    let home = temp("home");
    let cache = format!("{home}/Library/Caches/Homebrew");
    write(&format!("{cache}/downloads/abc--wget.tar.gz"), "x");
    write(&format!("{cache}/Cask/x.dmg"), "x");
    write(&format!("{cache}/wget--1.10.tar.gz"), "x");
    write(&format!("{cache}/.cleaned"), "");
    write(&format!("{cache}/node--20/x"), "x");
    write(&format!("{cache}/api/formula.jws.json"), "{}");
    write(&format!("{home}/Library/Logs/Homebrew/wget/01.log"), "x");
    let mut items: Vec<String> = cleanup_items(&home).into_iter().map(|p| p[cache.len().min(p.len())..].to_string()).collect();
    items.sort();
    assert!(items.contains(&"/downloads/abc--wget.tar.gz".to_string()));
    assert!(items.contains(&"/Cask".to_string()));
    assert!(items.contains(&"/wget--1.10.tar.gz".to_string()));
    assert!(items.contains(&"/node--20".to_string()));
    assert!(!items.iter().any(|i| i.contains(".cleaned") || i.contains("/api")));
    assert_eq!(items.len(), 5);
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn texts_of_brew() {
    assert_eq!(description("  desc \"A \\\"tool\"\n"), Some("A \\".into()));
    assert_eq!(cask_display_name("  basename \"x\"\n  name \"Real\""), Some("Real".into()));
    assert!(doctor_is_healthy("Your system is ready to brew."));
    assert!(analytics_enabled("") && analytics_enabled("false") && !analytics_enabled("true\n"));
    assert!(is_authentication_failure("Sorry, try again.\n"));
    assert!(!is_authentication_failure("==> Pouring wget"));

    let error = "Error: Refusing to uninstall /opt/homebrew/Cellar/openssl@3/3.4.0\nbecause it is required by curl and wget, which are currently installed.";
    assert_eq!(
        dependency_conflict(error, "openssl@3"),
        Some(BrewError::DependencyConflict { package: "openssl@3".into(), dependents: vec!["curl".into(), "wget".into()] })
    );
    assert_eq!(dependency_conflict("Error: nope", "x"), None);
    let exists = "Error: It seems there is already an App at '/Applications/Firefox.app'.";
    assert_eq!(app_already_exists(exists, "firefox"), Some(BrewError::AppAlreadyExists { package: "firefox".into(), path: "/Applications/Firefox.app".into() }));
    let conflict = "Error: Cannot install gnupg because conflicting formulae are installed.\n  gpg2: because both install the same binaries\n\nPlease `brew unlink gpg2` before continuing.";
    assert_eq!(formula_conflict(conflict, "gnupg"), Some(BrewError::FormulaConflict { package: "gnupg".into(), conflicts: "gpg2".into() }));

    let stderr = "==> Uninstalling Cask x\nWarning: The following files could not be trashed, please do so manually:\n  ~/Library/Containers/com.x\n  /Library/Other\n\nWarning: Another one\n  detail\n==> Removing files";
    let found = warnings(stderr);
    assert_eq!(found.len(), 5);
    let paths = paths_brew_could_not_trash(&found, "/Users/me", &|p| p.starts_with("/Users/me"));
    assert_eq!(paths, ["/Users/me/Library/Containers/com.x"]);
    assert_eq!(without_could_not_trash(&found), ["Warning: Another one", "  detail"]);
}

#[test]
fn password_checks() {
    let now = 1_800_000_000.0;
    let expiry = |s: f64| format!("{}", now + s).into_bytes();
    assert!(password_expired(Some(&expiry(-1.0)), now));
    assert!(password_expired(Some(&expiry(-86_400.0 * 30.0)), now));
    assert!(!password_expired(Some(&expiry(240.0)), now));
    assert!(!password_expired(Some(&expiry(86_400.0 * 2.0)), now));
    assert!(password_expired(None, now));
    assert!(password_expired(Some(b"soon"), now));
    assert!(password_expired(Some(&[0xff, 0xfe]), now));

    assert_eq!(password_cache_seconds(None), 300.0);
    assert_eq!(password_cache_seconds(Some(br#"{"value":2,"unit":"Hours"}"#)), 7200.0);
    assert_eq!(password_cache_seconds(Some(br#"{"value":1,"unit":"Days"}"#)), 86_400.0);
    assert_eq!(password_cache_seconds(Some(b"x")), 300.0);

    let app = "/Applications/PwareCleaner.app/Contents/MacOS/PwareCleaner";
    let from_app = AskPassCaller { ancestors: vec![SUDO.into(), "/opt/homebrew/Library/Homebrew/vendor/portable-ruby/bin/ruby".into(), app.into()] };
    assert!(from_app.is_sudo() && from_app.is_started_by(app));
    assert_eq!(from_app.description(), "ruby ← PwareCleaner");
    let direct = AskPassCaller { ancestors: vec!["/bin/zsh".into(), app.into()] };
    assert!(!direct.is_sudo() && !direct.is_started_by(app));
    let other = AskPassCaller { ancestors: vec![SUDO.into(), "/bin/bash".into(), "/sbin/launchd".into()] };
    assert!(other.is_sudo() && !other.is_started_by(app));
    assert!(!other.is_started_by(UNKNOWN_PROCESS));
    assert_eq!(AskPassCaller { ancestors: vec![SUDO.into()] }.description(), "?");
}
