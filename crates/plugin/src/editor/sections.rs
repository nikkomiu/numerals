//! The section tabs in the section bar.
//!
//! Up to [`MAX_PILLS`] sections show as pills: click one to open it, double-click to rename,
//! drag it sideways to reorder.
//!
//! With more, they fold into a dropdown that opens with the open section over the button:
//! - press, drag onto a section and let go to open it in one gesture;
//! - or click to leave the menu open, then click a section;
//! - with the menu open, drag a section up or down and let go inside the menu to reorder;
//! - double-click a section to rename it.

use super::NumeralsEditor;
use super::theme::*;
use super::widgets::pill_sense;
use egui::{Align2, FontId, Pos2, Rect, Sense, Stroke, Vec2, pos2, vec2};
use numerals_model::{SectionId, Song};

/// The most sections shown as pills before they fold into a dropdown.
pub(super) const MAX_PILLS: usize = 4;
const ITEM_H: f32 = 28.0;
const MENU_PAD: f32 = 4.0;
/// Pointer travel (points) that turns a press into a drag.
const DRAG_SLOP: f32 = 4.0;

/// The open dropdown.
#[derive(Debug, Clone, Copy)]
pub(super) struct SectionMenu {
    /// The button's rect when it opened.
    button: Rect,
    /// Still held from the press that opened it: when and where that press began.
    held: Option<(f64, Pos2)>,
    /// A section being dragged to a new place: its index and where the press began.
    dragging: Option<(usize, Pos2)>,
    /// A press on an item that has not moved far enough to be a drag yet.
    pressed: Option<(usize, Pos2)>,
}

impl NumeralsEditor {
    pub(super) fn section_tabs(&mut self, ui: &mut egui::Ui, song: &Song) {
        if song.sections.len() <= MAX_PILLS {
            self.section_menu = None;
            self.section_pills(ui, song);
        } else {
            self.section_dropdown(ui, song);
        }
    }

    fn open_section(&mut self, id: SectionId) {
        if self.shared.store.song().active_section != id {
            self.shared.store.edit(|song| song.active_section = id);
            self.cursor = 0;
            self.selection = None;
        }
    }

    fn start_rename(&mut self, id: SectionId, name: &str) {
        self.renaming = Some((id, name.to_string()));
        self.rename_focus = true;
    }

    /// The name field while a section is being renamed. Returns true if it was drawn.
    fn rename_field(&mut self, ui: &mut egui::Ui, id: SectionId) -> bool {
        let Some((rid, name)) = &mut self.renaming else {
            return false;
        };
        if *rid != id {
            return false;
        }
        let edit_id = ui.scope_id().with(("section_name", id));
        let r = ui.add(
            egui::TextEdit::singleline(name)
                .id(edit_id)
                .desired_width(90.0),
        );
        // Focus the field once, when renaming starts; after that, Enter, Tab or a click
        // anywhere else saves the name and Escape puts the old one back.
        if std::mem::take(&mut self.rename_focus) {
            r.request_focus();
            // Select the whole name, so typing replaces it.
            if let Some(mut st) = egui::text_edit::TextEditState::load(ui.ctx(), edit_id) {
                st.cursor
                    .set_char_range(Some(egui::text::CCursorRange::select_all_str(name)));
                st.store(ui.ctx(), edit_id);
            }
        }
        let cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let clicked_off = !r.has_focus()
            && !r.gained_focus()
            && ui.input(|i| i.pointer.any_pressed())
            && !r.hovered();
        if r.lost_focus() || clicked_off || cancel {
            let (id, name) = self.renaming.take().unwrap();
            let name = name.trim().to_string();
            if !cancel && !name.is_empty() {
                self.edit(|song| {
                    if let Some(sec) = song.sections.iter_mut().find(|x| x.id == id) {
                        sec.name = name;
                    }
                });
            }
        }
        true
    }

