//! PwareCleaner (Rust + Tauri). The window (Svelte, `ui/`) calls the commands
//! registered below; `--test <action>` and the command line run without it.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "macos")]
mod searches;
#[cfg(target_os = "macos")]
mod helper_selftest;
#[cfg(target_os = "macos")]
mod removal;
#[cfg(target_os = "macos")]
mod cli;
#[cfg(target_os = "macos")]
mod links;
#[cfg(target_os = "macos")]
mod services_menu;
#[cfg(target_os = "macos")]
mod prefs;
#[cfg(target_os = "macos")]
mod windows;
#[cfg(target_os = "macos")]
mod ui_apps;
#[cfg(target_os = "macos")]
mod ui_assets;
#[cfg(target_os = "macos")]
mod ui_volumes;
#[cfg(target_os = "macos")]
mod ui_files;
#[cfg(target_os = "macos")]
mod ui_orphans;
#[cfg(target_os = "macos")]
mod ui_history;
#[cfg(target_os = "macos")]
mod ui_tools;
#[cfg(target_os = "macos")]
mod ui_settings;
#[cfg(target_os = "macos")]
mod ui_folders;
#[cfg(target_os = "macos")]
mod ui_helper;
#[cfg(target_os = "macos")]
mod ui_services;
#[cfg(target_os = "macos")]
mod ui_plugins;
#[cfg(target_os = "macos")]
mod ui_packages;
#[cfg(target_os = "macos")]
mod ui_development;
#[cfg(target_os = "macos")]
mod ui_lipo;
#[cfg(target_os = "macos")]
mod ui_file_search;
#[cfg(target_os = "macos")]
mod brew;
#[cfg(target_os = "macos")]
mod keychain;
#[cfg(target_os = "macos")]
mod ui_brew;
#[cfg(target_os = "macos")]
mod ui_brew_browse;
#[cfg(target_os = "macos")]
mod ui_brew_autoupdate;
#[cfg(target_os = "macos")]
mod user_env;
#[cfg(target_os = "macos")]
mod console;
#[cfg(target_os = "macos")]
mod updater_bridge;
#[cfg(target_os = "macos")]
mod ui_updater;
#[cfg(target_os = "macos")]
mod ui_self_update;
#[cfg(target_os = "macos")]
mod ui_debug;
#[cfg(target_os = "macos")]
mod sentinel_refresh;
mod menu_titles;
#[cfg(target_os = "macos")]
mod sound;
mod services;

