//! App bar (with the section menu), inspector, palette, outputs, and status line.

use super::icons::{self, Icon};
use super::theme::*;
use super::widgets::{
    self, caption, card, chord_chip, icon_button, icon_toggle, pill, segmented, vsep, window_button,
};
use super::{NumeralsEditor, PaletteTab};
use crate::prefs::Audition;
use egui::{RichText, vec2};
use nice_plug::prelude::Param;
use numerals_model::{Lane, MAX_TEMPO, METERS, MIN_TEMPO, PlayMode, Song};
use numerals_sequencer::ClockSource;
use numerals_theory::{
    ChordSize, Key, Mode, SecondaryKind, Sus, build, label, palette, parse_progression, symbol,
};
use std::sync::atomic::Ordering;
use std::time::Duration;

/// Width of a progression card's contents; every card is the same width.
const CARD_W: f32 = 230.0;
const CHIP_H: f32 = 28.0;
const CHIP_MIN_W: f32 = 40.0;
const CHIP_GAP: f32 = 3.0;

/// How a progression of `n` chords splits into lines on a card: (chords per line, lines). Lines
/// hold as even a share as they can.
fn chip_lines(n: usize) -> (usize, usize) {
    let fit = (((CARD_W + CHIP_GAP) / (CHIP_MIN_W + CHIP_GAP)).floor() as usize).max(1);
    let lines = n.div_ceil(fit).max(1);
    (n.div_ceil(lines).max(1), lines)
}

/// What a progression card can do, from a click (insert) or its right-click menu.
#[derive(Debug, Clone, Copy, PartialEq)]
enum CardAction {
    Insert,
    ToSong,
    ToLibrary,
    Delete,
}

impl CardAction {
    fn label(self) -> &'static str {
        match self {
            CardAction::Insert => "Insert, one chord per bar",
            CardAction::ToSong => "Add to this song",
            CardAction::ToLibrary => "Save to my progressions",
            CardAction::Delete => "Delete",
        }
    }
}

/// Progressions as cards of one width, in as many columns as fit. Long ones wrap onto more
/// lines, the chords spread evenly. A click inserts; right-click offers `menu`. Returns the
/// card and what was asked of it.
fn progression_cards(
    ui: &mut egui::Ui,
    key: &Key,
    all: &[(String, Vec<numerals_theory::Chord>)],
    menu: &[CardAction],
    salt: &str,
) -> Option<(usize, CardAction)> {
    let gap = 10.0;
    let outer = CARD_W + 22.0;
    let per_row = ((ui.available_width() + gap) / (outer + gap))
        .floor()
        .max(1.0) as usize;
    let mut picked = None;
    for (r, row) in all.chunks(per_row).enumerate() {
        let lines = row
            .iter()
            .map(|(_, c)| chip_lines(c.len()).1)
            .max()
            .unwrap_or(1);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (j, (name, chords)) in row.iter().enumerate() {
                let idx = r * per_row + j;
                let shown = ui.scope(|ui| {
                    card(ui, |ui| {
                        ui.set_width(CARD_W);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(name).strong().color(text()));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if icon_button(ui, Icon::Plus, CardAction::Insert.label())
                                        .clicked()
                                    {
                                        picked = Some((idx, CardAction::Insert));
                                    }
                                },
                            );
                        });
                        if chords.is_empty() {
                            ui.label(
                                RichText::new("Can't read these chords")
                                    .small()
                                    .color(ui.visuals().error_fg_color),
                            );
                            return;
                        }
                        let (per, _) = chip_lines(chords.len());
                        let w = (CARD_W - CHIP_GAP * (per - 1) as f32) / per as f32;
                        ui.spacing_mut().item_spacing = vec2(CHIP_GAP, CHIP_GAP);
                        for line in chords.chunks(per) {
                            ui.horizontal(|ui| {
                                for c in line {
                                    let t = label(key, c).unwrap_or_default();
                                    let r =
                                        chord_chip(ui, &t, "", c.degree, vec2(w, CHIP_H), false);
                                    if r.hovered() {
                                        super::keyboard::hover_palette(ui.ctx(), *c);
                                    }
                                    if r.clicked() {
                                        picked = Some((idx, CardAction::Insert));
                                    }
                                }
                            });
                        }
                        // Cards in a row share a height.
                        let mine = chip_lines(chords.len()).1;
                        if mine < lines {
                            ui.add_space((CHIP_H + CHIP_GAP) * (lines - mine) as f32);
                        }
                    });
                });
                if menu.len() > 1 {
                    let resp = ui.interact(
                        shown.response.rect,
                        egui::Id::unique(("progression_card", salt, idx)),
                        egui::Sense::click(),
                    );
                    resp.context_menu(|ui| {
                        for a in menu {
                            if ui.button(a.label()).clicked() {
                                picked = Some((idx, *a));
                                ui.close();
                            }
                        }
                    });
                }
            }
        });
        ui.add_space(gap);
    }
    picked
}

/// The new-progression form under the Progressions tab's toolbar.
#[derive(Debug, Clone, Default)]
pub(super) struct ProgressionForm {
    name: String,
    chords: String,
    /// Save with this song instead of in the user's own list.
    to_song: bool,
}

