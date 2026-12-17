//! The chord staff: a row of bars with one colored box per chord.

use super::theme::*;
use super::{Drag, NumeralsEditor};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use numerals_model::{Content, Song, TICKS_PER_QUARTER, edit};
use numerals_theory::{label, symbol};

const BEAT_PX: f32 = 46.0;
const STAFF_H: f32 = 72.0;
const RULER_H: f32 = 20.0;
/// Space kept under the staff.
const STAFF_PAD: f32 = 4.0;
const SNAP: u32 = edit::SIXTEENTH;

/// Ticks of an empty bar to show after the section's end: a bar's worth when the last bar has a
/// chord or a note in it (and the section can still grow), else none.
pub(super) fn spare_bar(sec: &numerals_model::Section) -> u32 {
    let tpb = sec.ticks_per_bar();
    let len = sec.len_ticks();
    if sec.bars >= numerals_model::MAX_BARS || len < tpb {
        return 0;
    }
    let from = len - tpb;
    let busy = sec
        .chords
        .iter()
        .any(|e| e.end_tick() > from && !matches!(e.content, Content::Rest))
        || sec.melody.iter().any(|n| n.end_tick() > from);
    if busy { tpb } else { 0 }
}

impl NumeralsEditor {
    fn tick_px(&self) -> f32 {
        BEAT_PX * self.prefs.zoom / TICKS_PER_QUARTER as f32
    }

