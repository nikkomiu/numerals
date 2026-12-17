//! The melody grid: a piano roll above the chord staff whose rows are scale degrees.
//!
//! Rows run from high to low, one per degree, labelled 1-7 in each octave and colored like the
//! chords. Rows that are tones of the chord sounding at that moment are shaded, so it is easy to
//! see which notes fit. Hovering a chord block or a palette chord marks its tones and rings the
//! notes that fit it. Chromatic notes sit on their degree's row with a ♯ or ♭ mark.
//!
//! Mouse: click an empty spot to add a note (drag to place it), drag a note to move it, drag its
//! right edge to resize, right-click to delete (or hold the right button and drag over
//! notes to delete them all; Settings, Interface turns this off). The wheel scrolls up and down.

use super::NumeralsEditor;
use super::theme::*;
use crate::shared::AuditionMsg;
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use numerals_model::{Content, MAX_STEP, MIN_STEP, MelodyNote, Song, TICKS_PER_QUARTER, edit};
use numerals_sequencer::Audition;
use numerals_theory::scale::LETTERS;
use numerals_theory::scale::accidental_str;
use numerals_theory::{Key, build, degree_of_step, melody_pitch, step_of_pitch, step_spelling};

pub(super) const ROW_H: f32 = 14.0;
/// Fewest rows shown at once: an octave and two more. The grid grows with the window.
pub(super) const MIN_ROWS: i16 = 9;
/// The most rows shown: three octaves.
pub(super) const MAX_ROWS: i16 = 21;
/// Width of the row-label column (a note name, then the degree); the chord staff leaves the
/// same room.
pub(super) const LABEL_W: f32 = 52.0;
/// Width of the note-name part of the label column.
const NAME_W: f32 = 30.0;
const SNAP: u32 = edit::SIXTEENTH;
/// Velocity for notes drawn or typed in.
pub(super) const DRAWN_VELOCITY: u8 = 96;

/// A drag in progress on the melody grid.
#[derive(Debug, Clone, Copy)]
pub(super) struct MelodyDrag {
    /// The note as it was when the drag started.
    orig: MelodyNote,
    /// The note as it is now.
    now: MelodyNote,
    grab_tick: i64,
    grab_step: i16,
    resize: bool,
}

/// Index of `n` in the section's melody, matched by start, pitch, and length.
pub(super) fn find_note(melody: &[MelodyNote], n: &MelodyNote) -> Option<usize> {
    melody
        .iter()
        .position(|m| m.start_tick == n.start_tick && m.step == n.step && m.alter == n.alter)
}

/// A hovered chord: its pitch classes, the hover colour, and its span if it is a chord block.
type HoveredChord = (u16, Color32, Option<(u32, u32)>);

/// Pitch classes of the chord sounding at each chord event, for row shading.
fn chord_pcs(key: &Key, content: &Content) -> u16 {
    let Content::Chord(c) = content else {
        return 0;
    };
    build(key, c)
        .map(|b| b.pitch_classes().iter().fold(0u16, |m, &p| m | 1 << p))
        .unwrap_or(0)
}

impl NumeralsEditor {
    /// The step nearest `last` that has the given degree.
    pub(super) fn nearest_step(last: i16, degree: u8) -> i16 {
        let base = last.div_euclid(7) * 7 + degree as i16 - 1;
        [base - 7, base, base + 7]
            .into_iter()
            .min_by_key(|s| (s - last).abs())
            .unwrap_or(base)
            .clamp(MIN_STEP, MAX_STEP)
    }

    pub(super) fn audition_note(&self, key: &Key, step: i16, alter: i8) {
        self.shared.audition(AuditionMsg::Start {
            what: Audition::Note(melody_pitch(key, step, alter)),
            beats: Some(0.5),
        });
    }

