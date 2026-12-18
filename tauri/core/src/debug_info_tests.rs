use super::*;

#[test]
fn uptime_is_written_as_swift_wrote_it() {
    assert_eq!(format_uptime(59), "0m");
    assert_eq!(format_uptime(3 * 3600 + 4 * 60), "3h 4m");
    assert_eq!(format_uptime(2 * 86_400 + 3 * 3600 + 4 * 60 + 5), "2d 3h 4m");
}

#[test]
fn dates_are_written_in_utc() {
    assert_eq!(date_description(0), "1970-01-01 00:00:00 +0000");
    // 2026-12-18 07:05:09 UTC.
    assert_eq!(date_description(1_797_577_509), "2026-12-18 07:05:09 +0000");
}

#[test]
fn the_system_text_has_every_line() {
    let info = SystemInfo {
        version: "0.1.0".into(),
        build: "0.1.0".into(),
        bundle_identifier: "com.example".into(),
        arm: true,
        memory_usage: "120 MB".into(),
        os_version: "Version 27.3 (Build 25D60)".into(),
        os_build: "27.3.0".into(),
        system_memory: "16 GB".into(),
        cores: 10,
        active_cores: 10,
        uptime_seconds: 3700,
        full_disk_access: false,
        now_seconds: 0,
    };
    let text = system_text(&info);
    assert!(text.contains("Running Architecture: arm64 (Apple Silicon)"));
    assert!(text.contains("Processor Cores: 10 total, 10 active"));
    assert!(text.contains("System Uptime: 1h 1m"));
    assert!(text.contains("Full Disk Access: ✗ Not Granted"));
}

#[test]
fn the_app_text_lists_files_or_none() {
    let mut app = AppDebug { app_name: "Test".into(), arch: "arm".into(), ..AppDebug::default() };
    assert!(app_text(&app).contains("Files (0):\n  (none)"));
    app.files = vec![("/a".into(), "1 KB".into())];
    app.cask = Some("test".into());
    let text = app_text(&app);
    assert!(text.contains("  • /a (1 KB)"));
    assert!(text.contains("  Homebrew: true"));
}

#[test]
fn file_names_follow_the_swift_app() {
    assert_eq!(debug_file_name(Some(("Safari", "18.0")), "x"), "Debug-Safari(v18.0).txt");
    assert_eq!(debug_file_name(None, "2026-12-18_08-00-00"), "PwareCleanerDiagnostics-2026-12-18_08-00-00.txt");
}

#[test]
fn updater_report_has_the_three_sources_and_other_only_when_used() {
    let mut logs = UpdaterLogs::default();
    assert!(logs.is_empty());
    let empty = updater_report(&logs, "18 Dec 2026");
    assert_eq!(empty.matches("(No logs recorded)").count(), 3);
    assert!(!empty.contains("OTHER MESSAGES"));
    assert!(empty.starts_with(&"=".repeat(79)));
    logs.sparkle.push("[08:00:00] Firefox: 150.0 found".into());
    logs.other.push("bridge line".into());
    let full = updater_report(&logs, "18 Dec 2026");
    assert!(full.contains("SPARKLE UPDATE DETECTOR\n"));
    assert!(full.contains("  [08:00:00] Firefox: 150.0 found\n"));
    assert!(full.contains("OTHER MESSAGES"));
    assert!(full.ends_with(&format!("END OF DEBUG LOG\n{}\n", "=".repeat(79))));
}
