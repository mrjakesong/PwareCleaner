#!/bin/bash
# Signs the app inside out with the developer's own identity (a free Apple account works).
# PWARE_SIGN_IDENTITY picks the identity; otherwise the first "Apple Development" one.
set -euo pipefail
cd "$(dirname "$0")/.."

app="target/release/bundle/macos/PwareCleaner.app"
# The identity is taken by its SHA-1 hash: a keychain often holds several "Apple Development"
# certificates with the same name (a renewed one), and codesign refuses an ambiguous name.
identity="${PWARE_SIGN_IDENTITY:-$(security find-identity -v -p codesigning | awk '/"Apple Development/ { print $2; exit }')}"
if [ -z "$identity" ]; then
  echo "No Apple Development signing identity found (open Xcode > Settings > Accounts once)." >&2
  exit 1
fi

sign() { codesign --force --options runtime --sign "$identity" "$@"; }

xattr -cr "$app"
sign --identifier com.mrjakesong.PwareCleaner.Helper "$app/Contents/MacOS/PwareCleanerHelper"
sign --identifier com.mrjakesong.PwareCleaner.Sentinel "$app/Contents/MacOS/PwareCleanerSentinel"
sign --entitlements native/FinderOpen/FinderOpen.entitlements "$app/Contents/PlugIns/FinderOpen.appex"
# Sparkle from the inside out, as its documentation asks, then the bridge that links it.
sparkle="$app/Contents/Frameworks/Sparkle.framework/Versions/B"
for part in "$sparkle/XPCServices/Installer.xpc" "$sparkle/XPCServices/Downloader.xpc" "$sparkle/Autoupdate" "$sparkle/Updater.app"; do
  [ -e "$part" ] && sign --preserve-metadata=entitlements "$part"
done
sign "$app/Contents/Frameworks/Sparkle.framework"
sign "$app/Contents/Frameworks/libPwareUpdaterBridge.dylib"
sign "$app"

codesign --verify --strict --deep --verbose=2 "$app"
echo "Signed $app with: $identity"
