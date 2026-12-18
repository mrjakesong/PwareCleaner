#!/bin/bash
# Builds the Swift bridge (Sparkle and the App Store's private frameworks) into
# target/native/Frameworks: libPwareUpdaterBridge.dylib and Sparkle.framework, unsigned.
# The app loads the library with dlopen (app/src/updater_bridge.rs); scripts/sign.sh signs both.
set -euo pipefail
cd "$(dirname "$0")/.."

scratch="$PWD/target/updater-bridge"
out=target/native/Frameworks
swift build -c release --arch "$(uname -m)" --package-path native/UpdaterBridge --scratch-path "$scratch"
products="$(swift build -c release --arch "$(uname -m)" --package-path native/UpdaterBridge --scratch-path "$scratch" --show-bin-path)"

rm -rf "$out"
mkdir -p "$out"
cp "$products/libPwareUpdaterBridge.dylib" "$out/"
# ditto keeps the framework's symbolic links (Versions/Current…), which codesign needs.
ditto "$products/Sparkle.framework" "$out/Sparkle.framework"
otool -L "$out/libPwareUpdaterBridge.dylib" | grep -q "@rpath/Sparkle.framework" || { echo "The bridge does not link Sparkle through @rpath" >&2; exit 1; }
echo "Built $out"