impl NumeralsEditor {
    fn progressions_tab(&mut self, ui: &mut egui::Ui, song: &Song) {
        let key = song.active().key;
        let bar = song.active().ticks_per_bar();
        let parse = |list: &[numerals_model::CustomProgression]| -> Vec<_> {
            list.iter()
                .map(|p| {
                    let chords = parse_progression(&key, &p.chords).unwrap_or_default();
                    (p.name.clone(), chords)
                })
                .collect()
        };
        ui.horizontal(|ui| {
            if self.prog_form.is_none()
                && widgets::ghost_button(ui, "+  New progression")
                    .on_hover_text("Save a progression of your own, for this song or every song")
                    .clicked()
            {
                self.prog_form = Some(ProgressionForm::default());
            }
            ui.label(
                RichText::new("Right-click a progression for more. Edit yours in Settings.")
                    .small()
                    .color(text_faint()),
            );
        });
        ui.add_space(8.0);
        if let Some(form) = &mut self.prog_form {
            let mut done = None;
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut form.name)
                            .hint_text("Name")
                            .desired_width(150.0),
                    );
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut form.chords)
                            .hint_text("I V vi IV")
                            .font(egui::TextStyle::Monospace)
                            .desired_width(220.0),
                    );
                    let parsed = parse_progression(&key, &form.chords);
                    let ok = matches!(&parsed, Ok(c) if !c.is_empty());
                    segmented(
                        ui,
                        &mut form.to_song,
                        &[(false, "My progressions"), (true, "This song")],
                    );
                    let save = ui.add_enabled(ok, egui::Button::new("Save"));
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ok && (save.clicked() || enter) {
                        done = Some(true);
                    }
                    if widgets::ghost_button(ui, "Cancel").clicked() {
                        done = Some(false);
                    }
                });
                if let Err(e) = parse_progression(&key, &form.chords)
                    && !form.chords.trim().is_empty()
                {
                    ui.label(
                        RichText::new(e.to_string())
                            .small()
                            .color(ui.visuals().error_fg_color),
                    );
                }
            });
            ui.add_space(10.0);
            match done {
                Some(true) => {
                    let form = self.prog_form.take().unwrap_or_default();
                    let chords = form.chords.trim().to_string();
                    let name = match form.name.trim() {
                        "" => chords.clone(),
                        n => n.to_string(),
                    };
                    let p = numerals_model::CustomProgression { name, chords };
                    if form.to_song {
                        self.edit(|song| song.progressions.push(p));
                    } else {
                        self.library.push(p);
                        self.save_library();
                    }
                }
                Some(false) => self.prog_form = None,
                None => {}
            }
        }

        use CardAction::*;
        let mine = parse(&self.library);
        if !mine.is_empty() {
            caption(ui, "My progressions");
            ui.add_space(4.0);
            if let Some((i, a)) =
                progression_cards(ui, &key, &mine, &[Insert, ToSong, Delete], "mine")
            {
                match a {
                    Insert => self.insert_many(&mine[i].1, bar),
                    ToSong => {
                        let p = self.library[i].clone();
                        self.edit(|song| song.progressions.push(p));
                    }
                    Delete => {
                        self.library.remove(i);
                        self.save_library();
                    }
                    ToLibrary => {}
                }
            }
        }
        let in_song = parse(&song.progressions);
        if !in_song.is_empty() {
            caption(ui, "In this song");
            ui.add_space(4.0);
            if let Some((i, a)) =
                progression_cards(ui, &key, &in_song, &[Insert, ToLibrary, Delete], "song")
            {
                match a {
                    Insert => self.insert_many(&in_song[i].1, bar),
                    ToLibrary => {
                        self.library.push(song.progressions[i].clone());
                        self.save_library();
                    }
                    Delete => self.edit(|song| {
                        if i < song.progressions.len() {
                            song.progressions.remove(i);
                        }
                    }),
                    ToSong => {}
                }
            }
        }
        if !mine.is_empty() || !in_song.is_empty() {
            caption(ui, "Common progressions");
            ui.add_space(4.0);
        }
        let builtin: Vec<_> = palette::progressions(key.mode)
            .into_iter()
            .filter_map(|p| {
                parse_progression(&key, p.chords)
                    .ok()
                    .map(|c| (p.name.to_string(), p.chords.to_string(), c))
            })
            .collect();
        let all: Vec<_> = builtin
            .iter()
            .map(|(n, _, c)| (n.clone(), c.clone()))
            .collect();
        if let Some((i, a)) =
            progression_cards(ui, &key, &all, &[Insert, ToSong, ToLibrary], "common")
        {
            let p = numerals_model::CustomProgression {
                name: builtin[i].0.clone(),
                chords: builtin[i].1.clone(),
            };
            match a {
                Insert => self.insert_many(&builtin[i].2, bar),
                ToSong => self.edit(|song| song.progressions.push(p)),
                ToLibrary => {
                    self.library.push(p);
                    self.save_library();
                }
                Delete => {}
            }
        }
    }

    fn save_library(&mut self) {
        if let Err(e) = crate::library::save(&self.library) {
            self.say(format!("Could not save your progressions: {e}"));
        }
    }
}

/// Tabs on a darker strip that runs the panel's full width, over a full-width line. The open
/// tab is a raised tab joined to the panel below it.
pub(super) fn tab_header<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    value: &mut T,
    tabs: &[(T, &str)],
    note: &str,
    icons: &[Icon],
) {
    let h = 36.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), egui::Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, 0, bg());
    let line_y = rect.bottom() - 0.5;
    p.hline(rect.x_range(), line_y, egui::Stroke::new(1.0, border()));
    let font = egui::FontId::proportional(13.5);
    let mut x = rect.left() + 10.0;
    // With icons to fall back on, the names give way to them when they would not fit.
    let names_w: f32 = tabs
        .iter()
        .map(|(_, n)| {
            p.layout_no_wrap(n.to_string(), font.clone(), text())
                .size()
                .x
                + 30.0
        })
        .sum();
    let compact = !icons.is_empty() && names_w + 20.0 > rect.width();
    // The inspector's tabs (the ones with icons) are centred; the palette's start at the left.
    if !icons.is_empty() {
        let total = if compact {
            tabs.len() as f32 * 42.0 - 2.0
        } else {
            names_w - 2.0
        };
        x = rect.center().x - total / 2.0;
    }
    for (i, (tab, name)) in tabs.iter().enumerate() {
        let galley = p.layout_no_wrap(name.to_string(), font.clone(), text());
        let tab_w = if compact {
            40.0
        } else {
            galley.size().x + 28.0
        };
        let tab_rect = egui::Rect::from_min_max(
            egui::pos2(x, rect.top() + 6.0),
            egui::pos2(x + tab_w, rect.bottom()),
        );
        x = tab_rect.right() + 2.0;
        let r = ui.interact(
            tab_rect,
            ui.scope_id().with(("palette_tab", *name)),
            egui::Sense::click(),
        );
        let open = *value == *tab;
        let radius = egui::CornerRadius {
            nw: 7,
            ne: 7,
            sw: 0,
            se: 0,
        };
        if open {
            p.rect_filled(tab_rect, radius, surface());
            // Sides and top, leaving the bottom open into the panel.
            let t = tab_rect.shrink2(vec2(0.5, 0.0));
            let mut path = vec![t.left_bottom()];
            path.extend(rounded_top(t, 7.0));
            path.push(t.right_bottom());
            p.add(egui::Shape::line(path, egui::Stroke::new(1.0, border())));
            p.hline(
                tab_rect.x_range().shrink(1.0),
                line_y,
                egui::Stroke::new(1.5, surface()),
            );
        } else if r.hovered() {
            p.rect_filled(tab_rect.shrink2(vec2(0.0, 2.0)), radius, surface_2());
        }
        let fg = if open || r.hovered() {
            text()
        } else {
            text_muted()
        };
        if compact {
            icons::paint(
                &p,
                egui::Rect::from_center_size(tab_rect.center() + vec2(0.0, 1.0), vec2(16.0, 16.0)),
                icons[i],
                fg,
            );
            r.clone().on_hover_text(*name);
        } else {
            p.galley_with_override_text_color(
                tab_rect.center() - galley.size() / 2.0 + vec2(0.0, 1.0),
                galley,
                fg,
            );
        }
        if r.clicked() {
            *value = *tab;
        }
    }
    p.text(
        egui::pos2(rect.right() - 12.0, rect.center().y + 2.0),
        egui::Align2::RIGHT_CENTER,
        note,
        egui::FontId::proportional(11.5),
        text_faint(),
    );
}

/// The top edge of `r` with rounded corners of radius `rad`, left to right.
fn rounded_top(r: egui::Rect, rad: f32) -> Vec<egui::Pos2> {
    let mut pts = Vec::new();
    let arc = |c: egui::Pos2, from: f32, to: f32, pts: &mut Vec<egui::Pos2>| {
        for i in 0..=6 {
            let a = from + (to - from) * i as f32 / 6.0;
            pts.push(c + rad * vec2(a.cos(), a.sin()));
        }
    };
    use std::f32::consts::PI;
    arc(
        egui::pos2(r.left() + rad, r.top() + rad),
        PI,
        1.5 * PI,
        &mut pts,
    );
    arc(
        egui::pos2(r.right() - rad, r.top() + rad),
        1.5 * PI,
        2.0 * PI,
        &mut pts,
    );
    pts
}

