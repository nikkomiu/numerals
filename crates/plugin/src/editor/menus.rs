//! The File and Edit menus, described once and shown three ways: in the app bar, in the macOS
//! menu bar, and in a Linux desktop's global menu. Every way ends in a [`MenuCmd`] that
//! [`NumeralsEditor::run_menu`] carries out.

use super::NumeralsEditor;
use numerals_model::Song;

/// Everything the menus can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
#[cfg_attr(not(feature = "standalone"), allow(dead_code))]
pub enum MenuCmd {
    NewSong = 1,
    OpenSong,
    SaveSong,
    SaveSongAs,
    ImportMidi,
    ImportMidiInKey,
    ImportText,
    PasteText,
    ExportSectionMidi,
    ExportSongMidi,
    ExportSongText,
    CopySectionText,
    Undo,
    Redo,
    Settings,
    About,
    Quit,
}

#[cfg_attr(not(feature = "standalone"), allow(dead_code))]
impl MenuCmd {
    pub const ALL: [MenuCmd; 17] = [
        MenuCmd::NewSong,
        MenuCmd::OpenSong,
        MenuCmd::SaveSong,
        MenuCmd::SaveSongAs,
        MenuCmd::ImportMidi,
        MenuCmd::ImportMidiInKey,
        MenuCmd::ImportText,
        MenuCmd::PasteText,
        MenuCmd::ExportSectionMidi,
        MenuCmd::ExportSongMidi,
        MenuCmd::ExportSongText,
        MenuCmd::CopySectionText,
        MenuCmd::Undo,
        MenuCmd::Redo,
        MenuCmd::Settings,
        MenuCmd::About,
        MenuCmd::Quit,
    ];

    /// The command with this number (the menu item's tag or id).
    pub fn from_id(id: i64) -> Option<MenuCmd> {
        Self::ALL.into_iter().find(|c| *c as i64 == id)
    }
}

/// A keyboard shortcut: the platform's command key (⌘ or Ctrl), maybe Shift, and a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    pub shift: bool,
    /// Lower case letter or punctuation.
    pub key: char,
}

impl Shortcut {
    const fn cmd(key: char) -> Option<Self> {
        Some(Shortcut { shift: false, key })
    }
    const fn cmd_shift(key: char) -> Option<Self> {
        Some(Shortcut { shift: true, key })
    }

