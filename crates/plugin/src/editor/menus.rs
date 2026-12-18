//! The File and Edit menus, described once and shown three ways: in the app bar, in the macOS
//! menu bar, and in a Linux desktop's global menu. Every way ends in a [`MenuCmd`] that
//! [`NumeralsEditor::run_menu`] carries out.

use super::NumeralsEditor;
use numerals_model::Song;

/// Everything the menus can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
#[cfg_attr(
    not(all(feature = "standalone", any(target_os = "macos", target_os = "linux"))),
    allow(dead_code)
)]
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
    Print,
    ExportMusicXml,
    Undo,
    Redo,
    Settings,
    About,
    Quit,
    ShowMelody,
    ShowPalette,
    ShowInspector,
    ShowKeys,
    InspectorChord,
    InspectorSong,
    InspectorOutputs,
    InspectorMixer,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Welcome,
}

#[cfg_attr(
    not(all(feature = "standalone", any(target_os = "macos", target_os = "linux"))),
    allow(dead_code)
)]
impl MenuCmd {
    pub const ALL: [MenuCmd; 31] = [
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
        MenuCmd::Print,
        MenuCmd::ExportMusicXml,
        MenuCmd::Undo,
        MenuCmd::Redo,
        MenuCmd::Settings,
        MenuCmd::About,
        MenuCmd::Quit,
        MenuCmd::ShowMelody,
        MenuCmd::ShowPalette,
        MenuCmd::ShowInspector,
        MenuCmd::ShowKeys,
        MenuCmd::InspectorChord,
        MenuCmd::InspectorSong,
        MenuCmd::InspectorOutputs,
        MenuCmd::InspectorMixer,
        MenuCmd::ZoomIn,
        MenuCmd::ZoomOut,
        MenuCmd::ZoomReset,
        MenuCmd::Welcome,
    ];

    /// The command with this number (the menu item's tag or id).
    pub fn from_id(id: i64) -> Option<MenuCmd> {
        Self::ALL.into_iter().find(|c| *c as i64 == id)
    }
}

impl crate::shortcuts::Command {
    /// The menu command that does the same.
    pub(super) fn menu(self) -> Option<MenuCmd> {
        use crate::shortcuts::Command as C;
        Some(match self {
            C::NewSong => MenuCmd::NewSong,
            C::OpenSong => MenuCmd::OpenSong,
            C::SaveSong => MenuCmd::SaveSong,
            C::SaveSongAs => MenuCmd::SaveSongAs,
            C::Print => MenuCmd::Print,
            C::Undo => MenuCmd::Undo,
            C::Redo => MenuCmd::Redo,
            C::ToggleMelody => MenuCmd::ShowMelody,
            C::ToggleKeys => MenuCmd::ShowKeys,
            C::TogglePalette => MenuCmd::ShowPalette,
            C::ToggleInspector => MenuCmd::ShowInspector,
            C::InspectorChord => MenuCmd::InspectorChord,
            C::InspectorSong => MenuCmd::InspectorSong,
            C::InspectorOutputs => MenuCmd::InspectorOutputs,
            C::InspectorMixer => MenuCmd::InspectorMixer,
            C::ZoomIn => MenuCmd::ZoomIn,
            C::ZoomOut => MenuCmd::ZoomOut,
            C::ZoomReset => MenuCmd::ZoomReset,
            _ => return None,
        })
    }
}

/// The menu shortcut of each command: its first key that works anywhere in the window.
pub(super) fn keymap_shortcuts(km: &crate::shortcuts::Keymap) -> Vec<(MenuCmd, Shortcut)> {
    crate::shortcuts::Command::ALL
        .into_iter()
        .filter_map(|c| {
            let mc = c.menu()?;
            let b = km.bindings(c).iter().find(|b| b.is_global())?;
            Some((mc, Shortcut::of(b)?))
        })
        .collect()
}

/// A keyboard shortcut as a menu shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    /// The platform's command key (⌘ or Ctrl).
    pub cmd: bool,
    pub shift: bool,
    pub alt: bool,
    /// Lower case letter or punctuation, or a function key as AppKit's private-use character.
    pub key: char,
}

impl Shortcut {
    /// ⌘ and a key.
    const fn cmd(key: char) -> Option<Self> {
        Some(Shortcut {
            cmd: true,
            shift: false,
            alt: false,
            key,
        })
    }

