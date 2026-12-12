#!/bin/sh
# Build every Linux package for the current Cargo.toml version:
#
#   rustypapers-<version>-x86_64.tar.gz            portable tarball
#   RustyPapers-<version>-x86_64.AppImage          AppImage
#   rustypapers_<version>_amd64.deb                Debian/Ubuntu
#   rustypapers-bin-<version>-1-x86_64.pkg.tar.zst Arch/CachyOS
#   rustypapers-<version>-1.x86_64.rpm             Fedora/RHEL
#
# Prerequisites: `cargo build --release` has been run. Individual
# formats can be built on their own — see packaging/{appimage,deb,
# arch,rpm}/build-*.sh. The tarball is built first because the
# Arch and RPM packages consume it.
#
# None of the packages changes the default handler for PDF,
# Markdown or text files; they only register the app and its
# icons with the desktop.
#
# Usage: packaging/build-linux-packages.sh [output-dir]
# Output dir defaults to $OUTDIR or ~/pkg-out.
set -eu

REPO_ROOT=$(cd "$(dirname "$0")/.." && pwd)
OUTDIR=${1:-${OUTDIR:-$HOME/pkg-out}}
mkdir -p "$OUTDIR"
# Resolve to an absolute path: builders cd around.
OUTDIR=$(cd "$OUTDIR" && pwd)
export OUTDIR

"$REPO_ROOT/packaging/build-tarball.sh" "$OUTDIR"
"$REPO_ROOT/packaging/deb/build-deb.sh" "$OUTDIR"
"$REPO_ROOT/packaging/arch/build-arch.sh" "$OUTDIR"
"$REPO_ROOT/packaging/rpm/build-rpm.sh" "$OUTDIR"
"$REPO_ROOT/packaging/appimage/build-appimage.sh" "$OUTDIR"

echo
echo "all packages in $OUTDIR:"
ls -lh "$OUTDIR"
