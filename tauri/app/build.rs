// Every command the window may call is declared here. With an app manifest, Tauri refuses
// any command that a capability (capabilities/main.json) does not grant explicitly.
fn main() {
    askpass_texts();
    build_name();
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
        "services_status",
        "register_service",
        "unregister_service",
        "open_login_items",
        "helper_whoami",
        "finder_extension_status",
        "app_signature",
        "take_link_requests",
        "prefs_get",
        "prefs_set",
        "prefs_set_json_data",
        "list_apps",
        "preferred_languages",
        "format_sizes",
        "volumes",
        "eject_volume",
        "open_storage_settings",
        "user_profile",
        "app_files",
        "show_alert",
        "confirm_removal",
        "remove_app_files",
        "unlink_file",
        "reveal_in_finder",
        "open_path",
        "copy_text",
        "quit_app",
        "full_disk_access",
        "open_full_disk_access_settings",
        "start_orphan_search",
        "stop_orphan_search",
        "exclude_orphans",
        "link_orphans",
        "orphan_exclusions",
        "restore_orphan",
        "remove_orphans",
        "launch_services",
        "launch_service_action",
        "remove_launch_services",
        "list_plugins",
        "item_sizes",
        "plugin_related_files",
        "remove_plugin_files",
        "list_packages",
        "package_files",
        "forget_package",
        "remove_package_files",
        "dev_environments",
        "remove_dev_paths",
        "workspace_orphans",
        "remove_workspaces",
        "detect_python",
        "pip_list",
        "pip_sizes",
        "pip_uninstall",
        "choose_python",
        "lipo_savings",
        "lipo_apps",
        "start_file_search",
        "stop_file_search",
        "check_name_regex",
        "format_binary_sizes",
        "choose_search_folder",
        "open_finder_at",
        "rename_search_item",
        "remove_search_items",
        "existing_paths",
        "brew_status",
        "brew_cancel",
        "brew_installed",
        "brew_taps",
        "brew_add_tap",
        "brew_remove_tap",
        "brew_tap_packages",
        "brew_install",
        "brew_uninstall",
        "brew_pin",
        "brew_upgrade",
        "brew_version_info",
        "brew_update",
        "brew_doctor",
        "brew_cleanup_size",
        "brew_cleanup",
        "brew_analytics",
        "brew_set_analytics",
        "brew_available",
        "brew_outdated",
        "brew_package_info",
        "brew_details",
        "brew_autoupdate_state",
        "brew_autoupdate_set_enabled",
        "brew_autoupdate_apply",
        "brew_autoupdate_log",
        "uses_twelve_hour_clock",
        "console_output",
        "console_clear",
        "console_set_titles",
        "console_append",
        "updater_state",
        "updater_scan",
        "updater_cancel_scan",
        "updater_clear_source",
        "updater_remove_pre_releases",
        "updater_hide",
        "updater_hide_app",
        "updater_unhide",
        "updater_fetch_notes",
        "updater_update",
        "updater_update_all",
        "updater_open_in_app_store",
        "updater_app_store_reset",
        "updater_matching_casks",
        "updater_manual_cask",
        "updater_adopt",
        "self_update_state",
        "self_update_check",
        "self_update_close_sheet",
        "self_update_set_frequency",
        "self_update_placement",
        "self_update_install",
        "self_update_relaunch",
        "self_update_announcement",
        "self_update_announcement_viewed",
        "app_disk_image",
        "remove_disk_image",
        "machine_is_arm",
        "app_languages",
        "auto_prune_languages",
        "prune_languages",
        "updater_has_debug_log",
        "debug_logs",
        "clear_debug_logs",
        "open_debug_console",
        "export_debug_info",
        "export_updater_debug_log",
        "uninstall_self",
        "can_undo",
        "undo_removal",
        "history_records",
        "restore_history",
        "copy_file_paths",
        "export_file_paths",
        "bundle_files",
        "open_settings",
        "system_settings",
        "set_sentinel",
        "set_finder_extension",
        "open_extension_settings",
        "set_cli_link",
        "protected_apps",
        "add_protected_apps",
        "remove_protected_app",
        "clear_password_cache",
        "folder_settings",
        "drop_app_folders",
        "remove_app_folder",
        "set_default_folders_locked",
        "choose_app_folder",
        "drop_exclusions",
        "choose_exclusions",
        "add_exclusion_keyword",
        "set_exclusion",
        "remove_exclusion",
        "remove_all_exclusions",
        "helper_state",
        "helper_whoami_text",
        "administrator_logs",
        "reset_background_tasks",
        "reset_settings",
        "export_settings",
        "import_settings",
        "about_info",
        "system_menu_titles",
    ])))
    .expect("failed to run tauri-build");
}

/// `PWARE_BUILD`: the commit these sources are at and its date ("6701548 2026-12-25"), with a
/// "+" after the commit when a file of the repository was changed since. Empty without git
/// (sources downloaded as an archive).
fn build_name() {
    let git = |arguments: &[&str]| {
        // Without the optional locks, `status` leaves the index as it is: writing it would run
        // this script again at every build.
        let output = std::process::Command::new("git").arg("--no-optional-locks").args(arguments).output().ok()?;
        output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
    };
    let commit = git(&["show", "-s", "--abbrev=7", "--format=%h", "HEAD"]);
    let date = git(&["show", "-s", "--format=%cs", "HEAD"]);
    let changed = git(&["status", "--porcelain", "--untracked-files=no"]).is_some_and(|files| !files.is_empty());
    let build = match (commit, date) {
        (Some(commit), Some(date)) => format!("{commit}{} {date}", if changed { "+" } else { "" }),
        _ => String::new(),
    };
    println!("cargo:rustc-env=PWARE_BUILD={build}");
    // Again after a commit, another branch, or a change of what the app is made of.
    for file in ["HEAD", "logs/HEAD", "index"] {
        if let Some(path) = git(&["rev-parse", "--git-path", file]).filter(|p| std::path::Path::new(p).exists()) {
            println!("cargo:rerun-if-changed={path}");
        }
    }
    for part in ["src", "capabilities", "Cargo.toml", "build.rs", "../core", "../helper", "../mac", "../sentinel", "../xpc", "../resources", "../ui/src", "../Cargo.lock"] {
        println!("cargo:rerun-if-changed={part}");
    }
}

/// The texts of the password dialog of `ask-password` (a process without the window, so
/// without the window's translations), in every language of the string catalog.
fn askpass_texts() {
    const KEYS: [&str; 6] = [
        "Homebrew is requesting your password to perform a privileged action",
        "A program started outside PwareCleaner is requesting your administrator password. Enter it only if you expect this request, for example for a scheduled Homebrew update.",
        "Requested by: %@",
        "OK",
        "Cancel",
        "Password",
    ];
    let catalog = "../resources/Localizable.xcstrings";
    println!("cargo:rerun-if-changed={catalog}");
    let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(catalog).expect("string catalog")).expect("catalog JSON");
    let mut table = serde_json::Map::new();
    for key in KEYS {
        let localizations = json["strings"][key]["localizations"].as_object().cloned().unwrap_or_default();
        table.entry("en").or_insert_with(|| serde_json::json!({})).as_object_mut().unwrap().insert(key.into(), key.into());
        for (language, entry) in localizations {
            if let Some(text) = entry["stringUnit"]["value"].as_str() {
                let texts = table.entry(language).or_insert_with(|| serde_json::json!({}));
                texts.as_object_mut().unwrap().insert(key.into(), text.into());
            }
        }
    }
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("askpass_texts.json");
    std::fs::write(out, serde_json::Value::Object(table).to_string()).expect("askpass texts");
}
