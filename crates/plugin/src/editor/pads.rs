//! Palette chords on a Launchkey's pads.
//!
//! The top row is the palette's first row (the seven diatonic chords, left to right as in the
//! palette). The bottom row continues with the palette's next rows in order, up to eight
//! chords. The pads show the Chords tab, or with "follow" on, the Popular tab while it is open.
//! A press plays the chord for as long as the pad is held; while Record is armed it is also
//! written at the chord cursor.

use super::launchkey::{PADS, PadColor, PadEvent, ROW};
use super::theme::degree_color;
use super::{NumeralsEditor, PaletteTab};
use egui::Color32;
use numerals_model::{Content, Song};
use numerals_theory::{Chord, Key, label, palette, symbol};

/// The chords on the pads for this key and palette tab.
pub fn layout(key: &Key, tab: PaletteTab, follow: bool) -> [Option<Chord>; PADS] {
    let rows = if follow && tab == PaletteTab::Popular {
        palette::popular_rows(key.mode)
    } else {
        palette::chord_rows(key.mode)
    };
    let mut pads = [None; PADS];
    let mut rows = rows.into_iter();
    if let Some(first) = rows.next() {
        for (i, c) in first.chords.into_iter().take(ROW).enumerate() {
            pads[i] = Some(c);
        }
    }
    for (i, c) in rows.flat_map(|r| r.chords).take(ROW).enumerate() {
        pads[ROW + i] = Some(c);
    }
    pads
}

/// The pad colour for a chord: its degree colour at the pad's 0-127 scale, white while held.
fn color(chord: Option<Chord>, held: bool) -> Option<PadColor> {
    let c = chord?;
    Some(if held {
        led(Color32::WHITE, 1.0)
    } else {
        led(degree_color(c.degree), PAD_BRIGHTNESS)
    })
}

/// How bright idle pads are, of the LEDs' full range. Held pads light white at full.
const PAD_BRIGHTNESS: f32 = 0.75;

/// A screen colour as the pad's 0–127 RGB levels.
///
/// Screen colours are gamma-encoded, while an LED's level is linear light, so sending them
/// as-is lights the dim channels far too much: reds came out pink and greens turquoise. The
/// sRGB curve undoes the encoding.
fn led(c: Color32, brightness: f32) -> PadColor {
    let level = |v: u8| {
        let v = v as f32 / 255.0;
        let linear = if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        };
        (linear * brightness * 127.0).round() as u8
    };
    [level(c.r()), level(c.g()), level(c.b())]
}

impl NumeralsEditor {
    /// Talk to the pads: connect, act on presses, and keep their colours current.
    pub(super) fn pads(&mut self, song: &Song) {
        let events = self.launchkey.poll(self.prefs.pads, self.repaint.as_ref());
        let key = song.active().key;
        self.pad_chords = layout(&key, self.prefs.palette_tab, self.prefs.pads_follow);
        for e in events {
            match e {
                PadEvent::Press(i) => {
                    let Some(c) = self.pad_chords[i] else {
                        continue;
                    };
                    self.pad_held = Some(i);
                    if self.record.armed {
                        self.insert_at_cursor(Content::Chord(c));
                    }
                    self.audition_chord(&key, &c, None);
                    let numeral = label(&key, &c).unwrap_or_default();
                    let sym = symbol(&key, &c).unwrap_or_default();
                    self.launchkey.flash_text(&numeral, &sym);
                }
                PadEvent::Release(i) => {
                    if self.pad_held == Some(i) {
                        self.pad_held = None;
                        self.stop_audition();
                    }
                }
                PadEvent::Layout(_) => {}
            }
        }
        let colors: [Option<PadColor>; PADS] =
            std::array::from_fn(|i| color(self.pad_chords[i], self.pad_held == Some(i)));
        self.launchkey.show(&colors);
    }

    /// Whether `chord` is on a pad (for marking palette chips), and whether that pad is held.
    pub(super) fn on_pad(&self, chord: &Chord) -> Option<bool> {
        if !self.launchkey.active() {
            return None;
        }
        let i = self
            .pad_chords
            .iter()
            .position(|c| c.as_ref() == Some(chord))?;
        Some(self.pad_held == Some(i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use numerals_theory::Mode;

    #[test]
    fn pad_colours_keep_their_hue() {
        // Bootstrap red: a clean red, not pink.
        let [r, g, b] = led(Color32::from_rgb(0xDC, 0x35, 0x45), 1.0);
        assert!(r > 80 && g < 8 && b < 10, "{r} {g} {b}");
        // Bootstrap green: green, not turquoise.
        let [r, g, b] = led(Color32::from_rgb(0x19, 0x87, 0x54), 1.0);
        assert!(g > 2 * b && r < 3, "{r} {g} {b}");
        assert_eq!(led(Color32::WHITE, 1.0), [127, 127, 127]);
        assert_eq!(led(Color32::BLACK, 1.0), [0, 0, 0]);
    }

    #[test]
    fn top_row_is_diatonic_and_bottom_row_continues() {
        let key = Key::new(0, Mode::Major);
        let pads = layout(&key, PaletteTab::Chords, false);
        for d in 1..=7 {
            assert_eq!(pads[d as usize - 1], Some(Chord::diatonic(d)));
        }
        assert_eq!(pads[7], None);
        let rows = palette::chord_rows(Mode::Major);
        let next: Vec<Chord> = rows[1..]
            .iter()
            .flat_map(|r| r.chords.clone())
            .take(8)
            .collect();
        assert_eq!(
            pads[8..].iter().flatten().copied().collect::<Vec<_>>(),
            next
        );
        // Following the Popular tab only when asked.
        assert_eq!(layout(&key, PaletteTab::Popular, false), pads);
        let popular = layout(&key, PaletteTab::Popular, true);
        assert_eq!(popular[..7], pads[..7]);
    }
}
