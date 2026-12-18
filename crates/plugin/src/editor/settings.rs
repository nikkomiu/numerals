//! The settings window, in panes:
//!
//! - **Interface**: how the editor behaves (scroll direction). Changes apply at once and are
//!   saved with the layout (the host project, or the app's settings file).
//! - **Theme**: presets, colours, saturation and brightness, glass opacity, animation speed.
//! - **Sounds**: download, choose and remove sound packs.
//! - **Audio and MIDI** (standalone app only): output device, sample rate, buffer size and
//!   MIDI ports, saved to the settings file and used when the app next starts.

use super::NumeralsEditor;
use super::icons::{self, Icon};
use super::theme::*;
use super::widgets;
use crate::app::{self, Devices, Settings};
use egui::RichText;

/// The size of the pane beside the pane list, where the editor's window has room for it.
const PANE: egui::Vec2 = egui::vec2(560.0, 440.0);
/// The pane list, and the margin around the dialog's body.
const LIST_W: f32 = 160.0;
const PAD: f32 = 14.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Interface,
    Theme,
    Sounds,
    Progressions,
    Account,
    Controllers,
    Shortcuts,
    Updates,
    Audio,
}

impl Pane {
    fn title(self) -> &'static str {
        match self {
            Pane::Interface => "Interface",
            Pane::Sounds => "Sounds",
            Pane::Theme => "Theme",
            Pane::Progressions => "Progressions",
            Pane::Account => "Account",
            Pane::Controllers => "Controllers",
            Pane::Shortcuts => "Shortcuts",
            Pane::Updates => "Updates",
            Pane::Audio => "Audio and MIDI",
        }
    }
    fn icon(self) -> Icon {
        match self {
            Pane::Interface => Icon::SidebarRight,
            Pane::Sounds => Icon::Speaker,
            Pane::Theme => Icon::Palette,
            Pane::Progressions => Icon::Grid,
            Pane::Account => Icon::Account,
            Pane::Controllers => Icon::Midi,
            Pane::Shortcuts => Icon::Keys,
            Pane::Updates => Icon::Down,
            Pane::Audio => Icon::Outputs,
        }
    }
}

pub struct SettingsDialog {
    pub pane: Pane,
    pub draft: Settings,
    pub devices: Devices,
}

const RATES: [u32; 4] = [44_100, 48_000, 88_200, 96_000];
const PERIODS: [u32; 6] = [64, 128, 256, 512, 1024, 2048];

/// Flags the settings window sets, which a relaunch drops from the command line.
const DEVICE_FLAGS: [&str; 5] = [
    "--output-device",
    "--sample-rate",
    "--period-size",
    "--midi-input",
    "--midi-output",
];

impl NumeralsEditor {
    pub(super) fn open_settings(&mut self) {
        if self.settings.is_some() {
            return;
        }
        let (draft, devices) = if self.standalone {
            let draft = app::launch()
                .map(|l| l.settings.clone())
                .unwrap_or_else(|| Settings::load_from(&app::settings_path()));
            (draft, Devices::scan())
        } else {
            (Settings::default(), Devices::default())
        };
        self.settings = Some(SettingsDialog {
            pane: Pane::Interface,
            draft,
            devices,
        });
    }

