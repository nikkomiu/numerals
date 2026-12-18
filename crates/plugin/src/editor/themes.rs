//! The Theme pane in Settings: the theme in use and what can be done with it, the themes to
//! pick from, then its settings and colours.

use super::theme::*;
use super::widgets;
use crate::look::{self, Rgb, SavedThemes, Theme};
use egui::color_picker::{Alpha, color_edit_button_srgba};
use egui::{CornerRadius, RichText, Stroke};
use std::time::Duration;
use web_time::Instant;

/// What the header card is asking for, beyond its buttons.
#[derive(Default, Clone, Copy, PartialEq)]
enum Asking {
    #[default]
    Nothing,
    SaveAs,
    Rename,
    Delete,
}

/// The Theme pane's own state.
#[derive(Default)]
pub struct ThemesUi {
    saved: SavedThemes,
    listed_at: Option<Instant>,
    asking: Asking,
    /// The name being typed, and whether its field still needs the keyboard.
    name: String,
    focus: bool,
    note: Option<String>,
    /// Set by the Export button, for the editor to ask where to.
    pub export: bool,
}

impl ThemesUi {
    /// List the folder again now and then, so themes copied into it show up.
    fn refresh(&mut self, force: bool) {
        if force
            || self
                .listed_at
                .is_none_or(|t| t.elapsed() > Duration::from_secs(3))
        {
            self.saved = look::saved();
            self.listed_at = Some(Instant::now());
        }
    }

    fn saved_named(&self, name: &str) -> Option<&look::SavedTheme> {
        self.saved
            .themes
            .iter()
            .find(|t| t.theme.preset.eq_ignore_ascii_case(name.trim()))
    }

    fn ask(&mut self, what: Asking, name: String) {
        self.asking = what;
        self.name = name;
        self.focus = true;
        self.note = None;
    }
}

/// The theme as it was saved (or built in), to tell whether it has been changed since.
fn original(st: &ThemesUi, theme: &Theme) -> Option<Theme> {
    if Theme::is_builtin(&theme.preset) {
        Some(Theme::preset(&theme.preset))
    } else {
        st.saved_named(&theme.preset).map(|t| t.theme.clone())
    }
}

/// A bordered group that stands out from the Settings window.
fn group<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(surface())
        .stroke(Stroke::new(1.0, border()))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical(add).inner
        })
        .inner
}

/// The chord colours of a theme, as a strip of dots.
fn dots(painter: &egui::Painter, at: egui::Pos2, theme: &Theme) {
    for (i, c) in theme.chords.iter().enumerate() {
        painter.circle_filled(at + egui::vec2(i as f32 * 11.0 + 4.0, 0.0), 4.0, c.0);
    }
}

/// The theme in use: its name, where it is from, and what can be done with it.
fn current(ui: &mut egui::Ui, theme: &mut Theme, st: &mut ThemesUi) {
    let builtin = Theme::is_builtin(&theme.preset);
    let saved = st.saved_named(&theme.preset).cloned();
    let changed = original(st, theme).is_some_and(|o| o != *theme);
    group(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(&theme.preset)
                    .size(16.0)
                    .strong()
                    .color(text()),
            );
            let kind = if builtin {
                "Built in"
            } else if saved.is_some() {
                "Saved"
            } else {
                "Not saved"
            };
            ui.label(RichText::new(kind).small().color(text_faint()));
            if changed {
                ui.label(RichText::new("\u{b7} Edited").small().color(warning()));
            }
        });
        ui.add_space(8.0);
        match st.asking {
            Asking::Nothing => actions(ui, theme, st, saved.as_ref(), changed),
            Asking::SaveAs | Asking::Rename => naming(ui, theme, st, saved.as_ref()),
            Asking::Delete => deleting(ui, theme, st, saved.as_ref()),
        }
        if let Some(n) = &st.note {
            ui.add_space(4.0);
            ui.label(RichText::new(n).small().color(text_muted()));
        }
    });
}

