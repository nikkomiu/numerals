//! MIDI input in the editor: the live chord readout and melody recording.
//!
//! - Every frame the held input keys are named as a chord in the active section's key (or as a
//!   degree, for one note), the way a DAW's chord display names what you play.
//! - With Record on and the sequence playing, notes are captured in time. The take is drawn
//!   faint while it is being played and added to the melody in one undo step when playback
//!   stops or Record is turned off.
//! - With Record on and playback stopped, notes are step-entered at the melody cursor: each
//!   note (or chord) gets the current note length, and the cursor moves on when all keys are let
//!   go.

use super::NumeralsEditor;
use super::melody::step_for_key;
use crate::shared::{HeldKeys, InputMsg};
use egui::{Color32, RichText};
use numerals_model::{Content, MelodyNote, Song, TICKS_PER_QUARTER, edit};
use numerals_theory::scale::PC_NAMES;
use numerals_theory::{Detected, Key, degree_of_step, detect, step_label, step_of_pitch};
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;

const Q: f64 = TICKS_PER_QUARTER as f64;

/// Recording state.
#[derive(Default)]
pub(super) struct Record {
    pub armed: bool,
    /// Snap recorded starts and ends to sixteenth notes.
    pub quantize: bool,
    /// Id of the section the take belongs to.
    pub section: u32,
    /// Finished notes not yet added to the song.
    pub take: Vec<MelodyNote>,
    /// Keys down in real-time recording: key -> (start beat, velocity).
    open: BTreeMap<u8, (f64, u8)>,
    /// Last section position seen while playing, to close notes held through a stop.
    last_beat: f64,
    /// Keys down in step entry.
    step_down: BTreeMap<u8, ()>,
    /// Section length in quarter notes, for notes that wrap a loop.
    section_len: f64,
}

impl Record {
    pub fn new() -> Self {
        Record {
            quantize: true,
            ..Default::default()
        }
    }

    /// Notes still held, drawn up to the playhead.
    pub fn open_notes(&self, key: &Key, melody_octave: i8) -> Vec<MelodyNote> {
        self.open
            .iter()
            .map(|(&k, &(start, vel))| {
                let (step, alter) = step_for_key(key, k, melody_octave);
                let end = unwrap_end(start, self.last_beat, self.section_len);
                MelodyNote {
                    start_tick: (start * Q) as u32,
                    length_ticks: (((end - start) * Q) as u32).max(1),
                    step,
                    alter,
                    velocity: vel,
                }
            })
            .collect()
    }

    fn close(&mut self, k: u8, end: f64, key: &Key, melody_octave: i8, len_ticks: u32) {
        let Some((start, velocity)) = self.open.remove(&k) else {
            return;
        };
        let end = unwrap_end(start, end, self.section_len);
        let (mut a, mut b) = ((start * Q).round() as u32, (end * Q).round() as u32);
        if self.quantize {
            let s = edit::SIXTEENTH;
            a = (a + s / 2) / s * s;
            b = ((b + s / 2) / s * s).max(a + s);
        }
        if a >= len_ticks {
            a = len_ticks.saturating_sub(edit::SIXTEENTH);
        }
        b = b.min(len_ticks).max(a + 1);
        let (step, alter) = step_for_key(key, k, melody_octave);
        self.take.push(MelodyNote {
            start_tick: a,
            length_ticks: b - a,
            step,
            alter,
            velocity,
        });
    }
}

/// The end of a note that started at `start`, given the playhead at `end`. A playhead behind the
/// start by more than half the section means the note was held across the loop point. A
/// playhead only a little behind is the same moment reported a block early (the playhead is
/// read at block starts), so the note is just starting.
fn unwrap_end(start: f64, end: f64, section_len: f64) -> f64 {
    if end >= start {
        end
    } else if start - end > section_len / 2.0 {
        end + section_len
    } else {
        start
    }
}

/// How to name what is being held: a chord, a single degree, or just note names.
pub(super) enum Readout {
    Chord(Detected),
    Degree(String, u8),
    Notes(String),
}