    fn panes(&self) -> &'static [Pane] {
        // The browser has no MIDI, account service, audio devices or installer to update.
        if cfg!(target_arch = "wasm32") {
            return &[
                Pane::Interface,
                Pane::Theme,
                Pane::Sounds,
                Pane::Progressions,
                Pane::Shortcuts,
            ];
        }
        if self.standalone {
            &[
                Pane::Interface,
                Pane::Theme,
                Pane::Sounds,
                Pane::Progressions,
                Pane::Account,
                Pane::Controllers,
                Pane::Shortcuts,
                Pane::Updates,
                Pane::Audio,
            ]
        } else {
            &[
                Pane::Interface,
                Pane::Theme,
                Pane::Sounds,
                Pane::Progressions,
                Pane::Account,
                Pane::Controllers,
                Pane::Shortcuts,
                Pane::Updates,
            ]
        }
    }

    pub(super) fn settings_ui(&mut self, ctx: &egui::Context) {
        if std::mem::take(&mut self.themes_ui.export) {
            let name = crate::look::file_name(&self.prefs.theme.preset);
            self.save_dialog(super::files::FileAction::ExportTheme, name, "Theme", "json");
        }
        let mut panes = self.panes().to_vec();
        // The App Store delivers updates, and does not allow an app to point elsewhere for them.
        if cfg!(target_os = "ios") {
            panes.retain(|p| *p != Pane::Updates);
        }
        let Some(dlg) = &mut self.settings else {
            return;
        };
        let mut open = true;
        // Escape closes Settings, unless it is closing a dropdown or leaving a text field.
        if ctx.input(|i| i.key_pressed(egui::Key::Escape))
            && !ctx.egui_wants_keyboard_input()
            && self.shortcut_ui.capture.is_none()
            && !egui::Popup::is_any_open(ctx)
        {
            open = false;
        }
        let mut action: Option<bool> = None; // Some(restart)
        let effective = app::launch()
            .map(|l| l.effective.clone())
            .unwrap_or_default();
        let overridden: Vec<&str> = app::launch()
            .map(|l| {
                DEVICE_FLAGS
                    .iter()
                    .copied()
                    .filter(|f| {
                        l.user_args
                            .iter()
                            .any(|a| a == f || a.starts_with(&format!("{f}=")))
                    })
                    .collect()
            })
            .unwrap_or_default();

        let prefs = &mut self.prefs;
        let library = &mut self.library;
        let sounds = &mut self.sounds;
        let updates = &mut self.updates;
        let themes_ui = &mut self.themes_ui;
        let ht = &mut self.ht;
        let midi_ui = &mut self.midi_ui;
        let profiles = &mut self.profiles;
        let device = &mut self.device;
        let sc_ui = &mut self.shortcut_ui;
        let standalone = self.standalone;
        let mut library_changed = false;
        let screen = ctx.content_rect().size();
        let pane = egui::vec2(
            PANE.x.min(screen.x - LIST_W - 90.0),
            PANE.y.min(screen.y - 130.0),
        );
        // The list, its rule and the pane, with the space between them and around them.
        let width = PAD + LIST_W + 1.0 + 10.0 + pane.x + PAD + 16.0;
        egui::Window::new("Settings")
            .order(egui::Order::Foreground)
            .title_bar(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            // A dialog to read and set things in: solid, not glass.
            .frame(
                egui::Frame::window(&ctx.global_style())
                    .fill(surface_2())
                    .inner_margin(0),
            )
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 0.0;
                header(ui, "Settings", &mut open);
                let spacing = ctx.global_style().spacing.item_spacing;
                // The pane list sits on a darker column, filled in once its edge is known.
                let column = ui.painter().add(egui::Shape::Noop);
                let mut rule_x = 0.0;
                let body = egui::Frame::new().inner_margin(PAD as i8).show(ui, |ui| {
                ui.spacing_mut().item_spacing = spacing;
                ui.horizontal_top(|ui| {
                    // The pane list.
                    ui.vertical(|ui| {
                        ui.set_width(LIST_W);
                        ui.spacing_mut().item_spacing.y = 4.0;
                        for p in &panes {
                            if pane_tab(ui, *p, dlg.pane == *p).clicked() {
                                dlg.pane = *p;
                            }
                        }
                    });
                    let (r, _) = ui.allocate_exact_size(
                        egui::vec2(1.0, pane.y),
                        egui::Sense::hover(),
                    );
                    rule_x = r.center().x;
                    ui.painter().vline(r.center().x, r.y_range(), egui::Stroke::new(1.0, border()));
                    ui.add_space(10.0);
                    // A fixed area, so a pane's scrolling and wrapped rows never widen the window.
                    // Drawn in a child that the window does not measure, then exactly its
                    // rectangle is taken: whatever a pane holds, the window keeps its size.
                    let pane_rect = egui::Rect::from_min_size(
                        ui.cursor().min,
                        pane,
                    );
                    ui.allocate_rect(pane_rect, egui::Sense::hover());
                    let mut pane_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(pane_rect)
                            .layout(egui::Layout::top_down(egui::Align::Min)),
                    );
                    pane_ui.set_clip_rect(pane_rect.intersect(ui.clip_rect()));
                    {
                        let ui = &mut pane_ui;
                        ui.set_width(pane.x);
                        ui.set_max_width(pane.x);
                        ui.label(RichText::new(dlg.pane.title()).size(17.0).strong().color(text()));
                        ui.add_space(8.0);
                        match dlg.pane {
                            Pane::Interface => interface_pane(ui, prefs, standalone),
                            Pane::Sounds => super::sounds::sounds_pane(ui, prefs, sounds),
                            Pane::Theme => super::themes::theme_pane(ui, &mut prefs.theme, themes_ui),
                            Pane::Progressions => {
                                library_changed |= progressions_pane(ui, library);
                            }
                            Pane::Account => account_pane(ui, ht),
                            Pane::Shortcuts => {
                                super::shortcuts_ui::shortcuts_pane(ui, prefs, sc_ui, standalone)
                            }
                            Pane::Updates => super::updates::updates_pane(ui, prefs, updates, standalone),
                            Pane::Controllers => super::controllers::controllers_pane(
                                ui, prefs, midi_ui, profiles, device,
                            ),
                            Pane::Audio => {
                            let d = &mut dlg.draft;
                            egui::Grid::new("settings_grid")
                                .num_columns(2)
                                .spacing([14.0, 10.0])
                                .show(ui, |ui| {
                                    widgets::caption(ui, "Audio output");
                                    device_combo(
                                        ui,
                                        "out",
                                        &mut d.output_device,
                                        &dlg.devices.audio_outputs,
                                        "System default",
                                    );
                                    ui.end_row();

                                    widgets::caption(ui, "Sample rate");
                                    let mut rate = d.sample_rate.unwrap_or(48_000);
                                    egui::ComboBox::from_id_salt("rate")
                                        .width(140.0)
                                        .selected_text(format!("{rate} Hz"))
                                        .show_ui(ui, |ui| {
                                            for r in RATES {
                                                ui.selectable_value(&mut rate, r, format!("{r} Hz"));
                                            }
                                        });
                                    d.sample_rate = Some(rate);
                                    ui.end_row();

                                    widgets::caption(ui, "Buffer size");
                                    let mut period = d.period_size.unwrap_or(512);
                                    egui::ComboBox::from_id_salt("period")
                                        .width(140.0)
                                        .selected_text(format!("{period} samples"))
                                        .show_ui(ui, |ui| {
                                            for p in PERIODS {
                                                ui.selectable_value(&mut period, p, format!("{p} samples"));
                                            }
                                        });
                                    d.period_size = Some(period);
                                    ui.end_row();

                                    widgets::caption(ui, "MIDI input");
                                    device_combo(
                                        ui,
                                        "min",
                                        &mut d.midi_input,
                                        &dlg.devices.midi_inputs,
                                        "None",
                                    );
                                    ui.end_row();

                                    widgets::caption(ui, "MIDI output");
                                    device_combo(
                                        ui,
                                        "mout",
                                        &mut d.midi_output,
                                        &dlg.devices.midi_outputs,
                                        "None",
                                    );
                                    ui.end_row();
                                });

                            ui.add_space(8.0);
                            let running =
                                |v: &Option<String>, none: &str| v.clone().unwrap_or_else(|| none.to_string());
                            ui.label(
                                RichText::new(format!(
                                    "Running with: output {}, MIDI in {}, MIDI out {}",
                                    running(&effective.output_device, "default"),
                                    running(&effective.midi_input, "none"),
                                    running(&effective.midi_output, "none"),
                                ))
                                .small()
                                .color(text_muted()),
                            );
                            if !overridden.is_empty() {
                                ui.label(
                                    RichText::new(format!(
                                        "Started with {} on the command line, which wins over saved \
                                         settings. Save and restart drops those flags.",
                                        overridden.join(", ")
                                    ))
                                    .small()
                                    .color(warning()),
                                );
                            }
                            ui.label(
                                RichText::new(format!("Saved in {}", app::settings_path().display()))
                                    .small()
                                    .color(text_faint()),
                            );
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                if widgets::primary_button(ui, "Save and restart").clicked() {
                                    action = Some(true);
                                }
                                if ui
                                    .button("Save")
                                    .on_hover_text("Use these next time the app starts")
                                    .clicked()
                                {
                                    action = Some(false);
                                }
                                if ui.button("Rescan devices").clicked() {
                                    dlg.devices = Devices::scan();
                                }
                            });
                            }
                        }
                    }
                });
                });
                let rect = body.response.rect;
                ui.painter().set(
                    column,
                    egui::Shape::rect_filled(
                        egui::Rect::from_min_max(rect.min, egui::pos2(rule_x, rect.bottom())),
                        egui::CornerRadius { nw: 0, ne: 0, sw: 10, se: 0 },
                        bg(),
                    ),
                );
            });

        let library_error = library_changed
            .then(|| crate::library::save(&self.library).err())
            .flatten();
        if let Some(restart) = action {
            let mut s = dlg.draft.clone();
            s.prefs = self.prefs.clone();
            s.last_file = self.file_path.clone();
            match s.save_to(&app::settings_path()) {
                Ok(()) if restart => {
                    let _ = app::save_session(&self.shared.store.song());
                    if let Err(e) = app::relaunch(&DEVICE_FLAGS) {
                        self.say(format!("Saved, but could not restart: {e}"));
                    }
                }
                Ok(()) => self.say("Settings saved. They apply the next time Numerals starts."),
                Err(e) => self.say(format!("Could not save settings: {e}")),
            }
            self.settings = None;
        } else if !open {
            self.settings = None;
        }
        if let Some(e) = library_error {
            self.say(format!("Could not save your progressions: {e}"));
        }
    }
}

