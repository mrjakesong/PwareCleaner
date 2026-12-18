#!/bin/bash
# Puts the Swift bridge built by scripts/build-updater-bridge.sh into the app made by
# `tauri build`, in Contents/Frameworks. Tauri's own "frameworks" setting is not used: its
# build script would look for these files at every cargo build, Linux checks included.
set -euo pipefail
cd "$(dirname "$0")/.."

app="target/release/bundle/macos/PwareCleaner.app"
frameworks="$app/Contents/Frameworks"
mkdir -p "$frameworks"
rm -rf "$frameworks/Sparkle.framework" "$frameworks/libPwareUpdaterBridge.dylib"
ditto target/native/Frameworks/Sparkle.framework "$frameworks/Sparkle.framework"
cp target/native/Frameworks/libPwareUpdaterBridge.dylib "$frameworks/"
echo "Embedded the updater bridge in $app"