pub(super) fn readout(key: &Key, keys: &[u8]) -> Option<Readout> {
    match keys {
        [] => None,
        [k] => {
            let (step, alter) = step_of_pitch(key, *k as i16);
            Some(Readout::Degree(
                step_label(step, alter),
                degree_of_step(step),
            ))
        }
        _ => Some(match detect(key, keys) {
            Some(d) => Readout::Chord(d),
            None => Readout::Notes(
                keys.iter()
                    .map(|&k| {
                        let (step, alter) = step_of_pitch(key, k as i16);
                        step_label(step, alter)
                    })
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
        }),
    }
}

fn note_names(keys: &[u8]) -> String {
    keys.iter()
        .map(|&k| format!("{}{}", PC_NAMES[(k % 12) as usize], k as i32 / 12 - 1))
        .collect::<Vec<_>>()
        .join(" ")
}

impl NumeralsEditor {
    /// Drain MIDI input from the audio thread and record it. Called once per frame.
    pub(super) fn poll_input(&mut self, song: &Song) {
        let msgs: Vec<InputMsg> = {
            let mut rx = self.shared.input_rx.lock();
            let mut v = Vec::new();
            while let Ok(m) = rx.pop() {
                v.push(m);
            }
            v
        };
        let sec = song.active();
        let key = sec.key;
        let len = sec.len_ticks();
        let oct = self.params.melody_octave.value() as i8;
        let playing = self.shared.status.playing.load(Ordering::Relaxed);
        if let Some(b) = self.shared.status.section_beat()
            && playing
        {
            self.record.last_beat = b;
        }
        self.record.section_len = len as f64 / Q;

        for m in msgs {
            if !self.record.armed {
                continue;
            }
            if m.beat.is_finite() {
                // Real time. A take belongs to one section; switching sections commits it.
                if self.record.section != m.section {
                    self.commit_take();
                    self.record.section = m.section;
                }
                self.record.last_beat = m.beat;
                if m.on {
                    self.record.open.insert(m.key, (m.beat, m.velocity));
                } else {
                    self.record.close(m.key, m.beat, &key, oct, len);
                }
            } else if m.on {
                // Step entry.
                let (step, alter) = step_for_key(&key, m.key, oct);
                self.record.step_down.insert(m.key, ());
                let start = self.melody_cursor.min(len.saturating_sub(edit::SIXTEENTH));
                self.add_melody_note(MelodyNote {
                    start_tick: start,
                    length_ticks: self.melody_duration,
                    step,
                    alter,
                    velocity: m.velocity,
                });
            } else if self.record.step_down.remove(&m.key).is_some()
                && self.record.step_down.is_empty()
            {
                self.melody_cursor = (self.melody_cursor + self.melody_duration).min(len);
            } else {
                // A note let go after playback stopped.
                let end = self.record.last_beat;
                self.record.close(m.key, end, &key, oct, len);
            }
        }

        if !playing || !self.record.armed {
            let end = self.record.last_beat;
            let open: Vec<u8> = self.record.open.keys().copied().collect();
            for k in open {
                self.record.close(k, end, &key, oct, len);
            }
            self.commit_take();
        }
    }

    /// Add the take to its section in one undo step.
    pub(super) fn commit_take(&mut self) {
        if self.record.take.is_empty() {
            return;
        }
        let take = std::mem::take(&mut self.record.take);
        let section = self.record.section;
        self.edit(|song| {
            if let Some(s) = song.sections.iter_mut().find(|s| s.id.0 == section) {
                for n in take {
                    s.add_note(n);
                }
            }
        });
        self.say("Recorded take added to the melody (Z to undo)");
    }

    /// The MIDI group at the right of the status bar, laid out right to left: Quantize,
    /// The record arm button, beside Play.
    pub(super) fn record_toggle(&mut self, ui: &mut egui::Ui, song: &Song) {
        let armed = self.record.armed;
        let playing = self.shared.status.playing.load(Ordering::Relaxed);
        let pulse = if armed && playing {
            let t = ui.input(|i| i.time);
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(50));
            (0.5 + 0.5 * (t * std::f64::consts::TAU).sin()) as f32
        } else {
            0.0
        };
        let tip = match (armed, playing) {
            (true, true) => "Recording into the melody. Click to stop recording (R)",
            (true, false) => {
                "Armed: play to record in time, or play notes now to enter them at the melody \
                 cursor. Click to disarm (R)"
            }
            _ => {
                "Arm recording (R): MIDI input goes into the melody. Playing, notes land where \
                 you play them; stopped, each note or chord is entered at the melody cursor."
            }
        };
        let r =
            super::widgets::record_button(ui, armed, pulse, playing && !armed).on_hover_text(tip);
        if r.clicked() {
            self.record.armed = !self.record.armed;
            if !self.record.armed {
                self.poll_input(song);
            }
        }
    }

    /// Quantize, what is held (as a numeral), and the MIDI device button with its menu.
    pub(super) fn midi_controls(&mut self, ui: &mut egui::Ui, song: &Song) {
        let key = song.active().key;
        let bits = self.shared.held.bits();
        if bits != self.held_bits {
            self.held_bits = bits;
            self.held_readout = readout(&key, &HeldKeys::keys(bits));
        }
        use super::theme::*;
        use super::widgets;
        widgets::switch(ui, &mut self.record.quantize, "Quantize")
            .on_hover_text("Snap recorded notes to sixteenths");
        ui.add_space(4.0);
        let keys = HeldKeys::keys(bits);
        let mut insert = None;
        match &self.held_readout {
            None => {
                ui.label(
                    RichText::new("Play to see the numeral")
                        .small()
                        .color(text_faint()),
                );
            }
            Some(Readout::Chord(d)) => {
                if widgets::ghost_button(ui, "Insert")
                    .on_hover_text("Insert this chord at the chord cursor")
                    .clicked()
                {
                    insert = Some(d.chord);
                }
                ui.label(
                    RichText::new(note_names(&keys))
                        .small()
                        .color(text_muted())
                        .monospace(),
                );
                ui.label(RichText::new(&d.symbol).strong().color(text()));
                chip(
                    ui,
                    &d.label,
                    degree_color(d.chord.degree),
                    degree_text(d.chord.degree),
                );
            }
            Some(Readout::Degree(label, d)) => {
                ui.label(
                    RichText::new(note_names(&keys))
                        .small()
                        .color(text_muted())
                        .monospace(),
                );
                chip(ui, label, degree_color(*d), degree_text(*d));
            }
            Some(Readout::Notes(degrees)) => {
                ui.label(
                    RichText::new(note_names(&keys))
                        .small()
                        .color(text_muted())
                        .monospace(),
                );
                ui.label(RichText::new(degrees).strong());
            }
        }
        if let Some(c) = insert {
            self.insert_at_cursor(Content::Chord(c));
        }
        self.device_button(ui, song, bits != 0);
    }

    /// "MIDI in": the device button, lit while keys are held. Its menu links a Launchkey and
    /// sets what its keys, pads and faders do.
    fn device_button(&mut self, ui: &mut egui::Ui, song: &Song, lit: bool) {
        use super::icons::{Icon, paint};
        use super::theme::*;
        let linked = self.prefs.link_device;
        let (dot, status) = self.device_status();
        let text = egui::WidgetText::from(RichText::new("MIDI in").small().color(text_muted()));
        let galley = text.into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Body,
        );
        let size = egui::vec2(18.0 + 6.0 + galley.size().x + 6.0 + 10.0 + 14.0, 22.0);
        let (rect, r) = ui.allocate_exact_size(size, egui::Sense::click());
        let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&r));
        let p = ui.painter();
        if r.hovered() || open {
            p.rect_filled(rect, 6.0, surface_3());
        }
        let mut x = rect.min.x + 6.0;
        paint(
            p,
            egui::Rect::from_min_size(egui::pos2(x, rect.center().y - 8.0), egui::vec2(16.0, 16.0)),
            Icon::Keys,
            if lit { purple(2) } else { text_muted() },
        );
        x += 22.0;
        p.galley(
            egui::pos2(x, rect.center().y - galley.size().y / 2.0),
            galley.clone(),
            text_muted(),
        );
        x += galley.size().x + 6.0;
        if linked {
            p.circle_filled(egui::pos2(x + 3.0, rect.center().y), 3.0, dot);
        }
        paint(
            p,
            egui::Rect::from_center_size(
                egui::pos2(rect.max.x - 10.0, rect.center().y),
                egui::vec2(10.0, 10.0),
            ),
            Icon::Chevron,
            text_faint(),
        );
        let r = r.on_hover_text(status.clone());
        egui::Popup::from_toggle_button_response(&r)
            .align(egui::RectAlign::TOP_END)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(280.0);
                self.device_menu(ui, song, dot, &status);
            });
    }

    /// The controller's state, as a status dot and a sentence.
    fn device_status(&self) -> (egui::Color32, String) {
        super::controllers::status(&self.prefs, &self.device, &self.profiles)
    }

    fn device_menu(&mut self, ui: &mut egui::Ui, song: &Song, dot: egui::Color32, status: &str) {
        use super::theme::*;
        use super::widgets::{caption, switch};
        ui.spacing_mut().item_spacing.y = 6.0;
        caption(ui, "Input");
        ui.label(
            RichText::new(if self.standalone {
                "Keys come from the MIDI input chosen in Settings."
            } else {
                "Keys come from the MIDI the host sends this track."
            })
            .small()
            .color(text_muted()),
        );
        let mut echo = song.echo_input;
        if switch(ui, &mut echo, "Hear the keys")
            .on_hover_text("Play what you play through the melody lane, on its channel")
            .changed()
        {
            self.edit(|song| song.echo_input = echo);
        }
        ui.separator();
        caption(ui, "Controller");
        switch(ui, &mut self.prefs.link_device, "Link a controller").on_hover_text(
            "Use a MIDI controller's pads, faders and knobs: chords on the pads, mixer on the \
             faders and knobs. Turn off to give them back.",
        );
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
            ui.painter().circle_filled(r.center(), 3.5, dot);
            ui.label(RichText::new(status).small().color(text_muted()));
        });
        ui.add_enabled_ui(self.prefs.link_device, |ui| {
            switch(ui, &mut self.prefs.pads, "Chords on the pads")
                .on_hover_text("Light the pads with palette chords; press one to hear or record it");
            ui.indent("pads_follow", |ui| {
                ui.add_enabled_ui(self.prefs.pads, |ui| {
                    switch(ui, &mut self.prefs.pads_follow, "Follow the palette tab").on_hover_text(
                        "Pads show the palette tab you are on (Chords or Popular). Off: always Chords.",
                    );
                });
            });
            switch(ui, &mut self.prefs.faders, "Faders and knobs set the mixer").on_hover_text(
                "Levels, pans, lane sounds and the output volume, as the controller's profile \
                 maps them",
            );
        });
        if ui
            .button("Controller settings…")
            .on_hover_text("Choose a profile, and change what each control does")
            .clicked()
        {
            self.open_settings();
            if let Some(dlg) = &mut self.settings {
                dlg.pane = super::settings::Pane::Controllers;
            }
            ui.close();
        }
    }
}

