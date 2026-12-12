#!/bin/sh
# Build rustypapers_<version>_amd64.deb without dpkg-deb.
#
# A .deb is just an ar archive holding three members:
#   debian-binary   the format version ("2.0")
#   control.tar.gz  package metadata (control, md5sums, scripts)
#   data.tar.gz     the /usr tree to install
# so plain ar + tar are enough — this runs on any distro, no sudo.
#
# Usage: packaging/deb/build-deb.sh [output-dir]
# Output dir defaults to $OUTDIR or ~/pkg-out.
set -eu

REPO_ROOT=$(cd "$(dirname "$0")/../.." && pwd)
# shellcheck source=../stage.sh
. "$REPO_ROOT/packaging/stage.sh"

VERSION=$(rp_version)
OUTDIR=${1:-${OUTDIR:-$HOME/pkg-out}}
mkdir -p "$OUTDIR"
rp_require_binary

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# --- payload -------------------------------------------------------
stage_tree "$work/data"

# --- control archive ------------------------------------------------
mkdir -p "$work/control"
installed_size=$(du -sk "$work/data/usr" | cut -f1)
sed -e "s/@VERSION@/$VERSION/" \
    -e "s/@INSTALLED_SIZE@/$installed_size/" \
    "$REPO_ROOT/packaging/deb/control" > "$work/control/control"

# md5sums over every payload file, paths relative to the root.
(cd "$work/data" && find usr -type f -exec md5sum {} +) \
    > "$work/control/md5sums"

# Refresh the desktop/icon caches after install/remove. This only
# registers the app in menus; it never sets the default handler
# for PDF/Markdown/text.
for script in postinst postrm; do
    cat > "$work/control/$script" <<'EOF'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -f /usr/share/icons/hicolor || true
fi
exit 0
EOF
    chmod 755 "$work/control/$script"
done

# --- assemble -------------------------------------------------------
echo "2.0" > "$work/debian-binary"
tar --owner=0 --group=0 --numeric-owner -czf "$work/control.tar.gz" \
    -C "$work/control" ./control ./md5sums ./postinst ./postrm
tar --owner=0 --group=0 --numeric-owner -czf "$work/data.tar.gz" \
    -C "$work/data" ./usr

deb="$OUTDIR/rustypapers_${VERSION}_amd64.deb"
rm -f "$deb"
# Member order matters to dpkg: debian-binary first.
(cd "$work" && ar rc "$deb" debian-binary control.tar.gz data.tar.gz)

echo "built $deb"