/// Whether `at` was on an interactive widget other than `except` in `layer` last frame.
fn on_control(ctx: &egui::Context, layer: egui::LayerId, except: egui::Id, at: egui::Pos2) -> bool {
    ctx.viewport(|v| {
        v.prev_pass.widgets.get_layer(layer).any(|w| {
            w.id != except
                && w.enabled
                && (w.sense.senses_click() || w.sense.senses_drag())
                && w.interact_rect.contains(at)
        })
    })
}

impl NumeralsEditor {
    /// The top bar: app mark, file menu, undo, transport, and the panel toggles.
    pub(super) fn app_bar(&mut self, ui: &mut egui::Ui, song: &Song) {
        use super::chrome::{self, WinCmd};
        // The bar's whole height, frame margin included: the tempo, key and meter fill it.
        let full = ui.max_rect().expand2(vec2(0.0, 8.0)).y_range();
        // In the app, the bar is the title bar: drag it to move the window, double-click to
        // maximize. Widgets added after this take the clicks over it.
        if self.standalone && !chrome::MOBILE {
            let area = ui.max_rect().expand2(vec2(12.0, 8.0));
            let r = ui.interact(
                area,
                ui.scope_id().with("title_bar"),
                egui::Sense::click_and_drag(),
            );
            // Presses on a control (a button, the tempo, a menu) are the control's, not a move.
            let on_control = |at: egui::Pos2| on_control(ui.ctx(), r.layer_id, r.id, at);
            let pressed_at = ui.input(|i| i.pointer.press_origin());
            let background = pressed_at.is_none_or(|at| !on_control(at));
            if r.double_clicked() && background {
                self.win_cmds.push(WinCmd::ToggleMaximize);
            }
            if background {
                self.track_drag(&r, WinCmd::MoveStart);
            }
        }
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if self.standalone {
                ui.add_space(chrome::LEFT_INSET);
            }
            // The phone's bar keeps its room for the controls: no mark, no name.
            if !chrome::MOBILE {
                let (rect, _) = ui.allocate_exact_size(vec2(30.0, 30.0), egui::Sense::hover());
                icons::logo(ui.painter(), rect);
                ui.add_space(4.0);
                // A host shows the plugin's name in its own frame.
                if self.standalone {
                    ui.label(RichText::new("Numerals").strong().size(15.0).color(text()));
                }
            }
            if let Some(p) = self.file_path.as_ref().and_then(|p| p.file_stem()) {
                let dot = if chrome::MOBILE { "" } else { "· " };
                ui.label(
                    RichText::new(format!("{dot}{}", p.to_string_lossy()))
                        .color(text_muted())
                        .size(13.0),
                );
            }
            ui.add_space(8.0);
            if self.system_menu.is_none() {
                self.app_menus(ui, song);
            }
            let left_end = ui.cursor().min.x;

            // Tempo, key, meter and play mode, centred in the window (but never over the menus).
            let bar = ui.max_rect();
            let w = self.center_width;
            let cx = bar.center().x.max(left_end + 12.0 + w / 2.0);
            let rect =
                egui::Rect::from_center_size(egui::pos2(cx, bar.center().y), vec2(w, bar.height()));
            let inner = ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(rect)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    self.transport(ui, song);
                    ui.add_space(6.0);
                    // Key with tempo and meter, then the section: two dropdowns flush with
                    // the bar and with each other, so they read as one control in two parts.
                    ui.spacing_mut().item_spacing.x = 0.0;
                    self.key_cell(ui, full, song);
                    self.section_picker(ui, full, song);
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.min_rect().width()
                },
            );
            if (inner.inner - self.center_width).abs() > 0.5 {
                self.center_width = inner.inner;
                ui.ctx().request_repaint();
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if self.standalone && chrome::OWN_BUTTONS {
                    if window_button(ui, Icon::WinClose, "Close").clicked() {
                        self.win_cmds.push(WinCmd::Close);
                    }
                    if window_button(ui, Icon::WinMaximize, "Maximize").clicked() {
                        self.win_cmds.push(WinCmd::ToggleMaximize);
                    }
                    if window_button(ui, Icon::WinMinimize, "Minimize").clicked() {
                        self.win_cmds.push(WinCmd::Minimize);
                    }
                    vsep(ui);
                }
                // Right to left: the melody lane ends up leftmost.
                let p = &mut self.prefs;
                icon_toggle(ui, &mut p.inspector, Icon::Inspector, "Inspector (P)");
                icon_toggle(ui, &mut p.palette, Icon::Palette, "Chord palette");
                icon_toggle(
                    ui,
                    &mut p.keys,
                    Icon::Keys,
                    "Piano and fretboard: the notes that sound, and why",
                );
                icon_toggle(ui, &mut p.melody, Icon::PianoRoll, "Melody lane");
            });
        });
    }

    fn transport(&mut self, ui: &mut egui::Ui, song: &Song) {
        let linked = song.linked && !self.standalone;
        if !self.standalone {
            let mut l = song.linked;
            if icon_toggle(
                ui,
                &mut l,
                Icon::Link,
                "Linked: follow the host's tempo and transport. Unlinked: use the song tempo and the Play button.",
            )
            .changed()
            {
                self.shared.preview_playing.store(false, Ordering::Relaxed);
                self.edit(|song| song.linked = l);
            }
        }
        if !linked {
            let playing = self.shared.preview_playing.load(Ordering::Relaxed);
            let r = if playing {
                widgets::transport_button(ui, Icon::Stop, danger_bright(), true, "Stop (Space)")
            } else {
                widgets::transport_button(
                    ui,
                    Icon::Play,
                    widgets::PLAY_GREEN,
                    false,
                    "Play (Space)",
                )
            };
            if r.clicked() {
                self.shared
                    .preview_playing
                    .store(!playing, Ordering::Relaxed);
            }
        }
        self.record_toggle(ui, song);
        self.play_mode_toggle(ui, song);
    }

    /// Loop or Once, as one button like Play and Record: it shows the section's current mode
    /// (lit while looping), and a click switches to the other.
    fn play_mode_toggle(&mut self, ui: &mut egui::Ui, song: &Song) {
        let mode = song.active().play_mode;
        let (icon, on, tip, next) = match mode {
            PlayMode::Loop => (
                Icon::Loop,
                true,
                "Loop: the section repeats. Click to play it once instead.",
                PlayMode::Once,
            ),
            PlayMode::Once => (
                Icon::Once,
                false,
                "Once: the section plays through and stops. Click to loop it instead.",
                PlayMode::Loop,
            ),
        };
        if widgets::icon_button_ex(ui, icon, tip, on, true).clicked() {
            self.edit(|song| song.active_mut().play_mode = next);
        }
    }

    /// The key, tempo and meter dropdown. The cell names the key over the tempo and meter; the
    /// popup has the circle of fifths and the modes, then the tempo and the meter.
    fn key_cell(&mut self, ui: &mut egui::Ui, full: egui::Rangef, song: &Song) {
        let sec = song.active();
        let key = sec.key;
        let linked = song.linked && !self.standalone;
        let fmt = |v: f32| {
            if (v - v.round()).abs() < 0.05 {
                format!("{v:.0}")
            } else {
                format!("{v:.1}")
            }
        };
        let host = self.shared.status.tempo();
        let host_known = self.shared.status.source() == ClockSource::Host && host > 0.0;
        let tempo = if !linked {
            format!("{} BPM", fmt(song.unlinked_tempo_bpm))
        } else if host_known {
            format!("{host:.1} BPM")
        } else {
            "Host tempo".into()
        };
        let r = widgets::two_line_cell(
            ui,
            156.0,
            full,
            &format!("{}  {}", key.tonic_name(), key.mode.name()),
            &format!("{tempo} · {}/4", sec.beats_per_bar),
        );
        let r = r.on_hover_text("Key, tempo and meter of this section");

        let blur = self.popup_blur.clone();
        let host_meter = self
            .shared
            .status
            .time_sig()
            .filter(|&(n, d)| {
                !self.standalone
                    && d == 4
                    && n as u8 != sec.beats_per_bar
                    && METERS.contains(&(n as u8))
            })
            .map(|(n, _)| n as u8);
        let (mut new_key, mut new_tempo, mut new_meter) = (None, None, None);
        widgets::frosted_popup(&r, &blur, super::keypicker::SIZE + 8.0, |ui| {
            // Tempo on the left half, meter on the right: each a caption over a minus / value /
            // plus control, so a click steps through the values.
            ui.columns(2, |cols| {
                // Both controls have a fixed width, so they can be centred in their half.
                const BTN: f32 = 28.0;
                const GAP: f32 = 6.0;
                const VALUE: f32 = 52.0;
                const WIDTH: f32 = 2.0 * BTN + 2.0 * GAP + VALUE;
                let lead = |ui: &egui::Ui| ((ui.available_width() - WIDTH) / 2.0).max(0.0);
                cols[0].vertical_centered(|ui| {
                    caption(ui, "Tempo");
                    ui.add_space(2.0);
                    if linked {
                        ui.add_space(4.0);
                        ui.label(RichText::new(&tempo).color(text_muted()));
                        return;
                    }
                    let t0 = song.unlinked_tempo_bpm;
                    let mut t = f64::from(t0);
                    let (lo, hi) = (f64::from(MIN_TEMPO), f64::from(MAX_TEMPO));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = GAP;
                        ui.add_space(lead(ui));
                        if widgets::icon_button(ui, Icon::Minus, "Slower").clicked() {
                            t = (t - 1.0).max(lo);
                        }
                        ui.add_sized(
                            [VALUE, 24.0],
                            egui::DragValue::new(&mut t).range(lo..=hi).max_decimals(1),
                        )
                        .on_hover_text("Beats per minute. Drag or click to type.");
                        if widgets::icon_button(ui, Icon::Plus, "Faster").clicked() {
                            t = (t + 1.0).min(hi);
                        }
                    });
                    if (t as f32 - t0).abs() > f32::EPSILON {
                        new_tempo = Some(t as f32);
                    }
                });
                cols[1].vertical_centered(|ui| {
                    caption(ui, "Meter");
                    ui.add_space(2.0);
                    let at = METERS
                        .iter()
                        .position(|&m| m == sec.beats_per_bar)
                        .unwrap_or(2);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = GAP;
                        ui.add_space(lead(ui));
                        let down = widgets::icon_button_ex(
                            ui,
                            Icon::Minus,
                            "Fewer beats per bar",
                            false,
                            at > 0,
                        );
                        if down.clicked() {
                            new_meter = Some(METERS[at - 1]);
                        }
                        ui.add_sized(
                            [VALUE, 24.0],
                            egui::Label::new(
                                RichText::new(format!("{}/4", sec.beats_per_bar))
                                    .size(15.0)
                                    .color(text()),
                            ),
                        );
                        let up = widgets::icon_button_ex(
                            ui,
                            Icon::Plus,
                            "More beats per bar",
                            false,
                            at + 1 < METERS.len(),
                        );
                        if up.clicked() {
                            new_meter = Some(METERS[at + 1]);
                        }
                    });
                    if let Some(m) = host_meter
                        && ui
                            .small_button(format!("Match host ({m}/4)"))
                            .on_hover_text("Use the host's meter")
                            .clicked()
                    {
                        new_meter = Some(m);
                    }
                });
            });
            ui.add_space(8.0);
            new_key = super::keypicker::key_body(ui, key);
        });
        if let Some(k) = new_key.filter(|&k| k != key) {
            self.edit(|song| song.active_mut().key = k);
        }
        if let Some(t) = new_tempo {
            self.edit(|song| song.unlinked_tempo_bpm = t);
        }
        if let Some(m) = new_meter.filter(|&m| m != sec.beats_per_bar) {
            self.edit(|song| {
                let s = song.active_mut();
                s.beats_per_bar = m;
                s.sanitize();
            });
        }
    }

    /// The zoom: a slider that stops at set levels, and a menu of the common ones, which also
    /// reads out the level.
    fn zoom_controls(&mut self, ui: &mut egui::Ui) {
        let mut i = ZOOMS
            .iter()
            .enumerate()
            .min_by(|a, b| {
                (a.1 - self.prefs.zoom)
                    .abs()
                    .total_cmp(&(b.1 - self.prefs.zoom).abs())
            })
            .map_or(0, |(i, _)| i);
        let percent = |z: f32| format!("{}%", (z * 100.0).round());
        // Right to left: the menu, the slider, then its name.
        // Flush with the bar: no button box, just the percentage as text, lit when hovered.
        ui.scope(|ui| {
            let w = &mut ui.visuals_mut().widgets;
            for s in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
                s.bg_stroke = egui::Stroke::NONE;
                s.weak_bg_fill = egui::Color32::TRANSPARENT;
                s.bg_fill = egui::Color32::TRANSPARENT;
                s.expansion = 0.0;
            }
            egui::ComboBox::from_id_salt("zoom_levels")
                .width(46.0)
                .selected_text(egui::RichText::new(percent(ZOOMS[i])).color(text_muted()))
                .show_ui(ui, |ui| {
                    for (n, z) in ZOOMS.iter().enumerate() {
                        if COMMON_ZOOMS.contains(z) || n == i {
                            ui.selectable_value(&mut i, n, percent(*z));
                        }
                    }
                })
                .response
                .on_hover_text("Zoom to a common level. Ctrl or Cmd with + and - also zoom.");
        });
        let mut f = i as f32;
        let stops = ZOOMS.len();
        widgets::range_slider(
            ui,
            &mut f,
            0.0..=(stops - 1) as f32,
            120.0,
            purple(2),
            ZOOMS.iter().position(|z| *z == 1.0).unwrap_or(0) as f32,
            Some(stops),
        )
        .on_hover_text("Zoom the chord staff and melody grid. Double-click for 100%.");
        i = f.round() as usize;
        self.prefs.zoom = ZOOMS[i.min(ZOOMS.len() - 1)];
        caption(ui, "Zoom");
    }

    pub(super) fn status_line(&mut self, ui: &mut egui::Ui, song: &Song) {
        ui.horizontal_centered(|ui| {
            let st = &self.shared.status;
            let playing = st.playing.load(Ordering::Relaxed);
            let source = st.source();
            let alive = st.alive.load(Ordering::Relaxed);
            let (dot, state) = match (alive, source, playing) {
                (false, _, _) => (text_faint(), "Audio not running".to_string()),
                (_, ClockSource::NoTransport, _) if self.standalone => {
                    (text_faint(), "Stopped · Space to play".to_string())
                }
                (_, ClockSource::NoTransport, _) => {
                    (warning(), "Host gives no transport".to_string())
                }
                (_, ClockSource::Host, true) => (success(), "Host playing".to_string()),
                (_, ClockSource::Host, false) => (
                    text_faint(),
                    "Host stopped · Press play in the host".to_string(),
                ),
                (_, ClockSource::Internal, true) => (success(), "Playing".to_string()),
                (_, ClockSource::Internal, false) => {
                    (text_faint(), "Stopped · Space to play".to_string())
                }
            };
            let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), egui::Sense::hover());
            ui.painter().circle_filled(r.center(), 4.0, dot);
            ui.label(RichText::new(state).small().color(text_muted()));
            if let Some(b) = st.host_beat() {
                let (n, d) = st.time_sig().unwrap_or((4, 4));
                let bar_q = n as f64 * 4.0 / d as f64;
                let beat_q = 4.0 / d as f64;
                let bar = (b / bar_q).floor() as i64 + 1;
                let beat = ((b.rem_euclid(bar_q)) / beat_q).floor() as i64 + 1;
                ui.label(
                    RichText::new(format!("{bar}:{beat}"))
                        .monospace()
                        .color(text_muted()),
                );
            }
            if !self.standalone {
                ui.label(
                    RichText::new(if song.linked {
                        "· Linked"
                    } else {
                        "· Unlinked"
                    })
                    .small()
                    .color(text_faint()),
                );
            }
            let (what, ticks, tip) = if self.melody_focused {
                (
                    "notes",
                    self.melody_duration,
                    "Length of the next melody note (H J K L ;)",
                )
            } else {
                (
                    "chords",
                    self.duration,
                    "Length of the next chord you type (H J K L ;)",
                )
            };
            let beats = ticks as f32 / numerals_model::TICKS_PER_QUARTER as f32;
            ui.label(
                RichText::new(format!("· New {what}: {beats} beats"))
                    .small()
                    .color(text_faint()),
            )
            .on_hover_text(tip);
            if let Some(err) = self.shared.store.load_error() {
                ui.label(
                    RichText::new(format!("· Could not load saved song: {err}"))
                        .small()
                        .color(ui.visuals().error_fg_color),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().slider_width = 110.0;
                ui.spacing_mut().slider_rail_height = 4.0;
                ui.spacing_mut().interact_size.y = 14.0;
                // A quiet handle: egui outlines it with the text colour, which glares here.
                let w = &mut ui.visuals_mut().widgets;
                for s in [&mut w.inactive, &mut w.hovered, &mut w.active] {
                    s.fg_stroke = egui::Stroke::new(1.0, with_alpha(purple(2), 90));
                }
                self.zoom_controls(ui);
                vsep(ui);
                self.midi_controls(ui, song);
                ui.add_space(8.0);
                if let Some((msg, at)) = &self.message {
                    if at.elapsed() < Duration::from_secs(6) {
                        ui.label(RichText::new(msg).small().color(purple(1)));
                        ui.ctx().request_repaint_after(Duration::from_millis(500));
                    } else {
                        self.message = None;
                    }
                }
            });
        });
    }

    /// The outputs, as a sideways mixer: one strip per lane with its MIDI channel, MIDI out
    /// and preview-sound toggles, octave and velocity. The plugin, which has no mixer panel,
    /// also shows each lane's preview level and the output volume here.
    /// The outputs panel: each lane's MIDI channel, octave and preview sound. In the app the
    /// mixer (preview levels and output volume) has its own area on the right; the plugin, which
    /// has no mixer, shows the levels in the lane strips.
    /// The inspector's Outputs tab: one card a lane, with where it goes and what plays it. In
    /// the plugin the lanes' preview levels and the output volume are here too; the standalone
    /// app has them in the Mixer tab.
    pub(super) fn outputs_tab(&mut self, ui: &mut egui::Ui, song: &Song) {
        let Some(gui) = self.gui.clone() else { return };
        let setter = gui.param_setter();
        let levels_here = !self.standalone;
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for lane in Lane::ALL {
            let cfg = *song.lane(lane);
            // The on-screen piano, when it plays through another lane, has no settings here.
            let routed = lane == Lane::Piano && song.piano_route.is_some();
            let mut route = song.piano_route;
            let (mut out, mut audio, mut ch) = (cfg.midi_out, cfg.audio_preview, cfg.channel);
            let mut sound = None;
            let mut picked = None;
            strip_frame()
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    ui.horizontal(|ui| {
                        let (r, resp) =
                            ui.allocate_exact_size(vec2(8.0, 18.0), egui::Sense::click());
                        let swatch = egui::Rect::from_center_size(
                            r.center(),
                            vec2(if resp.hovered() { 8.0 } else { 5.0 }, 18.0),
                        );
                        ui.painter().rect_filled(swatch, 2.0, lane_color(&cfg));
                        let resp = resp
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(
                                "Lane colour (also lights its fader button on a Launchkey)",
                            );
                        egui::Popup::menu(&resp)
                            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                            .show(|ui| picked = color_grid(ui, &cfg));
                        ui.label(RichText::new(cfg.lane.name()).strong().color(text()));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            if routed {
                                return;
                            }
                            icon_toggle(
                                ui,
                                &mut audio,
                                Icon::Speaker,
                                "Play this lane through the preview sound",
                            );
                            icon_toggle(ui, &mut out, Icon::Midi, "Send this lane as MIDI");
                        });
                    });
                    if lane == Lane::Piano {
                        field_row(ui, "Route", |ui| piano_route_cell(ui, &mut route));
                        if routed {
                            return;
                        }
                    }
                    field_row(ui, "Channel", |ui| {
                        ui.add_sized(
                            [64.0, 22.0],
                            egui::DragValue::new(&mut ch).range(1..=16).prefix("Ch "),
                        )
                        .on_hover_text("MIDI channel for this lane");
                    });
                    field_row(ui, "Instrument", |ui| {
                        sound = self.instrument_cell(ui, lane, cfg.sound(), ui.available_width());
                    });
                    field_row(ui, "Octave", |ui| {
                        let octave = match lane {
                            Lane::Chords => &self.params.chord_octave,
                            Lane::Bass => &self.params.bass_octave,
                            Lane::Melody => &self.params.melody_octave,
                            Lane::Piano => {
                                ui.label(RichText::new("As played").small().color(text_faint()));
                                return;
                            }
                        };
                        let mut o = octave.value();
                        let label = if o == 0 {
                            "0".to_string()
                        } else {
                            format!("{o:+}")
                        };
                        if widgets::stepper(
                            ui,
                            &mut o,
                            -2..=2,
                            // The stepper adds 44 for its value; fit whatever room is left.
                            (ui.available_width() - 44.0).clamp(60.0, 120.0),
                            &label,
                        )
                        .on_hover_text("Octave shift")
                        .changed()
                        {
                            setter.begin_set_parameter(octave);
                            setter.set_parameter(octave, o);
                            setter.end_set_parameter(octave);
                        }
                    });
                    field_row(ui, "Velocity", |ui| match lane {
                        Lane::Chords => {
                            let p = &self.params.velocity;
                            let mut v = (p.value() - 1) as f32 / 126.0;
                            let w = (ui.available_width() - VALUE_W - PAN_SLOT).max(60.0);
                            let r = widgets::level_slider(
                                ui,
                                &mut v,
                                w,
                                lane_color(&cfg),
                                &p.value().to_string(),
                                (80 - 1) as f32 / 126.0,
                            )
                            .on_hover_text("How hard chord and bass notes are played");
                            param_drag(&setter, p, &r, 1 + (v * 126.0).round() as i32);
                        }
                        Lane::Bass | Lane::Piano => {
                            ui.label(RichText::new("As chords").small().color(text_faint()));
                        }
                        Lane::Melody => {
                            ui.label(RichText::new("From the notes").small().color(text_faint()));
                        }
                    });
                    if levels_here {
                        field_row(ui, "Level", |ui| self.level_cell(ui, &cfg));
                    }
                });
            if route != song.piano_route && lane == Lane::Piano {
                self.stop_audition();
                self.edit(|song| song.piano_route = route);
            }
            if let Some(c) = picked {
                self.edit(|song| song.lane_mut(lane).color = c);
            }
            if let Some(snd) = sound {
                self.edit(|song| {
                    let l = song.lane_mut(lane);
                    l.sound = Some(snd);
                    // Picking an instrument means wanting to hear it.
                    l.audio_preview = true;
                });
            }
            if out != cfg.midi_out || audio != cfg.audio_preview || ch != cfg.channel {
                self.edit(|song| {
                    let l = song.lane_mut(lane);
                    l.midi_out = out;
                    l.audio_preview = audio;
                    l.channel = ch;
                });
            }
        }
        if levels_here {
            strip_frame()
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    field_row(ui, "Output", |ui| self.output_volume(ui, &setter));
                });
        }
    }

    /// The inspector's Mixer tab (standalone app): each lane's preview level, and the output
    /// volume.
    pub(super) fn mixer_tab(&mut self, ui: &mut egui::Ui, song: &Song) {
        let Some(gui) = self.gui.clone() else { return };
        let setter = gui.param_setter();
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        // No card: the rows sit on the panel itself.
        ui.spacing_mut().item_spacing = vec2(8.0, 10.0);
        for lane in Lane::ALL {
            let cfg = *song.lane(lane);
            mixer_row(ui, lane_color(&cfg), lane.name(), |ui| {
                match song.piano_route {
                    Some(to) if lane == Lane::Piano => {
                        let text = format!("Through {}", to.name());
                        ui.label(RichText::new(text).small().color(text_faint()));
                    }
                    _ => self.level_cell(ui, &cfg),
                }
            });
        }
        mixer_row(ui, primary(), "Output", |ui| {
            self.output_volume(ui, &setter)
        });
    }

    /// A lane's preview level, from the preferences (the Launchkey's faders set it too).
    fn level_cell(&mut self, ui: &mut egui::Ui, cfg: &numerals_model::LaneConfig) {
        // The pan knob sits at the end of the row.
        let w = (ui.available_width() - VALUE_W - PAN_SLOT).max(60.0);
        let i = cfg.lane.index();
        let mut v = self.prefs.levels[i];
        let text = format!("{}%", (v * 100.0).round());
        widgets::level_slider(ui, &mut v, w, lane_color(cfg), &text, 1.0)
            .on_hover_text("Preview level of this lane. Double-click for 100%.");
        self.prefs.levels[i] = v;
        let mut pan = self.prefs.pans[i];
        let tip = match pan {
            p if p.abs() < 0.005 => {
                "Pan: centre. Drag to move it; double-click to centre.".to_string()
            }
            p if p < 0.0 => format!("Pan: {:.0}% left. Double-click to centre.", -p * 100.0),
            p => format!("Pan: {:.0}% right. Double-click to centre.", p * 100.0),
        };
        widgets::knob(
            ui,
            &mut pan,
            -1.0..=1.0,
            0.0,
            PAN_SLOT - 6.0,
            lane_color(cfg),
            true,
        )
        .on_hover_text(tip);
        self.prefs.pans[i] = pan;
    }

    /// The preview sound's output volume, a host parameter.
    fn output_volume(&mut self, ui: &mut egui::Ui, setter: &nice_plug::prelude::ParamSetter) {
        let w = (ui.available_width() - VALUE_W - PAN_SLOT).max(60.0);
        let p = &self.params.preview_volume;
        let mut v = p.unmodulated_normalized_value();
        let db = nice_plug::util::gain_to_db(p.value());
        let text = if db <= -59.5 {
            "-inf".to_string()
        } else {
            format!("{db:.0} dB")
        };
        let r = widgets::level_slider(
            ui,
            &mut v,
            w,
            primary(),
            &text,
            p.default_normalized_value(),
        )
        .on_hover_text("Output volume of the preview sound. Double-click for the default.");
        if r.drag_started() || (r.changed() && !r.dragged()) {
            setter.begin_set_parameter(p);
        }
        if r.changed() {
            setter.set_parameter_normalized(p, v);
        }
        if r.drag_stopped() || (r.changed() && !r.dragged()) {
            setter.end_set_parameter(p);
        }
    }

    /// The inspector's Chord tab: everything about the chord under the cursor.
    pub(super) fn properties(&mut self, ui: &mut egui::Ui, song: &Song) {
        let sec = song.active();
        let key = sec.key;
        let found = self.target_range(song).and_then(|(a, b)| {
            sec.chords
                .iter()
                .find(|e| e.start_tick < b && e.end_tick() > a)
                .copied()
        });
        let Some(e) = found else {
            empty_state(
                ui,
                "No chord selected",
                "Click a chord, or type 1–7 to add one.",
            );
            return;
        };
        let numerals_model::Content::Chord(c) = e.content else {
            empty_state(ui, "Rest", "Type a number to replace it with a chord.");
            return;
        };

        // The chord as a big tile.
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let text = label(&key, &c).unwrap_or_default();
            chord_chip(ui, &text, "", c.degree, vec2(84.0, 56.0), false);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(symbol(&key, &c).unwrap_or_default())
                        .size(20.0)
                        .strong()
                        .color(super::theme::text()),
                );
                if let Ok(bc) = build(&key, &c) {
                    ui.label(
                        RichText::new(bc.spelled().join("  "))
                            .monospace()
                            .color(text_muted()),
                    );
                }
                ui.label(
                    RichText::new(format!(
                        "{} · beat {}",
                        key.name(),
                        e.start_tick as f32 / numerals_model::TICKS_PER_QUARTER as f32 + 1.0
                    ))
                    .small()
                    .color(text_faint()),
                );
            });
        });
        ui.add_space(10.0);

        let mut n = c;
        caption(ui, "Degree");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for d in 1..=7u8 {
                let t = roman_for(&key, d);
                if chord_chip(
                    ui,
                    &t,
                    "",
                    d,
                    vec2(30.0, 28.0),
                    n.degree == d && n.secondary.is_none(),
                )
                .on_hover_text(format!("Degree {d}"))
                .clicked()
                {
                    n.degree = d;
                    n.secondary = None;
                }
            }
        });
        ui.add_space(8.0);

        caption(ui, "Size (E)");
        let sizes: Vec<(ChordSize, &str)> = ChordSize::ALL
            .iter()
            .map(|s| {
                (
                    *s,
                    match s {
                        ChordSize::Triad => "Triad",
                        ChordSize::Seventh => "7",
                        ChordSize::Ninth => "9",
                        ChordSize::Eleventh => "11",
                        ChordSize::Thirteenth => "13",
                    },
                )
            })
            .collect();
        segmented(ui, &mut n.size, &sizes);
        ui.add_space(8.0);

        caption(ui, "Inversion (I)");
        let names = ["Root", "1st", "2nd", "3rd"];
        let inv: Vec<(u8, &str)> = (0..=n.max_inversion())
            .map(|i| (i, names[i as usize]))
            .collect();
        segmented(ui, &mut n.inversion, &inv);
        ui.add_space(8.0);

        caption(ui, "Suspension");
        segmented(
            ui,
            &mut n.sus,
            &[
                (Sus::None, "None"),
                (Sus::Sus2, "sus2"),
                (Sus::Sus4, "sus4"),
            ],
        );
        ui.add_space(8.0);

        caption(ui, "Add and omit");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            toggle_pill(ui, &mut n.adds.nine, "add9");
            toggle_pill(ui, &mut n.adds.eleven, "add11");
            toggle_pill(ui, &mut n.adds.thirteen, "add13");
            toggle_pill(ui, &mut n.omit3, "no3");
            toggle_pill(ui, &mut n.omit5, "no5");
        });
        ui.add_space(8.0);

        caption(ui, "Alterations");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            toggle_pill(ui, &mut n.alterations.flat5, "♭5");
            toggle_pill(ui, &mut n.alterations.sharp5, "♯5");
            toggle_pill(ui, &mut n.alterations.flat9, "♭9");
            toggle_pill(ui, &mut n.alterations.sharp9, "♯9");
            toggle_pill(ui, &mut n.alterations.sharp11, "♯11");
            toggle_pill(ui, &mut n.alterations.flat13, "♭13");
        });
        ui.add_space(8.0);

        caption(ui, "Borrow from");
        let current = n.borrowed_from.map_or("The key", |m| m.name());
        egui::ComboBox::from_id_salt("borrow")
            .width(200.0)
            .selected_text(current)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut n.borrowed_from, None, "The key");
                for m in Mode::ALL {
                    if m != key.mode {
                        ui.selectable_value(&mut n.borrowed_from, Some(m), m.name());
                    }
                }
            });
        ui.add_space(8.0);

        caption(ui, "Secondary");
        ui.horizontal(|ui| {
            let mut kind = n.secondary.map(|s| s.kind);
            let mut target = n.secondary.map_or(5, |s| s.target);
            egui::ComboBox::from_id_salt("sec_kind")
                .width(70.0)
                .selected_text(kind.map_or("None", |k| k.name()))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut kind, None, "None");
                    for k in SecondaryKind::ALL {
                        ui.selectable_value(&mut kind, Some(k), k.name());
                    }
                });
            if kind.is_some() {
                ui.label(RichText::new("of").color(text_muted()));
                egui::ComboBox::from_id_salt("sec_target")
                    .width(60.0)
                    .selected_text(roman_for(&key, target))
                    .show_ui(ui, |ui| {
                        for d in 2..=7u8 {
                            ui.selectable_value(&mut target, d, roman_for(&key, d));
                        }
                    });
            }
            n.secondary = kind.map(|kind| numerals_theory::Secondary { kind, target });
            if let Some(s) = n.secondary {
                n.degree = (s.target - 1 + s.kind.degree() - 1) % 7 + 1;
            }
        });

        n.inversion = n.inversion.min(n.max_inversion());
        if n != c {
            if build(&key, &n).is_ok() {
                self.modify_chords(move |x| *x = n);
            } else {
                self.say("That combination does not make a chord");
            }
        }
    }

    pub(super) fn palette(&mut self, ui: &mut egui::Ui, song: &Song) {
        let tabs = [
            (PaletteTab::Chords, "Chords"),
            (PaletteTab::Popular, "Popular"),
            (PaletteTab::Find, "Find (8)"),
            (PaletteTab::Progressions, "Progressions"),
            (PaletteTab::Hooktheory, "Hooktheory"),
        ];
        tab_header(
            ui,
            &mut self.prefs.palette_tab,
            &tabs,
            self.prefs.audition.hint(),
            &[],
        );
        // The panel has no margin of its own, so the header can run edge to edge.
        egui::Frame::new()
            .inner_margin(egui::Margin {
                left: 12,
                right: 12,
                top: 10,
                bottom: 8,
            })
            .show(ui, |ui| self.palette_body(ui, song));
    }

    fn palette_body(&mut self, ui: &mut egui::Ui, song: &Song) {
        let key = song.active().key;
        // The Hooktheory tab has panels and scroll areas of its own.
        if self.prefs.palette_tab == PaletteTab::Hooktheory {
            self.hooktheory_tab(ui, song);
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt("palette_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| match self.prefs.palette_tab {
                PaletteTab::Chords => self.chord_row_grid(ui, &key, palette::chord_rows(key.mode)),
                PaletteTab::Popular => self.chord_row_grid(ui, &key, palette::popular_rows(key.mode)),
                PaletteTab::Find => {
                    ui.label(
                        RichText::new(
                            "Type chords relative to the key, such as  I vi IV9 I64 iiadd9 bVI #ivo i7dor V7/ii. Enter inserts.",
                        )
                        .color(text_muted()),
                    );
                    ui.add_space(4.0);
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.find_text)
                            .hint_text("I V vi IV")
                            .font(egui::TextStyle::Monospace)
                            .margin(egui::Margin::symmetric(10, 6))
                            .desired_width(f32::INFINITY),
                    );
                    if self.find_focus {
                        r.request_focus();
                        self.find_focus = false;
                    }
                    let parsed = parse_progression(&key, &self.find_text);
                    ui.add_space(6.0);
                    match &parsed {
                        Ok(chords) if !chords.is_empty() => {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                for c in chords {
                                    let t = label(&key, c).unwrap_or_default();
                                    let sym = symbol(&key, c).unwrap_or_default();
                                    let r = chord_chip(
                                        ui,
                                        &t,
                                        &sym,
                                        c.degree,
                                        vec2(60.0, 42.0),
                                        false,
                                    );
                                    if r.hovered() {
                                        super::keyboard::hover_palette(ui.ctx(), *c);
                                    }
                                }
                            });
                        }
                        Ok(_) => {}
                        Err(e) => {
                            ui.colored_label(ui.visuals().error_fg_color, e.to_string());
                        }
                    }
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.add_space(6.0);
                    if (enter || widgets::primary_button(ui, "Insert").clicked())
                        && let Ok(chords) = parsed
                        && !chords.is_empty()
                    {
                        let len = self.duration;
                        self.insert_many(&chords, len);
                        self.find_text.clear();
                        if let Some(id) = self.staff_id {
                            ui.memory_mut(|m| m.request_focus(id));
                        }
                    }
                }
                PaletteTab::Progressions => self.progressions_tab(ui, song),
                PaletteTab::Hooktheory => {}
            });
    }

    /// Rows of chord chips with a caption per row. Click inserts, hover auditions.
    fn chord_row_grid(&mut self, ui: &mut egui::Ui, key: &Key, rows: Vec<palette::ChordRow>) {
        let mut hovered = None;
        egui::Grid::new("chord_rows")
            .num_columns(2)
            .min_col_width(150.0)
            .spacing([12.0, 10.0])
            .show(ui, |ui| {
                for row in rows {
                    ui.vertical(|ui| {
                        ui.add_space(14.0);
                        caption(ui, row.name);
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                        for c in &row.chords {
                            let text = label(key, c).unwrap_or_default();
                            let sym = symbol(key, c).unwrap_or_default();
                            let r = chord_chip(ui, &text, &sym, c.degree, vec2(66.0, 46.0), false);
                            if let Some(held) = self.on_pad(c) {
                                pad_mark(ui, r.rect, held);
                            }
                            if r.hovered() {
                                super::keyboard::hover_palette(ui.ctx(), *c);
                            }
                            if self.wants_to_hear(ui, &r) {
                                hovered = Some((text.clone(), *c));
                            }
                            if r.clicked() {
                                self.insert_at_cursor(numerals_model::Content::Chord(*c));
                            }
                        }
                    });
                    ui.end_row();
                }
            });
        self.preview_on_hover(hovered, key);
    }

    /// Whether `r` asks to hear its chord under the audition setting. A click always places.
    fn wants_to_hear(&self, ui: &egui::Ui, r: &egui::Response) -> bool {
        match self.prefs.audition {
            Audition::Hover => r.hovered(),
            Audition::ShiftHover => r.hovered() && ui.input(|i| i.modifiers.shift),
            Audition::RightClick => r.secondary_clicked(),
        }
    }

    /// Play the chord asked for: once per chord while hovering, or on every right-click.
    fn preview_on_hover(&mut self, hovered: Option<(String, numerals_theory::Chord)>, key: &Key) {
        if self.prefs.audition == Audition::RightClick {
            if let Some((_, c)) = hovered {
                self.audition_chord(key, &c, Some(1.0));
            }
            self.hovered_palette = None;
            return;
        }
        let name = hovered.as_ref().map(|(s, _)| s.clone());
        if name != self.hovered_palette {
            if let Some((_, c)) = hovered {
                self.audition_chord(key, &c, Some(1.0));
            }
            self.hovered_palette = name;
        }
    }
}

