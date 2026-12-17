//! The keyboard map.
//!
//! | Keys | Action |
//! |---|---|
//! | `1`-`7` | Insert the chord on that degree at the cursor |
//! | `0` | Insert a rest |
//! | `Delete`, `Backspace` | Delete the selection |
//! | `H` `J` `K` `L` `;` | Duration: sixteenth, eighth, quarter, half, whole (`Shift` adds) |
//! | `/` | Split |
//! | `G` | Tie same-root neighbors |
//! | `E` | Cycle chord size |
//! | `I` | Cycle inversion |
//! | `P` | Toggle the properties panel |
//! | `8` | Open the chord finder |
//! | `←` `→` | Move the cursor (`Shift` extends the selection) |
//! | `↑` `↓` | Change the selected chord's root by one step |
//! | `C` `X` `V` | Copy, cut, paste |
//! | `Shift`+`D` | Duplicate |
//! | `A` | Select the whole section |
//! | `Z`, `Shift`+`Z` | Undo, redo |
//! | `Shift`+`Page Up`/`Page Down` | Previous or next section |
//! | `Enter` | Audition the selection (hold) |
//! | `Space` | Unlinked: play/stop the preview. Linked: passed to the host |
//! | `Escape` | Clear the selection and stop any audition |
//!
//! With the melody grid focused:
//!
//! | Keys | Action |
//! |---|---|
//! | `1`-`7` | Add a note on that degree at the melody cursor, in the octave nearest the last note |
//! | `0` | Rest: move the cursor on by the note length |
//! | `H` `J` `K` `L` `;` | Note length (resizes the selected note) |
//! | `↑` `↓` | Move the selected note a degree (`Shift`: an octave; `Alt`: sharpen or flatten) |
//! | `←` `→` | Select the previous or next note |
//! | `Delete`, `Backspace` | Delete the selected note |
//! | `R` | Toggle Record |
//! | `Z`, `Shift`+`Z`, `Space`, `P`, `Escape` | As on the chord staff |

use super::melody::DRAWN_VELOCITY;
use super::{NumeralsEditor, PaletteTab};
use egui::{Event, Key};
use numerals_model::{Content, MelodyNote, Song, edit};
use numerals_theory::Chord;
use std::sync::atomic::Ordering;

