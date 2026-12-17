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
//! | `C` `X` `V` | Copy, cut, paste. Pasting Theory Tab JSON imports its chords and melody at the cursor |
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
use numerals_model::{Content, MelodyNote, Song, edit, theorytab};
use numerals_theory::Chord;

use crate::shortcuts::Command;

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
        let ctx = ui.ctx().clone();
        let events = ui.input(|i| i.events.clone());
        let imported = self.import_clipboard(&events, false);
        for ev in events {
            match ev {
                // The paste shortcut also delivered Theory Tab text, which was just imported.
                Event::Key { key: Key::V, .. } if imported => {}
                // These arrive as text too, which is what is used.
                Event::Key {
                    key: Key::Semicolon | Key::Slash | Key::Colon | Key::Questionmark,
                    ..
                } => {}
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    repeat,
                    ..
                } => {
                    self.on_key(key, modifiers, repeat, &ctx, song);
                }
                Event::Key {
                    key: Key::Enter,
                    pressed: false,
                    ..
                } => self.stop_audition(),
                Event::Text(t) => {
                    if let Some((key, m)) = text_key(&t) {
                        self.on_key(key, m, false, &ctx, song);
                    }
                }
                Event::Copy => self.copy(false),
                Event::Cut => self.copy(true),
                _ => {}
            }
        }
    }

    fn on_key(
        &mut self,
        key: Key,
        m: egui::Modifiers,
        repeat: bool,
        ctx: &egui::Context,
        song: &Song,
    ) {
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
        // The keys you can change (Settings, Shortcuts).
        if let Some((c, add)) = self.keymap.lookup(key, &m)
            && self.run_command(c, add, ctx, song)
        {
            return;
        }
        match key {
            Key::Delete | Key::Backspace => self.delete(key == Key::Backspace, song),
            Key::ArrowLeft => self.move_cursor(-1, shift, song),
            Key::ArrowRight => self.move_cursor(1, shift, song),
            Key::ArrowUp => self.modify_chords(|c| c.degree = c.degree % 7 + 1),
            Key::ArrowDown => self.modify_chords(|c| c.degree = (c.degree + 5) % 7 + 1),
            Key::C if !shift => self.copy(false),
            Key::X if !shift => self.copy(true),
            Key::V if !shift => self.paste(),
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
            Key::Escape => {
                self.selection = None;
                self.stop_audition();
            }
            _ => {}
        }
    }

    fn handle_melody_keys(&mut self, ui: &mut egui::Ui, song: &Song) {
        let ctx = ui.ctx().clone();
        let events = ui.input(|i| i.events.clone());
        let imported = self.import_clipboard(&events, true);
        for ev in events {
            match ev {
                Event::Key { key: Key::V, .. } if imported => {}
                Event::Key {
                    key: Key::Semicolon | Key::Slash | Key::Colon | Key::Questionmark,
                    ..
                } => {}
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    repeat,
                    ..
                } => self.on_melody_key(key, modifiers, repeat, &ctx, song),
                Event::Text(t) => {
                    if let Some((key, m)) = text_key(&t) {
                        self.on_melody_key(key, m, false, &ctx, song);
                    }
                }
                _ => {}
            }
        }
    }

    fn on_melody_key(
        &mut self,
        key: Key,
        m: egui::Modifiers,
        repeat: bool,
        ctx: &egui::Context,
        song: &Song,
    ) {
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
        if let Some((c, add)) = self.keymap.lookup(key, &m)
            && self.run_command(c, add, ctx, song)
        {
            return;
        }
        match key {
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
            _ => {}
        }
    }

    /// Do a command that a key (or a shortcut in a menu) is bound to. Returns false if it does
    /// not apply here: a staff command with the melody grid focused, or a file command in a
    /// plugin, so the key can do its other job.
    pub(super) fn run_command(
        &mut self,
        c: Command,
        add: bool,
        ctx: &egui::Context,
        song: &Song,
    ) -> bool {
        if (c.standalone_only() && !self.standalone) || (c.staff_only() && self.melody_focused) {
            return false;
        }
        if let Some(mc) = c.menu() {
            self.run_menu(mc, ctx, song);
            return true;
        }
        let melody = self.melody_focused;
        let dur = |s: &mut Self, ticks: u32| {
            if melody {
                s.set_melody_duration(ticks, add)
            } else {
                s.set_duration(ticks, add)
            }
        };
        match c {
            Command::InsertRest if melody => {
                self.melody_cursor =
                    (self.melody_cursor + self.melody_duration).min(song.active().len_ticks());
                self.melody_sel = None;
            }
            Command::InsertRest => self.insert_at_cursor(Content::Rest),
            Command::FindChord => {
                self.prefs.palette = true;
                self.prefs.palette_tab = PaletteTab::Find;
                self.find_focus = true;
            }
            Command::Sixteenth => dur(self, edit::SIXTEENTH),
            Command::Eighth => dur(self, edit::EIGHTH),
            Command::Quarter => dur(self, edit::QUARTER),
            Command::Half => dur(self, edit::HALF),
            Command::Whole => dur(self, edit::WHOLE),
            Command::Tie => self.tie(),
            Command::CycleSize => self.modify_chords(|c| {
                c.size = c.size.cycle();
                c.inversion = c.inversion.min(c.max_inversion());
            }),
            Command::CycleInversion => self.modify_chords(|c| c.inversion = c.cycle_inversion()),
            Command::Split => self.split(),
            Command::DuplicateSelection => self.duplicate(),
            Command::SelectAll => {
                let len = song.active().len_ticks();
                self.selection = Some((0, len)).filter(|(a, b)| a < b);
                self.anchor = 0;
                self.cursor = 0;
            }
            Command::PrevSection => self.switch_section(-1),
            Command::NextSection => self.switch_section(1),
            _ => return false,
        }
        true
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

    pub(super) fn move_cursor(&mut self, dir: i32, extend: bool, song: &Song) {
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

    /// Import Theory Tab JSON that a paste delivered as text, at the chord cursor or (with the
    /// melody grid focused) the melody cursor. Returns whether there was any to import.
    fn import_clipboard(&mut self, events: &[Event], melody: bool) -> bool {
        let Some(text) = events.iter().find_map(|e| match e {
            Event::Text(t) if theorytab::looks_like(t) => Some(t),
            _ => None,
        }) else {
            return false;
        };
        let imp = match theorytab::parse(text) {
            Ok(i) => i,
            Err(e) => {
                self.say(format!("Could not import Theory Tab data: {e}"));
                return true;
            }
        };
        let at = if melody {
            self.melody_cursor
        } else {
            self.cursor
        };
        let end = self.edit(|song| theorytab::apply(song.active_mut(), at, &imp));
        self.selection = None;
        if melody {
            self.melody_cursor = end;
        } else {
            self.cursor = end;
        }
        self.say(format!(
            "Imported {} chord{} and {} note{} from Theory Tab (Z to undo)",
            imp.chords.len(),
            if imp.chords.len() == 1 { "" } else { "s" },
            imp.notes.len(),
            if imp.notes.len() == 1 { "" } else { "s" },
        ));
        true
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

/// A typed character that is a key of its own on the keyboard but arrives as text: `;` and `:`,
/// `/` and `?`, as the key and Shift.
fn text_key(t: &str) -> Option<(Key, egui::Modifiers)> {
    let shift = egui::Modifiers::SHIFT;
    let none = egui::Modifiers::NONE;
    match t {
        ";" => Some((Key::Semicolon, none)),
        ":" => Some((Key::Semicolon, shift)),
        "/" => Some((Key::Slash, none)),
        "?" => Some((Key::Slash, shift)),
        _ => None,
    }
}
