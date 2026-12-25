# PwareCleaner

<p align="center">
   <img src="PwareCleaner%20Resources/icon.svg" align="center" width="160" height="160" alt="PwareCleaner icon" />
</p>

A free Mac app cleaner by Jake Song: it removes apps with every file they leave behind, finds orphaned files, and keeps the Mac tidy. Written in Rust with [Tauri](https://v2.tauri.app/), its window in Svelte + TypeScript.

## Features
- **App uninstall** with the files of the app (caches, settings, containers, launch agents…), by drag and drop, from the Finder (right click), from the Services menu, from a `pwarecleaner://` link or from the command line (`pwarecleaner`)
- **Orphaned files**: what removed apps left behind
- **Sentinel**: when an app is moved to the Trash, PwareCleaner offers to remove its files too
- **Protection**: the apps of macOS and the apps you protect are never removed, a running app only after confirmation, and every removal goes to the Trash and can be undone (⌘Z, or `pwarecleaner undo`)
- **Utilities**: services and launch agents, plug-ins, installer packages, development caches, file search, Homebrew (packages, taps, scheduled updates), updates of the other apps (App Store, Sparkle, Homebrew), unused languages and architectures (Lipo)
- 22 languages

## Requirements
- macOS 14 or later (tested on macOS 27.3 Golden Gate)
- Full Disk Access, to search every folder
- The privileged helper, to act on system folders (everything it does is noted in `/Library/Logs/PwareCleaner.log`)

## Building from source
1. Install Rust (`rustup`), Node.js and Xcode's command line tools, and have an "Apple Development" signing identity (a free Apple account is enough: open Xcode › Settings › Accounts once).
2. Run `tauri/scripts/build.sh`: the signed app is `tauri/target/release/bundle/macos/PwareCleaner.app`. See [tauri/README.md](tauri/README.md).
3. Enable the privileged helper and Sentinel in the app's Settings, then allow PwareCleaner in System Settings › General › Login Items & Extensions.

## Issues
Please report problems [here](https://github.com/mrjakesong/PwareCleaner/issues).

## License
PwareCleaner is derived from [Pearcleaner](https://github.com/alienator88/Pearcleaner) by alienator88, and is licensed like it under Apache 2.0 with the [Commons Clause](https://commonsclause.com/): you can use, modify and share the source, but you may not sell the app or a modified version. See [LICENSE.md](LICENSE.md).