fn actions(
    ui: &mut egui::Ui,
    theme: &mut Theme,
    st: &mut ThemesUi,
    saved: Option<&look::SavedTheme>,
    changed: bool,
) {
    ui.horizontal_wrapped(|ui| {
        if changed && saved.is_some() && widgets::primary_button(ui, "Save").clicked() {
            st.note = Some(match look::save(theme) {
                Ok(_) => "Saved.".into(),
                Err(e) => format!("Could not save the theme: {e}"),
            });
            st.refresh(true);
        }
        if ui
            .button("Save as\u{2026}")
            .on_hover_text("Keep these colours and settings as a theme of their own")
            .clicked()
        {
            st.ask(Asking::SaveAs, format!("{} copy", theme.preset));
        }
        if saved.is_some() && ui.button("Rename").clicked() {
            st.ask(Asking::Rename, theme.preset.clone());
        }
        if ui
            .button("Export\u{2026}")
            .on_hover_text("Write these colours and settings to a file you choose, to share")
            .clicked()
        {
            st.export = true;
        }
        if changed
            && widgets::ghost_button(ui, "Revert")
                .on_hover_text("Go back to the theme as it was")
                .clicked()
            && let Some(o) = original(st, theme)
        {
            *theme = o;
            st.note = None;
        }
        if saved.is_some()
            && widgets::ghost_button(ui, RichText::new("Delete").color(danger_bright())).clicked()
        {
            st.ask(Asking::Delete, String::new());
        }
    });
}

/// The name field for Save as and Rename.
fn naming(
    ui: &mut egui::Ui,
    theme: &mut Theme,
    st: &mut ThemesUi,
    saved: Option<&look::SavedTheme>,
) {
    let rename = st.asking == Asking::Rename;
    let mut done = false;
    let mut cancel = false;
    ui.horizontal(|ui| {
        let field = ui.add(
            egui::TextEdit::singleline(&mut st.name)
                .desired_width(190.0)
                .hint_text("Theme name"),
        );
        if std::mem::take(&mut st.focus) {
            field.request_focus();
        }
        let name = st.name.trim().to_string();
        let taken = st.saved_named(&name).is_some()
            && !(rename && name.eq_ignore_ascii_case(&theme.preset));
        let ok = !name.is_empty() && !Theme::is_builtin(&name) && !(rename && taken);
        let label = match (rename, taken) {
            (true, _) => "Rename",
            (false, true) => "Replace",
            (false, false) => "Save",
        };
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let clicked = ui
            .add_enabled_ui(ok, |ui| widgets::primary_button(ui, label))
            .inner
            .on_disabled_hover_text("Use a name no other theme has")
            .clicked();
        done = ok && (clicked || enter);
        cancel = widgets::ghost_button(ui, "Cancel").clicked()
            || ui.input(|i| i.key_pressed(egui::Key::Escape));
    });
    if done {
        let name = st.name.trim().to_string();
        let result = match saved {
            Some(s) if rename => look::rename(s, &name),
            _ => {
                let mut t = theme.clone();
                t.preset = name.clone();
                look::save(&t)
            }
        };
        match result {
            Ok(_) => {
                theme.preset = name;
                st.note = Some(if rename { "Renamed." } else { "Saved." }.into());
                st.asking = Asking::Nothing;
            }
            Err(e) => st.note = Some(format!("Could not save the theme: {e}")),
        }
        st.refresh(true);
    } else if cancel {
        st.asking = Asking::Nothing;
        st.note = None;
    }
}

fn deleting(ui: &mut egui::Ui, theme: &Theme, st: &mut ThemesUi, saved: Option<&look::SavedTheme>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Delete this theme's file?").color(text()));
        if widgets::danger_button(ui, "Delete").clicked()
            && let Some(s) = saved
        {
            st.note = Some(match std::fs::remove_file(&s.path) {
                Ok(()) => format!(
                    "Deleted {}. Its colours stay until you pick another.",
                    theme.preset
                ),
                Err(e) => format!("Could not delete {}: {e}", s.path.display()),
            });
            st.asking = Asking::Nothing;
            st.refresh(true);
        }
        if widgets::ghost_button(ui, "Keep").clicked() {
            st.asking = Asking::Nothing;
        }
    });
}

/// A theme to pick: its name over its chord colours, on its own background.
fn tile(ui: &mut egui::Ui, t: &Theme, on: bool, w: f32) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(egui::vec2(w, 46.0), egui::Sense::click());
    let p = ui.painter();
    p.rect_filled(r, 8.0, t.background.0);
    let edge = if on {
        Stroke::new(2.0, primary())
    } else if resp.hovered() {
        Stroke::new(1.0, text_muted())
    } else {
        Stroke::new(1.0, border())
    };
    p.rect_stroke(r, 8.0, edge, egui::StrokeKind::Inside);
    p.with_clip_rect(r.shrink(4.0).intersect(ui.clip_rect()))
        .text(
            r.min + egui::vec2(10.0, 7.0),
            egui::Align2::LEFT_TOP,
            &t.preset,
            egui::FontId::proportional(13.0),
            t.text.0,
        );
    dots(p, r.min + egui::vec2(10.0, 33.0), t);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Tiles three to a row. Returns the one clicked.
