//! PwareCleaner logic without user interface, ported from the Swift app module by module.
//! Each module names the Swift file it replaces; its tests are those of the Swift unit
//! test program of the same name (Tests/unit/), plus the cases Rust needs.

pub mod orphan_matching;
pub mod paths;
pub mod text;
pub mod app_protection;
pub mod protected_folders;
pub mod orphaned_services;
pub mod matching;
pub mod locations;
pub mod orphans;
pub mod app_files;
pub mod history;
pub mod clock;
pub mod deep_link;
pub mod dev_paths;
pub mod disk_images;
pub mod sentinel;
pub mod translations;
pub mod trash;
pub mod app_list;
pub mod file_details;
pub mod file_search;
pub mod version;
pub mod brew;
pub mod brew_browse;
pub mod brew_schedule;
pub mod updater;
pub mod activity;
pub mod launch_services;
pub mod plugins;
pub mod packages;
pub mod debug_info;
pub mod self_uninstall;
pub mod self_update;
