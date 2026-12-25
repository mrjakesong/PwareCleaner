//! The command line of the app (port of PwareCleaner/Logic/CLI.swift): the same commands,
//! messages and exit codes. `ask-password` comes with Homebrew (plan step 5).

use std::io::{BufRead, IsTerminal, Write};

use pware_core::app_protection::{self, automatic_selection, excluding_user_content, needs_explicit_selection, LooseSpotlightMatches, Protection};
use pware_core::history::{History, Record};

use crate::removal;
use crate::searches::{self, Settings};

const COMMANDS: &[&str] =
    &["list", "list-orphaned", "uninstall", "uninstall-all", "remove-orphaned", "history", "undo", "helper", "--version", "version", "--help", "-h", "help"];

/// Whether the first argument is for the command line. Only what macOS itself gives an app
/// opens the window: its options with one dash (`-AppleLanguages`, `-psn_…`) and files or
/// links to open. An unknown command or option (`uninstal`, `--verbose`) opened the window and
/// kept the terminal waiting: it is refused, with the usage.
pub fn is_command_line(first: &str) -> bool {
    if COMMANDS.contains(&first) {
        return true;
    }
    first.starts_with("--") || !(first.is_empty() || first.starts_with('-') || first.contains('/'))
}

/// Through its link (`/usr/local/bin/pwarecleaner`), macOS did not take the program for the
/// app: the names of the apps were not in the user's language, so `list` and `uninstall-all`
/// did not find the files the window finds ("Calculator", 263 files; "Calculatrice" in the
/// window, 7). The program starts again from its own path, in the same process.
pub fn leave_the_link() {
    use std::os::unix::process::CommandExt;
    let Some(program) = std::env::current_exe().ok().and_then(|exe| linked_program(&exe)) else { return };
    // Only returns when it failed: the command then runs as before.
    let error = std::process::Command::new(&program).args(std::env::args_os().skip(1)).exec();
    pware_helper::log(&format!("Could not start again from {}: {error}", program.display()));
}

/// The program a link leads to; None for the program itself, so that it starts again once.
fn linked_program(exe: &std::path::Path) -> Option<std::path::PathBuf> {
    exe.is_symlink().then(|| std::fs::canonicalize(exe).ok()).flatten()
}

const USAGE: &str = "OVERVIEW: Command-line interface for the PwareCleaner app

USAGE: pwarecleaner <subcommand>

SUBCOMMANDS:
  list <path>                     List application files available for uninstall at the specified path
  list-orphaned                   List orphaned files available for removal
  uninstall <path> [--force]      Uninstall only the application bundle at the specified path
  uninstall-all <path> [--force]  Uninstall application bundle and ALL related files at the specified path
  remove-orphaned [--yes]         Remove ALL orphaned files (To ignore files, add them to the exception list within PwareCleaner settings)
  history                         List the removals that can be undone, the most recent first
  undo [<number>]                 Put back what a removal took: the last one, or the one with this number in the history
  helper [enable|disable]         Manage privileged helper tool status
  version                         Print the version of PwareCleaner
";

/// Runs one command; returns the exit code.
pub fn run(args: &[String]) -> i32 {
    let flag = |name: &str| args.iter().skip(1).any(|a| a == name);
    let argument = || args.iter().skip(1).find(|a| !a.starts_with("--")).cloned();
    match args.first().map(String::as_str) {
        Some("list") => {
            ends_with_its_reader();
            with_path(argument(), list)
        }
        Some("list-orphaned") => {
            ends_with_its_reader();
            list_orphaned()
        }
        Some("uninstall") => with_path(argument(), |p| uninstall(p, flag("--force"), false)),
        Some("uninstall-all") => with_path(argument(), |p| uninstall(p, flag("--force"), true)),
        Some("remove-orphaned") => remove_orphaned(flag("--yes")),
        Some("history") => {
            ends_with_its_reader();
            print!("{}", history_text(&removals()));
            0
        }
        Some("undo") => undo(argument().as_deref()),
        Some("helper") => helper(argument().as_deref()),
        Some("version" | "--version") => {
            println!("{} ({})", env!("CARGO_PKG_VERSION"), crate::ui_settings::build());
            0
        }
        Some("help" | "--help" | "-h") | None => {
            print!("{USAGE}");
            0
        }
        Some(unknown) => {
            eprintln!("Error: Unknown command '{unknown}'\n\n{USAGE}");
            64
        }
    }
}

