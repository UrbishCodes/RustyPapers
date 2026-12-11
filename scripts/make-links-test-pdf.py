#!/usr/bin/env python3
"""Make a tiny 3-page PDF with REAL link annotations (ADR-028 test fixture).

No dependencies — writes raw PDF syntax with a computed xref table, so the
fixture is deterministic and reproducible on any machine with python3.

Page 1 (Letter 612x792, Helvetica):
  - internal link rect [72 700 300 722] ("Go to page three") -> page 3,
    /XYZ dest left=72 top=500 (frac (792-500)/792 = 0.3687 down page 3)
  - external link rect [72 650 300 672] ("Visit example.com")
    -> https://example.com
Page 2: plain text, no links.
Page 3:
  - internal link rect [72 700 300 722] ("Back to page one") -> page 1,
    /XYZ dest left=72 top=700 (frac (792-700)/792 = 0.1162 down page 1)
Outline (2 entries): "Start" -> p.1, "Destination" -> p.3.

Usage: make-links-test-pdf.py [output-path]
Default output: /tmp/pdfviewer-links-test.pdf
"""

import sys

PAGE_W, PAGE_H = 612, 792


def stream(text: str) -> bytes:
    body = text.encode("ascii")
    return b"<< /Length %d >>\nstream\n" % len(body) + body + b"\nendstream"


def text_at(size: int, x: int, y: int, s: str) -> str:
    return f"BT /F1 {size} Tf {x} {y} Td ({s}) Tj ET\n"


OBJECTS = {
    1: b"<< /Type /Catalog /Pages 2 0 R /Outlines 10 0 R /PageMode /UseNone >>",
    2: b"<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>",
    3: (
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
        b"/Resources << /Font << /F1 6 0 R >> >> "
        b"/Contents 7 0 R /Annots [8 0 R 9 0 R] >>"
    ),
    4: (
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
        b"/Resources << /Font << /F1 6 0 R >> >> /Contents 11 0 R >>"
    ),
    5: (
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
        b"/Resources << /Font << /F1 6 0 R >> >> "
        b"/Contents 12 0 R /Annots [13 0 R] >>"
    ),
    6: b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    7: stream(
        text_at(18, 72, 740, "Page one - links test")
        + text_at(14, 72, 706, "Go to page three")
        + text_at(14, 72, 656, "Visit example.com")
    ),
    8: (
        b"<< /Type /Annot /Subtype /Link /Rect [72 700 300 722] "
        b"/Border [0 0 0] /A << /S /GoTo /D [5 0 R /XYZ 72 500 0] >> >>"
    ),
    9: (
        b"<< /Type /Annot /Subtype /Link /Rect [72 650 300 672] "
        b"/Border [0 0 0] /A << /S /URI /URI (https://example.com) >> >>"
    ),
    10: b"<< /Type /Outlines /First 14 0 R /Last 15 0 R /Count 2 >>",
    11: stream(text_at(18, 72, 740, "Page two - no links here")),
    12: stream(
        text_at(18, 72, 740, "Page three - destination")
        + text_at(14, 72, 706, "Back to page one")
    ),
    13: (
        b"<< /Type /Annot /Subtype /Link /Rect [72 700 300 722] "
        b"/Border [0 0 0] /A << /S /GoTo /D [3 0 R /XYZ 72 700 0] >> >>"
    ),
    14: (
        b"<< /Type /Outline /Title (Start) /Parent 10 0 R /Next 15 0 R "
        b"/Dest [3 0 R /XYZ 72 740 0] >>"
    ),
    15: (
        b"<< /Type /Outline /Title (Destination) /Parent 10 0 R /Prev 14 0 R "
        b"/Dest [5 0 R /XYZ 72 740 0] >>"
    ),
}


def build() -> bytes:
    out = bytearray(b"%PDF-1.4\n")
    offsets = {}
    for num in sorted(OBJECTS):
        offsets[num] = len(out)
        out += f"{num} 0 obj\n".encode("ascii")
        out += OBJECTS[num]
        out += b"\nendobj\n"
    xref_pos = len(out)
    n = max(OBJECTS) + 1
    out += f"xref\n0 {n}\n".encode("ascii")
    out += b"0000000000 65535 f \n"
    for num in range(1, n):
        out += f"{offsets[num]:010d} 00000 n \n".encode("ascii")
    out += (
        f"trailer\n<< /Size {n} /Root 1 0 R >>\n"
        f"startxref\n{xref_pos}\n%%EOF\n"
    ).encode("ascii")
    return bytes(out)


def main() -> int:
    path = sys.argv[1] if len(sys.argv) > 1 else "/tmp/pdfviewer-links-test.pdf"
    data = build()
    with open(path, "wb") as f:
        f.write(data)
    print(f"wrote {path} ({len(data)} bytes, 3 pages, 3 links, 2 outline entries)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
