//! Every non-ASCII character the editor can draw must have a glyph in the
//! fonts embedded in the plugin, or it renders as an empty box in the host.

use std::path::Path;

use egui::epaint::text::{Fonts, TextOptions};
use egui::{FontFamily, FontId};

/// Collects the non-ASCII characters inside string and char literals of every
/// `.rs` file under `dir` (comments are skipped).
fn literal_chars(dir: &Path, out: &mut Vec<(char, String)>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            literal_chars(&path, out);
            continue;
        }
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let src = std::fs::read_to_string(&path).unwrap();
        for line in src.lines() {
            let code = line.trim_start();
            if code.starts_with("//") {
                continue;
            }
            let mut in_str = false;
            let mut prev = ' ';
            for c in code.chars() {
                if !in_str && c == '/' && prev == '/' {
                    break;
                }
                if (c == '"' || c == '\'') && prev != '\\' {
                    in_str = !in_str;
                } else if in_str && !c.is_ascii() && !out.iter().any(|(o, _)| *o == c) {
                    out.push((c, path.display().to_string()));
                }
                prev = c;
            }
        }
    }
}

#[test]
fn every_ui_character_has_a_glyph() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut chars = Vec::new();
    literal_chars(&root.join("src"), &mut chars);
    literal_chars(&root.join("../theory/src"), &mut chars);
    assert!(
        chars.iter().any(|(c, _)| *c == '♭'),
        "scanner found no flats; it is broken"
    );

    let mut fonts = Fonts::new(TextOptions::default(), numerals::fonts::definitions());
    let mut view = fonts.with_pixels_per_point(1.0);
    let missing: Vec<_> = chars
        .iter()
        .filter(|(c, _)| {
            !view.has_glyph(&FontId::new(14.0, FontFamily::Proportional), *c)
                || !view.has_glyph(&FontId::new(14.0, FontFamily::Monospace), *c)
        })
        .collect();
    assert!(missing.is_empty(), "no glyph for: {missing:?}");
}

/// The fallback fonts sit with the text: ♭ stands on the baseline (its stem rises above the
/// capitals, as a flat does), ♯ and ▶ are centred on the capitals.
#[test]
fn fallback_glyphs_line_up_with_text() {
    let mut fonts = Fonts::new(TextOptions::default(), numerals::fonts::definitions());
    let mut view = fonts.with_pixels_per_point(2.0);
    let font = FontId::new(20.0, FontFamily::Proportional);
    // (top, bottom) of each glyph's drawn box, in points.
    let mut boxes = |s: &str| -> Vec<(f32, f32)> {
        let g = view.layout_no_wrap(s.into(), font.clone(), egui::Color32::WHITE);
        g.rows[0]
            .row
            .glyphs
            .iter()
            .map(|gl| {
                let top = gl.pos.y + gl.uv_rect.offset.y;
                (top, top + gl.uv_rect.size.y)
            })
            .collect()
    };
    let center = |b: (f32, f32)| (b.0 + b.1) / 2.0;
    let flat_v = boxes("♭V");
    let (flat, v) = (flat_v[0], flat_v[1]);
    assert!((flat.1 - v.1).abs() < 1.0, "♭ bottom {flat:?} vs V {v:?}");
    assert!(flat.0 < v.0, "♭ top {flat:?} vs V {v:?}");
    let sharp_v = boxes("♯V");
    let (sharp, v) = (sharp_v[0], sharp_v[1]);
    assert!(
        (center(sharp) - center(v)).abs() < 1.5,
        "♯ {sharp:?} vs V {v:?}"
    );
    let play_p = boxes("▶P");
    let (play, p) = (play_p[0], play_p[1]);
    assert!(
        (center(play) - center(p)).abs() < 2.0,
        "▶ {play:?} vs P {p:?}"
    );
}
