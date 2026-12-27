#!/usr/bin/env python3
"""Generate the 500-page mixed scroll-benchmark PDF (ADR-115).

Stdlib only. Page kinds cycle by index mod 3:
  0 = dense text, 1 = vector drawing, 2 = scanned-style
  full-page image (one shared image XObject, decoded by
  Poppler on every render like a real scan).
Usage: gen_bench_pdf.py [out.pdf] [pages]
"""
import math
import sys
import zlib

W, H = 595, 842  # A4 points


def esc(s):
    return s.replace("\\", "\\\\").replace("(", "\\(").replace(")", "\\)")


def text_page(i):
    lines = [f"BT /F1 20 Tf 48 {H-56} Td (Bench page {i+1} - TEXT) Tj ET"]
    y = H - 92
    for row in range(52):
        txt = (
            f"Line {row:02d} page {i+1}: the quick brown fox jumps over "
            f"the lazy dog 0123456789 scroll rendering benchmark."
        )
        lines.append(f"BT /F1 10.5 Tf 48 {y} Td ({esc(txt)}) Tj ET")
        y -= 13.5
    return "\n".join(lines).encode()


def vector_page(i):
    out = [f"BT /F1 20 Tf 48 {H-56} Td (Bench page {i+1} - VECTOR) Tj ET"]
    for k in range(240):
        x = 40 + (k % 16) * 32
        y = 60 + (k // 16) * 48
        r, g, b = ((k * 37 + i) % 256) / 255, ((k * 91) % 256) / 255, ((k * 53) % 256) / 255
        out.append(f"{r:.3f} {g:.3f} {b:.3f} rg {x} {y} 26 38 re f")
        cx, cy, rad = x + 13, y + 19, 9
        c = rad * 0.5523
        out.append(
            f"0 0 0 RG 0.7 w {cx-rad} {cy} m {cx-rad} {cy+c} {cx-c} {cy+rad} {cx} {cy+rad} c "
            f"{cx+c} {cy+rad} {cx+rad} {cy+c} {cx+rad} {cy} c "
            f"{cx+rad} {cy-c} {cx+c} {cy-rad} {cx} {cy-rad} c "
            f"{cx-c} {cy-rad} {cx-rad} {cy-c} {cx-rad} {cy} c S"
        )
    for k in range(40):
        y = 50 + k * 19
        out.append(f"0.2 0.4 0.8 RG 0.5 w 40 {y} m {W-40} {y + 30 * math.sin(k)} l S")
    return "\n".join(out).encode()


def scanned_page(i):
    return (
        f"q {W} 0 0 {H} 0 0 cm /Im1 Do Q\n"
        f"BT /F1 20 Tf 48 {H-56} Td (Bench page {i+1} - SCANNED) Tj ET"
    ).encode()


def image_bytes():
    iw, ih = 850, 1100
    raw = bytearray()
    for y in range(ih):
        for x in range(iw):
            # Photo-like gradient + checker detail + text-ish bands.
            band = 60 if (y // 22) % 2 == 0 and 60 < x < iw - 60 and (x // 7) % 3 else 0
            raw += bytes((
                (x * 255 // iw + band) % 256,
                (y * 255 // ih) % 256,
                ((x + y) * 255 // (iw + ih) + band) % 256,
            ))
    return iw, ih, zlib.compress(bytes(raw), 6)


def main():
    out_path = sys.argv[1] if len(sys.argv) > 1 else "bench-500.pdf"
    pages = int(sys.argv[2]) if len(sys.argv) > 2 else 500
    iw, ih, img = image_bytes()
    objects = []  # list of bytes, object numbers are index+1

    def add(body):
        objects.append(body if isinstance(body, bytes) else body.encode())
        return len(objects)

    # 1 catalog, 2 pages, 3 font, 4 image; page/content pairs after.
    add("")  # catalog placeholder
    add("")  # pages placeholder
    add("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
    add(
        f"<< /Type /XObject /Subtype /Image /Width {iw} /Height {ih} "
        f"/ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode "
        f"/Length {len(img)} >>\nstream\n".encode() + img + b"\nendstream"
    )
    kids = []
    for i in range(pages):
        content = [text_page, vector_page, scanned_page][i % 3](i)
        comp = zlib.compress(content, 6)
        cnum = add(
            f"<< /Length {len(comp)} /Filter /FlateDecode >>\nstream\n".encode()
            + comp + b"\nendstream"
        )
        pnum = add(
            f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W} {H}] "
            f"/Resources << /Font << /F1 3 0 R >> /XObject << /Im1 4 0 R >> >> "
            f"/Contents {cnum} 0 R >>"
        )
        kids.append(f"{pnum} 0 R")
    objects[0] = b"<< /Type /Catalog /Pages 2 0 R >>"
    objects[1] = (
        f"<< /Type /Pages /Count {pages} /Kids [{' '.join(kids)}] >>"
    ).encode()

    with open(out_path, "wb") as f:
        f.write(b"%PDF-1.4\n")
        offsets = []
        for num, body in enumerate(objects, 1):
            offsets.append(f.tell())
            f.write(f"{num} 0 obj\n".encode() + body + b"\nendobj\n")
        xref = f.tell()
        f.write(f"xref\n0 {len(objects)+1}\n".encode())
        f.write(b"0000000000 65535 f \n")
        for off in offsets:
            f.write(f"{off:010d} 00000 n \n".encode())
        f.write(
            f"trailer\n<< /Size {len(objects)+1} /Root 1 0 R >>\n"
            f"startxref\n{xref}\n%%EOF\n".encode()
        )
    print(f"wrote {out_path}: {pages} pages")


if __name__ == "__main__":
    main()
