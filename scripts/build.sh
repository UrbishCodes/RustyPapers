#!/bin/bash
# Build the release binary on the ASUS. Logs to /tmp/rustypapers-build.log.
set -u
cd "$HOME/Projects/pdf-viewer"
cargo build --release > /tmp/rustypapers-build.log 2>&1
code=$?
echo "cargo build exit: $code"
grep -n "^error" /tmp/rustypapers-build.log | head -40 || true
echo "log lines: $(wc -l < /tmp/rustypapers-build.log)"
exit $code
