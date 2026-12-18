#!/bin/bash
# Builds the Finder extension (Swift) into target/native/FinderOpen.appex, unsigned.
# Tauri cannot produce an app extension; scripts/sign.sh signs it inside the app.
set -euo pipefail
cd "$(dirname "$0")/.."

src=native/FinderOpen
out=target/native/FinderOpen.appex
rm -rf "$out"
mkdir -p "$out/Contents/MacOS"
cp "$src/Info.plist" "$out/Contents/Info.plist"

xcrun swiftc -O \
  -target "$(uname -m)-apple-macos14.0" \
  -module-name FinderOpen -parse-as-library -application-extension \
  -framework FinderSync -framework Cocoa \
  -Xlinker -application_extension -Xlinker -e -Xlinker _NSExtensionMain \
  "$src/FinderOpen.swift" -o "$out/Contents/MacOS/FinderOpen"
echo "Built $out"
