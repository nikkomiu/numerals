#!/usr/bin/env bash
# Sign macOS bundles (the app, the plugin) in place, before they are zipped or packaged.
# Usage: .github/scripts/macos-sign.sh <bundle>...
#   MACOS_APP_IDENTITY     "Developer ID Application: ..."; without it the signature is ad-hoc
#   MACOS_NOTARY_PROFILE   a notarytool keychain profile, to notarize and staple
set -euo pipefail
identity="${MACOS_APP_IDENTITY:-}"

for bundle in "$@"; do
  if [[ -n "$identity" ]]; then
    codesign --force --deep --options runtime --timestamp --sign "$identity" "$bundle"
  else
    codesign --force --deep --sign - "$bundle"
  fi
  codesign --verify --deep --strict "$bundle"
done

[[ -n "$identity" && -n "${MACOS_NOTARY_PROFILE:-}" ]] || exit 0
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir "$work/bundles"
for bundle in "$@"; do
  ditto "$bundle" "$work/bundles/$(basename "$bundle")"
done
ditto -c -k "$work/bundles" "$work/notarize.zip"
xcrun notarytool submit "$work/notarize.zip" --keychain-profile "$MACOS_NOTARY_PROFILE" --wait
for bundle in "$@"; do
  xcrun stapler staple "$bundle"
done
