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

# Windows: an .ico holding PNG images (Vista and later read these).
python3 -I - "$here" <<'PY'
import struct, sys, pathlib
here = pathlib.Path(sys.argv[1])
sizes = [16, 24, 32, 48, 64, 128, 256]
images = [(here / "png" / f"numerals-{s}.png").read_bytes() for s in sizes]
header = struct.pack("<HHH", 0, 1, len(sizes))
offset = 6 + 16 * len(sizes)
entries, data = b"", b""
for s, img in zip(sizes, images):
    entries += struct.pack("<BBBBHHII", s % 256, s % 256, 0, 0, 1, 32, len(img), offset + len(data))
    data += img
(here / "numerals.ico").write_bytes(header + entries + data)
PY
echo "Icons written to $here"