fn tiles(ui: &mut egui::Ui, id: &str, themes: &[Theme], used: &str) -> Option<Theme> {
    let mut pick = None;
    let w = ((ui.available_width() - 16.0) / 3.0).floor();
    egui::Grid::new(id).spacing([8.0, 8.0]).show(ui, |ui| {
        for (i, t) in themes.iter().enumerate() {
            if tile(ui, t, used.eq_ignore_ascii_case(&t.preset), w).clicked() {
                pick = Some(t.clone());
            }
            if (i + 1) % 3 == 0 {
                ui.end_row();
            }
        }
    });
    pick
}

fn library(ui: &mut egui::Ui, theme: &mut Theme, st: &mut ThemesUi) {
    let builtin: Vec<Theme> = Theme::PRESETS.iter().map(|n| Theme::preset(n)).collect();
    let mine: Vec<Theme> = st.saved.themes.iter().map(|t| t.theme.clone()).collect();
    widgets::caption(ui, "Built in");
    let mut pick = tiles(ui, "builtin_themes", &builtin, &theme.preset);
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        widgets::caption(ui, "Saved");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::ghost_button(ui, RichText::new("Open folder").small())
                .on_hover_text("Theme files are plain JSON: add one by copying it in here")
                .clicked()
            {
                let dir = look::themes_dir();
                let r =
                    std::fs::create_dir_all(&dir).and_then(|_| super::print::open_in_viewer(&dir));
                if let Err(e) = r {
                    st.note = Some(format!("Could not open {}: {e}", dir.display()));
                }
            }
        });
    });
    if mine.is_empty() {
        ui.label(
            RichText::new("None yet. Use Save as\u{2026} above to keep a theme.")
                .small()
                .color(text_faint()),
        );
    } else {
        pick = tiles(ui, "saved_themes", &mine, &theme.preset).or(pick);
    }
    if !st.saved.unreadable.is_empty() {
        ui.label(
            RichText::new(format!(
                "Could not read: {}",
                st.saved.unreadable.join(", ")
            ))
            .small()
            .color(warning()),
        );
    }
    if let Some(t) = pick {
        *theme = t;
        st.asking = Asking::Nothing;
        st.note = None;
    }
}

fn pick(ui: &mut egui::Ui, label: &str, c: &mut Rgb, w: f32) {
    ui.vertical(|ui| {
        ui.set_width(w);
        let mut col = c.0;
        if color_edit_button_srgba(ui, &mut col, Alpha::Opaque).changed() {
            *c = Rgb(col);
        }
        ui.label(RichText::new(label).small().color(text_muted()));
    });
}

/// Colour pickers in rows of `per_row` (a wrapped row would not wrap these columns).
fn picks(ui: &mut egui::Ui, id: &str, per_row: usize, items: Vec<(String, &mut Rgb)>) {
    let w = if per_row > 5 { 44.0 } else { 62.0 };
    egui::Grid::new(id).spacing([6.0, 8.0]).show(ui, |ui| {
        for (i, (label, c)) in items.into_iter().enumerate() {
            pick(ui, &label, c, w);
            if (i + 1) % per_row == 0 {
                ui.end_row();
            }
        }
    });
}

fn numbered(colours: &mut [Rgb; 7]) -> Vec<(String, &mut Rgb)> {
    colours
        .iter_mut()
        .enumerate()
        .map(|(i, c)| ((i + 1).to_string(), c))
        .collect()
}

/// One appearance setting as a knob with its value and name.
fn knob(
    ui: &mut egui::Ui,
    label: &str,
    v: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    tip: &str,
) {
    // Where each knob rests: the middle of the range for the ones that centre on 1.0.
    let default = if range.contains(&1.0) {
        1.0
    } else {
        *range.end()
    };
    let readout = format!("{:.2}", *v);
    widgets::knob_cell(
        ui,
        label,
        v,
        range,
        default,
        primary(),
        false,
        &readout,
        &format!("{tip}. Drag to turn (Shift for fine), double-click to reset."),
    );
}

