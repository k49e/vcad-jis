#!/bin/sh
# Build both executables locally on the Mac that will run them.
set -eu
cd "$(dirname "$0")/.."
if [ "$(uname -s)" != Darwin ]; then
    echo "This script builds a macOS app bundle. Use cargo build on other systems." >&2
    exit 1
fi
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
out="$CARGO_TARGET_DIR/dist"
app="$out/vcad-jis.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cargo build --locked --release -p vcad-jis
install -m755 "$CARGO_TARGET_DIR/release/vcad-jis" "$out/vcad-jis"
cargo build --locked --release -p vcad-jis --features gui
install -m755 "$CARGO_TARGET_DIR/release/vcad-jis" "$app/Contents/MacOS/vcad-jis-editor"
cp macos/Info.plist "$app/Contents/"
cp LICENSE NOTICE THIRD_PARTY.md assets/fonts/OFL.txt "$app/Contents/Resources/"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
printf 'App: %s\nCLI: %s\n' "$app" "$out/vcad-jis"
