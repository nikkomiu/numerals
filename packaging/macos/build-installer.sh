#!/usr/bin/env bash
# Build the macOS installer: Numerals-<version>.pkg (the app into /Applications and the plugin
# into /Library/Audio/Plug-Ins/CLAP, each a choice the user can untick), inside a .dmg.
#
# Usage: packaging/macos/build-installer.sh <Numerals.app> <Numerals.clap> <version> <out dir>
#
# Unsigned unless these are set (the release workflow sets them from secrets when they exist):
#   MACOS_APP_IDENTITY        "Developer ID Application: ..." to sign the app and the plugin
#   MACOS_INSTALLER_IDENTITY  "Developer ID Installer: ..." to sign the .pkg
#   MACOS_NOTARY_PROFILE      a notarytool keychain profile, to notarize and staple
# Without an identity the app and plugin keep the ad-hoc signature given here.
set -euo pipefail
app="$1"
clap="$2"
version="$3"
out="$4"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$out" "$work/app" "$work/clap" "$work/pkgs" "$work/resources" "$work/dmg"

cp -R "$app" "$work/app/Numerals.app"
cp -R "$clap" "$work/clap/Numerals.clap"

sign() {
  # Leave a Developer ID signature (and its stapled ticket) from .github/scripts/macos-sign.sh.
  local current
  current="$(codesign --display --verbose=2 "$1" 2>&1 || true)"
  if [[ "$current" == *"Authority=Developer ID Application"* ]]; then
    codesign --verify --deep --strict "$1"
  elif [[ -n "${MACOS_APP_IDENTITY:-}" ]]; then
    codesign --force --deep --options runtime --timestamp --sign "$MACOS_APP_IDENTITY" "$1"
  else
    codesign --force --deep --sign - "$1"
  fi
}
sign "$work/app/Numerals.app"
sign "$work/clap/Numerals.clap"

# Install where we say, not wherever another copy of the bundle happens to be.
component() {
  local dir="$1" plist="$2" n
  pkgbuild --analyze --root "$dir" "$plist" >/dev/null
  n="$(plutil -convert json -o - "$plist" | python3 -I -c 'import json,sys; print(len(json.load(sys.stdin)))')"
  for ((i = 0; i < n; i++)); do
    plutil -replace "$i.BundleIsRelocatable" -bool NO "$plist"
  done
}
component "$work/app" "$work/app.plist"
component "$work/clap" "$work/clap.plist"

pkgbuild --root "$work/app" --component-plist "$work/app.plist" \
  --identifier io.github.nikkomiu.numerals.app.pkg --version "$version" \
  --install-location /Applications "$work/pkgs/numerals-app.pkg"
pkgbuild --root "$work/clap" --component-plist "$work/clap.plist" \
  --identifier io.github.nikkomiu.numerals.clap.pkg --version "$version" \
  --install-location /Library/Audio/Plug-Ins/CLAP "$work/pkgs/numerals-clap.pkg"

cat > "$work/resources/welcome.html" <<HTML
<html><body style="font-family: -apple-system, sans-serif; font-size: 13px">
<h2>Numerals ${version}</h2>
<p>This installs the Numerals app into Applications and the Numerals CLAP plugin for every user.
Choose <b>Customize</b> on the Installation Type step to install just one of them.</p>
<p>After installing, rescan plugins in your DAW to find Numerals.</p>
</body></html>
HTML
if [[ -f "$root/LICENSE" ]]; then
  cp "$root/LICENSE" "$work/resources/license.txt"
  license_line='<license file="license.txt"/>'
else
  license_line=''
fi

cat > "$work/distribution.xml" <<XML
<?xml version="1.0" encoding="utf-8"?>
<installer-gui-script minSpecVersion="2">
  <title>Numerals ${version}</title>
  <welcome file="welcome.html"/>
  ${license_line}
  <options customize="allow" require-scripts="false" hostArchitectures="arm64,x86_64"/>
  <domains enable_localSystem="true"/>
  <os-version min="11.0"/>
  <choices-outline>
    <line choice="app"/>
    <line choice="clap"/>
  </choices-outline>
  <choice id="app" title="Numerals app" description="The standalone app, in Applications.">
    <pkg-ref id="io.github.nikkomiu.numerals.app.pkg"/>
  </choice>
  <choice id="clap" title="CLAP plugin" description="The plugin, in /Library/Audio/Plug-Ins/CLAP.">
    <pkg-ref id="io.github.nikkomiu.numerals.clap.pkg"/>
  </choice>
  <pkg-ref id="io.github.nikkomiu.numerals.app.pkg" version="${version}">numerals-app.pkg</pkg-ref>
  <pkg-ref id="io.github.nikkomiu.numerals.clap.pkg" version="${version}">numerals-clap.pkg</pkg-ref>
</installer-gui-script>
XML

pkg="$work/dmg/Numerals-${version}.pkg"
productbuild --distribution "$work/distribution.xml" --resources "$work/resources" \
  --package-path "$work/pkgs" "$work/unsigned.pkg"
if [[ -n "${MACOS_INSTALLER_IDENTITY:-}" ]]; then
  productsign --timestamp --sign "$MACOS_INSTALLER_IDENTITY" "$work/unsigned.pkg" "$pkg"
else
  mv "$work/unsigned.pkg" "$pkg"
fi
if [[ -n "${MACOS_NOTARY_PROFILE:-}" ]]; then
  xcrun notarytool submit "$pkg" --keychain-profile "$MACOS_NOTARY_PROFILE" --wait
  xcrun stapler staple "$pkg"
fi

dmg="$out/Numerals-${version}-macos-universal.dmg"
rm -f "$dmg"
hdiutil create -quiet -volname "Numerals ${version}" -srcfolder "$work/dmg" -fs HFS+ \
  -format UDZO -ov "$dmg"
echo "$dmg"
