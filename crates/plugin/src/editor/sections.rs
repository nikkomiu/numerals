//! The section dropdown in the app bar: a cell that names the open section, and a popup with
//! every section as a row, then the open section's length and what can be done with it.

use super::NumeralsEditor;
use super::icons::{self, Icon};
use super::theme::*;
use super::widgets::{self, caption};
use egui::{Align2, Color32, CornerRadius, FontId, Sense, Stroke, StrokeKind, vec2};
use numerals_model::{SectionId, Song};

const ROW_H: f32 = 40.0;

impl NumeralsEditor {
    pub(super) fn section_picker(&mut self, ui: &mut egui::Ui, full: egui::Rangef, song: &Song) {
        let sec = song.active();
        let index = song.active_index();
        let count = song.sections.len();
        let r = widgets::two_line_cell(
            ui,
            150.0,
            full,
            &sec.name,
            &format!("{} of {count} · {} bars", index + 1, sec.bars),
        );
        let r = r.on_hover_text("Sections. Shift+Page Up/Down to switch.");

        let blur = self.popup_blur.clone();
        let mut act = None;
        let (mut add, mut remove) = (false, false);
        let mut bars = f64::from(sec.bars);
        let mut start = sec.host_start;
        widgets::frosted_popup(&r, &blur, 340.0, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            widgets::well(ui, |ui| {
                ui.horizontal(|ui| {
                    caption(ui, "Length");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        widgets::number_stepper(
                            ui,
                            &mut bars,
                            1.0..=f64::from(numerals_model::song::MAX_BARS),
                            1.0,
                            0,
                            " bars",
                        );
                    });
                });
                if !self.standalone {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        caption(ui, "Starts at");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add(
                                egui::DragValue::new(&mut start.beat)
                                    .range(1..=12)
                                    .prefix("beat "),
                            );
                            ui.add(
                                egui::DragValue::new(&mut start.bar)
                                    .range(1..=9999)
                                    .prefix("bar "),
                            )
                            .on_hover_text("Where this section starts on the host timeline");
                        });
                    });
                }
            });
            ui.add_space(6.0);
            caption(ui, "Sections");
            egui::ScrollArea::vertical()
                .max_height(280.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for (i, s) in song.sections.iter().enumerate() {
                        let editing = matches!(&self.renaming, Some((rid, _)) if *rid == s.id);
                        let row = Row {
                            number: i + 1,
                            name: &s.name,
                            bars: s.bars,
                            active: s.id == song.active_section,
                            can_up: i > 0,
                            can_down: i + 1 < count,
                        };
                        let edit = match &mut self.renaming {
                            Some((_, name)) if editing => {
                                Some((name, std::mem::take(&mut self.rename_focus)))
                            }
                            _ => None,
                        };
                        if let Some(a) = section_row(ui, &row, edit) {
                            act = Some((i, s.id, s.name.clone(), a));
                            if matches!(a, RowAction::Open) {
                                ui.close();
                            }
                        }
                    }
                });
            ui.add_space(6.0);
            let gap = 8.0;
            let half = ((ui.available_width() - gap) / 2.0).floor();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                remove = big_button(
                    ui,
                    half,
                    Some(Icon::Trash),
                    "Remove",
                    danger(),
                    danger_bright(),
                    count > 1,
                    if count > 1 {
                        "Remove this section (you will be asked to confirm)"
                    } else {
                        "A song needs at least one section"
                    },
                );
                add = big_button(
                    ui,
                    half,
                    Some(Icon::Plus),
                    "Add",
                    primary(),
                    primary_hover(),
                    true,
                    "Add a new section after the last one",
                );
            });
            if add || remove {
                ui.close();
            }
        });

        if let Some((i, id, name, a)) = act {
            match a {
                RowAction::Open => self.open_section(id),
                RowAction::Rename => self.start_rename(id, &name),
                RowAction::Commit | RowAction::Cancel => {
                    if let Some((id, new)) = self.renaming.take()
                        && a == RowAction::Commit
                        && !new.trim().is_empty()
                    {
                        let new = new.trim().to_string();
                        self.edit(|song| {
                            if let Some(sec) = song.sections.iter_mut().find(|x| x.id == id) {
                                sec.name = new;
                            }
                        });
                    }
                }
                RowAction::Up => self.edit(|song| song.move_section(i, i - 1)),
                RowAction::Down => self.edit(|song| song.move_section(i, i + 2)),
            }
        }
        if add {
            self.edit(|song| song.add_section());
            self.cursor = 0;
            self.selection = None;
        }
        if remove {
            self.confirm_remove = true;
        }
        if self.confirm_remove {
            self.confirm_remove_ui(ui.ctx(), &sec.name);
        }
        let bars = bars as u32;
        if bars != sec.bars {
            self.edit(|song| {
                let s = song.active_mut();
                s.bars = bars;
                s.sanitize();
            });
        }
        if start != sec.host_start {
            self.edit(|song| song.active_mut().host_start = start);
        }
    }

    /// Ask before removing the open section.
    fn confirm_remove_ui(&mut self, ctx: &egui::Context, name: &str) {
        let (mut yes, mut no) = (false, false);
        let modal = egui::Modal::new(egui::Id::unique("confirm_remove_section")).show(ctx, |ui| {
            ui.set_width(320.0);
            ui.label(
                egui::RichText::new("Remove this section?")
                    .strong()
                    .size(16.0),
            );
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(format!(
                    "\"{name}\" and its chords and melody will be removed. You can undo this."
                ))
                .color(text_muted()),
            );
            ui.add_space(14.0);
            let gap = 8.0;
            let half = ((ui.available_width() - gap) / 2.0).floor();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                no = big_button(
                    ui,
                    half,
                    None,
                    "Cancel",
                    surface_3(),
                    mix(surface_3(), text_muted(), 0.25),
                    true,
                    "Keep the section",
                );
                yes = big_button(
                    ui,
                    half,
                    Some(Icon::Trash),
                    "Remove",
                    danger(),
                    danger_bright(),
                    true,
                    "Remove the section",
                );
            });
        });
        if yes {
            self.edit(|song| song.remove_active_section());
            self.cursor = 0;
            self.selection = None;
        }
        if yes || no || modal.should_close() {
            self.confirm_remove = false;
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
}