    /// Sections as pills; drag one sideways to move it.
    fn section_pills(&mut self, ui: &mut egui::Ui, song: &Song) {
        let active = song.active_section;
        let mut rects = Vec::with_capacity(song.sections.len());
        let mut dragged_rect = None;
        for (i, s) in song.sections.iter().enumerate() {
            if self.rename_field(ui, s.id) {
                rects.push(ui.min_rect());
                continue;
            }
            let dragging = self.section_drag == Some(i);
            let r = pill_sense(ui, s.id == active, &s.name, Sense::click_and_drag());
            rects.push(r.rect);
            if dragging {
                dragged_rect = Some(r.rect);
            }
            if r.clicked() {
                self.open_section(s.id);
            }
            if r.double_clicked() {
                self.start_rename(s.id, &s.name);
            }
            if r.drag_started() {
                self.section_drag = Some(i);
            }
            if r.dragged() || dragging {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            }
            if !dragging {
                r.on_hover_text(
                    "Click to open, double-click to rename, drag to reorder. \
                     Shift+Page Up/Down to switch.",
                );
            }
        }
        let Some(from) = self.section_drag else {
            return;
        };
        let pointer = ui.input(|i| i.pointer.latest_pos());
        // Where it would land: before the first pill whose centre is right of the pointer.
        let to = pointer.map_or(from, |p| {
            rects
                .iter()
                .position(|r| p.x < r.center().x)
                .unwrap_or(rects.len())
        });
        if let Some(r) = dragged_rect {
            ui.painter().rect_filled(r, 13, with_alpha(bg(), 140));
        }
        if to != from && to != from + 1 {
            let x = if to < rects.len() {
                rects[to].left() - 3.0
            } else {
                rects[rects.len() - 1].right() + 3.0
            };
            let y = rects
                .first()
                .map_or(ui.min_rect().y_range(), |r| r.y_range());
            ui.painter()
                .vline(x, y.expand(2.0), Stroke::new(2.0, cursor()));
        }
        if ui.input(|i| i.pointer.any_released() || !i.pointer.any_down()) {
            self.section_drag = None;
            if to != from && to != from + 1 {
                self.edit(|song| song.move_section(from, to));
            }
        }
    }

    /// The open section as a dropdown button, with the menu described in the module docs.
    fn section_dropdown(&mut self, ui: &mut egui::Ui, song: &Song) {
        let active = song.active_section;
        let a = song.active_index();
        let sec = song.active();
        if self.rename_field(ui, sec.id) {
            return;
        }
        let font = FontId::proportional(13.0);
        let widest = song
            .sections
            .iter()
            .map(|s| {
                ui.painter()
                    .layout_no_wrap(s.name.clone(), font.clone(), text())
                    .size()
                    .x
            })
            .fold(60.0_f32, f32::max);
        let w = widest + 52.0;
        let (rect, r) = ui.allocate_exact_size(vec2(w, 26.0), Sense::click_and_drag());
        let open = self.section_menu.is_some();
        let p = ui.painter();
        p.rect(
            rect,
            13,
            if open || r.hovered() {
                surface_3()
            } else {
                primary()
            },
            Stroke::new(1.0, if open { purple(5) } else { primary() }),
            egui::StrokeKind::Inside,
        );
        p.text(
            rect.left_center() + vec2(12.0, 0.0),
            Align2::LEFT_CENTER,
            &sec.name,
            font.clone(),
            egui::Color32::WHITE,
        );
        p.text(
            rect.right_center() - vec2(30.0, 0.0),
            Align2::RIGHT_CENTER,
            format!("{}/{}", a + 1, song.sections.len()),
            FontId::proportional(10.5),
            with_alpha(egui::Color32::WHITE, 150),
        );
        super::icons::paint(
            p,
            Rect::from_center_size(rect.right_center() - vec2(14.0, 0.0), Vec2::splat(11.0)),
            super::icons::Icon::Chevron,
            egui::Color32::WHITE,
        );
        if !open {
            let r = r.on_hover_text(
                "Sections: press and drag onto one to open it, or click for the list. \
                 Drag in the list to reorder, double-click to rename.",
            );
            if r.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed()) {
                let (now, at) = ui.input(|i| (i.time, i.pointer.interact_pos()));
                self.section_menu = Some(SectionMenu {
                    button: rect,
                    held: Some((now, at.unwrap_or(rect.center()))),
                    dragging: None,
                    pressed: None,
                });
            }
        }
        let Some(mut menu) = self.section_menu else {
            return;
        };
        menu.button = rect;

        // The menu, placed so the open section's row sits over the button.
        let n = song.sections.len();
        let menu_w = w.max(160.0);
        let menu_h = n as f32 * ITEM_H + 2.0 * MENU_PAD;
        let screen = ui.ctx().content_rect();
        let mut top = rect.center().y - MENU_PAD - (a as f32 + 0.5) * ITEM_H;
        // Kept below the app bar (and the window buttons in it) when there is room.
        let min_top = if menu_h + self.bar_height + 8.0 < screen.height() {
            screen.top() + self.bar_height + 4.0
        } else {
            screen.top() + 4.0
        };
        top = top.clamp(min_top, (screen.bottom() - menu_h - 4.0).max(min_top));
        let menu_rect = Rect::from_min_size(pos2(rect.left(), top), vec2(menu_w, menu_h));
        let item_rect = |i: usize| {
            Rect::from_min_size(
                pos2(
                    menu_rect.left() + MENU_PAD,
                    top + MENU_PAD + i as f32 * ITEM_H,
                ),
                vec2(menu_w - 2.0 * MENU_PAD, ITEM_H),
            )
        };
        let (pointer, pressed, released, down, double, time) = ui.input(|i| {
            (
                i.pointer.latest_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_released(),
                i.pointer.primary_down(),
                i.pointer
                    .button_double_clicked(egui::PointerButton::Primary),
                i.time,
            )
        });
        let hovered_item = pointer
            .filter(|p| menu_rect.contains(*p))
            .and_then(|p| (0..n).find(|&i| item_rect(i).contains(p)));
        let drop_at = |p: Pos2| -> usize {
            (((p.y - top - MENU_PAD) / ITEM_H + 0.5).floor().max(0.0) as usize).min(n)
        };

