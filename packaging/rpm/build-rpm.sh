#!/bin/sh
# Build rustypapers-<version>-1.x86_64.rpm with rpmbuild.
#
# The spec packages the prebuilt release tarball, so this script
# first makes sure that tarball exists in the output dir (building
# it via packaging/build-tarball.sh when needed), then runs
# rpmbuild with a throwaway topdir — no sudo, no ~/rpmbuild litter.
#
# Usage: packaging/rpm/build-rpm.sh [output-dir]
# Output dir defaults to $OUTDIR or ~/pkg-out.
set -eu

REPO_ROOT=$(cd "$(dirname "$0")/../.." && pwd)
# shellcheck source=../stage.sh
. "$REPO_ROOT/packaging/stage.sh"

VERSION=$(rp_version)
OUTDIR=${1:-${OUTDIR:-$HOME/pkg-out}}
mkdir -p "$OUTDIR"
rp_require_binary

# The spec's Version must match Cargo.toml, or the tarball it
# looks for will not be the one we just built.
spec_version=$(awk '/^Version:/ { print $2 }' \
    "$REPO_ROOT/packaging/rpm/rustypapers.spec")
if [ "$spec_version" != "$VERSION" ]; then
    echo "error: spec Version $spec_version != Cargo.toml $VERSION" >&2
    echo "       bump packaging/rpm/rustypapers.spec first" >&2
    exit 1
fi

tarball="$OUTDIR/rustypapers-$VERSION-x86_64.tar.gz"
if [ ! -f "$tarball" ]; then
    "$REPO_ROOT/packaging/build-tarball.sh" "$OUTDIR"
fi

topdir=$(mktemp -d)
trap 'rm -rf "$topdir"' EXIT
mkdir -p "$topdir/SOURCES" "$topdir/SPECS"
cp "$tarball" "$topdir/SOURCES/"
cp "$REPO_ROOT/packaging/rpm/rustypapers.spec" "$topdir/SPECS/"

rpmbuild -bb \
    --define "_topdir $topdir" \
    --define "_rpmdir $OUTDIR" \
    --define "_rpmfilename %%{NAME}-%%{VERSION}-%%{RELEASE}.%%{ARCH}.rpm" \
    "$topdir/SPECS/rustypapers.spec"

echo "built $OUTDIR/rustypapers-$VERSION-1.x86_64.rpm"
