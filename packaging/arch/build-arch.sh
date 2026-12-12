#!/bin/sh
# Build rustypapers-bin-<version>-1-x86_64.pkg.tar.zst with makepkg.
#
# The PKGBUILD packages the prebuilt release tarball. This script
# builds that tarball if needed, pins its sha256 into the repo's
# PKGBUILD (so the committed PKGBUILD verifies the published
# tarball), then runs makepkg in a throwaway directory with the
# tarball beside the PKGBUILD — makepkg uses the local file
# instead of downloading the release URL. No sudo: makepkg only
# assembles the package; installing it is pacman's job.
#
# Usage: packaging/arch/build-arch.sh [output-dir]
# Output dir defaults to $OUTDIR or ~/pkg-out.
set -eu

REPO_ROOT=$(cd "$(dirname "$0")/../.." && pwd)
# shellcheck source=../stage.sh
. "$REPO_ROOT/packaging/stage.sh"

VERSION=$(rp_version)
OUTDIR=${1:-${OUTDIR:-$HOME/pkg-out}}
mkdir -p "$OUTDIR"
rp_require_binary

pkgbuild="$REPO_ROOT/packaging/arch/PKGBUILD"
pkgver=$(awk -F= '/^pkgver=/ { print $2 }' "$pkgbuild")
if [ "$pkgver" != "$VERSION" ]; then
    echo "error: PKGBUILD pkgver $pkgver != Cargo.toml $VERSION" >&2
    echo "       bump packaging/arch/PKGBUILD first" >&2
    exit 1
fi

tarball="$OUTDIR/rustypapers-$VERSION-x86_64.tar.gz"
if [ ! -f "$tarball" ]; then
    "$REPO_ROOT/packaging/build-tarball.sh" "$OUTDIR"
fi

sha=$(sha256sum "$tarball" | cut -d' ' -f1)
# Pin the checksum in the repo PKGBUILD (placeholder or previous).
sed -i "s/^sha256sums=.*/sha256sums=('$sha')/" "$pkgbuild"
echo "pinned tarball sha256 in PKGBUILD: $sha"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp "$pkgbuild" "$work/"
cp "$tarball" "$work/"

(cd "$work" && makepkg -f --noconfirm --noprogressbar)

pkg=$(ls "$work"/rustypapers-bin-"$VERSION"-1-x86_64.pkg.tar.zst)
cp "$pkg" "$OUTDIR/"

echo "built $OUTDIR/$(basename "$pkg")"