        let mut close = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let mut choose = None;
        let mut rename = None;
        let mut reorder = None;
        if let Some((t0, origin)) = menu.held {
            // The press that opened the menu: let go on a section to open it. A quick click
            // (no travel, let go at once) leaves the menu open instead.
            if released {
                let quick =
                    time - t0 < 0.35 && pointer.is_none_or(|p| origin.distance(p) < DRAG_SLOP);
                if quick {
                    menu.held = None;
                } else if let Some(i) = hovered_item {
                    choose = Some(i);
                } else {
                    close = true;
                }
            } else if !down {
                menu.held = None;
            }
        } else {
            if pressed {
                match (pointer, hovered_item) {
                    (Some(p), Some(i)) => menu.pressed = Some((i, p)),
                    _ => close = true,
                }
            }
            if let (Some((i, at)), Some(p)) = (menu.pressed, pointer)
                && menu.dragging.is_none()
                && down
                && at.distance(p) > DRAG_SLOP
            {
                menu.dragging = Some((i, at));
                menu.pressed = None;
            }
            if double && let Some(i) = hovered_item {
                rename = Some(i);
            } else if released {
                if let Some((from, _)) = menu.dragging.take() {
                    // Reorder only when let go inside the open menu.
                    if let Some(p) = pointer.filter(|p| menu_rect.contains(*p)) {
                        let to = drop_at(p);
                        if to != from && to != from + 1 {
                            reorder = Some((from, to));
                        }
                    }
                } else if let Some((i, _)) = menu.pressed.take()
                    && hovered_item == Some(i)
                {
                    choose = Some(i);
                }
            }
        }

        // The menu, in its own area above everything else, so nothing under it reacts.
        let dragging = menu.dragging.map(|(i, _)| i);
        egui::Area::new(ui.scope_id().with("section_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(menu_rect.min)
            .show(ui.ctx(), |ui| {
                let _ = ui.allocate_exact_size(menu_rect.size(), Sense::click_and_drag());
                let p = ui.painter();
                let shadow = egui::epaint::Shadow {
                    offset: [0, 4],
                    blur: 14,
                    spread: 0,
                    color: egui::Color32::from_black_alpha(110),
                };
                p.add(shadow.as_shape(menu_rect, 8));
                p.rect(
                    menu_rect,
                    8,
                    surface_2(),
                    Stroke::new(1.0, border()),
                    egui::StrokeKind::Inside,
                );
                for (i, s) in song.sections.iter().enumerate() {
                    let ir = item_rect(i);
                    let is_active = s.id == active;
                    let lit = hovered_item == Some(i) && dragging.is_none();
                    if is_active {
                        p.rect_filled(ir, 6, with_alpha(primary(), 150));
                    } else if lit {
                        p.rect_filled(ir, 6, surface_3());
                    }
                    let fg = if dragging == Some(i) {
                        text_faint()
                    } else if is_active {
                        egui::Color32::WHITE
                    } else {
                        text()
                    };
                    p.text(
                        ir.left_center() + vec2(10.0, 0.0),
                        Align2::LEFT_CENTER,
                        &s.name,
                        font.clone(),
                        fg,
                    );
                    p.text(
                        ir.right_center() - vec2(10.0, 0.0),
                        Align2::RIGHT_CENTER,
                        format!("{} bars", s.bars),
                        FontId::proportional(11.0),
                        if is_active {
                            with_alpha(egui::Color32::WHITE, 170)
                        } else {
                            text_faint()
                        },
                    );
                }
                if let (Some(from), Some(p0)) = (dragging, pointer) {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                    if menu_rect.contains(p0) {
                        let to = drop_at(p0);
                        if to != from && to != from + 1 {
                            let y = top + MENU_PAD + to as f32 * ITEM_H;
                            p.hline(
                                menu_rect.x_range().shrink(6.0),
                                y,
                                Stroke::new(2.0, cursor()),
                            );
                        }
                    }
                    // The dragged name rides with the pointer.
                    p.text(
                        p0 + vec2(12.0, 0.0),
                        Align2::LEFT_CENTER,
                        &song.sections[from].name,
                        font.clone(),
                        text(),
                    );
                }
            });

        if let Some(i) = choose {
            self.open_section(song.sections[i].id);
            close = true;
        }
        if let Some(i) = rename {
            let s = &song.sections[i];
            self.open_section(s.id);
            self.start_rename(s.id, &s.name.clone());
            close = true;
        }
        if let Some((from, to)) = reorder {
            self.edit(|song| song.move_section(from, to));
        }
        self.section_menu = if close { None } else { Some(menu) };
        ui.ctx().request_repaint();
    }
}
