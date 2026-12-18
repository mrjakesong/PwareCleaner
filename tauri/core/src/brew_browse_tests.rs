use super::*;
use serde_json::json;

#[test]
fn codename_from_homebrew_table_or_known_names() {
    let rb = "class MacOSVersion\n  SYMBOLS = T.let({\n    golden_gate: \"27\",\n    tahoe:       \"26\",\n    sequoia:     \"15\",\n    catalina:    \"10.15\",\n  }.freeze, T::Hash[Symbol, String])\n";
    assert_eq!(macos_codename(27, Some(rb)), "golden_gate");
    assert_eq!(macos_codename(15, Some(rb)), "sequoia");
    // Without Homebrew's table: the newest known name for a newer macOS, as Swift did.
    assert_eq!(macos_codename(27, None), "tahoe");
    assert_eq!(macos_codename(14, Some("no table")), "sonoma");
}

#[test]
fn versions_of_casks_and_formulae() {
    let cask = json!({"version": "1.0,abc", "bundle_version": "100", "variations": {"arm64_sequoia": {"version": "1.1"}, "sequoia": {"version": "1.0.5"}}});
    assert_eq!(variation_version(&cask, "sequoia", true).as_deref(), Some("1.1"));
    assert_eq!(variation_version(&cask, "sequoia", false).as_deref(), Some("1.0.5"));
    assert_eq!(variation_version(&cask, "tahoe", true).as_deref(), Some("1.0,abc"));
    assert_eq!(latest_from_api(&cask, true, "tahoe", true), Some(Latest { version: "1.0".into(), bundle_version: Some("100".into()) }));
    let formula = json!({"versions": {"stable": "2.4"}, "revision": 1});
    assert_eq!(latest_from_api(&formula, false, "tahoe", true).unwrap().version, "2.4_1");
    assert!(formula_outdated("2.4", "2.4_1"));
    assert!(!formula_outdated("2.10", "2.9_3"));
}

#[test]
fn outdated_casks_use_the_app_and_its_bundle_version() {
    let latest = Latest { version: "116.0.7".into(), bundle_version: Some("200".into()) };
    // The app updated itself past Homebrew's record: not outdated.
    let app = AppVersion { version: "116.0.7".into(), build: Some("200".into()) };
    assert_eq!(cask_outdated("116.0.6", Some(&app), &latest), None);
    // Fewer numbers in the app: Homebrew's record counts.
    let short = AppVersion { version: "116.0".into(), build: Some("199".into()) };
    assert_eq!(cask_outdated("116.0.6", Some(&short), &latest).as_deref(), Some("116.0.6"));
    // Same version, newer build.
    let same = AppVersion { version: "116.0.7".into(), build: Some("199".into()) };
    assert_eq!(cask_outdated("116.0.7", Some(&same), &latest).as_deref(), Some("116.0.7"));
    assert_eq!(cask_outdated("116.0.7", None, &latest), None);
    assert_eq!(cask_outdated("latest", None, &Latest { version: "latest".into(), bundle_version: None }), None);
}

#[test]
fn tap_files_and_cask_apps() {
    let rb = "class Foo < Formula\n  # version \"0.1\"\n  version \"1.2.3\"\n  revision 2\n  url \"x\"\nend\n";
    assert_eq!(rb_version(rb, false).as_deref(), Some("1.2.3_2"));
    assert_eq!(rb_version("cask \"x\" do\n  version \"4.5,123\"\nend", true).as_deref(), Some("4.5"));
    assert_eq!(rb_version("url \"x\"", false), None);
    let cask = json!({"artifacts": [{"app": ["Foo.app", {"target": "Bar Desktop.app"}]}, {"uninstall": [{"quit": "x"}]}, {"app": ["Foo.app"]}]});
    assert_eq!(cask_app_names(&cask), ["Foo.app", "Bar Desktop.app"]);
    assert_eq!(cask_app_names_rb("  app \"Foo.app\"\n  app \"Bar.app\", target: \"Baz.app\"\n  binary \"x\""), ["Foo.app", "Baz.app"]);
}

