//! Defines `cfg(embedded)`: a build with no plugin host and no baseview window, where an app
//! crate draws the editor itself and runs the audio engine from its own callback. That is the
//! Android app and the browser.

fn main() {
    println!("cargo::rustc-check-cfg=cfg(embedded)");
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    if os == "android" || arch == "wasm32" {
        println!("cargo::rustc-cfg=embedded");
    }
}