    /// Scroll the grid so `step` is visible.
    pub(super) fn reveal_step(&mut self, step: i16) {
        let top = self.melody_top.round() as i16;
        if step > top {
            self.melody_top = step as f32;
        } else if step < top - self.melody_rows + 1 {
            self.melody_top = (step + self.melody_rows - 1) as f32;
        }
    }

    /// Add a note with undo, select it, and audition it.
    pub(super) fn add_melody_note(&mut self, note: MelodyNote) {
        let key = self.shared.store.song().active().key;
        self.edit(|song| {
            let s = song.active_mut();
            // A note in the spare bar after the end adds that bar.
            let end = edit::ensure_len(s, note.start_tick + note.length_ticks);
            if note.start_tick < end {
                s.add_note(MelodyNote {
                    length_ticks: note.length_ticks.min(end - note.start_tick),
                    ..note
                });
            }
        });
        self.melody_sel = Some(note);
        self.last_step = note.step;
        self.reveal_step(note.step);
        self.audition_note(&key, note.step, note.alter);
    }

    /// Replace the selected note (undoable), keep it selected, and audition it if its pitch
    /// changed.
    pub(super) fn change_selected_note(&mut self, f: impl Fn(&mut MelodyNote)) {
        let Some(sel) = self.melody_sel else { return };
        let song = self.shared.store.song();
        let s = song.active();
        let Some(i) = find_note(&s.melody, &sel) else {
            self.melody_sel = None;
            return;
        };
        let mut n = s.melody[i];
        f(&mut n);
        n.step = n.step.clamp(MIN_STEP, MAX_STEP);
        n.alter = n.alter.clamp(-1, 1);
        let len = s.len_ticks();
        n.length_ticks = n
            .length_ticks
            .clamp(SNAP, len.saturating_sub(n.start_tick).max(1));
        let key = s.key;
        let pitch_changed = (n.step, n.alter) != (s.melody[i].step, s.melody[i].alter);
        self.edit(|song| {
            let s = song.active_mut();
            s.melody.remove(i);
            s.add_note(n);
        });
        self.melody_sel = Some(n);
        self.last_step = n.step;
        self.reveal_step(n.step);
        if pitch_changed {
            self.audition_note(&key, n.step, n.alter);
        }
    }

    pub(super) fn delete_selected_note(&mut self) -> bool {
        let Some(sel) = self.melody_sel.take() else {
            return false;
        };
        self.edit(|song| {
            let s = song.active_mut();
            if let Some(i) = find_note(&s.melody, &sel) {
                s.melody.remove(i);
            }
        });
        true
    }