fn main() {
    #[cfg(target_os = "macos")]
    cli::leave_the_link();
    // Command line mode, for testing without the window: `PwareCleaner --test <action>`.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--test") {
        std::process::exit(services::run_test_command(&args[1..]));
    }
    // Hidden: the administrator password for sudo, started by Contents/Resources/askpass.sh.
    #[cfg(target_os = "macos")]
    if args.first().map(String::as_str) == Some("ask-password") {
        std::process::exit(brew::ask_password());
    }
    // The command line (`pwarecleaner <command>`, through the link the helper creates).
    #[cfg(target_os = "macos")]
    if args.first().is_some_and(|a| cli::is_command_line(a)) {
        std::process::exit(cli::run(&args));
    }

    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder
        .manage(links::Pending::default())
        .manage(ui_files::Loose::default())
        .manage(ui_orphans::OrphanScan::default())
        .manage(ui_file_search::FileSearchScan::default())
        .manage(ui_history::UndoStack::default())
        .manage(ui_services::Listing::default())
        .register_asynchronous_uri_scheme_protocol(ui_assets::SCHEME, |context, request, responder| {
            ui_assets::handle(context.app_handle(), request, responder)
        });
    let app = builder
        .setup(|_app| {
            #[cfg(target_os = "macos")]
            prefs::notify_windows(_app.handle());
            #[cfg(target_os = "macos")]
            if let Some(window) = tauri::Manager::get_webview_window(_app, "main") {
                ui_assets::remember_frame(&window);
            }
            // After an update or a move, Sentinel restarts from this copy.
            #[cfg(target_os = "macos")]
            std::thread::spawn(sentinel_refresh::refresh_if_stale);
            // The check of this app's own updates, by the chosen frequency.
            #[cfg(target_os = "macos")]
            std::thread::spawn(ui_self_update::launch_check);
            // The Homebrew schedules keep running when their agent went missing.
            #[cfg(target_os = "macos")]
            std::thread::spawn(ui_brew_autoupdate::restore_at_launch);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            services::services_status,
            services::register_service,
            services::unregister_service,
            services::open_login_items,
            services::helper_whoami,
            services::finder_extension_status,
            services::app_signature,
            #[cfg(target_os = "macos")]
            links::take_link_requests,
            #[cfg(target_os = "macos")]
            prefs::prefs_get,
            #[cfg(target_os = "macos")]
            prefs::prefs_set,
            #[cfg(target_os = "macos")]
            prefs::prefs_set_json_data,
            #[cfg(target_os = "macos")]
            ui_apps::list_apps,
            #[cfg(target_os = "macos")]
            ui_apps::preferred_languages,
            #[cfg(target_os = "macos")]
            ui_apps::format_sizes,
            #[cfg(target_os = "macos")]
            ui_volumes::volumes,
            #[cfg(target_os = "macos")]
            ui_volumes::eject_volume,
            #[cfg(target_os = "macos")]
            ui_volumes::open_storage_settings,
            #[cfg(target_os = "macos")]
            ui_volumes::user_profile,
            #[cfg(target_os = "macos")]
            ui_files::app_files,
            #[cfg(target_os = "macos")]
            ui_files::show_alert,
            #[cfg(target_os = "macos")]
            ui_files::confirm_removal,
            #[cfg(target_os = "macos")]
            ui_files::remove_app_files,
            #[cfg(target_os = "macos")]
            ui_files::unlink_file,
            #[cfg(target_os = "macos")]
            ui_files::reveal_in_finder,
            #[cfg(target_os = "macos")]
            ui_files::open_path,
            #[cfg(target_os = "macos")]
            ui_files::copy_text,
            #[cfg(target_os = "macos")]
            ui_files::quit_app,
            #[cfg(target_os = "macos")]
            ui_files::full_disk_access,
            #[cfg(target_os = "macos")]
            ui_files::open_full_disk_access_settings,
            #[cfg(target_os = "macos")]
            ui_orphans::start_orphan_search,
            #[cfg(target_os = "macos")]
            ui_orphans::stop_orphan_search,
            #[cfg(target_os = "macos")]
            ui_orphans::exclude_orphans,
            #[cfg(target_os = "macos")]
            ui_orphans::link_orphans,
            #[cfg(target_os = "macos")]
            ui_orphans::orphan_exclusions,
            #[cfg(target_os = "macos")]
            ui_orphans::restore_orphan,
            #[cfg(target_os = "macos")]
            ui_services::launch_services,
            #[cfg(target_os = "macos")]
            ui_services::launch_service_action,
            #[cfg(target_os = "macos")]
            ui_services::remove_launch_services,
            #[cfg(target_os = "macos")]
            ui_plugins::list_plugins,
            #[cfg(target_os = "macos")]
            ui_plugins::item_sizes,
            #[cfg(target_os = "macos")]
            ui_plugins::plugin_related_files,
            #[cfg(target_os = "macos")]
            ui_plugins::remove_plugin_files,
            #[cfg(target_os = "macos")]
            ui_packages::list_packages,
            #[cfg(target_os = "macos")]
            ui_packages::package_files,
            #[cfg(target_os = "macos")]
            ui_packages::forget_package,
            #[cfg(target_os = "macos")]
            ui_packages::remove_package_files,
            #[cfg(target_os = "macos")]
            ui_development::dev_environments,
            #[cfg(target_os = "macos")]
            ui_development::remove_dev_paths,
            #[cfg(target_os = "macos")]
            ui_development::workspace_orphans,
            #[cfg(target_os = "macos")]
            ui_development::remove_workspaces,
            #[cfg(target_os = "macos")]
            ui_development::detect_python,
            #[cfg(target_os = "macos")]
            ui_development::pip_list,
            #[cfg(target_os = "macos")]
            ui_development::pip_sizes,
            #[cfg(target_os = "macos")]
            ui_development::pip_uninstall,
            #[cfg(target_os = "macos")]
            ui_development::choose_python,
            #[cfg(target_os = "macos")]
            ui_lipo::lipo_savings,
            #[cfg(target_os = "macos")]
            ui_lipo::lipo_apps,
            #[cfg(target_os = "macos")]
            ui_file_search::start_file_search,
            #[cfg(target_os = "macos")]
            ui_file_search::stop_file_search,
            #[cfg(target_os = "macos")]
            ui_file_search::check_name_regex,
            #[cfg(target_os = "macos")]
            ui_file_search::format_binary_sizes,
            #[cfg(target_os = "macos")]
            ui_file_search::choose_search_folder,
            #[cfg(target_os = "macos")]
            ui_file_search::open_finder_at,
            #[cfg(target_os = "macos")]
            ui_file_search::rename_search_item,
            #[cfg(target_os = "macos")]
            ui_file_search::remove_search_items,
            #[cfg(target_os = "macos")]
            ui_file_search::existing_paths,
            #[cfg(target_os = "macos")]
            ui_brew::brew_status,
            #[cfg(target_os = "macos")]
            ui_brew::brew_cancel,
            #[cfg(target_os = "macos")]
            ui_brew::brew_installed,
            #[cfg(target_os = "macos")]
            ui_brew::brew_taps,
            #[cfg(target_os = "macos")]
            ui_brew::brew_add_tap,
            #[cfg(target_os = "macos")]
            ui_brew::brew_remove_tap,
            #[cfg(target_os = "macos")]
            ui_brew::brew_tap_packages,
            #[cfg(target_os = "macos")]
            ui_brew::brew_install,
            #[cfg(target_os = "macos")]
            ui_brew::brew_uninstall,
            #[cfg(target_os = "macos")]
            ui_brew::brew_pin,
            #[cfg(target_os = "macos")]
            ui_brew::brew_upgrade,
            #[cfg(target_os = "macos")]
            ui_brew::brew_version_info,
            #[cfg(target_os = "macos")]
            ui_brew::brew_update,
            #[cfg(target_os = "macos")]
            ui_brew::brew_doctor,
            #[cfg(target_os = "macos")]
            ui_brew::brew_cleanup_size,
            #[cfg(target_os = "macos")]
            ui_brew::brew_cleanup,
            #[cfg(target_os = "macos")]
            ui_brew::brew_analytics,
            #[cfg(target_os = "macos")]
            ui_brew::brew_set_analytics,
            #[cfg(target_os = "macos")]
            ui_brew_browse::brew_available,
            #[cfg(target_os = "macos")]
            ui_brew_browse::brew_outdated,
            #[cfg(target_os = "macos")]
            ui_brew_browse::brew_package_info,
            #[cfg(target_os = "macos")]
            ui_brew_browse::brew_details,
            #[cfg(target_os = "macos")]
            ui_brew_autoupdate::brew_autoupdate_state,
            #[cfg(target_os = "macos")]
            ui_brew_autoupdate::brew_autoupdate_set_enabled,
            #[cfg(target_os = "macos")]
            ui_brew_autoupdate::brew_autoupdate_apply,
            #[cfg(target_os = "macos")]
            ui_brew_autoupdate::brew_autoupdate_log,
            #[cfg(target_os = "macos")]
            ui_brew_autoupdate::uses_twelve_hour_clock,
            #[cfg(target_os = "macos")]
            console::console_output,
            #[cfg(target_os = "macos")]
            console::console_clear,
            #[cfg(target_os = "macos")]
            console::console_set_titles,
            #[cfg(target_os = "macos")]
            console::console_append,
            #[cfg(target_os = "macos")]
            ui_updater::updater_state,
            #[cfg(target_os = "macos")]
            ui_updater::updater_scan,
            #[cfg(target_os = "macos")]
            ui_updater::updater_cancel_scan,
            #[cfg(target_os = "macos")]
            ui_updater::updater_clear_source,
            #[cfg(target_os = "macos")]
            ui_updater::updater_remove_pre_releases,
            #[cfg(target_os = "macos")]
            ui_updater::updater_hide,
            #[cfg(target_os = "macos")]
            ui_updater::updater_hide_app,
            #[cfg(target_os = "macos")]
            ui_updater::updater_unhide,
            #[cfg(target_os = "macos")]
            ui_updater::updater_fetch_notes,
            #[cfg(target_os = "macos")]
            ui_updater::updater_update,
            #[cfg(target_os = "macos")]
            ui_updater::updater_update_all,
            #[cfg(target_os = "macos")]
            ui_updater::updater_open_in_app_store,
            #[cfg(target_os = "macos")]
            ui_updater::updater_app_store_reset,
            #[cfg(target_os = "macos")]
            ui_updater::updater_matching_casks,
            #[cfg(target_os = "macos")]
            ui_updater::updater_manual_cask,
            #[cfg(target_os = "macos")]
            ui_updater::updater_adopt,
            #[cfg(target_os = "macos")]
            ui_self_update::self_update_state,
            #[cfg(target_os = "macos")]
            ui_self_update::self_update_check,
            #[cfg(target_os = "macos")]
            ui_self_update::self_update_close_sheet,
            #[cfg(target_os = "macos")]
            ui_self_update::self_update_set_frequency,
            #[cfg(target_os = "macos")]
            ui_self_update::self_update_placement,
            #[cfg(target_os = "macos")]
            ui_self_update::self_update_install,
            #[cfg(target_os = "macos")]
            ui_self_update::self_update_relaunch,
            #[cfg(target_os = "macos")]
            ui_self_update::self_update_announcement,
            #[cfg(target_os = "macos")]
            ui_self_update::self_update_announcement_viewed,
            #[cfg(target_os = "macos")]
            ui_volumes::app_disk_image,
            #[cfg(target_os = "macos")]
            ui_volumes::remove_disk_image,
            #[cfg(target_os = "macos")]
            ui_lipo::machine_is_arm,
            #[cfg(target_os = "macos")]
            ui_lipo::app_languages,
            #[cfg(target_os = "macos")]
            ui_lipo::auto_prune_languages,
            #[cfg(target_os = "macos")]
            ui_lipo::prune_languages,
            #[cfg(target_os = "macos")]
            ui_updater::updater_has_debug_log,
            #[cfg(target_os = "macos")]
            ui_debug::debug_logs,
            #[cfg(target_os = "macos")]
            ui_debug::clear_debug_logs,
            #[cfg(target_os = "macos")]
            ui_debug::open_debug_console,
            #[cfg(target_os = "macos")]
            ui_debug::export_debug_info,
            #[cfg(target_os = "macos")]
            ui_debug::export_updater_debug_log,
            #[cfg(target_os = "macos")]
            ui_debug::uninstall_self,
            #[cfg(target_os = "macos")]
            ui_orphans::remove_orphans,
            #[cfg(target_os = "macos")]
            ui_history::can_undo,
            #[cfg(target_os = "macos")]
            ui_history::undo_removal,
            #[cfg(target_os = "macos")]
            ui_history::history_records,
            #[cfg(target_os = "macos")]
            ui_history::restore_history,
            #[cfg(target_os = "macos")]
            ui_tools::copy_file_paths,
            #[cfg(target_os = "macos")]
            ui_tools::export_file_paths,
            #[cfg(target_os = "macos")]
            ui_tools::bundle_files,
            #[cfg(target_os = "macos")]
            ui_settings::open_settings,
            #[cfg(target_os = "macos")]
            ui_settings::system_settings,
            #[cfg(target_os = "macos")]
            ui_settings::set_sentinel,
            #[cfg(target_os = "macos")]
            ui_settings::set_finder_extension,
            #[cfg(target_os = "macos")]
            ui_settings::open_extension_settings,
            #[cfg(target_os = "macos")]
            ui_settings::set_cli_link,
            #[cfg(target_os = "macos")]
            ui_settings::protected_apps,
            #[cfg(target_os = "macos")]
            ui_settings::add_protected_apps,
            #[cfg(target_os = "macos")]
            ui_settings::remove_protected_app,
            #[cfg(target_os = "macos")]
            ui_folders::folder_settings,
            #[cfg(target_os = "macos")]
            ui_folders::drop_app_folders,
            #[cfg(target_os = "macos")]
            ui_folders::remove_app_folder,
            #[cfg(target_os = "macos")]
            ui_folders::set_default_folders_locked,
            #[cfg(target_os = "macos")]
            ui_folders::choose_app_folder,
            #[cfg(target_os = "macos")]
            ui_folders::drop_exclusions,
            #[cfg(target_os = "macos")]
            ui_folders::choose_exclusions,
            #[cfg(target_os = "macos")]
            ui_folders::add_exclusion_keyword,
            #[cfg(target_os = "macos")]
            ui_folders::set_exclusion,
            #[cfg(target_os = "macos")]
            ui_folders::remove_exclusion,
            #[cfg(target_os = "macos")]
            ui_folders::remove_all_exclusions,
            #[cfg(target_os = "macos")]
            ui_helper::helper_state,
            #[cfg(target_os = "macos")]
            ui_helper::helper_whoami_text,
            ui_helper::administrator_logs,
            #[cfg(target_os = "macos")]
            ui_helper::reset_background_tasks,
            #[cfg(target_os = "macos")]
            ui_settings::reset_settings,
            #[cfg(target_os = "macos")]
            ui_settings::export_settings,
            #[cfg(target_os = "macos")]
            ui_settings::import_settings,
            #[cfg(target_os = "macos")]
            ui_settings::about_info,
            menu_titles::system_menu_titles,
            #[cfg(target_os = "macos")]
            ui_settings::clear_password_cache,
        ])
        .build(tauri::generate_context!())
        .expect("error while building PwareCleaner");
    app.run(|_handle, _event| {
        // Links and files opened with the app (macOS delivers them through the app delegate).
        #[cfg(target_os = "macos")]
        match _event {
            tauri::RunEvent::Ready => {
                services_menu::register(_handle);
                // A password kept for Homebrew goes once its time is over, even without a
                // new request (`removeExpiredPassword` at launch and at quit).
                std::thread::spawn(keychain::remove_expired);
            }
            tauri::RunEvent::Exit => keychain::remove_expired(),
            tauri::RunEvent::Opened { urls } => links::opened(_handle, urls.into_iter().map(String::from).collect()),
            _ => {}
        }
    });
}