fn chip(ui: &mut egui::Ui, text: &str, fill: Color32, fg: Color32) {
    egui::Frame::new()
        .fill(fill)
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(8, 0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(fg).size(14.0).strong());
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use numerals_theory::Mode;

    #[test]
    fn recorded_notes_quantize_and_wrap_the_loop() {
        let key = Key::new(0, Mode::Major);
        let mut r = Record::new();
        r.section_len = 16.0;
        let len = 16 * TICKS_PER_QUARTER;
        // E4 from just after beat 1 to just before beat 2: snaps to one quarter at 0.
        r.open.insert(64, (0.05, 90));
        r.close(64, 0.97, &key, 0, len);
        // G4 held across the loop point: from beat 15.5 to beat 0.5 of the next pass.
        r.open.insert(67, (15.5, 90));
        r.close(67, 0.5, &key, 0, len);
        assert_eq!(r.take[0].start_tick, 0);
        assert_eq!(r.take[0].length_ticks, 960);
        assert_eq!((r.take[0].step, r.take[0].alter), (2, 0));
        assert_eq!(r.take[1].start_tick, 15 * 960 + 480);
        assert_eq!(r.take[1].end_tick(), len);
        assert_eq!(r.take[1].step, 4);
    }

    #[test]
    fn loop_unwrapping() {
        assert_eq!(unwrap_end(15.5, 0.5, 16.0), 16.5);
        // The playhead read a block before the note started.
        assert_eq!(unwrap_end(4.0, 3.98, 16.0), 4.0);
        assert_eq!(unwrap_end(2.0, 3.0, 16.0), 3.0);
    }

    #[test]
    fn melody_octave_is_undone() {
        let key = Key::new(0, Mode::Major);
        // With the melody an octave up, C5 played is written as degree 1 of the base octave.
        assert_eq!(step_for_key(&key, 72, 1), (0, 0));
    }

    #[test]
    fn readouts() {
        let key = Key::new(0, Mode::Major);
        assert!(matches!(readout(&key, &[60, 64, 67]), Some(Readout::Chord(d)) if d.label == "I"));
        assert!(matches!(readout(&key, &[63]), Some(Readout::Degree(l, 3)) if l == "♭3"));
        assert!(matches!(readout(&key, &[60, 61]), Some(Readout::Notes(_))));
        assert!(readout(&key, &[]).is_none());
    }
}
