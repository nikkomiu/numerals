#!/usr/bin/env bash
# Put a base64 .p12 into a new temporary keychain on a CI runner and print the keychain's path.
# Usage: P12_BASE64=... P12_PASSWORD=... .github/scripts/apple-keychain.sh <name>
set -euo pipefail
kc="$RUNNER_TEMP/$1.keychain-db"
p12="$RUNNER_TEMP/$1.p12"
kcpass="$(uuidgen)"
trap 'rm -f "$p12"' EXIT
security create-keychain -p "$kcpass" "$kc" >&2
security set-keychain-settings -lut 21600 "$kc" >&2
security unlock-keychain -p "$kcpass" "$kc" >&2
echo "$P12_BASE64" | base64 --decode > "$p12"
security import "$p12" -k "$kc" -P "$P12_PASSWORD" -T /usr/bin/codesign -T /usr/bin/productsign >&2
security set-key-partition-list -S apple-tool:,apple: -s -k "$kcpass" "$kc" >/dev/null
# shellcheck disable=SC2046 # one keychain path per word
security list-keychains -d user -s "$kc" $(security list-keychains -d user | tr -d '"') >&2
echo "$kc"