/// `list … | head` ends quietly when `head` has read enough, as any command does: Rust ignores
/// that signal, and the next line printed ended in a crash message. Only for the commands that
/// remove nothing: the others are not cut short.
fn ends_with_its_reader() {
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
}

fn with_path(path: Option<String>, command: impl FnOnce(&str) -> i32) -> i32 {
    match path {
        Some(path) => command(&pware_core::paths::standardized(&path)),
        None => {
            eprintln!("Error: Missing expected argument '<path>'\n\n{USAGE}");
            64
        }
    }
}

/// Why `uninstall-all` leaves a file in place, for `list` and for `uninstall-all` itself.
const LEFT_IN_PLACE: &str =
    "personal folder, shared app-group data, a file that may be another app's, or what another installed copy of the app still uses";

/// What `uninstall-all` removes among the files found, the same selection as the app: the app
/// bundle itself, even on the Desktop or in Downloads, but no personal folder, no shared
/// app-group data, no file that may be another app's, and nothing but the app while another
/// copy of it is installed.
fn removed_by_uninstall_all(found: &pware_core::app_files::AppFiles, app_path: &str, home: &str) -> Vec<String> {
    let loose = LooseSpotlightMatches::default();
    loose.record(&found.loose, &found.confirmed);
    automatic_selection(&found.paths, app_path, home, &loose).into_iter().collect()
}

fn list(path: &str) -> i32 {
    let home = searches::home();
    let settings = Settings::load(&home);
    match searches::find_files(path, &settings) {
        Ok((app, found)) => {
            for file in &found.paths {
                println!("{file}");
            }
            println!("\nFound {} application files.\n", found.paths.len());
            // The list is the one of the window, where some files are shown unticked. Here
            // nothing told them apart: said after the list, so that nobody removes by hand a
            // file that may be another app's.
            let removed = removed_by_uninstall_all(&found, &app.path, &home);
            let kept: Vec<&String> = found.paths.iter().filter(|f| !removed.contains(*f)).collect();
            if !kept.is_empty() {
                println!("Left in place by uninstall-all ({LEFT_IN_PLACE}):\n");
                for file in kept {
                    println!("{file}");
                }
                println!();
            }
            0
        }
        Err(_) => {
            println!("Error: Invalid path or unable to fetch app info at path: {path}\n");
            1
        }
    }
}

fn orphaned(settings: &Settings) -> Result<Vec<String>, i32> {
    searches::orphans_with(settings).map_err(|error| {
        println!("Error: {error}.");
        println!("The orphaned files search needs the list of installed apps, nothing was searched.\n");
        1
    })
}

fn list_orphaned() -> i32 {
    let settings = Settings::load(&searches::home());
    match orphaned(&settings) {
        Ok(found) => {
            for file in &found {
                println!("{file}");
            }
            println!("\nFound {} orphaned files.\n", found.len());
            0
        }
        Err(code) => code,
    }
}

/// The command line refuses what the app refuses: the apps of macOS, the apps protected in
/// the settings, and a running app while running apps are protected (unless --force). An app
/// already in the Trash was put there by the user and is not refused for its protection.
fn refusal(app: &pware_core::app_list::AppInfo, settings: &Settings, force: bool) -> Option<String> {
    if !app.path.contains("/.Trash/") {
        let resolved = app_protection::resolved_path(&app.path);
        match app_protection::app_protection(&resolved, &app.bundle_identifier, &settings.protected_apps) {
            Protection::None => {}
            Protection::MacOs => return Some(format!("Error: {} is protected by macOS and cannot be removed.", app.app_name)),
            Protection::User => {
                return Some(format!(
                    "Error: {} is protected. Take it off the protected apps in PwareCleaner's Settings > General to remove it.",
                    app.app_name
                ))
            }
        }
    }
    (!force && settings.protect_running_apps && removal::is_running(&app.bundle_identifier))
        .then(|| format!("Error: {} is running. Quit it first, or run the command again with --force.", app.app_name))
}

