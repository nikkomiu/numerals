//! The chord staff: a row of bars with one colored box per chord.

use super::theme::*;
use super::{Drag, NumeralsEditor};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use numerals_model::{Content, Song, TICKS_PER_QUARTER, edit};
use numerals_theory::{label, symbol};

const BEAT_PX: f32 = 46.0;
const STAFF_H: f32 = 96.0;
const RULER_H: f32 = 20.0;
const SNAP: u32 = edit::SIXTEENTH;

impl NumeralsEditor {
    fn tick_px(&self) -> f32 {
        BEAT_PX * self.prefs.zoom / TICKS_PER_QUARTER as f32
    }

    pub(super) fn staff(&mut self, ui: &mut egui::Ui, song: &Song) -> egui::Response {
        let sec = song.active();
        let key = sec.key;
        let len = sec.len_ticks();
        let px = self.tick_px();
        // One empty bar of room past the end, so the cursor can sit after the last chord.
        let width = (len + sec.ticks_per_bar()) as f32 * px + 24.0 + super::melody::LABEL_W;

        let mut out_resp = None;
        egui::ScrollArea::horizontal()
            .id_salt("staff_scroll")
            .show(ui, |ui| {
                if self.prefs.melody {
                    self.melody_grid(ui, song, width, px);
                    ui.add_space(4.0);
                }
                let (rect, resp) = ui.allocate_exact_size(
                    Vec2::new(width.max(ui.available_width()), RULER_H + STAFF_H + 12.0),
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

                painter.rect_filled(staff_rect, CornerRadius::same(8), SURFACE);
                painter.rect_stroke(
                    staff_rect,
                    CornerRadius::same(8),
                    Stroke::new(1.0, BORDER),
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
                        Stroke::new(1.0, BORDER),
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
                            TEXT_FAINT,
                        );
                        for beat in 1..sec.beats_per_bar as u32 {
                            let bx = x_of(bar * tpb + beat * TICKS_PER_QUARTER);
                            painter.line_segment(
                                [Pos2::new(bx, staff_top), Pos2::new(bx, staff_top + 6.0)],
                                Stroke::new(1.0, SURFACE_3),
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
                    painter.rect_filled(r, CornerRadius::ZERO, with_alpha(PRIMARY, 70));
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
                                Stroke::new(1.0, SURFACE_3),
                                StrokeKind::Inside,
                            );
                            painter.text(
                                r.center(),
                                Align2::CENTER_CENTER,
                                "rest",
                                FontId::proportional(13.0),
                                TEXT_FAINT,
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

                // Cursor.
                let cx = x_of(self.cursor);
                painter.line_segment(
                    [
                        Pos2::new(cx, staff_top - 2.0),
                        Pos2::new(cx, staff_top + STAFF_H + 2.0),
                    ],
                    Stroke::new(2.0, CURSOR),
                );

                // Playhead.
                if let Some(beat) = self.shared.status.section_beat()
                    && self
                        .shared
                        .status
                        .playing
                        .load(std::sync::atomic::Ordering::Relaxed)
                {
                    let px_beat = origin.x + beat as f32 * BEAT_PX * self.prefs.zoom;
                    painter.line_segment(
                        [
                            Pos2::new(px_beat, staff_top - 6.0),
                            Pos2::new(px_beat, staff_top + STAFF_H + 6.0),
                        ],
                        Stroke::new(2.0, PLAYHEAD),
                    );
                }

                // Focus: keys reach the plugin only while its window is focused.
                let window_focused = ui.ctx().input(|i| i.viewport().focused.unwrap_or(true));
                self.staff_focused = window_focused && ui.memory(|m| m.has_focus(id));
                if !self.staff_focused {
                    painter.rect_filled(
                        staff_rect,
                        CornerRadius::same(8),
                        Color32::from_black_alpha(70),
                    );
                    let hint = Rect::from_center_size(
                        staff_rect.intersect(ui.clip_rect()).center(),
                        Vec2::new(150.0, 30.0),
                    );
                    painter.rect_filled(hint, CornerRadius::same(15), with_alpha(PURPLE[7], 235));
                    painter.rect_stroke(
                        hint,
                        CornerRadius::same(15),
                        Stroke::new(1.0, PURPLE[5]),
                        StrokeKind::Inside,
                    );
                    painter.text(
                        hint.center(),
                        Align2::CENTER_CENTER,
                        "Click to type chords",
                        FontId::proportional(13.0),
                        PURPLE[0],
                    );
                }

                // Mouse.
                let tick_at =
                    |p: Pos2| -> u32 { (((p.x - origin.x) / px).max(0.0) as u32).min(len) };
                let edge_hit = |p: Pos2| -> Option<u32> {
                    sec.chords
                        .iter()
                        .find(|e| (p.x - x_of(e.end_tick())).abs() < 5.0 && p.y > staff_top)
                        .map(|e| e.start_tick)
                };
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