fn device_combo(
    ui: &mut egui::Ui,
    id: &str,
    value: &mut Option<String>,
    list: &[String],
    none: &str,
) {
    let shown = value.clone().unwrap_or_else(|| none.to_string());
    let missing = value.as_ref().is_some_and(|v| !list.contains(v));
    egui::ComboBox::from_id_salt(id)
        .width(260.0)
        .selected_text(if missing {
            format!("{shown} (not connected)")
        } else {
            shown
        })
        .show_ui(ui, |ui| {
            ui.selectable_value(value, None, none);
            for d in list {
                ui.selectable_value(value, Some(d.clone()), d);
            }
        });
}

/// A pane in the settings sidebar.
/// The dialog's title bar, the full width of the dialog, with its close button.
/// A dialog's title bar, with its close button.
pub(super) fn header(ui: &mut egui::Ui, title: &str, open: &mut bool) {
    let (r, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 42.0), egui::Sense::hover());
    ui.painter().text(
        r.center(),
        egui::Align2::CENTER_CENTER,
        title,
        egui::FontId::proportional(16.0),
        text(),
    );
    ui.painter()
        .hline(r.x_range(), r.bottom(), egui::Stroke::new(1.0, border()));
    let close = egui::Rect::from_center_size(
        egui::pos2(r.right() - 22.0, r.center().y),
        egui::vec2(26.0, 26.0),
    );
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(close));
    if widgets::icon_button(&mut child, Icon::WinClose, "Close").clicked() {
        *open = false;
    }
}