/// A path as one word of a shell command: as it is when it needs no quoting.
fn shell_word(path: &str) -> String {
    if !path.is_empty() && path.chars().all(|c| c.is_ascii_alphanumeric() || "/._-+".contains(c)) {
        path.to_string()
    } else {
        removal::shq(path)
    }
}

fn protected_without_helper(files: &[String]) -> Vec<String> {
    if crate::services::services_status().helper_enabled() {
        return Vec::new();
    }
    files
        .iter()
        .filter(|f| std::ffi::CString::new(f.as_str()).is_ok_and(|c| unsafe { libc::access(c.as_ptr(), libc::W_OK) } != 0))
        .cloned()
        .collect()
}

fn uninstall(path: &str, force: bool, all: bool) -> i32 {
    let home = searches::home();
    let settings = Settings::load(&home);
    let found = if all {
        searches::find_files(path, &settings).map(|(app, found)| (app, Some(found))).map_err(|_| ())
    } else {
        pware_core::app_list::app_info_from_bundle(path, &home, &pware_mac::MacSystem).map(|app| (app, None)).ok_or(())
    };
    let Ok((app, found)) = found else {
        println!("Error: Invalid path or unable to fetch app info at path: {path}\n");
        return 1;
    };
    if let Some(message) = refusal(&app, &settings, force) {
        println!("{message}");
        return 1;
    }
    let to_remove: Vec<String> = match &found {
        None => vec![app.path.clone()],
        Some(found) => {
            let selection = removed_by_uninstall_all(found, &app.path, &home);
            // Only what would be removed can ask for sudo: a protected file that is skipped
            // anyway refused the whole command.
            let protected = protected_without_helper(&selection);
            if !protected.is_empty() {
                println!("Protected files detected. Please run this command with sudo:\n");
                println!("sudo pwarecleaner uninstall-all {}", shell_word(path));
                println!("\nProtected files:\n");
                for file in protected {
                    println!("{file}");
                }
                return 1;
            }
            for file in found.paths.iter().filter(|f| !selection.contains(*f)) {
                println!("Skipped ({LEFT_IN_PLACE}; delete manually if needed): {file}");
            }
            selection
        }
    };
    removal::quit_running_app(&app.bundle_identifier);
    let done = removal::remove(&to_remove, Some(&app.app_name), &settings.app_folders, true);
    match (done.error, all) {
        (None, false) => println!("Application deleted successfully. {UNDO}\n"),
        (None, true) => println!("The application and related files have been deleted successfully. {UNDO}\n"),
        (Some(error), false) => {
            eprintln!("{error}");
            println!("Failed to delete application.\n");
            return 1;
        }
        (Some(error), true) => {
            eprintln!("{error}");
            println!("Failed to delete some files, they might be protected or in use.\n");
            return 1;
        }
    }
    0
}

fn remove_orphaned(yes: bool) -> i32 {
    let home = searches::home();
    let settings = Settings::load(&home);
    let found = match orphaned(&settings) {
        Ok(found) => found,
        Err(code) => return code,
    };
    if found.is_empty() {
        println!("No orphaned files found.\n");
        return 0;
    }
    let loose = LooseSpotlightMatches::default();
    let to_remove: Vec<String> = excluding_user_content(&found, &home, &loose).into_iter().collect();
    // Only what would be removed can ask for sudo.
    let protected = protected_without_helper(&to_remove);
    if !protected.is_empty() {
        println!("Protected files detected. Please run this command with sudo:\n");
        println!("sudo pwarecleaner remove-orphaned");
        println!("\nProtected files:\n");
        for file in protected {
            println!("{file}");
        }
        return 1;
    }
    for file in found.iter().filter(|f| needs_explicit_selection(f, &home, &loose)) {
        println!("Skipped (personal or shared app-group folder, delete manually if needed): {file}");
    }
    if to_remove.is_empty() {
        println!("Nothing to remove.\n");
        return 0;
    }
    for file in &to_remove {
        println!("{file}");
    }
    if !yes {
        if !std::io::stdin().is_terminal() {
            println!("\nRefusing to remove {} orphaned files without confirmation.", to_remove.len());
            println!("Check the list above, then run again with --yes.\n");
            return 1;
        }
        print!("\nMove these {} orphaned files to the Trash? [y/N] ", to_remove.len());
        let _ = std::io::stdout().flush();
        let mut answer = String::new();
        let _ = std::io::stdin().lock().read_line(&mut answer);
        if !matches!(answer.trim().to_lowercase().as_str(), "y" | "yes") {
            println!("Cancelled, nothing was removed.\n");
            return 1;
        }
    }
    let done = removal::remove(&to_remove, None, &settings.app_folders, true);
    match done.error {
        None => {
            println!("Orphaned files have been deleted successfully. {UNDO}\n");
            0
        }
        Some(error) => {
            eprintln!("{error}");
            println!("Failed to delete some orphaned files.\n");
            1
        }
    }
}