    /// The menu's shortcut for a binding, if it has a key a menu can show.
    pub fn of(b: &crate::shortcuts::Binding) -> Option<Self> {
        Some(Shortcut {
            cmd: b.cmd,
            shift: b.shift,
            alt: b.alt,
            key: b.menu_char()?,
        })
    }

    // Only the macOS menu bar asks, and only in the app.
    #[cfg_attr(
        not(all(feature = "standalone", target_os = "macos")),
        allow(dead_code)
    )]
    /// Whether the macOS menu bar can carry it itself: ⌘ with a character key.
    pub fn native(&self) -> bool {
        self.cmd && !self.alt && self.function_key().is_none()
    }

    /// The F number, for a function key.
    pub fn function_key(&self) -> Option<u32> {
        let c = self.key as u32;
        (0xF704..=0xF70F).contains(&c).then(|| c - 0xF703)
    }

    /// As shown in a menu drawn by the app.
    pub fn text(&self) -> String {
        let key = match self.function_key() {
            Some(n) => format!("F{n}"),
            None => self.key.to_ascii_uppercase().to_string(),
        };
        if cfg!(target_os = "macos") {
            format!(
                "{}{}{}{key}",
                if self.alt { "⌥" } else { "" },
                if self.shift { "⇧" } else { "" },
                if self.cmd { "⌘" } else { "" },
            )
        } else {
            format!(
                "{}{}{}{key}",
                if self.cmd { "Ctrl+" } else { "" },
                if self.shift { "Shift+" } else { "" },
                if self.alt { "Alt+" } else { "" },
            )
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
        /// A checkmark item, and whether it is checked.
        checked: Option<bool>,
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
    /// Which panels are shown: melody, palette, inspector, keys.
    pub panels: [bool; 4],
    /// The shortcut each command has now (the keymap's first key that works anywhere).
    pub keys: Vec<(MenuCmd, Shortcut)>,
}

fn sc(st: &MenuState, cmd: MenuCmd) -> Option<Shortcut> {
    st.keys.iter().find(|(c, _)| *c == cmd).map(|(_, s)| *s)
}

fn act(cmd: MenuCmd, label: impl Into<String>, shortcut: Option<Shortcut>) -> Item {
    Item::Action {
        cmd,
        label: label.into(),
        shortcut,
        enabled: true,
        checked: None,
    }
}

fn check(cmd: MenuCmd, label: &str, shortcut: Option<Shortcut>, on: bool) -> Item {
    Item::Action {
        cmd,
        label: label.into(),
        shortcut,
        enabled: true,
        checked: Some(on),
    }
}

/// The File, Edit and View menus, and in the app a Window menu.
pub fn model(st: &MenuState) -> Vec<Menu> {
    let sc = |c: MenuCmd| sc(st, c);
    let file = Menu {
        title: "File",
        items: vec![
            Item::Header("Song"),
            act(MenuCmd::NewSong, "New song", sc(MenuCmd::NewSong)),
            act(MenuCmd::OpenSong, "Open song…", sc(MenuCmd::OpenSong)),
            act(MenuCmd::SaveSong, "Save song", sc(MenuCmd::SaveSong)),
            act(
                MenuCmd::SaveSongAs,
                "Save song as…",
                sc(MenuCmd::SaveSongAs),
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
            act(MenuCmd::ExportMusicXml, "Sheet music as MusicXML…", None),
            Item::Separator,
            act(MenuCmd::Print, "Print sheet music…", sc(MenuCmd::Print)),
        ],
    };
    let mut edit = vec![
        Item::Action {
            cmd: MenuCmd::Undo,
            label: "Undo".into(),
            shortcut: sc(MenuCmd::Undo),
            enabled: st.can_undo,
            checked: None,
        },
        Item::Action {
            cmd: MenuCmd::Redo,
            label: "Redo".into(),
            shortcut: sc(MenuCmd::Redo),
            enabled: st.can_redo,
            checked: None,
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
        view(st),
    ];
    // The welcome screen is the app's: a plugin's song belongs to its host's project. macOS
    // adds these items to its own Window menu.
    if st.standalone {
        menus.push(Menu {
            title: "Window",
            items: vec![act(MenuCmd::Welcome, "Show welcome screen", None)],
        });
    }
    // Where the system has no app menu to hold it.
    if !st.app_menu {
        menus.push(Menu {
            title: "Help",
            items: vec![act(MenuCmd::About, "About Numerals", None)],
        });
    }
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

/// The View menu: a checkmark for each panel, in the order of the buttons at the top right,
/// with ⌘1 to ⌘4 (Ctrl elsewhere); a command for each inspector tab; and the zoom.
fn view(st: &MenuState) -> Menu {
    let sc = |c: MenuCmd| sc(st, c);
    let [melody, palette, inspector, keys] = st.panels;
    let mut items = vec![
        check(
            MenuCmd::ShowMelody,
            "Melody lane",
            sc(MenuCmd::ShowMelody),
            melody,
        ),
        check(
            MenuCmd::ShowKeys,
            "Piano and fretboard",
            sc(MenuCmd::ShowKeys),
            keys,
        ),
        check(
            MenuCmd::ShowPalette,
            "Chord palette",
            sc(MenuCmd::ShowPalette),
            palette,
        ),
        check(
            MenuCmd::ShowInspector,
            "Inspector",
            sc(MenuCmd::ShowInspector),
            inspector,
        ),
        Item::Separator,
        act(
            MenuCmd::InspectorChord,
            "Inspector: Chord",
            sc(MenuCmd::InspectorChord),
        ),
        act(
            MenuCmd::InspectorSong,
            "Inspector: Song",
            sc(MenuCmd::InspectorSong),
        ),
        act(
            MenuCmd::InspectorOutputs,
            "Inspector: Outputs",
            sc(MenuCmd::InspectorOutputs),
        ),
    ];
    if st.standalone {
        items.push(act(
            MenuCmd::InspectorMixer,
            "Inspector: Mixer",
            sc(MenuCmd::InspectorMixer),
        ));
    }
    items.extend([
        Item::Separator,
        act(MenuCmd::ZoomIn, "Zoom in", sc(MenuCmd::ZoomIn)),
        act(MenuCmd::ZoomOut, "Zoom out", sc(MenuCmd::ZoomOut)),
        act(MenuCmd::ZoomReset, "Actual size", sc(MenuCmd::ZoomReset)),
    ]);
    Menu {
        title: "View",
        items,
    }
}

impl NumeralsEditor {
    pub(super) fn menu_state(&self, song: &Song) -> MenuState {
        MenuState {
            can_undo: self.history.can_undo(),
            can_redo: self.history.can_redo(),
            key_name: song.active().key.name(),
            standalone: self.standalone,
            app_menu: self.system_menu.as_ref().is_some_and(|m| m.has_app_menu()),
            panels: [
                self.prefs.melody,
                self.prefs.palette,
                self.prefs.inspector,
                self.prefs.keys,
            ],
            keys: if self.shortcut_ui.capture.is_some() {
                Vec::new()
            } else {
                keymap_shortcuts(&self.keymap)
            },
        }
    }

    /// Carry out a menu command.
    pub(super) fn run_menu(&mut self, cmd: MenuCmd, ctx: &egui::Context, song: &Song) {
        // A command from the system menu bar comes with no input event, so draw its result now.
        ctx.request_repaint();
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
            MenuCmd::Print => self.open_print(song, false),
            MenuCmd::ExportMusicXml => self.open_print(song, true),
            MenuCmd::Undo => self.undo(),
            MenuCmd::Redo => self.redo(),
            MenuCmd::Settings => self.open_settings(),
            MenuCmd::About => self.about.open = true,
            MenuCmd::Quit => {
                if self.standalone {
                    self.win_cmds.push(super::chrome::WinCmd::Close);
                }
            }
            MenuCmd::ShowMelody => self.prefs.melody ^= true,
            MenuCmd::ShowPalette => self.prefs.palette ^= true,
            MenuCmd::ShowInspector => self.prefs.inspector ^= true,
            MenuCmd::ShowKeys => self.prefs.keys ^= true,
            MenuCmd::InspectorChord => self.show_inspector_tab(super::inspector::Tab::Chord),
            MenuCmd::InspectorSong => self.show_inspector_tab(super::inspector::Tab::Song),
            MenuCmd::InspectorOutputs => self.show_inspector_tab(super::inspector::Tab::Outputs),
            MenuCmd::InspectorMixer => self.show_inspector_tab(super::inspector::Tab::Mixer),
            MenuCmd::ZoomIn => self.zoom_step(1),
            MenuCmd::ZoomOut => self.zoom_step(-1),
            MenuCmd::ZoomReset => self.prefs.zoom = 1.0,
            MenuCmd::Welcome => self.open_welcome(false),
        }
    }

    /// The menus drawn in the app bar, for when the system has no menu bar for them.
    pub(super) fn app_menus(&mut self, ui: &mut egui::Ui, song: &Song) {
        use super::theme::{text, text_muted};
        use super::widgets::caption;
        let ctx = ui.ctx().clone();
        // One menu button, with each menu (File, Edit, View) a submenu of it.
        let button = super::widgets::icon_button(ui, super::icons::Icon::Menu, "Menu");
        let mut chosen = None;
        egui::Popup::menu(&button)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_min_width(120.0);
                for menu in model(&self.menu_state(song)) {
                    ui.menu_button(egui::RichText::new(menu.title).color(text()), |ui| {
                        ui.set_min_width(260.0);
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
                                    checked,
                                } => {
                                    let name = match checked {
                                        Some(true) => format!("✓  {label}"),
                                        Some(false) => format!("     {label}"),
                                        None => label.clone(),
                                    };
                                    let mut b = egui::Button::new(name);
                                    // The shortcut sits at the right end, quieter than the name.
                                    if let Some(s) = shortcut {
                                        b = b.shortcut_text(
                                            egui::RichText::new(s.text()).color(text_muted()),
                                        );
                                    }
                                    if ui.add_enabled(*enabled, b).clicked() {
                                        chosen = Some(*cmd);
                                        ui.close();
                                    }
                                }
                            }
                        }
                    });
                }
            });
        if let Some(cmd) = chosen {
            egui::Popup::close_all(&ctx);
            self.run_menu(cmd, &ctx, song);
        }
    }

    /// Open the inspector (if it is closed) on a tab.
    pub(super) fn show_inspector_tab(&mut self, tab: super::inspector::Tab) {
        // The Mixer tab exists only in the standalone app.
        if tab == super::inspector::Tab::Mixer && !self.standalone {
            return;
        }
        self.prefs.inspector = true;
        self.inspector_tab = tab;
    }

    /// Zoom to the next level up or down.
    pub(super) fn zoom_step(&mut self, dir: i32) {
        let zooms = super::panels::ZOOMS;
        let nearest = zooms
            .iter()
            .enumerate()
            .min_by(|a, b| {
                (a.1 - self.prefs.zoom)
                    .abs()
                    .total_cmp(&(b.1 - self.prefs.zoom).abs())
            })
            .map_or(0, |(i, _)| i);
        let i = (nearest as i32 + dir).clamp(0, zooms.len() as i32 - 1) as usize;
        self.prefs.zoom = zooms[i];
    }

    /// The app's own shortcuts for menu commands: the keymap's keys that work anywhere in the
    /// window. The macOS menu bar takes the ones it can show; the rest are handled here. A
    /// plugin's host owns these keys, so there they work only with the editor focused.
    pub(super) fn menu_shortcuts(&mut self, ctx: &egui::Context, song: &Song) {
        if !self.standalone || self.shortcut_ui.capture.is_some() {
            return;
        }
        let system = self
            .system_menu
            .as_ref()
            .is_some_and(|m| m.handles_shortcuts());
        let mut run = None;
        // Settings has its own key everywhere.
        let settings = crate::shortcuts::Binding::new(true, false, false, egui::Key::Comma);
        if !system && crate::shortcuts::consume(ctx, &settings) {
            run = Some(MenuCmd::Settings);
        }
        for (c, b) in self.keymap.entries() {
            let Some(mc) = c.menu() else { continue };
            if !b.is_global() || (system && b.native()) {
                continue;
            }
            let enabled = match mc {
                MenuCmd::Undo => self.history.can_undo(),
                MenuCmd::Redo => self.history.can_redo(),
                _ => true,
            };
            if enabled && crate::shortcuts::consume(ctx, &b) {
                run = Some(mc);
                break;
            }
        }
        if let Some(mc) = run {
            self.run_menu(mc, ctx, song);
        }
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
            panels: [true; 4],
            keys: keymap_shortcuts(&crate::shortcuts::Keymap::default()),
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
    fn shortcuts_follow_the_keymap() {
        let st = state();
        let find = |cmd| {
            model(&st)
                .iter()
                .flat_map(|m| m.items.clone())
                .find_map(|i| match i {
                    Item::Action {
                        cmd: c, shortcut, ..
                    } if c == cmd => Some(shortcut),
                    _ => None,
                })
        };
        assert!(find(MenuCmd::SaveSong).flatten().is_some());
        assert!(find(MenuCmd::ShowMelody).flatten().is_some());
    }
}
