#!/usr/bin/env bash
# Build Numerals-<version>-linux-x86_64.tar.gz: the staged files plus install.sh.
# Usage: packaging/linux/build-tarball.sh <numerals binary> <Numerals.clap> <version> <out dir>
set -euo pipefail
bin="$1"
clap="$2"
version="$3"
out="$4"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
name="Numerals-${version}-linux-x86_64"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
"$here/stage.sh" "$bin" "$clap" "$work/$name"
cp "$here/install.sh" "$work/$name/install.sh"
chmod 755 "$work/$name/install.sh"
for f in LICENSE crates/plugin/assets/fonts/OFL.txt; do
  if [[ -f "$root/$f" ]]; then cp "$root/$f" "$work/$name/"; fi
done
mkdir -p "$out"
tar -C "$work" -czf "$out/$name.tar.gz" "$name"
echo "$out/$name.tar.gz"
