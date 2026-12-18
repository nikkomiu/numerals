# Numerals for Android

A local, sideloaded build of the standalone app for Android phones and tablets (64-bit ARM, Android 8+). The same editor as the desktop app runs full screen in landscape, scaled to fit the screen's height. Touch drives it: a long press is a right click.

## Build

One-time setup (macOS; the same pieces are needed anywhere):

```bash
brew install openjdk@17
rustup target add aarch64-linux-android      # x86_64-linux-android too, for --emulator
cargo install cargo-ndk
# Android SDK command-line tools, then:
sdkmanager "ndk;27.2.12479018" "build-tools;36.0.0" "platforms;android-37.0"
```

Then:

```bash
packaging/android/build.sh              # -> packaging/android/build/numerals.apk
packaging/android/build.sh --install    # also install and start it over adb
```

`build.sh --help` lists the other options. The APK is signed with the debug key (`~/.android/debug.keystore`, made if missing), so it installs only by sideloading.

On the phone, turn on Developer options and USB debugging, connect it, and run `--install`. Or copy `numerals.apk` over and open it from a file manager.

## Moving a song to the computer

- **File > Export > Song as MIDI** (or Section as MIDI, or as text) writes the file and opens the Android share sheet. Send it with Quick Share, Drive, email or Bluetooth, and drag it into the DAW.
- **File > Save song as...** does the same with a `.numerals` file, which the desktop app opens.
- **File > Open song...** (and the MIDI and text imports) use Android's file picker.

Files are written to the app's private `files/exports` folder first and shared from there. The session is saved automatically.

## What is different from the desktop app

- Audio plays through the phone (the built-in preview sounds and sound packs). There is no MIDI output to other apps, and USB MIDI controllers are not used.
- Print, PDF and MusicXML export are not wired up.
- Keyboard shortcuts work only with a hardware keyboard attached.

## CI and releases

CI builds the APK on every push (the `android` job, kept as a workflow artifact for a week). A release tag builds it again and attaches `Numerals-<version>-android-arm64.apk` to the GitHub release. Release builds are signed with the debug key unless the repository has the secrets `ANDROID_KEYSTORE` (base64 of a keystore), `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` and `ANDROID_KEY_PASSWORD`. Keep the same key from release to release, since Android only updates an app that is signed with the key it was installed with.