/// Said after a removal.
const UNDO: &str = "To put everything back: pwarecleaner undo";

/// The removals whose items are still in the Trash, the most recent first: those of the window
/// and those of the command line.
fn removals() -> Vec<Record> {
    History::load(removal::history_file(&searches::home()), &removal::may_exist).records().to_vec()
}

fn counted(items: usize) -> String {
    format!("{items} item{}", if items == 1 { "" } else { "s" })
}

fn history_text(removals: &[Record]) -> String {
    if removals.is_empty() {
        return "No removal can be undone.\n\n".into();
    }
    let lines: String = removals
        .iter()
        .enumerate()
        .map(|(index, r)| {
            let date = pware_helper::operations::local_time(r.timestamp, c"%Y-%m-%d %H:%M");
            format!("{:>3}. {date}  {}, {}\n", index + 1, r.app_name, counted(r.file_count))
        })
        .collect();
    format!("{lines}\nTo put back a removal: pwarecleaner undo <number>\n\n")
}

/// The removal asked for, by its number in `history` (the last one without a number), or the
/// message and the exit code.
fn asked<'a>(number: Option<&str>, removals: &'a [Record]) -> Result<&'a Record, (String, i32)> {
    let wanted = match number {
        None => 1,
        Some(text) => match text.parse::<usize>() {
            Ok(wanted) if wanted > 0 => wanted,
            _ => return Err((format!("Error: '{text}' is not a number of the list given by 'pwarecleaner history'\n\n{USAGE}"), 64)),
        },
    };
    removals.get(wanted - 1).ok_or_else(|| match removals.len() {
        0 => ("No removal can be undone.\n".into(), 1),
        count => (format!("Error: There is no removal {wanted}: 'pwarecleaner history' lists {count}.\n"), 1),
    })
}

/// The folders where the items go back, for `protected_without_helper`.
fn folders_of(removal: &Record) -> Vec<String> {
    let folder = |p: &str| p.rsplit_once('/').map_or("/", |(folder, _)| if folder.is_empty() { "/" } else { folder }).to_string();
    let mut folders: Vec<String> = removal.file_pairs.iter().map(|p| folder(&p.original)).filter(|f| std::path::Path::new(f).exists()).collect();
    folders.sort();
    folders.dedup();
    folders
}

fn undo(number: Option<&str>) -> i32 {
    let removals = removals();
    let removal = match asked(number, &removals) {
        Ok(removal) => removal,
        Err((message, code)) => {
            eprintln!("{message}");
            return code;
        }
    };
    let protected = protected_without_helper(&folders_of(removal));
    if !protected.is_empty() {
        println!("Protected folders detected. Please run this command with sudo:\n");
        println!("sudo pwarecleaner undo{}", number.map(|n| format!(" {n}")).unwrap_or_default());
        println!("\nProtected folders:\n");
        for folder in protected {
            println!("{folder}");
        }
        return 1;
    }
    match removal::restore(&removal.file_pairs, true) {
        Ok(()) => {
            println!("{}: {} put back.\n", removal.app_name, counted(removal.file_pairs.len()));
            0
        }
        Err(error) => {
            eprintln!("{error}");
            if error.contains(removal::TRASH_CLOSED) {
                eprintln!("For a command, it is the terminal app that needs Full Disk Access.");
            }
            println!("Failed to put everything back: what is still in the Trash stays in the history.\n");
            1
        }
    }
}

