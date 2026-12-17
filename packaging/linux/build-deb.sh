#!/usr/bin/env bash
# Build numerals_<version>_amd64.deb: the app in /usr/bin, the plugin in /usr/lib/clap.
# Usage: packaging/linux/build-deb.sh <numerals binary> <Numerals.clap> <version> <out dir>
set -euo pipefail
bin="$1"
clap="$2"
version="$3"
out="$4"
here="$(cd "$(dirname "$0")" && pwd)"

pkg="$(mktemp -d)/numerals"
trap 'rm -rf "$(dirname "$pkg")"' EXIT

"$here/stage.sh" "$bin" "$clap" "$pkg/usr"
mkdir -p "$pkg/DEBIAN" "$pkg/usr/share/doc/numerals"
{
  echo "Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/"
  echo "Upstream-Name: Numerals"
  echo "Source: https://github.com/nikkomiu/numerals"
  echo
  echo "Files: *"
  echo "Copyright: the Numerals contributors"
  echo "License: GPL-3.0-or-later"
  echo " On Debian systems, the full text is in /usr/share/common-licenses/GPL-3."
} > "$pkg/usr/share/doc/numerals/copyright"

size="$(du -sk "$pkg/usr" | cut -f1)"
cat > "$pkg/DEBIAN/control" <<CONTROL
Package: numerals
Version: ${version}
Architecture: amd64
Maintainer: Numerals contributors <https://github.com/nikkomiu/numerals/issues>
Installed-Size: ${size}
Depends: libc6, libasound2 | libasound2t64, libgl1, libx11-6, libx11-xcb1, libxcb1, libxcursor1, libdbus-1-3
Recommends: libjack-jackd2-0 | libjack0 | pipewire-jack
Section: sound
Priority: optional
Homepage: https://github.com/nikkomiu/numerals
Description: chord progression writer (app and CLAP plugin)
 Numerals writes songs in Roman numerals: place chords in any key and mode, add a
 bass line and a melody, and hear them through the built-in sound or send them to
 your instruments as MIDI. Installs the standalone app and the CLAP plugin
 (/usr/lib/clap/Numerals.clap).
CONTROL

mkdir -p "$out"
deb="$out/numerals_${version}_amd64.deb"
dpkg-deb --build --root-owner-group "$pkg" "$deb" >/dev/null
echo "$deb"