/// Accounts: Numerals needs none of its own; third-party services sign in here.
fn account_pane(ui: &mut egui::Ui, ht: &mut super::hooktheory::HtState) {
    ui.label(
        RichText::new("Numerals works without an account. Connect a service below to use it.")
            .color(text_muted()),
    );
    ui.add_space(10.0);
    ui.separator();
    ui.add_space(6.0);
    widgets::caption(ui, "3rd party");
    ui.add_space(6.0);
    egui::Frame::new()
        .fill(surface_3())
        .corner_radius(egui::CornerRadius::same(RADIUS))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ht.account_row(ui);
        });
    ui.add_space(6.0);
    ui.label(
        RichText::new(
            "Hooktheory suggests the next chord and finds songs that share a progression. \
             Signing in sends your username and password to hooktheory.com only.",
        )
        .size(12.0)
        .color(text_faint()),
    );
}

fn pane_tab(ui: &mut egui::Ui, pane: Pane, selected: bool) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(150.0, 30.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fill = if selected {
            surface_3()
        } else if r.hovered() {
            surface_2()
        } else {
            egui::Color32::TRANSPARENT
        };
        p.rect_filled(rect, egui::CornerRadius::same(RADIUS), fill);
        if selected {
            p.rect_filled(
                egui::Rect::from_min_size(rect.min + egui::vec2(0.0, 7.0), egui::vec2(3.0, 16.0)),
                egui::CornerRadius::same(2),
                primary(),
            );
        }
        let color = if selected { text() } else { text_muted() };
        let icon = egui::Rect::from_center_size(
            egui::pos2(rect.min.x + 20.0, rect.center().y),
            egui::vec2(16.0, 16.0),
        );
        icons::paint(p, icon, pane.icon(), color);
        p.text(
            egui::pos2(rect.min.x + 36.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            pane.title(),
            egui::FontId::proportional(13.5),
            color,
        );
    }
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The Interface pane: changes apply at once.
/// The user's own progressions: name and numerals, one per row. Returns true if any changed.
fn progressions_pane(ui: &mut egui::Ui, list: &mut Vec<numerals_model::CustomProgression>) -> bool {
    let mut changed = false;
    ui.label(
        RichText::new(
            "Your progressions appear in the palette's Progressions tab in every song. Write \
             them in numerals, such as I V vi IV, so they fit any key.",
        )
        .small()
        .color(text_faint()),
    );
    ui.add_space(8.0);
    let key = numerals_theory::Key::default();
    let mut remove = None;
    egui::ScrollArea::vertical()
        .id_salt("progressions_pane")
        .max_height((ui.available_height() - 97.0).max(80.0))
        .show(ui, |ui| {
            if list.is_empty() {
                ui.label(RichText::new("None yet.").color(text_muted()));
            }
            for (i, p) in list.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    ui.horizontal(|ui| {
                        changed |= ui
                            .add(
                                egui::TextEdit::singleline(&mut p.name)
                                    .hint_text("Name")
                                    .desired_width(120.0),
                            )
                            .changed();
                        changed |= ui
                            .add(
                                egui::TextEdit::singleline(&mut p.chords)
                                    .hint_text("I V vi IV")
                                    .font(egui::TextStyle::Monospace)
                                    .desired_width(190.0),
                            )
                            .changed();
                        match numerals_theory::parse_progression(&key, &p.chords) {
                            Ok(c) if !c.is_empty() => {}
                            Ok(_) => {
                                ui.label(RichText::new("Empty").small().color(warning()));
                            }
                            Err(e) => {
                                ui.label(
                                    RichText::new("Can't read")
                                        .small()
                                        .color(ui.visuals().error_fg_color),
                                )
                                .on_hover_text(e.to_string());
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if widgets::icon_button(ui, Icon::Minus, "Delete").clicked() {
                                remove = Some(i);
                            }
                        });
                    });
                });
            }
        });
    if let Some(i) = remove {
        list.remove(i);
        changed = true;
    }
    ui.add_space(8.0);
    if widgets::ghost_button(ui, "Add a progression").clicked() {
        list.push(numerals_model::CustomProgression {
            name: "New progression".into(),
            chords: "I V vi IV".into(),
        });
        changed = true;
    }
    changed
}

