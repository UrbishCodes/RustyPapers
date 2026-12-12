#!/bin/sh
# Build RustyPapers-<version>-x86_64.AppImage.
#
# linuxdeploy assembles an AppDir around the stripped release
# binary and bundles its non-excludelist dependencies — notably
# libpoppler-glib and libpoppler, so the AppImage renders PDFs
# even where Poppler is not installed. Libraries on the AppImage
# excludelist (glib, cairo, fontconfig, the graphics stack, glibc
# itself) come from the host, as AppImages are meant to work.
# appimagetool then packs the AppDir into a single file.
#
# Tools: linuxdeploy + appimagetool AppImages, looked up in
# $PKG_TOOLS (default ~/pkg-tools) and downloaded there on first
# use. They run via --appimage-extract-and-run, so building needs
# neither FUSE nor sudo.
#
# Usage: packaging/appimage/build-appimage.sh [output-dir]
# Output dir defaults to $OUTDIR or ~/pkg-out.
set -eu

REPO_ROOT=$(cd "$(dirname "$0")/../.." && pwd)
# shellcheck source=../stage.sh
. "$REPO_ROOT/packaging/stage.sh"

VERSION=$(rp_version)
OUTDIR=${1:-${OUTDIR:-$HOME/pkg-out}}
PKG_TOOLS=${PKG_TOOLS:-$HOME/pkg-tools}
mkdir -p "$OUTDIR" "$PKG_TOOLS"
rp_require_binary

# --- fetch tools on first use --------------------------------------
fetch_tool() {
    # fetch_tool <file> <url>
    if [ ! -x "$PKG_TOOLS/$1" ]; then
        echo "downloading $1"
        curl -fL --progress-bar -o "$PKG_TOOLS/$1.part" "$2"
        mv "$PKG_TOOLS/$1.part" "$PKG_TOOLS/$1"
        chmod +x "$PKG_TOOLS/$1"
    fi
}
fetch_tool linuxdeploy.AppImage \
    https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage
fetch_tool appimagetool.AppImage \
    https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
appdir="$work/RustyPapers.AppDir"

# Stripped copy for linuxdeploy to deploy (checkout stays intact).
install -m755 "$(rp_binary)" "$work/rustypapers"
strip --strip-unneeded "$work/rustypapers"

# Custom AppRun: a plain launcher. linuxdeploy rewrites the
# binary's RUNPATH to $ORIGIN/../lib, so no LD_LIBRARY_PATH is
# needed — and none leaks into child processes (print delegation
# to evince/okular, xdg-open) either.
cat > "$work/AppRun" <<'EOF'
#!/bin/sh
APPDIR=$(dirname "$(readlink -f "$0")")
exec "$APPDIR/usr/bin/rustypapers" "$@"
EOF
chmod +x "$work/AppRun"

# Poppler is passed explicitly as well as being a DT_NEEDED of the
# binary, so it is bundled even if excludelist rules change.
poppler_glib=$(readlink -f /usr/lib/libpoppler-glib.so.8)
poppler=$(readlink -f /usr/lib/libpoppler.so.166)

"$PKG_TOOLS/linuxdeploy.AppImage" --appimage-extract-and-run \
    --appdir "$appdir" \
    --executable "$work/rustypapers" \
    --library "$poppler_glib" \
    --library "$poppler" \
    --desktop-file "$REPO_ROOT/packaging/rustypapers.desktop" \
    --icon-file "$REPO_ROOT/packaging/icons/rustypapers-256.png" \
    --icon-filename rustypapers \
    --custom-apprun "$work/AppRun"

# linuxdeploy deploys the one icon it was given; add the rest of
# the hicolor set plus the scalable crab so every size is crisp.
for size in 16 32 48 64 128 256; do
    install -Dm644 "$REPO_ROOT/packaging/icons/rustypapers-$size.png" \
        "$appdir/usr/share/icons/hicolor/${size}x${size}/apps/rustypapers.png"
done
install -Dm644 "$REPO_ROOT/packaging/rustypapers.svg" \
    "$appdir/usr/share/icons/hicolor/scalable/apps/rustypapers.svg"

echo "bundled libraries:"
ls "$appdir/usr/lib" | sed 's/^/  /'

appimage="$OUTDIR/RustyPapers-$VERSION-x86_64.AppImage"
rm -f "$appimage"
ARCH=x86_64 "$PKG_TOOLS/appimagetool.AppImage" \
    --appimage-extract-and-run --no-appstream \
    "$appdir" "$appimage"
chmod +x "$appimage"

echo "built $appimage"
