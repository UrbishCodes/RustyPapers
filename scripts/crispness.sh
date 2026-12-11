#!/bin/bash
# Crispness check: render the same page with our renderer and with pdftoppm
# (same Poppler engine) at the same DPI, then compare dimensions + sharpness.
# Usage: crispness.sh <pdf> [page=1] [dpi=200]
# Runs on the ASUS.
set -euo pipefail
PDF="${1:?usage: crispness.sh <pdf> [page] [dpi]}"
PAGE="${2:-1}"
DPI="${3:-200}"
BIN="$HOME/Projects/pdf-viewer/target/release/pdfviewer"
OUT_DIR=/tmp/pdfviewer-crisp
mkdir -p "$OUT_DIR"
"$BIN" --dump-page "$PDF" "$PAGE" "$DPI" "$OUT_DIR/ours.png"
pdftoppm -r "$DPI" -png -f "$PAGE" -l "$PAGE" "$PDF" "$OUT_DIR/ref"
# pdftoppm zero-pads the page number (e.g. ref-01.png for a 96-page doc).
REF=$(ls "$OUT_DIR"/ref-*.png | head -n 1)
echo "== files =="
ls -la "$OUT_DIR/ours.png" "$REF"
echo "== dimensions (identify or python) =="
if command -v identify >/dev/null 2>&1; then
  identify "$OUT_DIR/ours.png" "$REF"
else
  python3 - "$OUT_DIR/ours.png" "$REF" <<'EOF'
import struct, sys, zlib
def png_size(p):
    with open(p, 'rb') as f:
        d = f.read(33)
    w, h = struct.unpack('>II', d[16:24])
    return w, h
for p in sys.argv[1:]:
    print(p, png_size(p))
EOF
fi
echo "== similarity (ffmpeg ssim/psnr, if ffmpeg present) =="
if command -v ffmpeg >/dev/null 2>&1; then
  ffmpeg -hide_banner -loglevel info -i "$OUT_DIR/ours.png" -i "$REF" \
    -filter_complex "[0:v][1:v]ssim;[0:v][1:v]psnr" -f null - 2>&1 \
    | grep -E "SSIM|PSNR" || true
else
  echo "no ffmpeg — visual comparison only"
fi