fn roman_for(key: &Key, degree: u8) -> String {
    label(key, &numerals_theory::Chord::diatonic(degree)).unwrap_or_default()
}

fn toggle_pill(ui: &mut egui::Ui, on: &mut bool, text: &str) -> egui::Response {
    let r = pill(ui, *on, text);
    if r.clicked() {
        *on = !*on;
    }
    r
}

fn empty_state(ui: &mut egui::Ui, title: &str, hint: &str) {
    ui.add_space(24.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(title).size(15.0).color(text_muted()));
        ui.label(RichText::new(hint).small().color(text_faint()));
    });
}

/// Marks a palette chip that is on a pad: a small pad square in its corner, and a white ring
/// while the pad is held.
fn pad_mark(ui: &egui::Ui, rect: egui::Rect, held: bool) {
    let p = ui.painter();
    let corner = egui::Rect::from_min_size(rect.right_top() + vec2(-11.0, 4.0), vec2(7.0, 7.0));
    p.rect_filled(
        corner,
        1.5,
        egui::Color32::from_white_alpha(if held { 255 } else { 150 }),
    );
    if held {
        p.rect_stroke(
            rect.expand(2.0),
            egui::CornerRadius::same(9),
            egui::Stroke::new(2.0, egui::Color32::WHITE),
            egui::StrokeKind::Outside,
        );
    }
}

