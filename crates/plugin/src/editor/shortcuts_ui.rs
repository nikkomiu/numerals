//! Settings, Shortcuts: pick a preset that follows another DAW, and change any key.
//!
//! Each command lists its keys. Click a key to replace it, add another with the plus, or reset
//! the command to the preset's own keys. A key given to one command is taken from the other
//! that had it.

use super::icons::Icon;
use super::theme::*;
use super::widgets;
use crate::prefs::UiPrefs;
use crate::shortcuts::{self, Binding, Command, Keymap};
use egui::RichText;

/// A key being recorded: for this command, replacing its key at this place (or adding one).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capture {
    pub cmd: Command,
    pub slot: Option<usize>,
}

#[derive(Default)]
pub struct ShortcutUi {
    pub capture: Option<Capture>,
    /// What happened to the last key you set, such as taking it from another command.
    pub note: Option<String>,
}

/// Take the first key press from this frame's input as the new binding.
fn recorded(ui: &egui::Ui) -> Option<Option<Binding>> {
    ui.input(|i| {
        i.events.iter().find_map(|e| match e {
            egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => Some(if *key == egui::Key::Escape && !modifiers.any() {
                None
            } else {
                Some(Binding::new(
                    modifiers.command || modifiers.ctrl,
                    modifiers.shift,
                    modifiers.alt,
                    *key,
                ))
            }),
            _ => None,
        })
    })
}

fn apply(prefs: &mut UiPrefs, st: &mut ShortcutUi, cap: Capture, b: Binding) {
    if b.reserved() {
        st.note = Some(format!(
            "{} is used for entering chords and moving around, in every preset. Choose another key.",
            b.text()
        ));
        return;
    }
    let km = Keymap::build(&prefs.shortcuts);
    // The key moves from whoever had it.
    st.note = None;
    if let Some(owner) = km.owner(&b)
        && owner != cap.cmd
    {
        let rest: Vec<Binding> = km
            .bindings(owner)
            .iter()
            .copied()
            .filter(|o| *o != b)
            .collect();
        shortcuts::set_bindings(&mut prefs.shortcuts, owner, &rest);
        st.note = Some(format!(
            "{} moved here from \"{}\".",
            b.text(),
            owner.label()
        ));
    }
    let mut list = km.bindings(cap.cmd).to_vec();
    match cap.slot {
        Some(i) if i < list.len() => list[i] = b,
        _ => list.push(b),
    }
    list.dedup();
    shortcuts::set_bindings(&mut prefs.shortcuts, cap.cmd, &list);
}

pub(super) fn shortcuts_pane(
    ui: &mut egui::Ui,
    prefs: &mut UiPrefs,
    st: &mut ShortcutUi,
    standalone: bool,
) {
    if let Some(cap) = st.capture
        && let Some(got) = recorded(ui)
    {
        if let Some(b) = got {
            apply(prefs, st, cap, b);
        }
        st.capture = None;
    }
    let km = Keymap::build(&prefs.shortcuts);

    egui::ScrollArea::vertical()
        .id_salt("shortcuts_pane")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 10.0);
            ui.spacing_mut().item_spacing.y = 5.0;

            widgets::caption(ui, "Preset");
            let current = shortcuts::preset(&prefs.shortcuts.preset);
            ui.horizontal(|ui| {
                let mut chosen = current.id;
                egui::ComboBox::from_id_salt("shortcut_preset")
                    .width(200.0)
                    .selected_text(current.name)
                    .show_ui(ui, |ui| {
                        for p in shortcuts::PRESETS {
                            ui.selectable_value(&mut chosen, p.id, p.name);
                        }
                    });
                if chosen != current.id {
                    prefs.shortcuts.preset = chosen.into();
                    prefs.shortcuts.custom.clear();
                    st.capture = None;
                    st.note = None;
                }
                let any = !prefs.shortcuts.custom.is_empty();
                if ui
                    .add_enabled(any, egui::Button::new("Undo my changes"))
                    .on_hover_text("Go back to the preset's own keys")
                    .clicked()
                {
                    prefs.shortcuts.custom.clear();
                    st.note = None;
                }
            });
            ui.label(RichText::new(current.note).small().color(text_faint()));
            ui.label(
                RichText::new(
                    "Choosing a preset replaces your changes. Presets carry over the keys \
                     that match something in Numerals and leave the rest as they were.",
                )
                .small()
                .color(text_faint()),
            );
            if let Some(n) = st.note.clone() {
                ui.label(RichText::new(n).small().color(warning()));
            }
            if !standalone {
                ui.label(
                    RichText::new(
                        "In a DAW the host keeps keys such as Ctrl+S and Ctrl+Z; these work \
                         while the staff or melody grid has the focus.",
                    )
                    .small()
                    .color(text_faint()),
                );
            }

            for group in Command::GROUPS {
                let cmds: Vec<Command> = Command::ALL
                    .into_iter()
                    .filter(|c| c.group() == group && (standalone || !c.standalone_only()))
                    .collect();
                if cmds.is_empty() {
                    continue;
                }
                ui.add_space(8.0);
                ui.separator();
                widgets::caption(ui, group);
                for c in cmds {
                    command_row(ui, prefs, st, &km, c);
                }
            }
        });
}

fn command_row(
    ui: &mut egui::Ui,
    prefs: &mut UiPrefs,
    st: &mut ShortcutUi,
    km: &Keymap,
    c: Command,
) {
    let mut remove = None;
    ui.horizontal(|ui| {
        ui.add_sized(
            [240.0, 22.0],
            egui::Label::new(RichText::new(c.label()).color(text())).halign(egui::Align::LEFT),
        );
        let list = km.bindings(c);
        for (i, b) in list.iter().enumerate() {
            let want = Capture {
                cmd: c,
                slot: Some(i),
            };
            let recording = st.capture == Some(want);
            let label = if recording {
                "Press the keys…".to_string()
            } else {
                b.text()
            };
            let r = widgets::pill(ui, recording, label).on_hover_text(if b.is_global() {
                "Click, then press the new keys. Works anywhere in the window."
            } else {
                "Click, then press the new keys. Works with the staff or melody grid focused."
            });
            if r.clicked() {
                st.capture = if recording { None } else { Some(want) };
                st.note = None;
            }
            if widgets::icon_button(ui, Icon::Minus, "Remove this key").clicked() {
                remove = Some(i);
            }
        }
        let add = Capture { cmd: c, slot: None };
        let adding = st.capture == Some(add);
        let tip = "Add another key for this command";
        if widgets::pill(ui, adding, if adding { "Press the keys…" } else { "Add" })
            .on_hover_text(tip)
            .clicked()
        {
            st.capture = if adding { None } else { Some(add) };
            st.note = None;
        }
        if prefs.shortcuts.custom.contains_key(c.id())
            && widgets::icon_button(ui, Icon::Loop, "Back to the preset's keys").clicked()
        {
            prefs.shortcuts.custom.remove(c.id());
        }
    });
    if let Some(i) = remove {
        let mut list = km.bindings(c).to_vec();
        list.remove(i);
        shortcuts::set_bindings(&mut prefs.shortcuts, c, &list);
        st.capture = None;
    }
}
