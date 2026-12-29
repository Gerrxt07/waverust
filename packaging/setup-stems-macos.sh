#!/bin/sh
# Private Python + Demucs; nothing is installed on PATH or into system Python.
set -eu
root=$1
mkdir -p "$root"
lock="$root/stem-setup.lock"
mkdir "$lock" || { echo 'Stem setup already active; check the lock if a previous setup was interrupted.' >&2; exit 1; }
work=$(mktemp -d "$root/Stem-setup-XXXXXX")
trap 'rm -rf "$work"; rmdir "$lock"' EXIT
trap 'exit 130' INT TERM
export UV_PYTHON_INSTALL_DIR="$root/Stem Python"
export UV_CACHE_DIR="$work/cache"
export UV_HTTP_TIMEOUT=60
curl -fsSL --proto '=https' --connect-timeout 15 --max-time 180 --max-filesize 67108864 \
  https://github.com/astral-sh/uv/releases/download/0.14.0/uv-aarch64-apple-darwin.tar.gz -o "$work/uv.tar.gz"
printf '%s  %s\n' 9f29a3f22aff771cb5695eb5e3f77e359177e6d09ea0278b0aa3928ec6b63fb1 "$work/uv.tar.gz" | shasum -a 256 -c -
tar -xzf "$work/uv.tar.gz" -C "$work" uv-aarch64-apple-darwin/uv
uv="$work/uv-aarch64-apple-darwin/uv"
"$uv" venv --managed-python --python 3.12 --relocatable "$work/environment"
"$uv" pip install --python "$work/environment/bin/python" demucs==4.0.1 torch==2.8.0 torchaudio==2.8.0 soundfile
"$work/environment/bin/python" -c 'import demucs, torch, torchaudio, soundfile'
export TORCH_HOME="$root/Stem Models"
"$work/environment/bin/python" -c 'from demucs.pretrained import get_model; get_model("htdemucs")'
mkdir -p "$TORCH_HOME"
printf 'htdemucs
' > "$TORCH_HOME/ready"
destination="$root/Stem Separation"
backup="$root/Stem Separation.previous"
[ ! -e "$backup" ] || { echo 'Previous runtime backup exists; resolve it before retrying.' >&2; exit 1; }
if [ -e "$destination" ]; then mv "$destination" "$backup"; fi
if ! mv "$work/environment" "$destination"; then
  if [ -e "$backup" ]; then mv "$backup" "$destination"; fi
  exit 1
fi
rm -rf "$backup"
