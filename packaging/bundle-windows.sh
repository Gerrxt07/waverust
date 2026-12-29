#!/bin/sh
set -eu

packaging_dir=$(cd "$(dirname "$0")" && pwd)
executable=$1
destination=${2:-target/dist/WaveRust-windows-x64.zip}
bundle_tmp=$(mktemp -d)
trap 'rm -rf "$bundle_tmp"' EXIT
bundle="$bundle_tmp/WaveRust"

mkdir -p "$bundle" "$(dirname "$destination")"
cp "$executable" "$bundle/WaveRust.exe"
# The default portable package is slim. Tools install on explicit feature opt-in.
if [ "${WAVERUST_BUNDLE_TOOLS:-0}" = 1 ]; then
    sh "$packaging_dir/bundle-download-tools.sh" windows-x64 "$bundle/tools"
fi
cp "$executable" "$(dirname "$destination")/WaveRust-Setup.exe"
(
    cd "$bundle_tmp"
    zip -qr WaveRust-windows-x64.zip WaveRust
)
mv "$bundle_tmp/WaveRust-windows-x64.zip" "$destination"