fn interface_pane(ui: &mut egui::Ui, prefs: &mut crate::prefs::UiPrefs, standalone: bool) {
    egui::ScrollArea::vertical()
        .id_salt("interface_pane")
        .max_height(ui.available_height())
        .show(ui, |ui| {
            if standalone {
                welcome_options(ui, prefs);
            }
            interface_options(ui, prefs)
        });
}

fn welcome_options(ui: &mut egui::Ui, prefs: &mut crate::prefs::UiPrefs) {
    widgets::caption(ui, "Welcome screen");
    ui.add_space(2.0);
    widgets::switch(
        ui,
        &mut prefs.welcome,
        "Show the welcome screen at start-up",
    );
    widgets::switch(
        ui,
        &mut prefs.welcome_notes,
        "Show release notes on the welcome screen",
    )
    .on_hover_text("Asks GitHub for this version's notes once, then keeps a copy.");
    ui.add_space(10.0);
}

fn interface_options(ui: &mut egui::Ui, prefs: &mut crate::prefs::UiPrefs) {
    widgets::caption(ui, "Scrolling");
    ui.add_space(2.0);
    widgets::switch(
        ui,
        &mut prefs.invert_scroll_x,
        "Invert horizontal scrolling",
    )
    .on_hover_text("Scroll the staff and lanes sideways the other way.");
    widgets::switch(ui, &mut prefs.invert_scroll_y, "Invert vertical scrolling")
        .on_hover_text("Scroll up and down the other way.");
    ui.add_space(6.0);
    ui.label(
        RichText::new(
            "These apply on top of the system's scroll setting, for when a mouse and a \
             trackpad disagree.",
        )
        .small()
        .color(text_faint()),
    );
    ui.add_space(10.0);
    widgets::caption(ui, "Melody grid");
    ui.add_space(2.0);
    widgets::switch(ui, &mut prefs.erase_drag, "Right-drag to erase notes").on_hover_text(
        "On: hold the right button and drag over notes to delete them as you go. \
         Off: a right-click deletes the one note under the pointer.",
    );
    ui.add_space(10.0);
    widgets::caption(ui, "Melody grid scroll speed");
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        widgets::range_slider(
            ui,
            &mut prefs.melody_scroll,
            0.1..=1.5,
            220.0,
            primary(),
            0.35,
            None,
        )
        .on_hover_text(
            "How far the melody grid moves for each wheel step. 100% is the default. \
                 Double-click to reset.",
        );
        ui.label(
            RichText::new(format!("{:.0}%", prefs.melody_scroll / 0.35 * 100.0))
                .monospace()
                .color(text_muted()),
        );
    });
    ui.add_space(14.0);
    widgets::caption(ui, "Palette chords");
    ui.add_space(2.0);
    let options: Vec<(crate::prefs::Audition, &str)> = crate::prefs::Audition::ALL
        .iter()
        .map(|a| (*a, a.name()))
        .collect();
    widgets::segmented(ui, &mut prefs.audition, &options);
    ui.add_space(4.0);
    ui.label(
        RichText::new("A click always places the chord at the cursor.")
            .small()
            .color(text_faint()),
    );
    ui.add_space(14.0);
    widgets::caption(ui, "Octave names");
    ui.add_space(2.0);
    widgets::segmented(
        ui,
        &mut prefs.middle_c,
        &[
            (4, "Middle C = C4"),
            (3, "Middle C = C3"),
            (5, "Middle C = C5"),
        ],
    );
    ui.add_space(4.0);
    ui.label(
        RichText::new(
            "How the melody grid numbers octaves. C4 is scientific pitch notation; some DAWs \
             call middle C C3 or C5.",
        )
        .small()
        .color(text_faint()),
    );
    ui.add_space(14.0);
    ui.label(
        RichText::new("Changes apply right away.")
            .small()
            .color(text_faint()),
    );
}
