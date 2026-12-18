#!/bin/bash
# Full build on a Mac: helper and Sentinel (Rust), Finder extension and updater bridge (Swift),
# app (Tauri), signature.
# Needs Rust (rustup), Node.js, and Xcode's command line tools.
set -euo pipefail
cd "$(dirname "$0")/.."

[ -d node_modules ] || npm ci
cargo build --release -p pware-helper -p pware-sentinel
scripts/build-finder-extension.sh
scripts/build-updater-bridge.sh
npx tauri build --no-sign --bundles app
scripts/embed-updater-bridge.sh
scripts/sign.sh