#[derive(Clone, Copy, PartialEq)]
enum RowAction {
    Open,
    Rename,
    Commit,
    Cancel,
    Up,
    Down,
}

struct Row<'a> {
    number: usize,
    name: &'a str,
    bars: u32,
    active: bool,
    can_up: bool,
    can_down: bool,
}

/// One section in the popup: its number in a round badge, its name and length, and buttons to
/// rename it and move it up or down. The open one is tinted and outlined. Click the row to open
/// the section.
fn section_row(
    ui: &mut egui::Ui,
    row: &Row,
    edit: Option<(&mut String, bool)>,
) -> Option<RowAction> {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
    let p = ui.painter();
    let fill = if row.active {
        with_alpha(primary(), 70)
    } else if r.is_pointer_button_down_on() {
        surface_3()
    } else if r.hovered() {
        with_alpha(surface_3(), 160)
    } else {
        Color32::TRANSPARENT
    };
    p.rect_filled(rect, CornerRadius::same(8), fill);
    if row.active {
        p.rect_stroke(
            rect,
            CornerRadius::same(8),
            Stroke::new(1.0, purple(5)),
            StrokeKind::Inside,
        );
    }
    let badge = rect.left_center() + vec2(22.0, 0.0);
    p.circle_filled(
        badge,
        12.0,
        if row.active { primary() } else { surface_3() },
    );
    p.text(
        badge,
        Align2::CENTER_CENTER,
        row.number.to_string(),
        FontId::proportional(12.0),
        if row.active {
            Color32::WHITE
        } else {
            text_muted()
        },
    );
    // The three buttons at the right; the length sits to their left, the name takes the rest.
    let buttons_w = 3.0 * 28.0 + 2.0 * 2.0;
    let buttons_left = rect.right() - 8.0 - buttons_w;
    let clip = egui::Rect::from_min_max(rect.min, egui::pos2(buttons_left - 56.0, rect.max.y));
    if edit.is_none() {
        p.with_clip_rect(clip).text(
            rect.left_center() + vec2(44.0, 0.0),
            Align2::LEFT_CENTER,
            row.name,
            FontId::proportional(14.0),
            text(),
        );
        p.text(
            egui::pos2(buttons_left - 8.0, rect.center().y),
            Align2::RIGHT_CENTER,
            format!("{} bars", row.bars),
            FontId::proportional(11.5),
            text_muted(),
        );
    }
    if let Some((name, focus)) = edit {
        // Renaming: the name is a text field in the row. Enter or a click elsewhere keeps the
        // new name, Escape puts the old one back.
        let field = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 40.0, rect.center().y - 14.0),
            egui::pos2(rect.right() - 8.0, rect.center().y + 14.0),
        );
        let id = ui.scope_id().with(("section_rename", row.number));
        let te = ui.put(
            field,
            egui::TextEdit::singleline(name)
                .id(id)
                .align(egui::Align2::LEFT_CENTER)
                .desired_width(field.width()),
        );
        if focus {
            te.request_focus();
            if let Some(mut st) = egui::text_edit::TextEditState::load(ui.ctx(), id) {
                st.cursor
                    .set_char_range(Some(egui::text::CCursorRange::select_all_str(name)));
                st.store(ui.ctx(), id);
            }
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            return Some(RowAction::Cancel);
        }
        let clicked_off = !te.has_focus() && !focus && ui.input(|i| i.pointer.any_pressed());
        if te.lost_focus() || clicked_off {
            return Some(RowAction::Commit);
        }
        return None;
    }
    let mut act = r.clicked().then_some(RowAction::Open);
    let mut tools = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(egui::Rect::from_min_size(
                egui::pos2(buttons_left, rect.center().y - 14.0),
                vec2(buttons_w, 28.0),
            ))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    tools.spacing_mut().item_spacing.x = 2.0;
    if widgets::icon_button(&mut tools, Icon::Edit, "Rename this section").clicked() {
        act = Some(RowAction::Rename);
    }
    let up = if row.can_up {
        "Move this section earlier"
    } else {
        "This is already the first section"
    };
    if widgets::icon_button_ex(&mut tools, Icon::Up, up, false, row.can_up).clicked() {
        act = Some(RowAction::Up);
    }
    let down = if row.can_down {
        "Move this section later"
    } else {
        "This is already the last section"
    };
    if widgets::icon_button_ex(&mut tools, Icon::Down, down, false, row.can_down).clicked() {
        act = Some(RowAction::Down);
    }
    act
}

