# Numerals for iOS

The standalone app, drawn by eframe with Metal (`crates/ios`). There is no plugin build: iOS
hosts plugins as AUv3, not CLAP.

```bash
rustup target add aarch64-apple-ios-sim
packaging/ios/build.sh --install   # into the booted Simulator
```

Differences from the desktop app:

- Landscape only. On an iPhone the editor is scaled down to fit.
- MIDI: keyboards are heard without choosing one, and what Numerals plays goes to every
  connected device and to a virtual source named "Numerals" that other apps can record from.
  Ports with "DAW" in the name are kept for the editor's controller support. There is no port
  picker, and no in-app Bluetooth MIDI pairing.
- Audio keeps running in the background, so another app can record the MIDI source.
- Saving and exporting write into the app's folder, then open the share sheet.
- No Updates pane (the App Store handles updates).
- Dialogs have an opaque backdrop: the blur is OpenGL.

`build.sh --device` builds for a real device, and signs for the App Store when given a
distribution identity and provisioning profile. Release tags upload that build to TestFlight;
see [SIGNING.md](../SIGNING.md).

The app uses the UIKit scene life cycle (`UIApplicationSceneManifest` in `Info.plist`): built
with the iOS 27 SDK, it would not launch without it. winit 0.30 has no scene support, so
`vendor/winit` is a patched copy that attaches its window to the scene (search "Numerals patch").
Drop it once a winit release does this. CI builds with Xcode 27 and launches the app in the
Simulator.

`vendor/egui-wgpu` is a patched copy: without it, the iOS drawing surface is sized to the safe
area and stretched over the screen. When upgrading egui, check whether the patch is still needed.
