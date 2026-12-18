//! Defines `cfg(embedded)`: a build with no plugin host and no baseview window, where an app
//! crate draws the editor itself and runs the audio engine from its own callback. That is the
//! Android app, the iOS app and the browser.
//!
//! And `cfg(midi)`: a build that can open MIDI ports.

fn main() {
    println!("cargo::rustc-check-cfg=cfg(embedded)");
    println!("cargo::rustc-check-cfg=cfg(midi)");
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    if os == "android" || os == "ios" || arch == "wasm32" {
        println!("cargo::rustc-cfg=embedded");
    }
    // midir reaches CoreMIDI, ALSA and WinMM, on iOS too.
    if os != "android" && arch != "wasm32" {
        println!("cargo::rustc-cfg=midi");
    }
}
