#!/bin/bash
# Usage: packaging/appimage.sh BINARY APPIMAGETOOL RUNTIME OUTPUT
# The result needs a system at least as recent as the one that built BINARY.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
dir=$(mktemp -d)
chmod 755 "$dir"
trap 'rm -rf "$dir"' EXIT
install -Dm755 "$1" "$dir/usr/bin/onedin"
install -Dm644 "$here/onedin.desktop" "$dir/usr/share/applications/onedin.desktop"
install -Dm644 "$here/onedin.svg" "$dir/usr/share/icons/hicolor/scalable/apps/onedin.svg"
install -Dm644 "$here/../LICENSE" "$dir/usr/share/licenses/onedin/LICENSE"
ln -s usr/share/applications/onedin.desktop "$dir/onedin.desktop"
ln -s usr/share/icons/hicolor/scalable/apps/onedin.svg "$dir/onedin.svg"
ln -s usr/bin/onedin "$dir/AppRun"
ARCH=x86_64 "$2" --appimage-extract-and-run --runtime-file "$3" "$dir" "$4"
