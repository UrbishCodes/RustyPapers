# Shared staging helper for the Linux package builders.
#
# Sourced (not executed) by the scripts under packaging/. It knows
# how to lay out a /usr tree (binary, desktop entry, hicolor icons)
# from the release binary, so the .deb, .rpm and Arch builders all
# ship byte-identical payloads.
#
# Expected globals before sourcing:
#   REPO_ROOT   absolute path of the pdf-viewer checkout
#   VERSION     package version (read from Cargo.toml by callers)

# Print the version from Cargo.toml's [package] section.
rp_version() {
    awk '
        /^\[package\]/ { in_pkg = 1; next }
        /^\[/          { in_pkg = 0 }
        in_pkg && /^version[[:space:]]*=/ {
            gsub(/[" ]/, "", $3)
            print $3
            exit
        }
    ' "$REPO_ROOT/Cargo.toml"
}

# The release binary every package is built from. Override with
# RUSTYPAPERS_BIN to package a binary built elsewhere.
rp_binary() {
    echo "${RUSTYPAPERS_BIN:-$REPO_ROOT/target/release/rustypapers}"
}

# Fail early with a useful message when the binary is missing.
rp_require_binary() {
    local bin
    bin=$(rp_binary)
    if [ ! -x "$bin" ]; then
        echo "error: release binary not found: $bin" >&2
        echo "       build it first: cargo build --release" >&2
        exit 1
    fi
}

# stage_tree <destroot>
# Populate <destroot>/usr/{bin,share/applications,share/icons/...}
# with a stripped copy of the binary, the desktop entry and the
# full hicolor icon set. The desktop entry keeps its plain
# `Exec=rustypapers %F` (the binary lands on PATH as /usr/bin).
# Nothing here touches the default PDF/Markdown/text handler.
stage_tree() {
    local root=$1
    local bin
    bin=$(rp_binary)

    install -Dm755 "$bin" "$root/usr/bin/rustypapers"
    # The cargo release binary carries full symbols (~32 MB);
    # packages ship it stripped (~23 MB). The checkout's binary
    # itself is never modified.
    strip --strip-unneeded "$root/usr/bin/rustypapers"

    install -Dm644 "$REPO_ROOT/packaging/rustypapers.desktop" \
        "$root/usr/share/applications/rustypapers.desktop"

    local size
    for size in 16 32 48 64 128 256; do
        install -Dm644 \
            "$REPO_ROOT/packaging/icons/rustypapers-$size.png" \
            "$root/usr/share/icons/hicolor/${size}x${size}/apps/rustypapers.png"
    done
    install -Dm644 "$REPO_ROOT/packaging/rustypapers.svg" \
        "$root/usr/share/icons/hicolor/scalable/apps/rustypapers.svg"
}