/// Room at the end of a mixer row for a lane's pan knob; the other sliders leave it empty so
/// all of them end together.
const PAN_SLOT: f32 = 32.0;

/// Room left of a slider's end for its value, so every slider in the inspector ends at the
/// same place.
const VALUE_W: f32 = 56.0;

/// The zoom levels the slider stops at.
pub(super) const ZOOMS: [f32; 14] = [
    0.5, 0.6, 0.7, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.25, 2.5,
];
/// The ones the zoom menu lists.
const COMMON_ZOOMS: [f32; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];

/// A label of fixed width, then its control.
fn field_row(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(68.0, 22.0), egui::Sense::hover());
        ui.painter().text(
            r.left_center(),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(12.0),
            text_muted(),
        );
        add(ui);
    });
}

/// Where the on-screen piano plays: its own output, or one of the song's parts.
fn piano_route_cell(ui: &mut egui::Ui, route: &mut Option<Lane>) {
    let name = |r: Option<Lane>| r.map_or("Its own output", Lane::name);
    egui::ComboBox::from_id_salt("piano_route")
        .width(ui.available_width())
        .selected_text(name(*route))
        .show_ui(ui, |ui| {
            for r in std::iter::once(None).chain(Lane::PARTS.map(Some)) {
                ui.selectable_value(route, r, name(r));
            }
        })
        .response
        .on_hover_text("Which output the piano at the bottom of the window plays through");
}

