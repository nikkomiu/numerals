#!/usr/bin/env bash
# Build Numerals-<version>-x86_64.AppImage of the standalone app (the plugin is not in it: DAWs
# load plugins from the CLAP folders, so it comes in the .deb and the tar.gz).
# Usage: packaging/linux/build-appimage.sh <numerals binary> <version> <out dir> <appimagetool>
set -euo pipefail
bin="$1"
version="$2"
out="$3"
tool="$4"
here="$(cd "$(dirname "$0")" && pwd)"
id=io.github.nikkomiu.numerals
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
dir="$work/Numerals.AppDir"
install -Dm755 "$bin" "$dir/usr/bin/numerals"
install -Dm644 "$here/$id.desktop" "$dir/usr/share/applications/$id.desktop"
install -Dm644 "$here/$id.metainfo.xml" "$dir/usr/share/metainfo/$id.appdata.xml"
for s in 16 32 48 64 128 256 512; do
  install -Dm644 "$here/../icons/png/numerals-$s.png" "$dir/usr/share/icons/hicolor/${s}x${s}/apps/$id.png"
done
cp "$here/$id.desktop" "$dir/$id.desktop"
cp "$here/../icons/png/numerals-256.png" "$dir/$id.png"
ln -s "$id.png" "$dir/.DirIcon"
cat > "$dir/AppRun" <<'RUN'
#!/bin/sh
here="$(dirname "$(readlink -f "$0")")"
exec "$here/usr/bin/numerals" "$@"
RUN
chmod 755 "$dir/AppRun"
mkdir -p "$out"
image="$out/Numerals-${version}-x86_64.AppImage"
# Run the tool without FUSE (CI runners have none).
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 VERSION="$version" "$tool" --no-appstream "$dir" "$image"
echo "$image"
