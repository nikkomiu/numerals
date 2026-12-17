//! The editor's own fonts, embedded in the plugin so text never depends on the host or the OS.
//!
//! All four are Noto fonts under the SIL Open Font License 1.1 (see `assets/fonts/OFL.txt`).
//! Noto Sans and Noto Sans Mono carry the text; Noto Music adds the accidentals (♭ ♯ 𝄪 𝄫) and
//! Noto Sans Symbols 2 the transport and arrow symbols. Fallbacks are tried in list order.

use egui::epaint::text::FontTweak;
use egui::{FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

const SANS: &[u8] = include_bytes!("../assets/fonts/NotoSans-Regular.ttf");
const MONO: &[u8] = include_bytes!("../assets/fonts/NotoSansMono-Regular.ttf");
const MUSIC: &[u8] = include_bytes!("../assets/fonts/NotoMusic-Regular.ttf");
const SYMBOLS: &[u8] = include_bytes!("../assets/fonts/NotoSansSymbols2-Regular.ttf");

/// Font definitions with only the embedded fonts.
pub fn definitions() -> FontDefinitions {
    let mut defs = FontDefinitions::empty();
    // egui puts every glyph's baseline at the row bottom minus its own font's descent, so a
    // fallback font with a deeper descent than Noto Sans (0.293 em) floats above the text. Push
    // those down by the difference: Noto Music 0.398 em, Noto Sans Symbols 2 0.630 em.
    // Noto Music's accidentals are drawn small for staff notation; scale them up so ♯ and ♭ read
    // at text size next to a note name, then lift them so ♭ stands on the baseline and ♯ is
    // centred on the capitals.
    for (name, bytes, drop, scale) in [
        ("sans", SANS, 0.0, 1.0),
        ("mono", MONO, 0.0, 1.0),
        ("music", MUSIC, -0.30, 1.5),
        ("symbols", SYMBOLS, 0.137, 1.0),
    ] {
        let data = FontData::from_static(bytes).tweak(FontTweak {
            y_offset_factor: drop,
            scale,
            ..Default::default()
        });
        defs.font_data.insert(name.into(), Arc::new(data));
    }
    let fallbacks = ["music", "symbols"].map(String::from);
    let family = |first: &str| {
        std::iter::once(first.to_string())
            .chain(fallbacks.iter().cloned())
            .collect::<Vec<_>>()
    };
    defs.families
        .insert(FontFamily::Proportional, family("sans"));
    defs.families.insert(FontFamily::Monospace, family("mono"));
    defs
}
