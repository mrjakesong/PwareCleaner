#!/bin/bash
# Packs the signed app for a GitHub release, under the name the app's own updater looks for
# (core/src/self_update.rs): PwareCleaner-arm.zip, PwareCleaner-intel.zip, or
# PwareCleaner.zip for a universal build. Run after scripts/build.sh.
#
# The updater installs an archive only when the app inside is signed by the same team, with the
# same identifier, and is not older than the running one: release the archive of a build signed
# by scripts/sign.sh, with a version (app/tauri.conf.json) above the previous release's.
set -euo pipefail
cd "$(dirname "$0")/.."

app="target/release/bundle/macos/PwareCleaner.app"
codesign --verify --strict --deep "$app"

archs="$(lipo -archs "$app/Contents/MacOS/PwareCleaner")"
case "$archs" in
  arm64) name="PwareCleaner-arm.zip" ;;
  x86_64) name="PwareCleaner-intel.zip" ;;
  *) name="PwareCleaner.zip" ;;
esac

mkdir -p target/release/dist
out="target/release/dist/$name"
rm -f "$out"
ditto -c -k --sequesterRsrc --keepParent "$app" "$out"
version="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist")"
echo "Packed $app (version $version, $archs) into $out"
echo "Attach it to a release tagged v$version."
