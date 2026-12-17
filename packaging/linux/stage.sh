#!/usr/bin/env bash
# Lay out Numerals in a Linux prefix: bin/numerals, lib/clap/Numerals.clap, and the desktop
# entry, AppStream metadata and hicolor icons under share/.
# Usage: packaging/linux/stage.sh <numerals binary> <Numerals.clap> <prefix dir>
set -euo pipefail
bin="$1"
clap="$2"
prefix="$3"
here="$(cd "$(dirname "$0")" && pwd)"
icons="$here/../icons/png"
id=io.github.nikkomiu.numerals

install -Dm755 "$bin" "$prefix/bin/numerals"
mkdir -p "$prefix/lib/clap"
cp -R "$clap" "$prefix/lib/clap/Numerals.clap"
install -Dm644 "$here/$id.desktop" "$prefix/share/applications/$id.desktop"
install -Dm644 "$here/$id.metainfo.xml" "$prefix/share/metainfo/$id.metainfo.xml"
for s in 16 24 32 48 64 128 256 512; do
  install -Dm644 "$icons/numerals-$s.png" "$prefix/share/icons/hicolor/${s}x${s}/apps/$id.png"
done
