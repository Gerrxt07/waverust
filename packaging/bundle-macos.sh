#!/bin/sh
set -eu

cd "$(dirname "$0")/.."
cargo build --locked --release
bundle=${1:-target/dist/WaveRust.app}
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
icon_tmp=$(mktemp -d)
trap 'rm -rf "$icon_tmp"' EXIT
iconset="$icon_tmp/WaveRust.iconset"
mkdir "$iconset"
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" assets/waverust.png --out "$iconset/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    sips -z "$double" "$double" assets/waverust.png --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$bundle/Contents/Resources/WaveRust.icns"
cp packaging/Info.plist "$bundle/Contents/Info.plist"
cp target/release/waverust "$bundle/Contents/MacOS/waverust"
if [ "${WAVERUST_BUNDLE_TOOLS:-0}" = 1 ]; then
    sh packaging/bundle-download-tools.sh macos-arm64 "$bundle/Contents/Helpers" "$bundle/Contents/Resources"
else
    rm -rf "$bundle/Contents/Helpers"
fi
codesign --force --sign - "$bundle"