    /// Draw the melody grid. `width` and `px` match the chord staff below it so the two line up.
    pub(super) fn melody_grid(&mut self, ui: &mut egui::Ui, song: &Song, width: f32, px: f32) {
        let sec = song.active();
        let key = sec.key;
        let len = sec.len_ticks();
        let view = len + super::staff::spare_bar(sec);
        let rows = self.melody_rows;
        let height = rows as f32 * ROW_H;
        let (rect, resp) = ui.allocate_exact_size(
            Vec2::new(width.max(ui.available_width()), height + 6.0),
            Sense::click_and_drag(),
        );
        let id = resp.id;
        self.melody_id = Some(id);
        let painter = ui.painter_at(rect);
        let origin = Pos2::new(rect.min.x + LABEL_W + 6.0, rect.min.y + 2.0);
        let x_of = |t: u32| origin.x + t as f32 * px;
        let grid = Rect::from_min_max(origin, Pos2::new(x_of(view), origin.y + height));

        // Scroll with the wheel while hovered.
        if resp.hovered() {
            let dy = ui.input(|i| i.smooth_scroll_delta.y);
            if dy != 0.0 {
                self.melody_top += dy / ROW_H * self.prefs.melody_scroll;
                ui.ctx().input_mut(|i| i.smooth_scroll_delta.y = 0.0);
            }
        }
        self.melody_top = self
            .melody_top
            .clamp((MIN_STEP + rows - 1) as f32, MAX_STEP as f32);
        let top = self.melody_top;
        let y_of = |step: i16| origin.y + (top - step as f32) * ROW_H;
        let step_at = |y: f32| -> i16 {
            ((top - (y - origin.y) / ROW_H).ceil() as i16).clamp(MIN_STEP, MAX_STEP)
        };
        let first = top.floor() as i16 + 1;
        let last = (top - rows as f32).floor() as i16;

        painter.rect_filled(grid, CornerRadius::same(8), surface());
        if view > len {
            // The spare bar: dimmer, until something is put in it.
            let ghost = Rect::from_min_max(Pos2::new(x_of(len), grid.min.y), grid.max);
            painter.rect_filled(ghost, CornerRadius::same(8), with_alpha(bg(), 150));
        }

        // Rows: a line under each tonic and a slight lift on the octave from middle C up.
        let shift = self.params.melody_octave.value() as i8;
        let middle =
            |step: i16| (60..72).contains(&(melody_pitch(&key, step, 0) + 12 * shift as i16));
        let pcs: Vec<u8> = (0..7).map(|d| key.degree_pc(d + 1)).collect();
        for step in (last..=first).rev() {
            let y = y_of(step);
            let r = Rect::from_min_max(Pos2::new(grid.min.x, y), Pos2::new(grid.max.x, y + ROW_H))
                .intersect(grid);
            if r.height() <= 0.0 {
                continue;
            }
            let d = degree_of_step(step);
            if middle(step) {
                painter.rect_filled(r, CornerRadius::ZERO, Color32::from_white_alpha(5));
            }
            if d == 1 {
                painter.line_segment(
                    [Pos2::new(r.min.x, y + ROW_H), Pos2::new(r.max.x, y + ROW_H)],
                    Stroke::new(1.0, border()),
                );
            }
        }

        // A hovered chord: a chord block on the staff (its own stretch of time lights up), or
        // else a palette chord. Its tones are marked across the grid in the hover colour.
        let hover = &self.keys_hover;
        let hovered: Option<HoveredChord> = match (hover.main, hover.palette) {
            (Some(super::keyboard::MainHover::Chord(c)), _) => Some((
                chord_pcs(&key, &Content::Chord(c)),
                super::theme::hover_main(),
                hover.main_span,
            )),
            (_, Some(c)) => Some((
                chord_pcs(&key, &Content::Chord(c)),
                super::theme::hover_palette(),
                None,
            )),
            _ => None,
        }
        .filter(|h| h.0 != 0);
        if let Some((mask, color, _)) = hovered {
            for step in last..=first {
                let pc = pcs[(degree_of_step(step) - 1) as usize];
                if mask >> pc & 1 == 1 {
                    let y = y_of(step);
                    let r = Rect::from_min_max(
                        Pos2::new(grid.min.x, y),
                        Pos2::new(grid.max.x, y + ROW_H),
                    )
                    .intersect(grid);
                    if r.height() > 0.0 {
                        painter.rect_filled(r, CornerRadius::ZERO, with_alpha(color, shade(14)));
                    }
                }
            }
        }

        // Shade the rows that are tones of the chord under each stretch of time; the hovered
        // chord block's stretch is brighter.
        for e in &sec.chords {
            let mask = chord_pcs(&key, &e.content);
            if mask == 0 {
                continue;
            }
            let lit = hovered.is_some_and(|h| h.2 == Some((e.start_tick, e.end_tick())));
            let alpha = if lit { 72 } else { 26 };
            for step in last..=first {
                let pc = pcs[(degree_of_step(step) - 1) as usize];
                if mask >> pc & 1 == 1 {
                    let y = y_of(step);
                    let r = Rect::from_min_max(
                        Pos2::new(x_of(e.start_tick), y),
                        Pos2::new(x_of(e.end_tick()), y + ROW_H),
                    )
                    .intersect(grid);
                    if r.height() > 0.0 {
                        let c = melody_color(degree_of_step(step));
                        painter.rect_filled(
                            r,
                            CornerRadius::ZERO,
                            Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), shade(alpha)),
                        );
                    }
                }
            }
        }

        // Bar and beat lines.
        let tpb = sec.ticks_per_bar();
        for bar in 0..=(view / tpb) {
            let x = x_of(bar * tpb);
            painter.line_segment(
                [Pos2::new(x, grid.min.y), Pos2::new(x, grid.max.y)],
                Stroke::new(1.0, border()),
            );
            if bar < view / tpb {
                for beat in 1..sec.beats_per_bar as u32 {
                    let bx = x_of(bar * tpb + beat * TICKS_PER_QUARTER);
                    painter.line_segment(
                        [Pos2::new(bx, grid.min.y), Pos2::new(bx, grid.max.y)],
                        Stroke::new(1.0, surface_2()),
                    );
                }
            }
        }

        // Notes, then the recording in progress on top, drawn faint.
        let note_rect = |n: &MelodyNote| {
            let y = y_of(n.step);
            Rect::from_min_max(
                Pos2::new(x_of(n.start_tick) + 0.5, y + 1.0),
                Pos2::new(x_of(n.end_tick().min(len)) - 0.5, y + ROW_H - 1.0),
            )
        };
        // Notes that are tones of the hovered chord (within the hovered block, if it is one).
        let fits_hover = |n: &MelodyNote| {
            hovered.is_some_and(|(mask, _, span)| {
                let pc = melody_pitch(&key, n.step, n.alter).rem_euclid(12);
                mask >> pc & 1 == 1
                    && span.is_none_or(|(a, b)| n.start_tick < b && n.end_tick() > a)
            })
        };
        let draw_note = |n: &MelodyNote, alpha: u8, selected: bool| {
            let r = note_rect(n);
            if r.max.y < grid.min.y || r.min.y > grid.max.y {
                return;
            }
            let d = degree_of_step(n.step);
            let c = melody_color(d);
            painter.rect_filled(
                r,
                CornerRadius::same(3),
                Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha),
            );
            // Only a chromatic note is marked (♯ or ♭); the row says the rest.
            if n.alter != 0 && r.width() > 10.0 {
                painter.text(
                    Pos2::new(r.min.x + 3.0, r.center().y),
                    Align2::LEFT_CENTER,
                    accidental_str(n.alter),
                    FontId::proportional(10.0),
                    degree_text(d),
                );
            }
            if selected {
                painter.rect_stroke(
                    r,
                    CornerRadius::same(3),
                    Stroke::new(1.5, Color32::WHITE),
                    StrokeKind::Outside,
                );
            } else if let Some((_, color, _)) = hovered
                && fits_hover(n)
            {
                painter.rect_stroke(
                    r,
                    CornerRadius::same(3),
                    Stroke::new(1.5, color),
                    StrokeKind::Outside,
                );
            }
        };
        for n in &sec.melody {
            let selected = self.melody_sel.is_some_and(|s| {
                s.start_tick == n.start_tick && s.step == n.step && s.alter == n.alter
            });
            draw_note(n, 255, selected);
        }
        if self.record.section == sec.id.0 {
            let octave = self.params.melody_octave.value() as i8;
            for n in self
                .record
                .take
                .iter()
                .copied()
                .chain(self.record.open_notes(&key, octave))
            {
                draw_note(&n, 120, false);
            }
        }

        // Row labels, pinned to the visible left edge.
        let label_x = ui.clip_rect().min.x.max(rect.min.x);
        let labels = Rect::from_min_max(
            Pos2::new(label_x, grid.min.y),
            Pos2::new(label_x + LABEL_W, grid.max.y),
        );
        painter.rect_filled(
            labels,
            CornerRadius {
                nw: 8,
                sw: 8,
                ne: 0,
                se: 0,
            },
            bg(),
        );
        for step in last..=first {
            let y = y_of(step) + ROW_H / 2.0;
            if y < grid.min.y || y > grid.max.y {
                continue;
            }
            let d = degree_of_step(step);
            // The note name in a fixed-width column; the C row also gives its octave.
            let (letter, acc, octave) = step_spelling(&key, step, shift, self.prefs.middle_c);
            let mut name = format!("{}{}", LETTERS[letter as usize], accidental_str(acc));
            if letter == 0 {
                name.push_str(&octave.to_string());
            }
            let lift = if middle(step) {
                text_muted()
            } else {
                text_faint()
            };
            painter.text(
                Pos2::new(label_x + 5.0, y),
                Align2::LEFT_CENTER,
                name,
                FontId::proportional(if letter == 0 { 10.5 } else { 10.0 }),
                if letter == 0 { text_muted() } else { lift },
            );
            painter.text(
                Pos2::new(label_x + NAME_W + (LABEL_W - NAME_W) / 2.0, y),
                Align2::CENTER_CENTER,
                d.to_string(),
                FontId::proportional(12.0),
                melody_color(d),
            );
        }

        // Cursor and playhead.
        let cx = x_of(self.melody_cursor.min(len));
        painter.line_segment(
            [Pos2::new(cx, grid.min.y), Pos2::new(cx, grid.max.y)],
            Stroke::new(1.5, cursor()),
        );
        if let Some(beat) = self.shared.status.section_beat()
            && self
                .shared
                .status
                .playing
                .load(std::sync::atomic::Ordering::Relaxed)
        {
            let x = origin.x + beat as f32 * TICKS_PER_QUARTER as f32 * px;
            painter.line_segment(
                [Pos2::new(x, grid.min.y), Pos2::new(x, grid.max.y)],
                Stroke::new(2.0, playhead()),
            );
        }

        // Focus border.
        let window_focused = ui.ctx().input(|i| i.viewport().focused.unwrap_or(true));
        self.melody_focused = window_focused && ui.memory(|m| m.has_focus(id));
        if self.melody_focused {
            painter.rect_stroke(
                grid,
                CornerRadius::same(8),
                Stroke::new(1.5, purple(3)),
                StrokeKind::Outside,
            );
        } else if sec.melody.is_empty() && self.record.take.is_empty() {
            painter.text(
                grid.center(),
                Align2::CENTER_CENTER,
                "Melody: click to add notes, or play your MIDI keyboard with Record on",
                FontId::proportional(13.0),
                text_faint(),
            );
        }

        // The note names are keys: press one to hear its note for as long as it is held.
        let key_row = ui.scope_id().with("melody_key_down");
        let held: Option<i16> = ui.data(|d| d.get_temp(key_row));
        let primary_now = ui.input(|i| i.pointer.primary_down());
        if let Some(step) = held {
            let y = y_of(step);
            painter.rect_filled(
                Rect::from_min_max(
                    Pos2::new(labels.min.x, y),
                    Pos2::new(labels.max.x, y + ROW_H),
                )
                .intersect(labels),
                CornerRadius::ZERO,
                with_alpha(melody_color(degree_of_step(step)), 90),
            );
            if !primary_now {
                self.stop_audition();
                ui.data_mut(|d| d.remove::<i16>(key_row));
            }
        }
        if resp.is_pointer_button_down_on()
            && ui.input(|i| i.pointer.primary_pressed())
            && let Some(p) = resp.interact_pointer_pos()
            && labels.contains(p)
        {
            let step = step_at(p.y);
            ui.data_mut(|d| d.insert_temp(key_row, step));
            self.shared.audition(AuditionMsg::Start {
                what: Audition::Note(melody_pitch(&key, step, 0)),
                beats: None,
            });
            self.last_step = step;
            resp.request_focus();
        }

        // Mouse.
        let tick_at = |p: Pos2| -> i64 { ((p.x - origin.x) / px).round() as i64 };
        let hit = |p: Pos2| -> Option<(MelodyNote, bool)> {
            sec.melody.iter().rev().find_map(|n| {
                let r = note_rect(n).expand2(Vec2::new(0.0, 0.5));
                r.contains(p)
                    .then(|| (*n, p.x > r.max.x - 5.0 && r.width() > 10.0))
            })
        };
        if let Some(p) = resp.hover_pos()
            && grid.y_range().contains(p.y)
        {
            let (step, alter) = hit(p)
                .filter(|_| p.x > labels.max.x)
                .map(|(n, _)| (n.step, n.alter))
                .unwrap_or((step_at(p.y), 0));
            super::keyboard::hover_main(ui.ctx(), super::keyboard::MainHover::Step(step, alter));
        }
        if let Some(p) = resp.hover_pos()
            && p.x > labels.max.x
            && let Some((_, edge)) = hit(p)
        {
            ui.ctx().set_cursor_icon(if edge {
                egui::CursorIcon::ResizeHorizontal
            } else {
                egui::CursorIcon::Grab
            });
        }
        let secondary_down = ui.input(|i| i.pointer.secondary_down());
        let erasing = self.prefs.erase_drag
            && secondary_down
            && !ui.input(|i| i.pointer.primary_down())
            && self.melody_drag.is_none()
            && (resp.is_pointer_button_down_on() || self.melody_erase.is_some());
        if erasing {
            // Right button held: delete every note the pointer passes over, including the ones
            // it skipped between frames.
            if let Some(p) = ui.input(|i| i.pointer.latest_pos()) {
                let from = self.melody_erase.unwrap_or(p);
                let steps = ((p - from).length() / 3.0).ceil().max(1.0) as usize;
                let mut gone: Vec<MelodyNote> = Vec::new();
                for i in 0..=steps {
                    let q = from + (p - from) * (i as f32 / steps as f32);
                    if q.x > labels.max.x
                        && let Some((n, _)) = hit(q)
                        && !gone.contains(&n)
                    {
                        gone.push(n);
                    }
                }
                if !gone.is_empty() {
                    resp.request_focus();
                    // One undo step for the whole stroke.
                    if !self.erase_recorded {
                        self.history.record(song.clone(), self.cursor);
                        self.erase_recorded = true;
                    }
                    self.melody_sel = None;
                    self.shared.store.edit(|song| {
                        song.active_mut()
                            .melody
                            .retain(|m| !gone.iter().any(|g| g == m));
                    });
                }
                self.melody_erase = Some(p);
            }
        } else if !secondary_down {
            self.melody_erase = None;
            self.erase_recorded = false;
        }
        if !self.prefs.erase_drag
            && resp.secondary_clicked()
            && let Some(p) = resp.interact_pointer_pos()
        {
            resp.request_focus();
            if let Some((n, _)) = hit(p) {
                self.melody_sel = Some(n);
                self.delete_selected_note();
            }
        }
        // A press is handled once: the drag it starts lasts until the button comes up. (Hosts
        // may deliver a click with no hover before it, so this does not rely on hover.)
        let primary_down = ui.input(|i| i.pointer.primary_down());
        if resp.is_pointer_button_down_on()
            && primary_down
            && self.melody_drag.is_none()
            && !self.melody_press
            && let Some(p) = resp.interact_pointer_pos()
            && p.x > labels.max.x
            && grid.contains(p)
        {
            self.melody_press = true;
            resp.request_focus();
            let step = step_at(p.y);
            let note = match hit(p) {
                Some((n, edge)) => {
                    self.melody_sel = Some(n);
                    self.last_step = n.step;
                    // As in a piano roll, the next note drawn takes the length of the one
                    // picked last.
                    self.melody_duration = n.length_ticks;
                    self.audition_note(&key, n.step, n.alter);
                    // One undo step for the whole drag.
                    self.history.record(song.clone(), self.cursor);
                    self.melody_drag = Some(MelodyDrag {
                        orig: n,
                        now: n,
                        grab_tick: tick_at(p),
                        grab_step: step,
                        resize: edge,
                    });
                    None
                }
                None => {
                    // A new note starts on a slot of its own size (a quarter on a quarter
                    // beat); Alt places it on the finest grid.
                    let unit = if ui.input(|i| i.modifiers.alt) {
                        SNAP
                    } else {
                        slot_for(self.melody_duration)
                    };
                    let t = (tick_at(p).max(0) as u32 / unit * unit).min(view.saturating_sub(SNAP));
                    Some(MelodyNote {
                        start_tick: t,
                        length_ticks: self.melody_duration,
                        step,
                        alter: 0,
                        velocity: DRAWN_VELOCITY,
                    })
                }
            };
            if let Some(n) = note {
                self.add_melody_note(n);
                self.melody_cursor = n.end_tick().min(len);
                let s = self.shared.store.song();
                if let Some(i) = find_note(&s.active().melody, &n) {
                    let n = s.active().melody[i];
                    self.melody_sel = Some(n);
                    self.melody_drag = Some(MelodyDrag {
                        orig: n,
                        now: n,
                        grab_tick: tick_at(p),
                        grab_step: step,
                        resize: false,
                    });
                }
            }
        }
        if let Some(mut drag) = self.melody_drag {
            if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
                let dt = tick_at(p) - drag.grab_tick;
                let snap_round =
                    |t: i64| ((t + SNAP as i64 / 2).div_euclid(SNAP as i64) * SNAP as i64).max(0);
                let mut n = drag.orig;
                if drag.resize {
                    let end = snap_round(drag.orig.end_tick() as i64 + dt)
                        .max(n.start_tick as i64 + SNAP as i64)
                        .min(len as i64);
                    n.length_ticks = (end - n.start_tick as i64).max(1) as u32;
                } else {
                    let start = snap_round(drag.orig.start_tick as i64 + dt)
                        .min((len as i64 - SNAP as i64).max(0));
                    n.start_tick = start as u32;
                    n.length_ticks = n.length_ticks.min(len - n.start_tick);
                    n.step =
                        (drag.orig.step + step_at(p.y) - drag.grab_step).clamp(MIN_STEP, MAX_STEP);
                }
                if n != drag.now {
                    let old = drag.now;
                    self.shared.store.edit(|song| {
                        let s = song.active_mut();
                        if let Some(i) = find_note(&s.melody, &old) {
                            s.melody.remove(i);
                        }
                        s.add_note(n);
                    });
                    if (n.step, n.alter) != (old.step, old.alter) {
                        self.audition_note(&key, n.step, n.alter);
                    }
                    drag.now = n;
                    if drag.resize {
                        self.melody_duration = n.length_ticks;
                    }
                    self.melody_sel = Some(n);
                    self.last_step = n.step;
                    self.melody_cursor = n.end_tick();
                }
            }
            self.melody_drag = Some(drag);
            if !primary_down {
                self.melody_drag = None;
            }
        }
        if !primary_down {
            self.melody_press = false;
        }
        if resp.clicked() {
            resp.request_focus();
        }
    }
}

/// The grid a new note of `length` ticks lands on: the largest plain note value (whole down to
/// a sixteenth) that fits in it, so a quarter starts on a quarter slot, a dotted quarter too.
fn slot_for(length: u32) -> u32 {
    let mut unit = edit::WHOLE;
    while unit > length && unit > SNAP {
        unit /= 2;
    }
    unit
}

/// Convert a recorded MIDI key to a melody step in `key`, undoing the melody octave parameter.
pub(super) fn step_for_key(key: &Key, midi: u8, melody_octave: i8) -> (i16, i8) {
    step_of_pitch(key, midi as i16 - 12 * melody_octave as i16)
}
