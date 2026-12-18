#!/usr/bin/env bash
# Build the iOS app into packaging/ios/build/Numerals.app.
#
#   packaging/ios/build.sh              release build for the Simulator
#   packaging/ios/build.sh --debug      debug build (slow to run, quick to build)
#   packaging/ios/build.sh --install    also install and launch on the booted Simulator
#   packaging/ios/build.sh --device     build for a real device
#
# A --device build is signed for the App Store, and also packaged as build/Numerals.ipa, when
# these are set (see packaging/SIGNING.md); without them it is left unsigned:
#   IOS_SIGN_IDENTITY   an "Apple Distribution" identity (name or hash) in the keychain
#   IOS_PROFILE         path to the App Store provisioning profile
#   IOS_BUILD_NUMBER    CFBundleVersion, higher on each upload (default: the version)
#
# Needs: macOS with Xcode, and Rust with the aarch64-apple-ios-sim (or aarch64-apple-ios) target.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
app="$here/build/Numerals.app"
target=aarch64-apple-ios-sim
sdk=iphonesimulator
platform=iPhoneSimulator
device=0

profile=release
install=0
for arg in "$@"; do
  case "$arg" in
    --debug) profile=debug ;;
    --install) install=1 ;;
    --device) device=1 target=aarch64-apple-ios sdk=iphoneos platform=iPhoneOS ;;
    -h | --help) sed -n '2,16p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown option: $arg" >&2; exit 2 ;;
  esac
done

if [[ $install -eq 1 && $device -eq 1 ]]; then
  echo "--install is for the Simulator only" >&2
  exit 2
fi

version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)"

echo "==> executable ($profile, $target)"
cargo_args=(build -p numerals-ios --target "$target")
[[ "$profile" == release ]] && cargo_args+=(--release)
(cd "$root" && IPHONEOS_DEPLOYMENT_TARGET=15.0 cargo "${cargo_args[@]}")

echo "==> bundle"
short="${version%%[-+]*}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
rm -rf "$app" "$here/build/Numerals.ipa"
mkdir -p "$app"
cp "${CARGO_TARGET_DIR:-$root/target}/$target/$profile/numerals-ios" "$app/"
plist="$app/Info.plist"
sed -e "s/@VERSION@/$short/g" -e "s/@PLATFORM@/$platform/" "$here/Info.plist" > "$plist"
plutil -replace CFBundleVersion -string "${IOS_BUILD_NUMBER:-$short}" "$plist"
cp "$here/PrivacyInfo.xcprivacy" "$app/"

# The icon, as an asset catalog.
set_dir="$work/Assets.xcassets/AppIcon.appiconset"
mkdir -p "$set_dir"
cp "$root/packaging/icons/ios/numerals-1024.png" "$set_dir/"
cat > "$set_dir/Contents.json" <<JSON
{
  "images": [{ "filename": "numerals-1024.png", "idiom": "universal", "platform": "ios", "size": "1024x1024" }],
  "info": { "author": "xcode", "version": 1 }
}
JSON
xcrun actool "$work/Assets.xcassets" --compile "$app" --platform "$sdk" \
  --minimum-deployment-target 15.0 --app-icon AppIcon --target-device iphone --target-device ipad \
  --output-partial-info-plist "$work/icons.plist" --output-format human-readable-text >/dev/null
/usr/libexec/PlistBuddy -c "Merge $work/icons.plist" "$plist"

# The toolchain keys Xcode would add; App Store uploads are rejected without them.
sdk_version="$(xcrun --sdk "$sdk" --show-sdk-version)"
sdk_build="$(xcrun --sdk "$sdk" --show-sdk-build-version)"
xcode_build="$(xcodebuild -version | awk '/^Build version/ {print $3}')"
# "26.0.1" is written 2601.
xcode="$(xcodebuild -version | awk '/^Xcode/ {split($2, v, "."); printf "%02d%d%d", v[1], v[2], v[3]}')"
for entry in "BuildMachineOSBuild=$(sw_vers -buildVersion)" DTCompiler=com.apple.compilers.llvm.clang.1_0 \
  "DTPlatformName=$sdk" "DTPlatformVersion=$sdk_version" "DTPlatformBuild=$sdk_build" \
  "DTSDKName=$sdk$sdk_version" "DTSDKBuild=$sdk_build" "DTXcode=$xcode" "DTXcodeBuild=$xcode_build"; do
  plutil -replace "${entry%%=*}" -string "${entry#*=}" "$plist"
done

if [[ $device -eq 0 ]]; then
  codesign --force --sign - "$app"
elif [[ -n "${IOS_SIGN_IDENTITY:-}" && -n "${IOS_PROFILE:-}" ]]; then
  echo "==> sign"
  cp "$IOS_PROFILE" "$app/embedded.mobileprovision"
  security cms -D -i "$IOS_PROFILE" > "$work/profile.plist"
  plutil -extract Entitlements xml1 -o "$work/entitlements.plist" "$work/profile.plist"
  bundle_id="$(plutil -extract CFBundleIdentifier raw "$plist")"
  app_id="$(/usr/libexec/PlistBuddy -c 'Print :application-identifier' "$work/entitlements.plist")"
  if [[ "${app_id#*.}" != "$bundle_id" ]]; then
    echo "the provisioning profile is for ${app_id#*.}, not $bundle_id" >&2
    exit 1
  fi
  # The profile allows any keychain group of the team; claim only the app's own.
  plutil -replace keychain-access-groups -json "[\"$app_id\"]" "$work/entitlements.plist"
  codesign --force --sign "$IOS_SIGN_IDENTITY" --entitlements "$work/entitlements.plist" "$app"
  codesign --verify --strict "$app"
  mkdir "$work/Payload"
  cp -R "$app" "$work/Payload/"
  ditto -c -k --norsrc --keepParent "$work/Payload" "$here/build/Numerals.ipa"
  echo "built $here/build/Numerals.ipa"
else
  echo "IOS_SIGN_IDENTITY and IOS_PROFILE are not set: the app is unsigned"
fi
echo "built $app"

if [[ $install -eq 1 ]]; then
  echo "==> install"
  xcrun simctl install booted "$app"
  xcrun simctl launch booted io.github.nikkomiu.numerals
fi
