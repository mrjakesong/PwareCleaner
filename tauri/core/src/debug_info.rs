//! The texts of Help › Export Debug Info and Export Updater Debug Log (port of
//! `getSystemDebugString` of Logic/Utilities.swift and `AppInfo.getDebugString` of
//! Logic/AppState.swift).

/// What the system text shows; the sizes come already written ("16 GB").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemInfo {
    pub version: String,
    pub build: String,
    pub bundle_identifier: String,
    pub arm: bool,
    pub memory_usage: String,
    /// "Version 27.3 (Build 25D60)".
    pub os_version: String,
    /// "27.3.0".
    pub os_build: String,
    pub system_memory: String,
    pub cores: usize,
    pub active_cores: usize,
    pub uptime_seconds: u64,
    pub full_disk_access: bool,
    pub now_seconds: i64,
}

/// `formatTimeInterval`: "2d 3h 4m", "3h 4m" or "4m".
pub fn format_uptime(seconds: u64) -> String {
    let days = seconds / 86_400;
    let hours = (seconds % 86_400) / 3600;
    let minutes = (seconds % 3600) / 60;
    if days > 0 {
        format!("{days}d {hours}h {minutes}m")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}

/// `Date().description`: "2026-12-18 07:05:09 +0000".
pub fn date_description(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    // Days to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02} +0000", rest / 3600, (rest % 3600) / 60, rest % 60)
}

/// `getSystemDebugString`.
pub fn system_text(info: &SystemInfo) -> String {
    let line = "====================================";
    let arch = if info.arm { "arm64 (Apple Silicon)" } else { "x86_64 (Intel)" };
    let access = if info.full_disk_access { "✓ Granted" } else { "✗ Not Granted" };
    format!(
        "\n{line}\nSystem & PwareCleaner Debug Info\n{line}\nPwareCleaner Version: {} (Build {})\nBundle ID: {}\nRunning Architecture: {arch}\nMemory Usage: {}\n{line}\nmacOS Version: {}\nmacOS Build: {}\n{line}\nSystem Memory: {}\nProcessor Cores: {} total, {} active\nSystem Uptime: {}\n{line}\nFull Disk Access: {access}\n{line}\nTimestamp: {}\n{line}",
        info.version,
        info.build,
        info.bundle_identifier,
        info.memory_usage,
        info.os_version,
        info.os_build,
        info.system_memory,
        info.cores,
        info.active_cores,
        format_uptime(info.uptime_seconds),
        date_description(info.now_seconds),
    )
}

/// What the app text shows (`AppInfo.getDebugString`); sizes and dates come already written.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppDebug {
    pub app_name: String,
    pub bundle_identifier: String,
    pub path: String,
    pub version: String,
    pub build_number: Option<String>,
    /// "arm", "intel", "universal" or "empty".
    pub arch: String,
    pub web_app: bool,
    pub wrapped: bool,
    pub system: bool,
    pub steam: bool,
    pub cask: Option<String>,
    pub auto_updates: Option<bool>,
    pub bundle_size: String,
    pub total_size: String,
    pub creation_date: Option<String>,
    pub content_change_date: Option<String>,
    pub last_used_date: Option<String>,
    pub date_added: Option<String>,
    pub entitlements: Option<Vec<String>>,
    pub team_identifier: Option<String>,
    pub is_app_store: bool,
    pub has_sparkle: bool,
    /// Path and size written, sorted by path.
    pub files: Vec<(String, String)>,
}

