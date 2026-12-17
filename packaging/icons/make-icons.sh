#!/usr/bin/env bash
# Regenerate the app icons (macOS only): the PNGs, numerals.icns and numerals.ico.
# Usage: packaging/icons/make-icons.sh
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
swift "$here/make-icons.swift" "$here"

# macOS: an iconset of the Apple-grid images, then iconutil.
set_dir="$(mktemp -d)/numerals.iconset"
mkdir -p "$set_dir"
for s in 16 32 128 256 512; do
  cp "$here/macos/numerals-$s.png" "$set_dir/icon_${s}x${s}.png"
  cp "$here/macos/numerals-$((s * 2)).png" "$set_dir/icon_${s}x${s}@2x.png"
done
iconutil -c icns -o "$here/numerals.icns" "$set_dir"

# Windows: an .ico of 32-bit bitmap images. The resource compiler that embeds it in numerals.exe
# rejects PNG-compressed entries ("not in 3.00 format"), so decode the PNGs into DIBs.
python3 -I - "$here" <<'PY'
import struct, sys, zlib, pathlib
here = pathlib.Path(sys.argv[1])

def decode(png):
    """8-bit RGBA, non-interlaced PNG -> (width, height, rows of RGBA bytes)."""
    assert png[:8] == b"\x89PNG\r\n\x1a\n"
    pos, idat, w = 8, b"", 0
    while pos < len(png):
        n, kind = struct.unpack(">I4s", png[pos:pos + 8])
        body = png[pos + 8:pos + 8 + n]
        if kind == b"IHDR":
            w, h, depth, ctype, _, _, interlace = struct.unpack(">IIBBBBB", body)
            assert (depth, ctype, interlace) == (8, 6, 0), "expected 8-bit RGBA, not interlaced"
        elif kind == b"IDAT":
            idat += body
        pos += 12 + n
    raw, stride, rows, prev = zlib.decompress(idat), w * 4, [], bytearray(w * 4)
    for y in range(h):
        f, line = raw[y * (stride + 1)], bytearray(raw[y * (stride + 1) + 1:(y + 1) * (stride + 1)])
        for x in range(stride):
            a = line[x - 4] if x >= 4 else 0
            b = prev[x]
            c = prev[x - 4] if x >= 4 else 0
            if f == 1: line[x] = (line[x] + a) & 255
            elif f == 2: line[x] = (line[x] + b) & 255
            elif f == 3: line[x] = (line[x] + ((a + b) >> 1)) & 255
            elif f == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                line[x] = (line[x] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        rows.append(bytes(line))
        prev = line
    return w, h, rows

def dib(png):
    w, h, rows = decode(png)
    pixels = b"".join(
        b"".join(bytes((r[i + 2], r[i + 1], r[i], r[i + 3])) for i in range(0, len(r), 4))
        for r in reversed(rows)
    )
    mask = bytes(((w + 31) // 32 * 4) * h)  # alpha carries the transparency; the mask is all 0
    head = struct.pack("<IiiHHIIiiII", 40, w, h * 2, 1, 32, 0, len(pixels) + len(mask), 0, 0, 0, 0)
    return head + pixels + mask

sizes = [16, 24, 32, 48, 64, 128, 256]
images = [dib((here / "png" / f"numerals-{s}.png").read_bytes()) for s in sizes]
header = struct.pack("<HHH", 0, 1, len(sizes))
offset = 6 + 16 * len(sizes)
entries, data = b"", b""
for s, img in zip(sizes, images):
    entries += struct.pack("<BBBBHHII", s % 256, s % 256, 0, 0, 1, 32, len(img), offset + len(data))
    data += img
(here / "numerals.ico").write_bytes(header + entries + data)
PY
echo "Icons written to $here"
