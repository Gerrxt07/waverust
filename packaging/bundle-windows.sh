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
sh "$packaging_dir/bundle-download-tools.sh" windows-x64 "$bundle/tools"
(
    cd "$bundle_tmp"
    zip -qr WaveRust-windows-x64.zip WaveRust
)
mv "$bundle_tmp/WaveRust-windows-x64.zip" "$destination"