impl NumeralsEditor {
    pub(super) fn handle_keys(&mut self, ui: &mut egui::Ui, song: &Song) {
        // Typing in a text field (a section name, the search box) is not a shortcut.
        if self.renaming.is_some() || ui.ctx().text_edit_focused() {
            return;
        }
        if self.melody_focused {
            self.handle_melody_keys(ui, song);
            return;
        }
        if !self.staff_focused {
            return;
        }
        let events = ui.input(|i| i.events.clone());
        for ev in events {
            match ev {
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    repeat,
                    ..
                } => {
                    self.on_key(key, modifiers, repeat, song);
                }
                Event::Key {
                    key: Key::Enter,
                    pressed: false,
                    ..
                } => self.stop_audition(),
                Event::Text(t) => match t.as_str() {
                    ";" => self.set_duration(edit::WHOLE, false),
                    ":" => self.set_duration(edit::WHOLE, true),
                    "/" | "?" => self.split(),
                    _ => {}
                },
                Event::Copy => self.copy(false),
                Event::Cut => self.copy(true),
                _ => {}
            }
        }
    }

    fn on_key(&mut self, key: Key, m: egui::Modifiers, repeat: bool, song: &Song) {
        let shift = m.shift;
        let cmd = m.command || m.ctrl;
        let digit = match key {
            Key::Num1 => Some(1),
            Key::Num2 => Some(2),
            Key::Num3 => Some(3),
            Key::Num4 => Some(4),
            Key::Num5 => Some(5),
            Key::Num6 => Some(6),
            Key::Num7 => Some(7),
            _ => None,
        };
        if let Some(d) = digit {
            if !cmd {
                self.insert_at_cursor(Content::Chord(Chord::diatonic(d)));
            }
            return;
        }
        match key {
            Key::Num0 if !cmd => self.insert_at_cursor(Content::Rest),
            Key::Num8 if !cmd => {
                self.prefs.palette = true;
                self.prefs.palette_tab = PaletteTab::Find;
                self.find_focus = true;
            }
            Key::Delete | Key::Backspace => self.delete(key == Key::Backspace, song),
            Key::H if !cmd => self.set_duration(edit::SIXTEENTH, shift),
            Key::J if !cmd => self.set_duration(edit::EIGHTH, shift),
            Key::K if !cmd => self.set_duration(edit::QUARTER, shift),
            Key::L if !cmd => self.set_duration(edit::HALF, shift),
            Key::G if !cmd => self.tie(),
            Key::E if !cmd => self.modify_chords(|c| {
                c.size = c.size.cycle();
                c.inversion = c.inversion.min(c.max_inversion());
            }),
            Key::I if !cmd => self.modify_chords(|c| c.inversion = c.cycle_inversion()),
            Key::P if !cmd => self.prefs.inspector = !self.prefs.inspector,
            Key::ArrowLeft => self.move_cursor(-1, shift, song),
            Key::ArrowRight => self.move_cursor(1, shift, song),
            Key::ArrowUp => self.modify_chords(|c| c.degree = c.degree % 7 + 1),
            Key::ArrowDown => self.modify_chords(|c| c.degree = (c.degree + 5) % 7 + 1),
            Key::C if !shift => self.copy(false),
            Key::X if !shift => self.copy(true),
            Key::V if !shift => self.paste(),
            Key::D if shift && !cmd => self.duplicate(),
            Key::A => {
                let len = song.active().len_ticks();
                self.selection = Some((0, len)).filter(|(a, b)| a < b);
                self.anchor = 0;
                self.cursor = 0;
            }
            Key::Z if shift => self.redo(),
            Key::Z => self.undo(),
            Key::Y if cmd => self.redo(),
            Key::PageUp if shift => self.switch_section(-1),
            Key::PageDown if shift => self.switch_section(1),
            Key::Enter if !repeat => {
                if let Some((a, _)) = self.target_range(song) {
                    let s = song.active();
                    if let Some(i) = s.event_at(a)
                        && let Content::Chord(c) = s.chords[i].content
                    {
                        self.audition_chord(&s.key, &c, None);
                    }
                }
            }
            Key::Space if !song.linked && !repeat => {
                let now = self.shared.preview_playing.load(Ordering::Relaxed);
                self.shared.preview_playing.store(!now, Ordering::Relaxed);
            }
            Key::Escape => {
                self.selection = None;
                self.stop_audition();
            }
            _ => {}
        }
    }

    fn handle_melody_keys(&mut self, ui: &mut egui::Ui, song: &Song) {
        let events = ui.input(|i| i.events.clone());
        for ev in events {
            match ev {
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    repeat,
                    ..
                } => self.on_melody_key(key, modifiers, repeat, song),
                Event::Text(t) if t == ";" || t == ":" => {
                    self.set_melody_duration(edit::WHOLE, t == ":")
                }
                _ => {}
            }
        }
    }

    fn on_melody_key(&mut self, key: Key, m: egui::Modifiers, repeat: bool, song: &Song) {
        let cmd = m.command || m.ctrl;
        let sec = song.active();
        let len = sec.len_ticks();
        let digit = match key {
            Key::Num1 => Some(1),
            Key::Num2 => Some(2),
            Key::Num3 => Some(3),
            Key::Num4 => Some(4),
            Key::Num5 => Some(5),
            Key::Num6 => Some(6),
            Key::Num7 => Some(7),
            _ => None,
        };
        if let Some(d) = digit {
            if !cmd && self.melody_cursor < len {
                let step = Self::nearest_step(self.last_step, d);
                let at = self.melody_cursor;
                self.add_melody_note(MelodyNote {
                    start_tick: at,
                    length_ticks: self.melody_duration,
                    step,
                    alter: 0,
                    velocity: DRAWN_VELOCITY,
                });
                self.melody_cursor = (at + self.melody_duration).min(len);
            }
            return;
        }
        match key {
            Key::Num0 if !cmd => {
                self.melody_cursor = (self.melody_cursor + self.melody_duration).min(len);
                self.melody_sel = None;
            }
            Key::H if !cmd => self.set_melody_duration(edit::SIXTEENTH, m.shift),
            Key::J if !cmd => self.set_melody_duration(edit::EIGHTH, m.shift),
            Key::K if !cmd => self.set_melody_duration(edit::QUARTER, m.shift),
            Key::L if !cmd => self.set_melody_duration(edit::HALF, m.shift),
            Key::ArrowUp | Key::ArrowDown => {
                let up = key == Key::ArrowUp;
                let d: i16 = if up { 1 } else { -1 };
                if m.alt {
                    self.change_selected_note(|n| {
                        let a = n.alter as i16 + d;
                        if (-1..=1).contains(&a) {
                            n.alter = a as i8;
                        }
                    });
                } else {
                    let by = if m.shift { 7 } else { 1 };
                    self.change_selected_note(|n| {
                        n.step += d * by;
                        n.alter = 0;
                    });
                }
            }
            Key::ArrowLeft | Key::ArrowRight => {
                let here = self.melody_sel.map_or(self.melody_cursor, |n| n.start_tick);
                let next = if key == Key::ArrowRight {
                    sec.melody.iter().find(|n| n.start_tick > here)
                } else {
                    sec.melody.iter().rev().find(|n| n.start_tick < here)
                };
                match next {
                    Some(n) => {
                        self.melody_sel = Some(*n);
                        self.melody_cursor = n.start_tick;
                        self.last_step = n.step;
                        self.reveal_step(n.step);
                        self.audition_note(&sec.key, n.step, n.alter);
                    }
                    None => {
                        self.melody_sel = None;
                        self.melody_cursor = if key == Key::ArrowRight {
                            (self.melody_cursor + self.melody_duration).min(len)
                        } else {
                            self.melody_cursor.saturating_sub(self.melody_duration)
                        };
                    }
                }
            }
            Key::Delete | Key::Backspace => {
                if !self.delete_selected_note() && key == Key::Backspace {
                    let before = sec
                        .melody
                        .iter()
                        .filter(|n| n.start_tick < self.melody_cursor)
                        .max_by_key(|n| n.start_tick)
                        .copied();
                    if let Some(n) = before {
                        self.melody_sel = Some(n);
                        self.delete_selected_note();
                        self.melody_cursor = n.start_tick;
                    }
                }
            }
            Key::R if !cmd && !repeat => {
                self.record.armed = !self.record.armed;
                self.say(if self.record.armed {
                    "Record on"
                } else {
                    "Record off"
                });
            }
            Key::Escape => {
                self.melody_sel = None;
                self.stop_audition();
            }
            Key::Z | Key::Y | Key::Space | Key::P | Key::PageUp | Key::PageDown => {
                self.on_key(key, m, repeat, song)
            }
            _ => {}
        }
    }

    /// Set the length for new melody notes, and resize the selected note.
    fn set_melody_duration(&mut self, ticks: u32, add: bool) {
        self.melody_duration = if add {
            (self.melody_duration + ticks).min(edit::WHOLE * 4)
        } else {
            ticks
        };
        let len = self.melody_duration;
        self.change_selected_note(|n| n.length_ticks = len);
        let beats = len as f32 / numerals_model::TICKS_PER_QUARTER as f32;
        self.say(format!("Note length: {beats} beats"));
    }

    /// Set the duration for new chords. With a single chord selected, resize it too (its
    /// neighbors are pushed). Shift adds to the current duration.
    fn set_duration(&mut self, ticks: u32, add: bool) {
        self.duration = if add {
            (self.duration + ticks).min(edit::WHOLE * 16)
        } else {
            ticks
        };
        let song = self.shared.store.song();
        let s = song.active();
        let target = match self.selection {
            Some((a, b)) => s
                .chords
                .iter()
                .position(|e| e.start_tick == a && e.end_tick() == b),
            None => None,
        };
        if let Some(i) = target {
            let start = s.chords[i].start_tick;
            let len = self.duration;
            self.edit(|song| edit::set_length_push(song.active_mut(), i, len));
            self.selection = Some((start, start + len));
            self.cursor = start;
        }
        let beats = self.duration as f32 / numerals_model::TICKS_PER_QUARTER as f32;
        self.say(format!("Duration: {beats} beats"));
    }

    fn delete(&mut self, backspace: bool, song: &Song) {
        let s = song.active();
        let range = match self.selection {
            Some(r) => Some(r),
            None if backspace => s
                .chords
                .iter()
                .rev()
                .find(|e| e.start_tick < self.cursor)
                .map(|e| (e.start_tick, e.end_tick())),
            None => s
                .event_at(self.cursor)
                .map(|i| (s.chords[i].start_tick, s.chords[i].end_tick())),
        };
        if let Some((a, b)) = range {
            self.edit(|song| edit::delete_range(song.active_mut(), a, b));
            self.cursor = a;
            self.anchor = a;
            self.selection = None;
        }
    }

    fn split(&mut self) {
        let song = self.shared.store.song();
        let s = song.active();
        let Some(i) = s.event_at(self.selection.map_or(self.cursor, |(a, _)| a)) else {
            return;
        };
        let start = s.chords[i].start_tick;
        if self.edit(|song| edit::split(song.active_mut(), i)) {
            let s = self.shared.store.song();
            let e = s.active().chords[i];
            self.selection = Some((e.start_tick, e.end_tick()));
            self.cursor = start;
        }
    }

    fn tie(&mut self) {
        let song = self.shared.store.song();
        let Some((a, b)) = self.target_range(&song) else {
            return;
        };
        let merged = self.edit(|song| edit::tie(song.active_mut(), a, b));
        if merged == 0 {
            self.say("Nothing to tie: neighbors must touch and share a root");
        } else {
            let s = self.shared.store.song();
            if let Some(i) = s.active().event_at(a) {
                let e = s.active().chords[i];
                self.selection = Some((e.start_tick, e.end_tick()));
            }
        }
    }

    fn move_cursor(&mut self, dir: i32, extend: bool, song: &Song) {
        let s = song.active();
        let len = s.len_ticks();
        let here = self.cursor;
        // Step to the next event boundary; in a gap, step by the current duration.
        let next = if dir > 0 {
            let boundary = s
                .chords
                .iter()
                .flat_map(|e| [e.start_tick, e.end_tick()])
                .filter(|&t| t > here)
                .min();
            boundary.unwrap_or((here + self.duration).min(len)).min(len)
        } else {
            let boundary = s
                .chords
                .iter()
                .flat_map(|e| [e.start_tick, e.end_tick()])
                .filter(|&t| t < here)
                .max();
            boundary.unwrap_or(here.saturating_sub(self.duration))
        };
        self.cursor = next;
        if extend {
            let (a, b) = (self.anchor.min(next), self.anchor.max(next));
            self.selection = (a < b).then_some((a, b));
        } else {
            self.anchor = next;
            self.selection = s
                .event_at(next)
                .filter(|_| dir != 0)
                .map(|i| (s.chords[i].start_tick, s.chords[i].end_tick()))
                .filter(|(a, _)| *a == next);
        }
    }

    fn copy(&mut self, cut: bool) {
        let song = self.shared.store.song();
        let Some((a, b)) = self.target_range(&song) else {
            return;
        };
        let clip = edit::extract(song.active(), a, b);
        self.clipboard = Some((clip, b - a));
        if cut {
            self.edit(|song| edit::delete_range(song.active_mut(), a, b));
            self.cursor = a;
            self.selection = None;
        }
    }

    fn paste(&mut self) {
        let Some((clip, len)) = self.clipboard.clone() else {
            return;
        };
        let at = self.cursor;
        let end = self.edit(|song| edit::paste(song.active_mut(), at, &clip, len));
        self.selection = Some((at, end)).filter(|(a, b)| a < b);
        self.cursor = end;
    }

    fn duplicate(&mut self) {
        let song = self.shared.store.song();
        let Some((a, b)) = self.target_range(&song) else {
            return;
        };
        let (na, nb) = self.edit(|song| edit::duplicate(song.active_mut(), a, b));
        self.selection = Some((na, nb)).filter(|(x, y)| x < y);
        self.cursor = na;
    }

    /// Switching tabs is navigation, not an edit, so it skips the undo stack.
    pub(super) fn switch_section(&mut self, delta: i32) {
        self.shared
            .store
            .edit(|song| song.step_active_section(delta));
        self.cursor = 0;
        self.selection = None;
    }
}
