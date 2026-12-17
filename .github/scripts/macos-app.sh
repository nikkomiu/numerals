#!/usr/bin/env bash
# Wrap the standalone binary in a macOS app bundle.
# Usage: macos-app.sh <path to numerals binary> <output dir> <version>
set -euo pipefail
bin="$1"
out="$2"
version="$3"
app="$out/Numerals.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$bin" "$app/Contents/MacOS/Numerals"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Numerals</string>
  <key>CFBundleDisplayName</key><string>Numerals</string>
  <key>CFBundleIdentifier</key><string>io.github.nikkomiu.numerals.app</string>
  <key>CFBundleExecutable</key><string>Numerals</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${version}</string>
  <key>CFBundleVersion</key><string>${version}</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSMicrophoneUsageDescription</key><string>Numerals does not record audio. macOS asks because the audio engine can open input devices.</string>
</dict>
</plist>
PLIST
echo "$app"