#[test]
fn jws_and_details() {
    let payload = json!([{"name": "wget", "desc": "Get", "versions": {"stable": "1.25"}}, {"name": "Awk", "versions": {"stable": "1"}}]).to_string();
    let jws = json!({"payload": payload, "signatures": []}).to_string();
    let found = parse_jws(&jws, false, "tahoe", true).unwrap();
    assert_eq!(found.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Awk", "wget"]);
    assert_eq!(found[1].version.as_deref(), Some("1.25"));
    assert!(parse_jws("{}", true, "tahoe", true).is_none());

    let formula = json!({
        "desc": "d", "versions": {"stable": "1.0"}, "requirements": [{"name": "xcode", "version": "15.0"}],
        "bottle": {"stable": {"files": {"arm64_tahoe": {}, "sonoma": {}}}},
        "keg_only": true, "keg_only_reason": {"reason": ":provided_by_macos", "explanation": ""},
        "uses_from_macos": ["zlib", {"bison": "build"}], "service": {"run": ["/bin/x", "--y"], "keep_alive": {"always": true}},
        "analytics": {"install": {"30d": {"wget": 10, "wget --HEAD": 2}}}
    });
    let details = details(&formula, "wget", false, "tahoe", true);
    assert!(details.bottled);
    assert_eq!(details.requirements.as_deref(), Some("xcode (15.0)"));
    assert_eq!(details.keg_only_reason.as_deref(), Some(":provided_by_macos"));
    assert_eq!(details.keg_only_explanation, None);
    assert_eq!(details.uses_from_macos, ["zlib", "bison"]);
    assert_eq!(details.service.as_ref().unwrap().run, ["/bin/x", "--y"]);
    assert_eq!(details.analytics.as_ref().unwrap().install30d, Some(12));
    assert!(!super::details(&formula, "wget", false, "sequoia", true).bottled);

    let cask = json!({
        "name": ["Foo"], "version": "2", "conflicts_with": {"cask": ["bar"]}, "depends_on": {"macos": {">=": ["12"]}, "arch": [{"type": "arm", "bits": 64}]},
        "artifacts": [{"app": ["Foo.app"]}, {"zap": []}], "analytics": {"install": {"30d": {"foo": 5}}}
    });
    let details = super::details(&cask, "foo", true, "tahoe", true);
    assert_eq!(details.conflicts, ["bar"]);
    assert_eq!(details.minimum_macos.as_deref(), Some(">= 12"));
    assert_eq!(details.architecture.as_deref(), Some("arm"));
    assert_eq!(details.artifacts, ["app", "zap"]);
    assert_eq!(details.analytics.unwrap().install30d, Some(5));
}

#[test]
fn homebrew_7_packages_file() {
    // The shape of api/internal/packages.arm64_golden_gate.jws.json (Homebrew 7.0.21).
    let payload = json!({
        "metadata": {"homebrew_version": "7.0.21", "bottle_tag": "arm64_golden_gate"},
        "formulae": {"hello": {"desc": "GNU hello", "stable_version": "2.12.3"}, "awk": {"stable_version": "1"}},
        "casks": {"firefox": {"desc": "Web browser", "names": ["Mozilla Firefox"], "version": "162.0.1",
            "raw_artifacts": [[":uninstall", {":quit": "org.mozilla.firefox"}], [":app", ["Firefox.app"]], [":app", ["X.app", {":target": "Y.app"}]]]}}
    })
    .to_string();
    let jws = json!({"payload": payload, "signatures": []}).to_string();
    let formulae = parse_jws(&jws, false, "golden_gate", true).unwrap();
    assert_eq!(formulae.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["awk", "hello"]);
    assert_eq!(formulae[1].version.as_deref(), Some("2.12.3"));
    let casks = parse_jws(&jws, true, "golden_gate", true).unwrap();
    assert_eq!(casks[0].name, "firefox");
    assert_eq!(casks[0].display_name.as_deref(), Some("Mozilla Firefox"));
    assert_eq!(casks[0].version.as_deref(), Some("162.0.1"));
    let (_, firefox) = jws_packages(&jws, true).unwrap().into_iter().next().unwrap();
    assert_eq!(cask_app_names(&firefox), ["Firefox.app", "X.app", "Y.app"]);
    let hello = json!({"stable_version": "2.12.3"});
    assert_eq!(latest_from_api(&hello, false, "golden_gate", true).unwrap().version, "2.12.3");
}
