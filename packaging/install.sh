#!/bin/sh
# RustyPapers per-user install (no sudo). Installs a real desktop
# application: binary, app-grid entry, and hicolor icons. It does
# NOT set the default handler for PDF/Markdown/text — that stays
# system settings.
set -eu
here=$(dirname "$0")
bin_dir="$HOME/.local/bin"
app_dir="$HOME/.local/share/applications"
icon_root="$HOME/.local/share/icons/hicolor"

mkdir -p "$bin_dir" "$app_dir" "$icon_root/scalable/apps"
install -m755 "$here/rustypapers" "$bin_dir/rustypapers"

# Use an absolute Exec path so GNOME can launch the app from the
# grid even when ~/.local/bin is not in the desktop session PATH.
sed "s|^Exec=.*|Exec=$bin_dir/rustypapers %F|" \
    "$here/rustypapers.desktop" > "$app_dir/rustypapers.desktop"
chmod 644 "$app_dir/rustypapers.desktop"

install -m644 "$here/rustypapers.svg" \
    "$icon_root/scalable/apps/rustypapers.svg"
for s in 256 128 64 48 32 16; do
    if [ -f "$here/icons/rustypapers-$s.png" ]; then
        mkdir -p "$icon_root/${s}x${s}/apps"
        install -m644 "$here/icons/rustypapers-$s.png" \
            "$icon_root/${s}x${s}/apps/rustypapers.png"
    fi
done

# A user hicolor theme without index.theme may never invalidate a
# stale cached icon in GNOME. Seed it from the system theme when
# available, then regenerate both caches.
if [ ! -f "$icon_root/index.theme" ] && \
   [ -f /usr/share/icons/hicolor/index.theme ]; then
    install -m644 /usr/share/icons/hicolor/index.theme \
        "$icon_root/index.theme"
fi
# Registering MimeTypes can silently promote this app to default
# handler where the previous default was only a system default.
# Capture the current defaults and restore them afterwards: the
# installer never chooses the default handler (ADR-099/100).
prev_pdf=$(xdg-mime query default application/pdf 2>/dev/null || true)
prev_md=$(xdg-mime query default text/markdown 2>/dev/null || true)
prev_txt=$(xdg-mime query default text/plain 2>/dev/null || true)
command -v update-desktop-database >/dev/null && \
    update-desktop-database "$app_dir" || true
[ -n "$prev_pdf" ] && xdg-mime default "$prev_pdf" application/pdf || true
[ -n "$prev_md" ] && xdg-mime default "$prev_md" text/markdown || true
[ -n "$prev_txt" ] && xdg-mime default "$prev_txt" text/plain || true
command -v gtk-update-icon-cache >/dev/null && \
    gtk-update-icon-cache -f -q "$icon_root" || true
touch "$app_dir" "$icon_root" "$icon_root/scalable/apps"

echo "RustyPapers installed. Launch it from your app grid, or run: rustypapers"
