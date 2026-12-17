#!/usr/bin/env sh
# Install Numerals from this folder.
#
#   ./install.sh              for you: ~/.local/bin, ~/.clap, ~/.local/share
#   sudo ./install.sh --system  for everyone: /usr/local/bin, /usr/lib/clap, /usr/local/share
#   ./install.sh --uninstall  (add --system to remove a system install)
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
id=io.github.nikkomiu.numerals
system=0
uninstall=0
for a in "$@"; do
  case "$a" in
    --system) system=1 ;;
    --uninstall) uninstall=1 ;;
    -h | --help) sed -n '2,7p' "$0"; exit 0 ;;
    *) echo "Unknown option: $a" >&2; exit 2 ;;
  esac
done
if [ "$system" = 1 ]; then
  bin=/usr/local/bin clap=/usr/lib/clap share=/usr/local/share
else
  bin="$HOME/.local/bin" clap="$HOME/.clap" share="${XDG_DATA_HOME:-$HOME/.local/share}"
fi

if [ "$uninstall" = 1 ]; then
  rm -f "$bin/numerals" "$share/applications/$id.desktop" "$share/metainfo/$id.metainfo.xml"
  rm -rf "$clap/Numerals.clap"
  for d in "$share"/icons/hicolor/*/apps; do rm -f "$d/$id.png"; done
  echo "Numerals removed."
  exit 0
fi

mkdir -p "$bin" "$clap" "$share/applications" "$share/metainfo"
cp "$here/bin/numerals" "$bin/numerals"
chmod 755 "$bin/numerals"
rm -rf "$clap/Numerals.clap"
cp -R "$here/lib/clap/Numerals.clap" "$clap/Numerals.clap"
cp "$here/share/applications/$id.desktop" "$share/applications/"
cp "$here/share/metainfo/$id.metainfo.xml" "$share/metainfo/"
for d in "$here"/share/icons/hicolor/*; do
  mkdir -p "$share/icons/hicolor/$(basename "$d")/apps"
  cp "$d/apps/$id.png" "$share/icons/hicolor/$(basename "$d")/apps/"
done
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$share/applications" 2>/dev/null || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q "$share/icons/hicolor" 2>/dev/null || true
echo "Numerals installed: the app in $bin, the plugin in $clap."
case ":$PATH:" in *":$bin:"*) ;; *) echo "Note: $bin is not on your PATH." ;; esac