/// `AppInfo.getDebugString` (the Swift app also wrote its random id and the lipo savings
/// never measured there: left out).
pub fn app_text(app: &AppDebug) -> String {
    let line = "====================================";
    let none = || "nil".to_string();
    let files = if app.files.is_empty() {
        "  (none)".to_string()
    } else {
        app.files.iter().map(|(path, size)| format!("  • {path} ({size})")).collect::<Vec<_>>().join("\n")
    };
    format!(
        "{line}\nAppInfo Debug Output\n{line}\nApp Name: {}\nBundle ID: {}\nPath: {}\nVersion: {}\nBuild Number: {}\n{line}\nArchitecture: {}\nWeb App: {}\nWrapped: {}\nSystem App: {}\nSteam Game: {}\nCask: {}\n  Auto Updates: {}\n{line}\nBundle Size: {}\nTotal Size: {}\n{line}\nCreation Date: {}\nContent Change: {}\nLast Used: {}\nDate Added: {}\n{line}\nEntitlements/Binaries:\n{}\n{line}\nTeam ID: {}\n{line}\nUpdate Sources:\n  App Store: {}\n  Homebrew: {}\n  Sparkle: {}\n{line}\nFiles ({}):\n{files}\n{line}",
        app.app_name,
        app.bundle_identifier,
        app.path,
        app.version,
        app.build_number.clone().unwrap_or_else(none),
        app.arch,
        app.web_app,
        app.wrapped,
        app.system,
        app.steam,
        app.cask.clone().unwrap_or_else(none),
        app.auto_updates.unwrap_or(false),
        app.bundle_size,
        app.total_size,
        app.creation_date.clone().unwrap_or_else(none),
        app.content_change_date.clone().unwrap_or_else(none),
        app.last_used_date.clone().unwrap_or_else(none),
        app.date_added.clone().unwrap_or_else(none),
        app.entitlements.as_ref().map(|e| e.join("\n")).unwrap_or_else(none),
        app.team_identifier.clone().unwrap_or_else(none),
        app.is_app_store,
        app.cask.is_some(),
        app.has_sparkle,
        app.files.len(),
    )
}

/// The name of the file of Export Debug Info: "Debug-<app>(v<version>).txt" for an app, else
/// "PwareCleanerDiagnostics-<date>.txt" (`yyyy-MM-dd_HH-mm-ss`, local time given).
pub fn debug_file_name(app: Option<(&str, &str)>, local_stamp: &str) -> String {
    match app {
        Some((name, version)) => format!("Debug-{}(v{version}).txt", name.replace('/', ":")),
        None => format!("PwareCleanerDiagnostics-{local_stamp}.txt"),
    }
}

/// The lines of the updater's debug log (`UpdaterDebugLogger`), by source; `other` holds the
/// lines of the Swift bridge that name no source (the Swift app never recorded them).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdaterLogs {
    pub app_store: Vec<String>,
    pub sparkle: Vec<String>,
    pub homebrew: Vec<String>,
    pub other: Vec<String>,
}

impl UpdaterLogs {
    pub fn is_empty(&self) -> bool {
        self.app_store.is_empty() && self.sparkle.is_empty() && self.homebrew.is_empty() && self.other.is_empty()
    }
}

/// `UpdaterDebugLogger.generateDebugReport`; `generated` is the date already written.
pub fn updater_report(logs: &UpdaterLogs, generated: &str) -> String {
    let double = "=".repeat(79);
    let heavy = "━".repeat(79);
    let mut report = format!("{double}\nUPDATER DEBUG LOG\nGenerated: {generated}\n{double}\n\n");
    let mut section = |title: &str, lines: &[String]| {
        report.push_str(&format!("{heavy}\n{title}\n{heavy}\n"));
        if lines.is_empty() {
            report.push_str("  (No logs recorded)\n");
        }
        for line in lines {
            report.push_str(&format!("  {line}\n"));
        }
        report.push('\n');
    };
    section("APP STORE UPDATE CHECKER", &logs.app_store);
    section("SPARKLE UPDATE DETECTOR", &logs.sparkle);
    section("HOMEBREW UPDATE CHECKER", &logs.homebrew);
    if !logs.other.is_empty() {
        section("OTHER MESSAGES", &logs.other);
    }
    report.push_str(&format!("{double}\nEND OF DEBUG LOG\n{double}\n"));
    report
}

#[cfg(test)]
#[path = "debug_info_tests.rs"]
mod tests;