fn helper_is_enabled() -> bool {
    crate::services::mac::whoami().is_ok_and(|who| who.is_root())
}

fn helper(action: Option<&str>) -> i32 {
    let Some(action) = action.map(str::to_lowercase) else {
        println!("{}", if helper_is_enabled() { "Enabled" } else { "Disabled" });
        return 0;
    };
    if action != "enable" && action != "disable" {
        println!("Error: Invalid action. Use 'enable', 'disable', or omit for status.\n");
        return 1;
    }
    let enable = action == "enable";
    if helper_is_enabled() == enable {
        println!("Privileged helper is already {}.\n", if enable { "enabled" } else { "disabled" });
        return 0;
    }
    let which = crate::services::Which::Helper;
    let result = if enable { crate::services::register_service(which) } else { crate::services::unregister_service(which) };
    if result.is_ok() && helper_is_enabled() == enable {
        println!("Privileged helper {} successfully.\n", if enable { "enabled" } else { "disabled" });
        0
    } else {
        let reason = result.err().unwrap_or_else(|| format!("Failed to {action} privileged helper"));
        println!("Error: {reason}\n");
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_link_leads_to_the_program_once() {
        let folder = std::env::temp_dir().join(format!("pwarecleaner-tests-link-{}", std::process::id()));
        let program = folder.join("PwareCleaner.app/Contents/MacOS/PwareCleaner");
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(&program, "").unwrap();
        let link = folder.join("pwarecleaner");
        std::os::unix::fs::symlink(&program, &link).unwrap();
        let dangling = folder.join("gone");
        std::os::unix::fs::symlink(folder.join("missing"), &dangling).unwrap();

        let found = linked_program(&link).unwrap();
        assert!(found.ends_with("PwareCleaner.app/Contents/MacOS/PwareCleaner"));
        assert_eq!(linked_program(&found), None, "the program itself does not start again");
        assert_eq!(linked_program(&dangling), None);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_removal_is_undone_by_its_number() {
        let removal = |name: &str, files: usize| Record {
            id: name.into(),
            timestamp: std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_798_233_000),
            app_name: name.into(),
            file_count: files,
            bundle_folder_path: format!("/Users/a/.Trash/{name}"),
            file_pairs: vec![],
        };
        let removals = [removal("Last", 1), removal("Before", 12)];
        let name = |number| asked(number, &removals).map(|r| r.app_name.as_str()).map_err(|(_, code)| code);
        assert_eq!([name(None), name(Some("1")), name(Some("2"))], [Ok("Last"), Ok("Last"), Ok("Before")]);
        assert_eq!([name(Some("3")), name(Some("0")), name(Some("-1")), name(Some("Last"))], [Err(1), Err(64), Err(64), Err(64)]);
        assert_eq!(asked(None, &[]).map_err(|(_, code)| code).err(), Some(1));

        let text = history_text(&removals);
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].starts_with("  1. 2026-12-") && lines[0].ends_with("  Last, 1 item"), "{}", lines[0]);
        assert!(lines[1].ends_with("  Before, 12 items"), "{}", lines[1]);
        assert_eq!(history_text(&[]), "No removal can be undone.\n\n");
    }

    #[test]
    fn an_unknown_command_does_not_open_the_window() {
        for known in COMMANDS {
            assert!(is_command_line(known), "{known}");
        }
        for unknown in ["uninstal", "List", "--verbose", "--force"] {
            assert!(is_command_line(unknown), "{unknown}");
            assert_eq!(run(&[unknown.to_string()]), 64, "{unknown}");
        }
        // What macOS gives an app: its options, a file, a link.
        for window in ["-AppleLanguages", "-psn_0_12345", "/Applications/Some App.app", "pwarecleaner://openPwareCleaner", ""] {
            assert!(!is_command_line(window), "{window}");
        }
        assert_eq!(run(&["--version".to_string()]), 0);
    }
}
