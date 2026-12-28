#!/bin/sh
set -eu

platform=$1
destination=$2
notices=${3:-"$destination"}
yt_dlp_version=2026.12.12
deno_version=v2.9.10

case "$platform" in
    macos-arm64)
        yt_dlp_asset=yt-dlp_macos
        yt_dlp_sha=1f5896e8d8f6a29c97ce1b9831923284cbe852d086a52b9d7286065e5bbed619
        deno_asset=deno-aarch64-apple-darwin.zip
        deno_sha=ca251cc3a3e5372d6e3e45fe897f618b85b810996d23397d5c07c2581e7d0b85
        suffix=
        ;;
    windows-x64)
        yt_dlp_asset=yt-dlp.exe
        yt_dlp_sha=4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6
        deno_asset=deno-x86_64-pc-windows-msvc.zip
        deno_sha=a450f28de01bcad49005eb4a1963883e871c19a0a1f642292882e5d079f3482d
        suffix=.exe
        ;;
    *) echo "Unsupported download tools platform: $platform" >&2; exit 1 ;;
esac

tool_tmp=$(mktemp -d)
trap 'rm -rf "$tool_tmp"' EXIT

fetch() {
    curl -fsSL --connect-timeout 15 --max-time 120 --retry 3 "$1" -o "$tool_tmp/$2"
    printf '%s  %s\n' "$3" "$tool_tmp/$2" | shasum -a 256 -c -
}

yt_dlp_release="https://github.com/yt-dlp/yt-dlp/releases/download/$yt_dlp_version"
deno_release="https://github.com/denoland/deno/releases/download/$deno_version"
fetch "$yt_dlp_release/$yt_dlp_asset" "$yt_dlp_asset" "$yt_dlp_sha"
fetch "$deno_release/$deno_asset" "$deno_asset" "$deno_sha"
unzip -p "$tool_tmp/$deno_asset" "deno$suffix" > "$tool_tmp/deno$suffix"

mkdir -p "$destination" "$notices"
install -m 755 "$tool_tmp/$yt_dlp_asset" "$destination/yt-dlp$suffix"
install -m 755 "$tool_tmp/deno$suffix" "$destination/deno$suffix"
cat > "$notices/Third-party-tools.txt" <<TOOLS
WaveRust ships these upstream executables as separate programs.

yt-dlp $yt_dlp_version (official bundled executable, GPLv3+)
Release: https://github.com/yt-dlp/yt-dlp/releases/tag/$yt_dlp_version
Source and license information: https://github.com/yt-dlp/yt-dlp/tree/$yt_dlp_version

Deno $deno_version (MIT)
Release: https://github.com/denoland/deno/releases/tag/$deno_version
Source and license information: https://github.com/denoland/deno/tree/$deno_version
TOOLS
curl -fsSL --max-time 30 "https://raw.githubusercontent.com/denoland/deno/$deno_version/LICENSE.md" \
    -o "$notices/Deno-LICENSE.md"
curl -fsSL --max-time 30 "https://raw.githubusercontent.com/spdx/license-list-data/v3.28.0/text/GPL-3.0-or-later.txt" -o "$notices/yt-dlp-GPL-3.0.txt"
