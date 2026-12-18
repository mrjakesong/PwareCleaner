# PwareCleaner in Rust + Tauri

This folder holds PwareCleaner, written in Rust + Tauri.

## What the app is made of

| Piece | Language | Where it goes in the .app |
| --- | --- | --- |
| App and window | Rust + Tauri, HTML/JS | `Contents/MacOS/PwareCleaner` |
| Privileged helper (launch daemon, XPC, caller checked by code signature) | Rust | `Contents/MacOS/PwareCleanerHelper`, `Contents/Library/LaunchDaemons/` |
| Sentinel (launch agent watching the Trash) | Rust | `Contents/MacOS/PwareCleanerSentinel`, `Contents/Library/LaunchAgents/` |
| Finder extension | Swift (an .appex cannot be made by Tauri) | `Contents/PlugIns/FinderOpen.appex` |

The app's identifiers are `com.mrjakesong.PwareCleaner*`.

## Build on a Mac

Needs Rust (`rustup`), Node.js and Xcode's command line tools, and an "Apple Development"
signing identity (a free Apple account is enough: open Xcode > Settings > Accounts once).

```sh
tauri/scripts/build.sh
```

The signed app is `tauri/target/release/bundle/macos/PwareCleaner.app`.
`PWARE_SIGN_IDENTITY` picks another signing identity.

## Layout

- `app/`: the Tauri app (`tauri.conf.json`, commands in `src/`, allowed commands in
  `build.rs` and `capabilities/main.json`).
- `ui/`: the window, in Svelte + TypeScript (`npm run check`, `npm run build`). Its texts are
  the keys and translations of the string catalog `resources/Localizable.xcstrings` (started
  from the Swift app's catalog, read by `ui/plugins/translations.ts`); SF
  Symbols and app icons are drawn by macOS and served by the `pware:` scheme
  (`app/src/ui_assets.rs`); settings keep the Swift app's keys (`app/src/prefs.rs`). One
  folder per page: `ui/src/apps/` (the app list and the start view), `ui/src/files/` (the
  files of an app and their removal, served by `app/src/ui_files.rs`), `ui/src/orphans/` (the
  orphaned files, served by `app/src/ui_orphans.rs`).
- `helper/`, `sentinel/`: the launchd programs.
- `xpc/`: bindings to libxpc and to the code signing APIs, shared by the app and the helper.
- `native/FinderOpen/`: the Finder extension.
- `launchd/`: the launchd property lists registered with SMAppService.
- `scripts/`: build and signing; `package-release.sh` packs the signed app for a GitHub release
  (the archive the app's own updater installs, see `core/src/self_update.rs`).
