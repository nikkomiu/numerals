#!/usr/bin/env bash
# Build the standalone app for the Mac App Store: universal and sandboxed, into
# packaging/macos/build/Numerals.app. The CLAP plugin is not part of it.
#
# Signed with these set (see packaging/SIGNING.md), it is also packaged as build/Numerals.pkg for
# upload; without them it is signed ad-hoc, sandbox included, to try on this Mac:
#   MAC_APP_IDENTITY        an "Apple Distribution" identity (name or hash) in the keychain
#   MAC_INSTALLER_IDENTITY  a "3rd Party Mac Developer Installer" identity
#   MAC_PROFILE             path to the Mac App Store provisioning profile
#   MAC_BUILD_NUMBER        CFBundleVersion, higher on each upload (default: the version)
# MAC_TARGETS narrows the architectures, for a quicker local build.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
out="$here/build"
app="$out/Numerals.app"
target="${CARGO_TARGET_DIR:-$root/target}"
read -r -a targets <<<"${MAC_TARGETS:-aarch64-apple-darwin x86_64-apple-darwin}"

version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)"
short="${version%%[-+]*}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

bins=()
for t in "${targets[@]}"; do
  (cd "$root" && cargo build -p numerals-app --features app-store --release --locked --target "$t")
  bins+=("$target/$t/release/numerals")
done
lipo -create -output "$work/numerals" "${bins[@]}"

rm -rf "$out"
mkdir -p "$out"
"$root/.github/scripts/macos-app.sh" "$work/numerals" "$out" "$short" >/dev/null
plist="$app/Contents/Info.plist"
# The iOS app's ID, so that the two are one app in the store.
plutil -replace CFBundleIdentifier -string io.github.nikkomiu.numerals "$plist"
plutil -replace CFBundleVersion -string "${MAC_BUILD_NUMBER:-$short}" "$plist"

# The toolchain keys Xcode would add.
sdk_version="$(xcrun --sdk macosx --show-sdk-version)"
sdk_build="$(xcrun --sdk macosx --show-sdk-build-version)"
xcode_build="$(xcodebuild -version | awk '/^Build version/ {print $3}')"
xcode="$(xcodebuild -version | awk '/^Xcode/ {split($2, v, "."); printf "%02d%d%d", v[1], v[2], v[3]}')"
for entry in "BuildMachineOSBuild=$(sw_vers -buildVersion)" DTCompiler=com.apple.compilers.llvm.clang.1_0 \
  DTPlatformName=macosx "DTPlatformVersion=$sdk_version" "DTPlatformBuild=$sdk_build" \
  "DTSDKName=macosx$sdk_version" "DTSDKBuild=$sdk_build" "DTXcode=$xcode" "DTXcodeBuild=$xcode_build"; do
  plutil -replace "${entry%%=*}" -string "${entry#*=}" "$plist"
done

entitlements="$work/entitlements.plist"
cp "$here/AppStore.entitlements" "$entitlements"
if [[ -n "${MAC_APP_IDENTITY:-}" && -n "${MAC_INSTALLER_IDENTITY:-}" && -n "${MAC_PROFILE:-}" ]]; then
  cp "$MAC_PROFILE" "$app/Contents/embedded.provisionprofile"
  xattr -cr "$app"
  security cms -D -i "$MAC_PROFILE" > "$work/profile.plist"
  # The app's and team's IDs, as the profile gives them.
  for key in com.apple.application-identifier com.apple.developer.team-identifier; do
    value="$(/usr/libexec/PlistBuddy -c "Print :Entitlements:$key" "$work/profile.plist")"
    /usr/libexec/PlistBuddy -c "Add :$key string $value" "$entitlements"
  done
  app_id="$(/usr/libexec/PlistBuddy -c 'Print :Entitlements:com.apple.application-identifier' "$work/profile.plist")"
  if [[ "${app_id#*.}" != io.github.nikkomiu.numerals ]]; then
    echo "the provisioning profile is for ${app_id#*.}, not io.github.nikkomiu.numerals" >&2
    exit 1
  fi
  codesign --force --options runtime --timestamp --sign "$MAC_APP_IDENTITY" --entitlements "$entitlements" "$app"
  codesign --verify --strict "$app"
  # Signed with productsign: the runner's keychain lets it use the key, while productbuild
  # --sign would wait at a permission prompt nobody sees.
  productbuild --component "$app" /Applications "$work/unsigned.pkg"
  productsign --sign "$MAC_INSTALLER_IDENTITY" "$work/unsigned.pkg" "$out/Numerals.pkg"
  echo "built $out/Numerals.pkg"
else
  codesign --force --sign - --entitlements "$entitlements" "$app"
  echo "no signing identities: signed ad-hoc"
fi
echo "built $app"
