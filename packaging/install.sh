#!/bin/bash
# Usage: packaging/install.sh APPIMAGE
# Puts OneDIN in the applications menu, for this user only.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
data=${XDG_DATA_HOME:-$HOME/.local/share}
app=$HOME/.local/bin/onedin
mkdir -p "$(dirname "$app")"
# Written aside and renamed, so a running OneDIN is not disturbed.
install -m755 "$1" "$app.new"
mv "$app.new" "$app"
install -Dm644 "$here/onedin.svg" "$data/icons/hicolor/scalable/apps/onedin.svg"
install -Dm644 "$here/onedin.desktop" "$data/applications/onedin.desktop"
sed -i "s|^Exec=.*|Exec=\"$app\"|" "$data/applications/onedin.desktop"
if command -v update-desktop-database >/dev/null; then
    update-desktop-database "$data/applications"
fi
