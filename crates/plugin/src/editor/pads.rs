//! What a linked MIDI controller does.
//!
//! Its messages are mapped to actions by the profile's bindings (see [`crate::midi_profile`]).
//! Chord pads: the top row is the palette's first row (the seven diatonic chords, left to
//! right as in the palette). The bottom row continues with the palette's next rows in order,
//! up to eight chords. The pads show the Chords tab, or with "follow" on, the Popular tab while
//! it is open. A press plays the chord for as long as the pad is held; while Record is armed it
//! is also written at the chord cursor. Faders and knobs set the mixer; buttons play, record
//! and move around.

use super::device::LedColor as PadColor;
use super::theme::{degree_color, lane_color};
use super::{NumeralsEditor, PaletteTab};
use crate::midi_profile::{Action, Binding, Fire, MAX_PADS, Message, resolve};
use egui::Color32;
use nice_plug::prelude::Param;
use numerals_model::{Content, Lane, Song};
use numerals_theory::{Chord, Key, label, palette, symbol};

/// Pads in all, and in a row.
pub const PADS: usize = MAX_PADS;
pub const ROW: usize = 8;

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
    /// The bindings in force: the ones you edited for the profile, or its own.
    pub(super) fn active_bindings(&self) -> Vec<Binding> {
        let id = self
            .prefs
            .midi
            .profile
            .clone()
            .or_else(|| self.device.connected().map(|(p, _)| p.id.clone()));
        let Some(id) = id else { return Vec::new() };
        if let Some(edited) = self.prefs.midi.edits.get(&id) {
            return edited.clone();
        }
        self.profiles
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.bindings.clone())
            .unwrap_or_default()
    }

    /// Talk to the controller: connect, act on its controls, and keep its lights current.
    pub(super) fn pads(&mut self, song: &Song) {
        let msgs = self.device.poll(
            self.prefs.link_device,
            &self.profiles,
            self.prefs.midi.profile.as_deref(),
            self.prefs.midi.port.as_deref(),
            self.repaint.as_ref(),
        );
        let key = song.active().key;
        self.pad_chords = if self.prefs.pads {
            layout(&key, self.prefs.palette_tab, self.prefs.pads_follow)
        } else {
            [None; PADS]
        };
        let bindings = self.active_bindings();
        for m in msgs {
            if self.learn(m) {
                continue;
            }
            for (action, fire) in resolve(&bindings, m) {
                self.apply_midi(song, &key, action, fire);
            }
        }
        // Lights: the pads show their chords; a lane's sound button its colour.
        let mut lights: Vec<(u8, PadColor)> = Vec::new();
        for b in &bindings {
            match b.action {
                Action::Pad(i) if (i as usize) < PADS => {
                    let c = color(
                        self.pad_chords[i as usize],
                        self.pad_held == Some(i as usize),
                    );
                    lights.push((b.source.number, c.unwrap_or([0, 0, 0])));
                }
                Action::LaneSound(lane) => {
                    let c = if self.prefs.faders {
                        let cfg = song.lane(lane);
                        led(
                            lane_color(cfg),
                            if cfg.audio_preview {
                                PAD_BRIGHTNESS
                            } else {
                                0.06
                            },
                        )
                    } else {
                        [0, 0, 0]
                    };
                    lights.push((b.source.number, c));
                }
                _ => {}
            }
        }
        for (id, c) in lights {
            self.device.light(id, c);
        }
    }

    /// While a control is being learned, take this message as it. Returns whether it was used.
    fn learn(&mut self, m: Message) -> bool {
        use crate::midi_profile::{Kind, Mode};
        let Some(target) = self.midi_ui.learn else {
            return false;
        };
        // A note-off, or a CC that is just a button letting go, is not the control moving.
        if m.source.kind == Kind::Note && m.value == 0 {
            return true;
        }
        let Some(id) = self
            .prefs
            .midi
            .profile
            .clone()
            .or_else(|| self.device.connected().map(|(p, _)| p.id.clone()))
        else {
            self.midi_ui.learn = None;
            return true;
        };
        let mut list = self.active_bindings();
        match target {
            super::controllers::Learn::Row(i) => {
                if let Some(b) = list.get_mut(i) {
                    b.source = m.source;
                }
            }
            super::controllers::Learn::New => list.push(Binding {
                source: m.source,
                action: Action::LaneLevel(Lane::Chords),
                mode: Mode::Absolute,
            }),
        }
        self.prefs.midi.edits.insert(id, list);
        self.midi_ui.learn = None;
        true
    }

    /// Do what a control asked.
    fn apply_midi(&mut self, song: &Song, key: &Key, action: Action, fire: Fire) {
        if action.is_pad() && !self.prefs.pads || action.is_mixer() && !self.prefs.faders {
            return;
        }
        let pressed = fire == Fire::Press;
        match action {
            Action::Pad(i) => {
                let i = i as usize;
                match fire {
                    Fire::Press => {
                        let Some(c) = self.pad_chords.get(i).copied().flatten() else {
                            return;
                        };
                        self.pad_held = Some(i);
                        if self.record.armed {
                            self.insert_at_cursor(Content::Chord(c));
                        }
                        self.audition_chord(key, &c, None);
                        let numeral = label(key, &c).unwrap_or_default();
                        let sym = symbol(key, &c).unwrap_or_default();
                        self.device.flash_text(&numeral, &sym);
                    }
                    Fire::Release if self.pad_held == Some(i) => {
                        self.pad_held = None;
                        self.stop_audition();
                    }
                    _ => {}
                }
            }
            Action::LaneLevel(lane) => {
                let i = lane.index();
                let v = moved(self.prefs.levels[i], fire, 0.0, 1.0);
                self.prefs.levels[i] = v;
                self.device
                    .flash_text(lane.name(), &format!("{}%", (v * 100.0).round()));
            }
            Action::LanePan(lane) => {
                let i = lane.index();
                let v = moved(self.prefs.pans[i], fire, -1.0, 1.0);
                // A pan near the middle snaps to it, so a knob's centre is the centre.
                let v = if v.abs() < 0.03 { 0.0 } else { v };
                self.prefs.pans[i] = v;
                let text = match v {
                    0.0 => "Centre".to_string(),
                    v if v < 0.0 => format!("{:.0}% L", -v * 100.0),
                    v => format!("{:.0}% R", v * 100.0),
                };
                self.device
                    .flash_text(&format!("{} pan", lane.name()), &text);
            }
            Action::LaneSound(lane) if pressed => {
                let on = !song.lane(lane).audio_preview;
                self.edit(|song| song.lane_mut(lane).audio_preview = on);
                self.device
                    .flash_text(lane.name(), if on { "On" } else { "Off" });
            }
            Action::OutputVolume => {
                if let Some(gui) = &self.gui {
                    let setter = gui.param_setter();
                    let p = &self.params.preview_volume;
                    let v = moved(p.unmodulated_normalized_value(), fire, 0.0, 1.0);
                    setter.begin_set_parameter(p);
                    setter.set_parameter_normalized(p, v);
                    setter.end_set_parameter(p);
                    self.device
                        .flash_text("Output", &format!("{}%", (v * 100.0).round()));
                }
            }
            Action::Velocity => {
                if let Some(gui) = &self.gui {
                    let setter = gui.param_setter();
                    let p = &self.params.velocity;
                    let v = moved(p.unmodulated_normalized_value(), fire, 0.0, 1.0);
                    setter.begin_set_parameter(p);
                    setter.set_parameter_normalized(p, v);
                    setter.end_set_parameter(p);
                    self.device
                        .flash_text("Velocity", &format!("{}", p.value()));
                }
            }
            Action::PlayStop if pressed && !song.linked => {
                use std::sync::atomic::Ordering;
                let now = self.shared.preview_playing.load(Ordering::Relaxed);
                self.shared.preview_playing.store(!now, Ordering::Relaxed);
            }
            Action::RecordArm if pressed => {
                self.record.armed = !self.record.armed;
                self.device
                    .flash_text("Record", if self.record.armed { "On" } else { "Off" });
            }
            Action::PrevSection if pressed => self.switch_section(-1),
            Action::NextSection if pressed => self.switch_section(1),
            Action::CursorLeft if pressed => self.move_cursor(-1, false, song),
            Action::CursorRight if pressed => self.move_cursor(1, false, song),
            _ => {}
        }
    }

    /// Whether `chord` is on a pad (for marking palette chips), and whether that pad is held.
    pub(super) fn on_pad(&self, chord: &Chord) -> Option<bool> {
        if !self.device.active() || !self.prefs.pads {
            return None;
        }
        let i = self
            .pad_chords
            .iter()
            .position(|c| c.as_ref() == Some(chord))?;
        Some(self.pad_held == Some(i))
    }
}

/// A value after a control moved it: set to a position in `lo..=hi`, or nudged by a fraction of
/// the range.
fn moved(current: f32, fire: Fire, lo: f32, hi: f32) -> f32 {
    match fire {
        Fire::Set(p) => lo + p.clamp(0.0, 1.0) * (hi - lo),
        Fire::Nudge(d) => (current + d * (hi - lo)).clamp(lo, hi),
        Fire::Press | Fire::Release => current,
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

    #[test]
    fn controls_set_or_nudge() {
        assert_eq!(moved(0.2, Fire::Set(1.0), 0.0, 1.0), 1.0);
        assert_eq!(moved(0.2, Fire::Set(0.5), -1.0, 1.0), 0.0);
        assert!((moved(0.5, Fire::Nudge(0.25), 0.0, 1.0) - 0.75).abs() < 1e-6);
        assert_eq!(moved(0.9, Fire::Nudge(0.5), 0.0, 1.0), 1.0);
        // A pan moves over twice the span for the same turn of an encoder.
        assert!((moved(0.0, Fire::Nudge(0.25), -1.0, 1.0) - 0.5).abs() < 1e-6);
        assert_eq!(moved(0.3, Fire::Press, 0.0, 1.0), 0.3);
    }
}
