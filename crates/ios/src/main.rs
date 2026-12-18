//! Numerals for iOS: the editor drawn by eframe (Metal, through winit's UIKit backend), the
//! audio engine in a cpal stream, and the share sheet and file picker from UIKit. Build the app
//! with `packaging/ios/build.sh`.
//!
//! Everything here is iOS-only; on any other target this is an empty program, so the rest of the
//! workspace builds without the iOS SDK.

#[cfg(target_os = "ios")]
mod app;
/// The same cpal output as the Android app.
#[cfg(target_os = "ios")]
#[path = "../../android/src/audio.rs"]
mod audio;
#[cfg(target_os = "ios")]
mod bridge;
#[cfg(target_os = "ios")]
mod midi;

fn main() {
    #[cfg(target_os = "ios")]
    app::run();
}
