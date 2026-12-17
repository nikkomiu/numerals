//! Settings, Controllers: pick a MIDI controller profile and edit what its controls do.
//!
//! Laid out like a DAW's MIDI settings: the device and its state, a monitor that shows the last
//! message it sent, and a table of mappings where each row links one control to one action. To
//! link a control, press its row's Learn button and move the control.

use super::device::Device;
use super::icons::Icon;
use super::theme::*;
use super::widgets;
use crate::midi_profile::{self, Action, Binding, Kind, Mode, Profile};
use crate::prefs::UiPrefs;
use egui::{Color32, RichText};
use std::time::Duration;

/// What the next control moved is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Learn {
    /// Replace the control of this mapping.
    Row(usize),
    /// Add a mapping for it.
    New,
}

#[derive(Default)]
pub struct MidiUi {
    pub learn: Option<Learn>,
}

/// The controller's state as a dot colour and a sentence. Shared with the status bar's menu.
pub fn status(prefs: &UiPrefs, device: &Device, profiles: &[Profile]) -> (Color32, String) {
    if !prefs.link_device {
        return (text_faint(), "No controller linked".into());
    }
    match device.connected() {
        Some((p, _)) if device.active() => (success(), format!("Linked to {}", p.name)),
        Some((p, _)) => (
            warning(),
            format!(
                "{}: switch the pads to the DAW layout to see chords",
                p.name
            ),
        ),
        None => {
            let want = prefs
                .midi
                .profile
                .as_deref()
                .and_then(|id| profiles.iter().find(|p| p.id == id));
            let text = match want {
                Some(p) if !p.auto() && prefs.midi.port.is_none() => {
                    format!("Choose the port for {} in Settings", p.name)
                }
                Some(p) => format!("Looking for {}…", p.name),
                None => "Looking for a controller…".into(),
            };
            (text_faint(), text)
        }
    }
}

pub(super) fn controllers_pane(
    ui: &mut egui::Ui,
    prefs: &mut UiPrefs,
    st: &mut MidiUi,
    profiles: &mut Vec<Profile>,
    device: &mut Device,
) {
    device.refresh_ports();
    egui::ScrollArea::vertical()
        .id_salt("controllers_pane")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 10.0);
            ui.spacing_mut().item_spacing.y = 6.0;

            widgets::caption(ui, "Controller");
            widgets::switch(ui, &mut prefs.link_device, "Link a controller").on_hover_text(
                "Use a MIDI controller's pads, faders and knobs. Turn off to give them back.",
            );
            let (dot, line) = status(prefs, device, profiles);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 3.5, dot);
                ui.label(RichText::new(line).small().color(text_muted()));
            });

            // The profile.
            let current = prefs.midi.profile.clone();
            let name_of = |id: &Option<String>| match id {
                None => "Detect automatically".to_string(),
                Some(i) => profiles
                    .iter()
                    .find(|p| &p.id == i)
                    .map_or_else(|| format!("{i} (missing)"), |p| p.name.clone()),
            };
            let mut chosen = current.clone();
            ui.horizontal(|ui| {
                ui.label(RichText::new("Profile").color(text_muted()));
                egui::ComboBox::from_id_salt("midi_profile")
                    .width(240.0)
                    .selected_text(name_of(&chosen))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut chosen, None, "Detect automatically");
                        for p in profiles.iter() {
                            ui.selectable_value(&mut chosen, Some(p.id.clone()), &p.name);
                        }
                    });
            });
            if chosen != current {
                prefs.midi.profile = chosen.clone();
                st.learn = None;
            }
            // The profile shown: the chosen one, or the one that connected.
            let view: Option<Profile> = prefs
                .midi
                .profile
                .as_deref()
                .and_then(|id| profiles.iter().find(|p| p.id == id))
                .or_else(|| {
                    let (c, _) = device.connected()?;
                    profiles.iter().find(|p| p.id == c.id)
                })
                .cloned();

            if let Some(p) = &view {
                if !p.note.is_empty() {
                    ui.label(RichText::new(&p.note).small().color(text_faint()));
                }
                if !p.auto() {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Port").color(text_muted()));
                        let ports: Vec<String> = device.ports().to_vec();
                        egui::ComboBox::from_id_salt("midi_port")
                            .width(300.0)
                            .selected_text(
                                prefs
                                    .midi
                                    .port
                                    .clone()
                                    .unwrap_or_else(|| "Choose a port".into()),
                            )
                            .show_ui(ui, |ui| {
                                for name in &ports {
                                    ui.selectable_value(
                                        &mut prefs.midi.port,
                                        Some(name.clone()),
                                        name,
                                    );
                                }
                            });
                    });
                }
            }

            ui.add_space(6.0);
            ui.separator();
            widgets::caption(ui, "Last message from the controller");
            match device.last {
                Some((m, at)) => {
                    let fresh = at.elapsed() < Duration::from_millis(600);
                    ui.label(
                        RichText::new(format!("{} = {}", m.source.describe(), m.value))
                            .monospace()
                            .color(if fresh { text() } else { text_muted() }),
                    );
                    if fresh {
                        ui.ctx().request_repaint_after(Duration::from_millis(100));
                    }
                }
                None => {
                    ui.label(RichText::new("Move a control to see it here.").color(text_faint()));
                }
            }

            ui.add_space(6.0);
            ui.separator();
            widgets::caption(ui, "Mappings");
            let Some(view) = view else {
                ui.label(
                    RichText::new(
                        "Connect a controller, or choose a profile above, to see its mappings.",
                    )
                    .color(text_faint()),
                );
                return;
            };
            mappings(ui, prefs, st, &view);

            ui.add_space(10.0);
            ui.separator();
            ui.horizontal(|ui| {
                if ui
                    .button("Reload profiles")
                    .on_hover_text("Read the profile files again")
                    .clicked()
                {
                    *profiles = midi_profile::load_all(&midi_profile::user_dir());
                }
            });
            ui.label(
                RichText::new(format!(
                    "Add your own controller as a JSON file in {}. A file with a built-in \
                     profile's id replaces it.",
                    midi_profile::user_dir().display()
                ))
                .small()
                .color(text_faint()),
            );
        });
}