    /// As shown in a menu drawn by the app.
    pub fn text(&self) -> String {
        let key = self.key.to_ascii_uppercase();
        if cfg!(target_os = "macos") {
            format!("{}⌘{key}", if self.shift { "⇧" } else { "" })
        } else {
            format!("Ctrl+{}{key}", if self.shift { "Shift+" } else { "" })
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Action {
        cmd: MenuCmd,
        label: String,
        shortcut: Option<Shortcut>,
        enabled: bool,
    },
    /// A small heading over a group (drawn by the app only; system menus show a separator).
    Header(&'static str),
    Separator,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Menu {
    pub title: &'static str,
    pub items: Vec<Item>,
}

/// What the menus depend on.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuState {
    pub can_undo: bool,
    pub can_redo: bool,
    pub key_name: String,
    pub standalone: bool,
    /// Whether the app's own menu (About, Settings, Quit) is shown by the system (macOS), so
    /// Settings need not be in Edit.
    pub app_menu: bool,
}

fn act(cmd: MenuCmd, label: impl Into<String>, shortcut: Option<Shortcut>) -> Item {
    Item::Action {
        cmd,
        label: label.into(),
        shortcut,
        enabled: true,
    }
}

/// The File and Edit menus.
pub fn model(st: &MenuState) -> Vec<Menu> {
    let file = Menu {
        title: "File",
        items: vec![
            Item::Header("Song"),
            act(MenuCmd::NewSong, "New song", Shortcut::cmd('n')),
            act(MenuCmd::OpenSong, "Open song…", Shortcut::cmd('o')),
            act(MenuCmd::SaveSong, "Save song", Shortcut::cmd('s')),
            act(
                MenuCmd::SaveSongAs,
                "Save song as…",
                Shortcut::cmd_shift('s'),
            ),
            Item::Separator,
            Item::Header("Import"),
            act(MenuCmd::ImportMidi, "MIDI file (find the key)…", None),
            act(
                MenuCmd::ImportMidiInKey,
                format!("MIDI file in {}…", st.key_name),
                None,
            ),
            act(MenuCmd::ImportText, "Text file…", None),
            act(MenuCmd::PasteText, "Paste progression text…", None),
            Item::Separator,
            Item::Header("Export"),
            act(MenuCmd::ExportSectionMidi, "Section as MIDI…", None),
            act(MenuCmd::ExportSongMidi, "Song as MIDI…", None),
            act(MenuCmd::ExportSongText, "Song as text…", None),
            act(MenuCmd::CopySectionText, "Copy section as text", None),
        ],
    };
    let mut edit = vec![
        Item::Action {
            cmd: MenuCmd::Undo,
            label: "Undo".into(),
            shortcut: Shortcut::cmd('z'),
            enabled: st.can_undo,
        },
        Item::Action {
            cmd: MenuCmd::Redo,
            label: "Redo".into(),
            shortcut: Shortcut::cmd_shift('z'),
            enabled: st.can_redo,
        },
    ];
    if !st.app_menu {
        edit.push(Item::Separator);
        edit.push(act(MenuCmd::Settings, "Settings…", Shortcut::cmd(',')));
    }
    let mut menus = vec![
        file,
        Menu {
            title: "Edit",
            items: edit,
        },
    ];
    // In a plugin the host owns ⌘S, ⌘Z and the rest, so the menus promise no shortcuts.
    if !st.standalone {
        for m in &mut menus {
            for i in &mut m.items {
                if let Item::Action { shortcut, .. } = i {
                    *shortcut = None;
                }
            }
        }
    }
    menus
}

impl NumeralsEditor {
    pub(super) fn menu_state(&self, song: &Song) -> MenuState {
        MenuState {
            can_undo: self.history.can_undo(),
            can_redo: self.history.can_redo(),
            key_name: song.active().key.name(),
            standalone: self.standalone,
            app_menu: self.system_menu.as_ref().is_some_and(|m| m.has_app_menu()),
        }
    }

    /// Carry out a menu command.
    pub(super) fn run_menu(&mut self, cmd: MenuCmd, ctx: &egui::Context, song: &Song) {
        match cmd {
            MenuCmd::NewSong => self.new_song(),
            MenuCmd::OpenSong => self.open_song(),
            MenuCmd::SaveSong => self.save_song(song, false),
            MenuCmd::SaveSongAs => self.save_song(song, true),
            MenuCmd::ImportMidi => self.import_mid(false),
            MenuCmd::ImportMidiInKey => self.import_mid(true),
            MenuCmd::ImportText => self.import_text_file(),
            MenuCmd::PasteText => self.text_dialog.open = true,
            MenuCmd::ExportSectionMidi => self.export_mid(song, false),
            MenuCmd::ExportSongMidi => self.export_mid(song, true),
            MenuCmd::ExportSongText => self.export_text(true),
            MenuCmd::CopySectionText => self.copy_text(ctx, song),
            MenuCmd::Undo => self.undo(),
            MenuCmd::Redo => self.redo(),
            MenuCmd::Settings => self.open_settings(),
            MenuCmd::About => {
                if let Some(m) = &self.system_menu {
                    m.about();
                }
            }
            MenuCmd::Quit => {
                if self.standalone {
                    self.win_cmds.push(super::chrome::WinCmd::Close);
                }
            }
        }
    }

    /// The menus drawn in the app bar, for when the system has no menu bar for them.
    pub(super) fn app_menus(&mut self, ui: &mut egui::Ui, song: &Song) {
        use super::theme::TEXT;
        use super::widgets::caption;
        let ctx = ui.ctx().clone();
        for menu in model(&self.menu_state(song)) {
            let mut chosen = None;
            ui.menu_button(egui::RichText::new(menu.title).color(TEXT), |ui| {
                ui.set_min_width(230.0);
                for item in &menu.items {
                    match item {
                        Item::Header(t) => {
                            caption(ui, t);
                        }
                        Item::Separator => {
                            ui.separator();
                        }
                        Item::Action {
                            cmd,
                            label,
                            shortcut,
                            enabled,
                        } => {
                            let mut b = egui::Button::new(label.as_str());
                            if let Some(s) = shortcut {
                                b = b.shortcut_text(s.text());
                            }
                            if ui.add_enabled(*enabled, b).clicked() {
                                chosen = Some(*cmd);
                                ui.close();
                            }
                        }
                    }
                }
            });
            if let Some(cmd) = chosen {
                self.run_menu(cmd, &ctx, song);
            }
        }
    }

    /// The app's own shortcuts for menu commands (⌘ on macOS, Ctrl elsewhere). The macOS menu
    /// bar handles its own, so this is for the other cases.
    pub(super) fn menu_shortcuts(&mut self, ctx: &egui::Context, song: &Song) {
        if self
            .system_menu
            .as_ref()
            .is_some_and(|m| m.handles_shortcuts())
        {
            return;
        }
        for menu in model(&self.menu_state(song)) {
            for item in menu.items {
                let Item::Action {
                    cmd,
                    shortcut: Some(s),
                    enabled: true,
                    ..
                } = item
                else {
                    continue;
                };
                let Some(key) = egui_key(s.key) else { continue };
                let mods = if s.shift {
                    egui::Modifiers::COMMAND | egui::Modifiers::SHIFT
                } else {
                    egui::Modifiers::COMMAND
                };
                if ctx.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(mods, key))) {
                    self.run_menu(cmd, ctx, song);
                }
            }
        }
    }
}

fn egui_key(c: char) -> Option<egui::Key> {
    match c {
        ',' => Some(egui::Key::Comma),
        c => egui::Key::from_name(&c.to_ascii_uppercase().to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> MenuState {
        MenuState {
            can_undo: true,
            can_redo: false,
            key_name: "E Major".into(),
            standalone: true,
            app_menu: false,
        }
    }

    #[test]
    fn ids_round_trip() {
        for c in MenuCmd::ALL {
            assert_eq!(MenuCmd::from_id(c as i64), Some(c));
        }
        assert_eq!(MenuCmd::from_id(0), None);
    }

    #[test]
    fn settings_moves_to_the_app_menu() {
        let has_settings = |st: &MenuState| {
            model(st).iter().flat_map(|m| m.items.clone()).any(|i| {
                matches!(
                    i,
                    Item::Action {
                        cmd: MenuCmd::Settings,
                        ..
                    }
                )
            })
        };
        assert!(has_settings(&state()));
        assert!(!has_settings(&MenuState {
            app_menu: true,
            ..state()
        }));
        // The plugin has the Interface settings, in Edit.
        assert!(has_settings(&MenuState {
            standalone: false,
            ..state()
        }));
    }

    #[test]
    fn shortcut_keys_exist() {
        for m in model(&state()) {
            for i in m.items {
                if let Item::Action {
                    shortcut: Some(s), ..
                } = i
                {
                    assert!(egui_key(s.key).is_some(), "{s:?}");
                }
            }
        }
    }
}
