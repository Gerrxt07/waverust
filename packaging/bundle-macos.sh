#!/bin/sh
set -eu

cd "$(dirname "$0")/.."
cargo build --locked --release
bundle=target/dist/WaveRust.app
mkdir -p "$bundle/Contents/MacOS"
cp packaging/Info.plist "$bundle/Contents/Info.plist"
cp target/release/waverust "$bundle/Contents/MacOS/waverust"
codesign --force --sign - "$bundle"