/// The table of mappings for one profile.
fn mappings(ui: &mut egui::Ui, prefs: &mut UiPrefs, st: &mut MidiUi, profile: &Profile) {
    let edited = prefs.midi.edits.contains_key(&profile.id);
    let original: Vec<Binding> = prefs
        .midi
        .edits
        .get(&profile.id)
        .cloned()
        .unwrap_or_else(|| profile.bindings.clone());
    let mut list = original.clone();
    let mut remove = None;
    let mut learn_toggle = None;

    if list.is_empty() {
        ui.label(
            RichText::new("Nothing is mapped yet. Add a mapping, then move a control.")
                .color(text_faint()),
        );
    }
    egui::Grid::new("midi_mappings")
        .num_columns(5)
        .spacing([8.0, 6.0])
        .show(ui, |ui| {
            for (i, b) in list.iter_mut().enumerate() {
                let learning = st.learn == Some(Learn::Row(i));
                let label = if learning { "Move it…" } else { "Learn" };
                if widgets::pill(ui, learning, label).clicked() {
                    learn_toggle = Some(Learn::Row(i));
                }
                ui.label(RichText::new(b.source.describe()).monospace().color(text()));
                egui::ComboBox::from_id_salt(("midi_action", i))
                    .width(150.0)
                    .selected_text(b.action.label())
                    .show_ui(ui, |ui| {
                        for a in Action::all() {
                            ui.selectable_value(&mut b.action, a, a.label());
                        }
                    });
                if b.action.continuous() && b.source.kind == Kind::Cc {
                    egui::ComboBox::from_id_salt(("midi_mode", i))
                        .width(104.0)
                        .selected_text(b.mode.name())
                        .show_ui(ui, |ui| {
                            for m in Mode::ALL {
                                ui.selectable_value(&mut b.mode, m, m.name());
                            }
                        });
                } else {
                    ui.label(RichText::new("").small());
                }
                if widgets::icon_button(ui, Icon::Minus, "Remove this mapping").clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
    if let Some(i) = remove {
        list.remove(i);
        st.learn = None;
    }
    if let Some(l) = learn_toggle {
        st.learn = if st.learn == Some(l) { None } else { Some(l) };
    }

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let adding = st.learn == Some(Learn::New);
        if widgets::pill(
            ui,
            adding,
            if adding {
                "Move a control…"
            } else {
                "Add a mapping"
            },
        )
        .on_hover_text("Press, then move the control to add")
        .clicked()
        {
            st.learn = if adding { None } else { Some(Learn::New) };
        }
        if ui
            .add_enabled(edited, egui::Button::new("Reset to the profile's mappings"))
            .clicked()
        {
            prefs.midi.edits.remove(&profile.id);
            st.learn = None;
        }
    });
    if list != original {
        prefs.midi.edits.insert(profile.id.clone(), list);
    }
}
