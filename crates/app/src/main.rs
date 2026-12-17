//! Numerals as a standalone app. Run `numerals --help` for audio and MIDI options; options given
//! on the command line override the ones saved from the app's settings menu.

// No console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    if !numerals::app::run() {
        std::process::exit(1);
    }
}