/// A mixer row: a lane colour bar, a name and a slider.
fn mixer_row(ui: &mut egui::Ui, color: egui::Color32, name: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(68.0, 22.0), egui::Sense::hover());
        ui.painter().rect_filled(
            egui::Rect::from_center_size(r.left_center() + vec2(2.0, 0.0), vec2(4.0, 18.0)),
            2.0,
            color,
        );
        ui.painter().text(
            r.left_center() + vec2(12.0, 0.0),
            egui::Align2::LEFT_CENTER,
            name,
            egui::FontId::proportional(13.0),
            text(),
        );
        add(ui);
    });
}

/// The lane colours to pick from, and "Default".
fn color_grid(ui: &mut egui::Ui, cfg: &numerals_model::LaneConfig) -> Option<Option<u8>> {
    let mut picked = None;
    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
    for row in lane_colors().chunks(5).enumerate() {
        ui.horizontal(|ui| {
            for (j, c) in row.1.iter().enumerate() {
                let i = (row.0 * 5 + j) as u8;
                let (r, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), egui::Sense::click());
                ui.painter().rect_filled(r.shrink(1.0), 4.0, *c);
                if cfg.color == Some(i) || resp.hovered() {
                    ui.painter().rect_stroke(
                        r,
                        5.0,
                        egui::Stroke::new(1.5, text()),
                        egui::StrokeKind::Inside,
                    );
                }
                if resp.clicked() {
                    picked = Some(Some(i));
                    ui.close();
                }
            }
        });
    }
    if ui
        .add_enabled(cfg.color.is_some(), egui::Button::new("Default").small())
        .clicked()
    {
        picked = Some(None);
        ui.close();
    }
    picked
}

fn strip_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(surface_2())
        .stroke(egui::Stroke::new(1.0, border()))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(6, 4))
}

/// Send a whole-number parameter from a slider drag as one host gesture.
fn param_drag(
    setter: &nice_plug::prelude::ParamSetter,
    p: &nice_plug::prelude::IntParam,
    r: &egui::Response,
    value: i32,
) {
    if r.drag_started() || (r.changed() && !r.dragged()) {
        setter.begin_set_parameter(p);
    }
    if r.changed() {
        setter.set_parameter(p, value);
    }
    if r.drag_stopped() || (r.changed() && !r.dragged()) {
        setter.end_set_parameter(p);
    }
}
