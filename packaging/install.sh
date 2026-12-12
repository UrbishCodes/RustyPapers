#!/bin/sh
# RustyPapers per-user install (no sudo). Does NOT set the default
# PDF handler — that stays your choice in system settings.
set -eu
here=$(dirname "$0")
mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications" \
         "$HOME/.local/share/icons/hicolor/scalable/apps"
install -m755 "$here/rustypapers" "$HOME/.local/bin/rustypapers"
install -m644 "$here/rustypapers.desktop" "$HOME/.local/share/applications/rustypapers.desktop"
install -m644 "$here/rustypapers.svg" "$HOME/.local/share/icons/hicolor/scalable/apps/rustypapers.svg"
for s in 256 128 64 48 32 16; do
    if [ -f "$here/icons/rustypapers-$s.png" ]; then
        mkdir -p "$HOME/.local/share/icons/hicolor/${s}x${s}/apps"
        install -m644 "$here/icons/rustypapers-$s.png" \
            "$HOME/.local/share/icons/hicolor/${s}x${s}/apps/rustypapers.png"
    fi
done
command -v update-desktop-database >/dev/null && update-desktop-database "$HOME/.local/share/applications" || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q "$HOME/.local/share/icons/hicolor" || true
echo "RustyPapers installed. Launch it from your app grid, or run: rustypapers"