    pub(super) fn staff(&mut self, ui: &mut egui::Ui, song: &Song) -> egui::Response {
        let sec = song.active();
        let key = sec.key;
        let len = sec.len_ticks();
        let px = self.tick_px();
        // Just enough room past the end for the cursor after the last chord.
        let spare = spare_bar(sec);
        let width = (len + spare) as f32 * px + 16.0 + super::melody::LABEL_W;

        // Room for the sideways scroll bar is kept only when there is one.
        let bar_room = if width > ui.available_width() {
            18.0
        } else {
            2.0
        };
        let mut out_resp = None;
        egui::ScrollArea::horizontal()
            .id_salt("staff_scroll")
            .show(ui, |ui| {
                let top_y = ui.cursor().min.y;
                // The melody grid slides down into place, or up out of it.
                let shown = ui.ctx().animate_bool_with_time(
                    ui.scope_id().with("melody_slide"),
                    self.prefs.melody,
                    anim(super::PANEL_SLIDE),
                );
                if shown > 0.0 {
                    // As many rows as the main area has room for, within limits.
                    let room = self.main_h - (RULER_H + STAFF_H + STAFF_PAD) - 10.0 - bar_room;
                    self.melody_rows = ((room / super::melody::ROW_H).floor() as i16)
                        .clamp(super::melody::MIN_ROWS, super::melody::MAX_ROWS);
                    let full = self.melody_rows as f32 * super::melody::ROW_H + 10.0;
                    let w = width.max(ui.available_width());
                    let (slot, _) =
                        ui.allocate_exact_size(Vec2::new(w, full * shown), Sense::hover());
                    let inner = Rect::from_min_size(
                        Pos2::new(slot.min.x, slot.max.y - full),
                        Vec2::new(w, full),
                    );
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
                    child.set_clip_rect(slot.intersect(ui.clip_rect()));
                    self.melody_grid(&mut child, song, width, px);
                }
                // Spare height goes between the melody grid and the chords, which stay pinned
                // to the bottom of the panel.
                let used = ui.cursor().min.y - top_y;
                let gap = self.main_h - used - (RULER_H + STAFF_H + STAFF_PAD) - bar_room;
                if gap > 0.0 {
                    ui.add_space(gap);
                }
                let (rect, resp) = ui.allocate_exact_size(
                    Vec2::new(
                        width.max(ui.available_width()),
                        RULER_H + STAFF_H + STAFF_PAD,
                    ),
                    Sense::click_and_drag(),
                );
                let id = resp.id;
                self.staff_id = Some(id);
                let painter = ui.painter_at(rect);
                let origin = rect.min + Vec2::new(super::melody::LABEL_W + 6.0, 0.0);
                let x_of = |t: u32| origin.x + t as f32 * px;
                let staff_top = origin.y + RULER_H;
                let staff_rect = Rect::from_min_max(
                    Pos2::new(x_of(0), staff_top),
                    Pos2::new(x_of(len), staff_top + STAFF_H),
                );

                // A last bar with something in it is followed by an empty one to work in; typing
                // there adds the bar.
                if spare > 0 {
                    let next = Rect::from_min_max(
                        Pos2::new(x_of(len) + 4.0, staff_top),
                        Pos2::new(x_of(len + spare), staff_top + STAFF_H),
                    );
                    painter.rect_stroke(
                        next,
                        CornerRadius::same(8),
                        Stroke::new(1.0, border()),
                        StrokeKind::Inside,
                    );
                }
                painter.rect_filled(staff_rect, CornerRadius::same(8), surface());
                painter.rect_stroke(
                    staff_rect,
                    CornerRadius::same(8),
                    Stroke::new(1.0, border()),
                    StrokeKind::Inside,
                );

                // Ruler and bar lines. Bar numbers are host bars; off the bar grid they show bar:beat.
                let tpb = sec.ticks_per_bar();
                for bar in 0..=sec.bars {
                    let x = x_of(bar * tpb);
                    painter.line_segment(
                        [
                            Pos2::new(x, staff_top - 4.0),
                            Pos2::new(x, staff_top + STAFF_H),
                        ],
                        Stroke::new(1.0, border()),
                    );
                    if bar < sec.bars {
                        let hb = sec.host_start.bar + bar;
                        let text = if sec.host_start.beat == 1 {
                            format!("{hb}")
                        } else {
                            format!("{hb}:{}", sec.host_start.beat)
                        };
                        painter.text(
                            Pos2::new(x + 3.0, origin.y + 2.0),
                            Align2::LEFT_TOP,
                            text,
                            FontId::proportional(11.0),
                            text_faint(),
                        );
                        for beat in 1..sec.beats_per_bar as u32 {
                            let bx = x_of(bar * tpb + beat * TICKS_PER_QUARTER);
                            painter.line_segment(
                                [Pos2::new(bx, staff_top), Pos2::new(bx, staff_top + 6.0)],
                                Stroke::new(1.0, surface_3()),
                            );
                        }
                    }
                }

                // Selection.
                if let Some((a, b)) = self.selection {
                    let r = Rect::from_min_max(
                        Pos2::new(x_of(a), staff_top),
                        Pos2::new(x_of(b), staff_top + STAFF_H),
                    );
                    painter.rect_filled(r, CornerRadius::ZERO, with_alpha(primary(), 70));
                }

                // Chords.
                for e in &sec.chords {
                    let r = Rect::from_min_max(
                        Pos2::new(x_of(e.start_tick) + 1.5, staff_top + 4.0),
                        Pos2::new(x_of(e.end_tick()) - 1.5, staff_top + STAFF_H - 4.0),
                    );
                    let selected = self
                        .selection
                        .is_some_and(|(a, b)| e.start_tick < b && e.end_tick() > a);
                    match e.content {
                        Content::Rest => {
                            painter.rect_stroke(
                                r,
                                CornerRadius::same(6),
                                Stroke::new(1.0, surface_3()),
                                StrokeKind::Inside,
                            );
                            painter.text(
                                r.center(),
                                Align2::CENTER_CENTER,
                                "rest",
                                FontId::proportional(13.0),
                                text_faint(),
                            );
                        }
                        Content::Chord(c) => {
                            let base = degree_color(c.degree);
                            painter.rect_filled(r, CornerRadius::same(6), base);
                            // A lighter top half for depth.
                            painter.rect_filled(
                                Rect::from_min_max(r.min, Pos2::new(r.max.x, r.center().y)),
                                CornerRadius {
                                    nw: 6,
                                    ne: 6,
                                    sw: 0,
                                    se: 0,
                                },
                                Color32::from_white_alpha(16),
                            );
                            let fg = degree_text(c.degree);
                            let roman = label(&key, &c).unwrap_or_else(|_| "?".into());
                            let sym = symbol(&key, &c).unwrap_or_default();
                            let big = if r.width() > 60.0 { 24.0 } else { 16.0 };
                            painter.text(
                                r.center() - Vec2::new(0.0, 8.0),
                                Align2::CENTER_CENTER,
                                roman,
                                FontId::proportional(big),
                                fg,
                            );
                            if r.width() > 36.0 {
                                painter.text(
                                    Pos2::new(r.center().x, r.max.y - 14.0),
                                    Align2::CENTER_CENTER,
                                    sym,
                                    FontId::proportional(12.0),
                                    fg,
                                );
                            }
                        }
                    }
                    if selected {
                        painter.rect_stroke(
                            r,
                            CornerRadius::same(8),
                            Stroke::new(2.0, Color32::WHITE),
                            StrokeKind::Outside,
                        );
                    }
                }

                // Focus: keys reach the plugin only while its window is focused.
                let window_focused = ui.ctx().input(|i| i.viewport().focused.unwrap_or(true));
                self.staff_focused = window_focused && ui.memory(|m| m.has_focus(id));

                // Cursor, dimmed while the staff does not have the keys.
                let cx = x_of(self.cursor);
                painter.line_segment(
                    [
                        Pos2::new(cx, staff_top - 2.0),
                        Pos2::new(cx, staff_top + STAFF_H + 2.0),
                    ],
                    Stroke::new(
                        2.0,
                        if self.staff_focused {
                            cursor()
                        } else {
                            with_alpha(cursor(), 120)
                        },
                    ),
                );

                // Playhead.
                let playing = self
                    .shared
                    .status
                    .playing
                    .load(std::sync::atomic::Ordering::Relaxed);
                let visible = ui.clip_rect();
                let left_edge = visible.left() + super::melody::LABEL_W + 6.0;
                if let Some(beat) = self.shared.status.section_beat()
                    && playing
                {
                    let px_beat = origin.x + beat as f32 * BEAT_PX * self.prefs.zoom;
                    // Follow the playhead a page at a time once it nears the right edge.
                    if px_beat > visible.right() - 24.0 || px_beat < left_edge {
                        let at = px_beat - (left_edge - visible.left()) - 24.0;
                        ui.scroll_to_rect(
                            Rect::from_x_y_ranges(at..=at + 1.0, staff_rect.y_range()),
                            Some(egui::Align::Min),
                        );
                    }
                    painter.line_segment(
                        [
                            Pos2::new(px_beat, staff_top - 6.0),
                            Pos2::new(px_beat, staff_top + STAFF_H + 6.0),
                        ],
                        Stroke::new(2.0, playhead()),
                    );
                }

                // Keep what the keys move in view: the cursor, the selection, the melody cursor.
                let seen = (self.cursor, self.selection, self.melody_cursor);
                if seen != self.follow_seen && !playing {
                    self.follow_seen = seen;
                    let (a, b) = self.selection.unwrap_or((self.cursor, self.cursor));
                    let (a, b) = (a.min(self.melody_cursor), b.max(self.melody_cursor));
                    let (x0, x1) = (x_of(a), x_of(b).min(x_of(a) + visible.width() * 0.8));
                    let off_left = x0 < left_edge;
                    if off_left || x1 > visible.right() - 8.0 {
                        let pad = left_edge - visible.left() + 16.0;
                        let r = Rect::from_x_y_ranges(x0 - pad..=x1 + 16.0, staff_rect.y_range());
                        ui.scroll_to_rect(r, None);
                    }
                }

                // Unfocused and empty: say how to start.
                let empty = !sec
                    .chords
                    .iter()
                    .any(|e| matches!(e.content, Content::Chord(_)));
                if !self.staff_focused && empty {
                    // Kept inside the chord box, however far it is scrolled.
                    let painter = painter.with_clip_rect(staff_rect.intersect(ui.clip_rect()));
                    painter.rect_filled(
                        staff_rect,
                        CornerRadius::same(8),
                        Color32::from_black_alpha(70),
                    );
                    let hint = Rect::from_center_size(
                        staff_rect.intersect(ui.clip_rect()).center(),
                        Vec2::new(150.0, 30.0),
                    );
                    painter.rect_filled(hint, CornerRadius::same(15), with_alpha(purple(7), 235));
                    painter.rect_stroke(
                        hint,
                        CornerRadius::same(15),
                        Stroke::new(1.0, purple(5)),
                        StrokeKind::Inside,
                    );
                    painter.text(
                        hint.center(),
                        Align2::CENTER_CENTER,
                        "Click to type chords",
                        FontId::proportional(13.0),
                        purple(0),
                    );
                }

                // Mouse.
                let tick_at =
                    |p: Pos2| -> u32 { (((p.x - origin.x) / px).max(0.0) as u32).min(len + spare) };
                let edge_hit = |p: Pos2| -> Option<u32> {
                    sec.chords
                        .iter()
                        .find(|e| (p.x - x_of(e.end_tick())).abs() < 5.0 && p.y > staff_top)
                        .map(|e| e.start_tick)
                };
                if let Some(p) = resp.hover_pos()
                    && p.y > staff_top
                    && p.y < staff_top + STAFF_H
                    && let Some(e) = sec
                        .chords
                        .iter()
                        .find(|e| x_of(e.start_tick) <= p.x && p.x < x_of(e.end_tick()))
                    && let Content::Chord(c) = e.content
                {
                    super::keyboard::hover_main(ui.ctx(), super::keyboard::MainHover::Chord(c));
                    super::keyboard::hover_main_span(ui.ctx(), e.start_tick, e.end_tick());
                }
                if let Some(p) = resp.hover_pos()
                    && edge_hit(p).is_some()
                {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
                if resp.drag_started()
                    && let Some(p) = resp.interact_pointer_pos()
                    && let Some(start) = edge_hit(p)
                {
                    let consume = ui.input(|i| i.modifiers.alt);
                    self.drag = Some(Drag {
                        event_start: start,
                        consume,
                    });
                }
                if let Some(drag) = self.drag {
                    if let Some(p) = resp.interact_pointer_pos() {
                        let t = tick_at(p);
                        let new_end = ((t + SNAP / 2) / SNAP * SNAP).max(drag.event_start + SNAP);
                        let cur_end = sec
                            .chords
                            .iter()
                            .find(|e| e.start_tick == drag.event_start)
                            .map(|e| e.end_tick());
                        if cur_end.is_some_and(|e| e != new_end) {
                            self.duration = new_end - drag.event_start;
                            self.edit(|song| {
                                let s = song.active_mut();
                                if let Some(i) = s
                                    .chords
                                    .iter()
                                    .position(|e| e.start_tick == drag.event_start)
                                {
                                    if drag.consume {
                                        edit::set_end_consume(s, i, new_end);
                                    } else {
                                        edit::set_length_push(s, i, new_end - drag.event_start);
                                    }
                                }
                            });
                        }
                    }
                    if resp.drag_stopped() {
                        self.drag = None;
                    }
                } else if resp.is_pointer_button_down_on()
                    && !self.mouse_audition
                    && let Some(p) = resp.interact_pointer_pos()
                {
                    resp.request_focus();
                    self.melody_sel = None;
                    let t = tick_at(p);
                    let shift = ui.input(|i| i.modifiers.shift);
                    if let Some(i) = sec.event_at(t) {
                        let e = sec.chords[i];
                        if shift {
                            let a = self.anchor.min(e.start_tick);
                            let b = self.anchor.max(e.end_tick());
                            self.selection = Some((a, b));
                        } else {
                            self.selection = Some((e.start_tick, e.end_tick()));
                            self.anchor = e.start_tick;
                            // The next chord typed takes the length of the one picked last.
                            self.duration = e.length_ticks;
                        }
                        self.cursor = e.start_tick;
                        if let Content::Chord(c) = e.content {
                            self.audition_chord(&key, &c, None);
                            self.mouse_audition = true;
                        }
                    } else {
                        let snapped = (t / SNAP) * SNAP;
                        self.cursor = snapped;
                        self.anchor = snapped;
                        self.selection = None;
                    }
                }
                if self.mouse_audition && !ui.input(|i| i.pointer.any_down()) {
                    self.stop_audition();
                    self.mouse_audition = false;
                }
                if resp.clicked() {
                    resp.request_focus();
                }

                out_resp = Some(resp);
            });
        let resp = out_resp.expect("staff drawn");
        for id in [self.staff_id, self.melody_id].into_iter().flatten() {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    id,
                    egui::EventFilter {
                        tab: true,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: true,
                    },
                )
            });
        }
        resp
    }
}
