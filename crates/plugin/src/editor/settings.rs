//! The settings window, in panes:
//!
//! - **Interface**: how the editor behaves (scroll direction). Changes apply at once and are
//!   saved with the layout (the host project, or the app's settings file).
//! - **Audio and MIDI** (standalone app only): output device, sample rate, buffer size and
//!   MIDI ports, saved to the settings file and used when the app next starts.

use super::NumeralsEditor;
use super::icons::{self, Icon};
use super::theme::*;
use super::widgets;
use crate::app::{self, Devices, Settings};
use egui::RichText;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Interface,
    Audio,
}

impl Pane {
    fn title(self) -> &'static str {
        match self {
            Pane::Interface => "Interface",
            Pane::Audio => "Audio and MIDI",
        }
    }
    fn icon(self) -> Icon {
        match self {
            Pane::Interface => Icon::SidebarRight,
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
        if self.standalone {
            &[Pane::Interface, Pane::Audio]
        } else {
            &[Pane::Interface]
        }
    }

    pub(super) fn settings_ui(&mut self, ctx: &egui::Context) {
        let panes = self.panes();
        let Some(dlg) = &mut self.settings else {
            return;
        };
        let mut open = true;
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
        egui::Window::new("Settings")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .fixed_size([600.0, 380.0])
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    // The pane list.
                    ui.vertical(|ui| {
                        ui.set_width(150.0);
                        ui.spacing_mut().item_spacing.y = 4.0;
                        for p in panes {
                            if pane_tab(ui, *p, dlg.pane == *p).clicked() {
                                dlg.pane = *p;
                            }
                        }
                    });
                    let (r, _) = ui.allocate_exact_size(
                        egui::vec2(1.0, 360.0),
                        egui::Sense::hover(),
                    );
                    ui.painter().vline(r.center().x, r.y_range(), egui::Stroke::new(1.0, BORDER));
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(dlg.pane.title()).size(17.0).strong().color(TEXT));
                        ui.add_space(8.0);
                        match dlg.pane {
                            Pane::Interface => interface_pane(ui, prefs),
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
                                .color(TEXT_MUTED),
                            );
                            if !overridden.is_empty() {
                                ui.label(
                                    RichText::new(format!(
                                        "Started with {} on the command line, which wins over saved \
                                         settings. Save and restart drops those flags.",
                                        overridden.join(", ")
                                    ))
                                    .small()
                                    .color(WARNING),
                                );
                            }
                            ui.label(
                                RichText::new(format!("Saved in {}", app::settings_path().display()))
                                    .small()
                                    .color(TEXT_FAINT),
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
                    });
                });
            });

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
fn pane_tab(ui: &mut egui::Ui, pane: Pane, selected: bool) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(150.0, 30.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fill = if selected {
            SURFACE_3
        } else if r.hovered() {
            SURFACE_2
        } else {
            egui::Color32::TRANSPARENT
        };
        p.rect_filled(rect, egui::CornerRadius::same(RADIUS), fill);
        if selected {
            p.rect_filled(
                egui::Rect::from_min_size(rect.min + egui::vec2(0.0, 7.0), egui::vec2(3.0, 16.0)),
                egui::CornerRadius::same(2),
                PRIMARY,
            );
        }
        let color = if selected { TEXT } else { TEXT_MUTED };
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
fn interface_pane(ui: &mut egui::Ui, prefs: &mut crate::prefs::UiPrefs) {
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
        .color(TEXT_FAINT),
    );
    ui.add_space(4.0);
    ui.label(
        RichText::new("Changes apply right away.")
            .small()
            .color(TEXT_FAINT),
    );
}