pub(super) fn theme_pane(ui: &mut egui::Ui, theme: &mut Theme, st: &mut ThemesUi) {
    egui::ScrollArea::vertical()
        .id_salt("theme_pane")
        .max_height(ui.available_height())
        .auto_shrink([false, true])
        .show(ui, |ui| {
            // Room for the scroll bar beside the cards.
            ui.set_max_width(ui.available_width() - 10.0);
            st.refresh(false);
            current(ui, theme, st);
            ui.add_space(12.0);
            library(ui, theme, st);
            ui.add_space(14.0);

            widgets::caption(ui, "Appearance");
            ui.add_space(2.0);
            group(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 8.0);
                    {
                        knob(
                            ui,
                            "Saturation",
                            &mut theme.saturation,
                            0.0..=2.0,
                            "0 is grey, 1 as picked",
                        );
                        knob(
                            ui,
                            "Brightness",
                            &mut theme.brightness,
                            0.5..=1.5,
                            "Every colour, lighter or darker",
                        );
                        knob(
                            ui,
                            "Glass opacity",
                            &mut theme.overlay_opacity,
                            0.3..=1.0,
                            "How solid the inspector, menus and popups are over what's behind them",
                        );
                        knob(
                            ui,
                            "Grid shading",
                            &mut theme.shading,
                            0.0..=2.0,
                            "How strongly chord colours shade the melody grid",
                        );
                        knob(
                            ui,
                            "Animation speed",
                            &mut theme.animation,
                            0.0..=2.0,
                            "0 turns animations off; 2 is twice as fast",
                        );
                    }
                });
                ui.add_space(6.0);
                let mut dark = theme.dark_piano();
                if widgets::switch(ui, &mut dark, "Dark piano keys").changed() {
                    theme.piano_dark = Some(dark);
                }
            });
            ui.add_space(14.0);

            widgets::caption(ui, "Chord colours");
            ui.add_space(2.0);
            group(ui, |ui| {
                picks(ui, "chord_colours", 7, numbered(&mut theme.chords));
                ui.add_space(8.0);
                let mut same = theme.melody.is_none();
                if widgets::switch(ui, &mut same, "Melody rows use these too").changed() {
                    theme.melody = if same { None } else { Some(theme.chords) };
                }
                if let Some(m) = &mut theme.melody {
                    ui.add_space(6.0);
                    ui.label(RichText::new("Melody rows").small().color(text_muted()));
                    picks(ui, "melody_colours", 7, numbered(m));
                }
            });
            ui.add_space(14.0);

            widgets::caption(ui, "Interface colours");
            ui.add_space(2.0);
            let t = &mut *theme;
            let groups: [(&str, Vec<(String, &mut Rgb)>); 4] = [
                (
                    "Surfaces",
                    vec![
                        ("Back".into(), &mut t.background),
                        ("Surface".into(), &mut t.surface),
                        ("Raised".into(), &mut t.surface_2),
                        ("Raised 2".into(), &mut t.surface_3),
                        ("Border".into(), &mut t.border),
                    ],
                ),
                (
                    "Text",
                    vec![
                        ("Main".into(), &mut t.text),
                        ("Muted".into(), &mut t.text_muted),
                        ("Faint".into(), &mut t.text_faint),
                    ],
                ),
                (
                    "Highlights",
                    vec![
                        ("Accent".into(), &mut t.accent),
                        ("Cursor".into(), &mut t.cursor),
                        ("Playhead".into(), &mut t.playhead),
                        ("Palette".into(), &mut t.hover_palette),
                        ("Staff".into(), &mut t.hover_main),
                    ],
                ),
                (
                    "Status",
                    vec![
                        ("Success".into(), &mut t.success),
                        ("Danger".into(), &mut t.danger),
                        ("Warning".into(), &mut t.warning),
                    ],
                ),
            ];
            group(ui, |ui| {
                for (i, (name, items)) in groups.into_iter().enumerate() {
                    if i > 0 {
                        ui.add_space(8.0);
                    }
                    ui.label(RichText::new(name).small().strong().color(text()));
                    picks(ui, name, 5, items);
                }
            });
            ui.add_space(8.0);
            ui.label(
                RichText::new("Changes apply right away.")
                    .small()
                    .color(text_faint()),
            );
        });
}
