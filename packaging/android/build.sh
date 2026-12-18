#!/usr/bin/env bash
# Build the Android app into packaging/android/build/numerals.apk (a debug-signed APK for
# sideloading; nothing here is for the Play Store).
#
#   packaging/android/build.sh              release build for 64-bit ARM phones
#   packaging/android/build.sh --debug      debug build (slow to run, quick to build)
#   packaging/android/build.sh --install    also install on the connected device with adb
#   packaging/android/build.sh --emulator   also build for the x86_64 emulator
#   packaging/android/build.sh --dev        build "Numerals Dev", which installs beside the release
#
# Needs: Rust with the aarch64-linux-android target (and x86_64-linux-android for --emulator),
# cargo-ndk, the Android NDK and SDK build-tools/platform, and a JDK 17+. The locations come
# from ANDROID_HOME (default ~/Library/Android/sdk on macOS, ~/Android/Sdk elsewhere),
# ANDROID_NDK_HOME (default: the newest NDK in the SDK) and JAVA_HOME.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
out="$here/build"

profile=release
install=0
app_id=io.github.nikkomiu.numerals
label=Numerals
targets=(arm64-v8a)
for arg in "$@"; do
  case "$arg" in
    --debug) profile=debug ;;
    --install) install=1 ;;
    --emulator) targets+=(x86_64) ;;
    --dev) app_id=io.github.nikkomiu.numerals.dev; label="Numerals Dev" ;;
    -h | --help) sed -n '2,14p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown option: $arg" >&2; exit 2 ;;
  esac
done

if [[ -z "${ANDROID_HOME:-}" ]]; then
  if [[ -d "$HOME/Library/Android/sdk" ]]; then ANDROID_HOME="$HOME/Library/Android/sdk"; else ANDROID_HOME="$HOME/Android/Sdk"; fi
fi
export ANDROID_HOME
if [[ -z "${ANDROID_NDK_HOME:-}" ]]; then
  ANDROID_NDK_HOME="$(ls -d "$ANDROID_HOME"/ndk/* 2>/dev/null | sort -V | tail -1)"
fi
export ANDROID_NDK_HOME
if [[ -z "${JAVA_HOME:-}" && -d /opt/homebrew/opt/openjdk@17 ]]; then
  export JAVA_HOME=/opt/homebrew/opt/openjdk@17
fi
[[ -n "${JAVA_HOME:-}" ]] && export PATH="$JAVA_HOME/bin:$PATH"

tools="$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)"
platform="$(ls -d "$ANDROID_HOME"/platforms/android-* | sort -V | tail -1)"
android_jar="$platform/android.jar"
for need in "$tools/aapt2" "$tools/d8" "$tools/zipalign" "$tools/apksigner" "$android_jar" "$ANDROID_NDK_HOME"; do
  [[ -e "$need" ]] || { echo "missing: $need" >&2; exit 1; }
done
command -v cargo-ndk >/dev/null || { echo "missing: cargo-ndk (cargo install cargo-ndk)" >&2; exit 1; }
command -v javac >/dev/null || { echo "missing: a JDK (javac)" >&2; exit 1; }

version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)"
# 0.1.1 -> 101: Android needs a number that goes up with every release.
IFS=. read -r v_major v_minor v_patch <<<"${version%%[-+]*}"
version_code=$((v_major * 10000 + v_minor * 100 + v_patch))

rm -rf "$out"
mkdir -p "$out"/{libs,classes,res,dex}

echo "==> native library ($profile: ${targets[*]})"
ndk_args=()
for t in "${targets[@]}"; do ndk_args+=(-t "$t"); done
cargo_args=(build -p numerals-android)
[[ "$profile" == release ]] && cargo_args+=(--release)
(cd "$root" && cargo ndk --platform 26 "${ndk_args[@]}" -o "$out/libs" "${cargo_args[@]}")

echo "==> Java"
javac --release 11 -classpath "$android_jar" -d "$out/classes" "$here"/java/io/github/nikkomiu/numerals/*.java
"$tools/d8" --release --min-api 26 --lib "$android_jar" --output "$out/dex" "$out"/classes/io/github/nikkomiu/numerals/*.class

echo "==> resources and manifest"
cp -R "$here/res/." "$out/res/"
sed -e "s/@VERSION@/$version/" -e "s/@VERSION_CODE@/$version_code/" -e "s/@APP_ID@/$app_id/g" -e "s/@LABEL@/$label/" "$here/AndroidManifest.xml" > "$out/AndroidManifest.xml"
"$tools/aapt2" compile --dir "$out/res" -o "$out/res.zip"
"$tools/aapt2" link -o "$out/base.apk" -I "$android_jar" --manifest "$out/AndroidManifest.xml" \
  --min-sdk-version 26 --target-sdk-version 34 "$out/res.zip"

echo "==> package"
stage="$out/stage"
mkdir -p "$stage"
cp "$out/dex/classes.dex" "$stage/"
mkdir -p "$stage/lib"
cp -R "$out/libs/"* "$stage/lib/"
# cargo-ndk also copies the plugin's own library, which the app does not use.
rm -f "$stage"/lib/*/libnumerals.so
(cd "$stage" && zip -q -r -0 "$out/base.apk" lib && zip -q "$out/base.apk" classes.dex)
"$tools/zipalign" -f -p 4 "$out/base.apk" "$out/aligned.apk"

# A release key comes from NUMERALS_ANDROID_KEYSTORE with its _KEYSTORE_PASSWORD, _KEY_ALIAS
# and _KEY_PASSWORD; otherwise the debug key.
store_pass="${NUMERALS_ANDROID_KEYSTORE_PASSWORD:-android}"
key_alias="${NUMERALS_ANDROID_KEY_ALIAS:-androiddebugkey}"
key_pass="${NUMERALS_ANDROID_KEY_PASSWORD:-$store_pass}"
keystore="${NUMERALS_ANDROID_KEYSTORE:-$HOME/.android/debug.keystore}"
if [[ ! -f "$keystore" ]]; then
  mkdir -p "$(dirname "$keystore")"
  keytool -genkeypair -keystore "$keystore" -storepass "$store_pass" -keypass "$store_pass" \
    -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 \
    -dname "CN=Android Debug,O=Android,C=US" >/dev/null
fi
SIGN_STORE_PASS="$store_pass" SIGN_KEY_PASS="$key_pass" "$tools/apksigner" sign --ks "$keystore" --ks-pass env:SIGN_STORE_PASS --key-pass env:SIGN_KEY_PASS \
  --ks-key-alias "$key_alias" --out "$out/numerals.apk" "$out/aligned.apk"
"$tools/apksigner" verify "$out/numerals.apk"
echo "built $out/numerals.apk ($(du -h "$out/numerals.apk" | cut -f1))"

if [[ $install -eq 1 ]]; then
  adb="$ANDROID_HOME/platform-tools/adb"
  echo "==> install"
  "$adb" install -r "$out/numerals.apk"
  "$adb" shell am start -n "$app_id/io.github.nikkomiu.numerals.NumeralsActivity"
fi