/// A large rounded button with an optional icon before its label.
#[allow(clippy::too_many_arguments)]
fn big_button(
    ui: &mut egui::Ui,
    w: f32,
    icon: Option<Icon>,
    label: &str,
    fill: Color32,
    hover: Color32,
    enabled: bool,
    tip: &str,
) -> bool {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, r) = ui.allocate_exact_size(vec2(w, 40.0), sense);
    let bg = match (enabled, r.is_pointer_button_down_on(), r.hovered()) {
        (false, ..) => with_alpha(surface_3(), 160),
        (_, true, _) => mix(fill, bg(), 0.3),
        (_, _, true) => hover,
        _ => fill,
    };
    let fg = if enabled {
        Color32::WHITE
    } else {
        text_faint()
    };
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(8), bg);
    let font = FontId::proportional(14.5);
    let galley = p.layout_no_wrap(label.to_string(), font.clone(), fg);
    let icon_w = if icon.is_some() { 18.0 + 8.0 } else { 0.0 };
    let total = icon_w + galley.size().x;
    let x0 = rect.center().x - total / 2.0;
    if let Some(icon) = icon {
        icons::paint(
            p,
            egui::Rect::from_center_size(egui::pos2(x0 + 9.0, rect.center().y), vec2(18.0, 18.0)),
            icon,
            fg,
        );
    }
    p.galley(
        egui::pos2(x0 + icon_w, rect.center().y - galley.size().y / 2.0),
        galley,
        fg,
    );
    r.on_hover_text(tip).clicked()
}
