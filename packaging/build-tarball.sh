#!/bin/sh
# Build rustypapers-<version>-x86_64.tar.gz, the portable release
# tarball. It carries the stripped binary, desktop entry, icons
# and the per-user install.sh (no sudo, installs into ~/.local,
# never touches the default PDF/Markdown/text handler).
#
# The Arch PKGBUILD and the RPM spec both consume this tarball,
# so it is built first by packaging/build-linux-packages.sh.
#
# Usage: packaging/build-tarball.sh [output-dir]
# Output dir defaults to $OUTDIR or ~/pkg-out.
set -eu

REPO_ROOT=$(cd "$(dirname "$0")/.." && pwd)
# shellcheck source=stage.sh
. "$REPO_ROOT/packaging/stage.sh"

VERSION=$(rp_version)
OUTDIR=${1:-${OUTDIR:-$HOME/pkg-out}}
mkdir -p "$OUTDIR"
rp_require_binary

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

name="rustypapers-$VERSION-x86_64"
mkdir -p "$work/$name/icons"

install -m755 "$(rp_binary)" "$work/$name/rustypapers"
strip --strip-unneeded "$work/$name/rustypapers"
install -m644 "$REPO_ROOT/packaging/rustypapers.desktop" "$work/$name/"
install -m644 "$REPO_ROOT/packaging/rustypapers.svg" "$work/$name/"
install -m755 "$REPO_ROOT/packaging/install.sh" "$work/$name/"
for size in 16 32 48 64 128 256; do
    install -m644 "$REPO_ROOT/packaging/icons/rustypapers-$size.png" \
        "$work/$name/icons/"
done

# A short README so the tarball explains itself without the repo.
cat > "$work/$name/README.txt" <<EOF
RustyPapers $VERSION (x86_64 Linux)

Install for your user only (no sudo, default handlers untouched):

    ./install.sh

Then launch RustyPapers from your app grid, or run: rustypapers

Runtime needs: libpoppler-glib, glib2, cairo and a Wayland or X11
desktop with EGL. Source and docs:
https://github.com/UrbishCodes/RustyPapers
EOF

tarball="$OUTDIR/$name.tar.gz"
# Reproducible archive: sorted entries, fixed mtime (HEAD commit
# time), gzip without a stored name/timestamp. The Arch PKGBUILD
# pins this tarball's sha256, so rebuilds must not change it.
mtime=$(git -C "$REPO_ROOT" log -1 --format=%ct 2>/dev/null || echo 0)
tar --sort=name --mtime="@$mtime" \
    --owner=0 --group=0 --numeric-owner -cf - -C "$work" "$name" \
    | gzip -n > "$tarball"

echo "built $tarball"
