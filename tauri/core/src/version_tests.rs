use super::*;
use std::cmp::Ordering::{Equal, Greater, Less};

#[test]
fn sparkle_order() {
    assert_eq!(compare_text("1.3", "1.2"), Greater);
    assert_eq!(compare_text("1.2", "1.3"), Less);
    assert_eq!(compare_text("1.10", "1.9"), Greater);
    assert_eq!(compare_text("1.2A", "1.2B"), Less);
    assert_eq!(compare_text("1.2A", "1.2.2"), Less);
    assert_eq!(compare_text("1.2.3", "1.2A"), Greater);
    assert_eq!(compare_text("1.2", "1.2.0"), Equal);
    assert_eq!(compare_text("1.2", "1.2."), Equal);
    assert_eq!(compare_text("1.2", "1.2.2"), Less);
    assert_eq!(compare_text("1.2.2", "1.2"), Greater);
    // Same number of components: the extra letter is not looked at (as in Sparkle and Swift).
    assert_eq!(compare_text("1.2", "1.2A"), Equal);
    assert_eq!(compare_text("1.2", "1.2.A"), Greater);
    assert_eq!(compare_text("1.0b5", "1.0b4"), Greater);
    assert_eq!(compare_text("2.14.1", "2.14.1"), Equal);
    // A dash separates components (Swift read "-4" as a negative number).
    assert_eq!(compare_text("8.27.2-4", "8.27.2-3"), Greater);
    assert_eq!(compare_text("141.0.7390.122", "141.0.7390.65"), Greater);
}

#[test]
fn build_numbers_and_sanitizing() {
    let a = Version::new(Some("1.2"), Some("41"));
    let b = Version::new(Some("1.2"), Some("40"));
    assert!(a.is_newer_than(&b));
    assert_eq!(Version::of("1.0").compare(&Version::new(None, None)), None);
    assert!(Version::new(None, None).is_empty());
    assert!(!Version::of("1").is_empty());

    // App 1.2 (40), remote "1.2.40": the last part is the build number.
    let app = Version::new(Some("1.2"), Some("40"));
    assert_eq!(Version::of("1.2.40").sanitized(&app), Version::new(Some("1.2"), Some("40")));
    // App 1.2 (123), remote "123": a build number.
    let app = Version::new(Some("1.2"), Some("123"));
    assert_eq!(Version::of("123").sanitized(&app), Version::new(None, Some("123")));
    assert_eq!(Version::of("1.3").sanitized(&app), Version::of("1.3"));
}

#[test]
fn pre_releases() {
    assert!(is_pre_release("1.0.0-beta"));
    assert!(is_pre_release("2.0rc1"));
    assert!(is_pre_release("3.0-alpha.2"));
    assert!(!is_pre_release("1.2.3"));
    assert!(!is_pre_release("Preview 1"));
}
