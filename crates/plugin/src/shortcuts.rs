//! Keyboard shortcuts you can change, and presets that follow other DAWs.
//!
//! A [`Command`] is something a key can do. A [`Binding`] is a key with its modifiers. A preset
//! gives each command its keys; your changes are saved on top of the preset as text such as
//! `Cmd+Shift+S` (`Cmd` is Command on macOS and Ctrl elsewhere). Keys that enter chords (1 to 7),
//! move the cursor and delete are not commands: they are the same in every preset.
//!
//! The DAW presets are best-effort: they carry over the shortcuts that exist in Numerals and
//! leave the rest as they are. Anything can be changed in Settings, Shortcuts.

use egui::{Key, Modifiers};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Command {
    NewSong,
    OpenSong,
    SaveSong,
    SaveSongAs,
    Print,
    Undo,
    Redo,
    SelectAll,
    DuplicateSelection,
    Split,
    Tie,
    CycleSize,
    CycleInversion,
    FindChord,
    InsertRest,
    Sixteenth,
    Eighth,
    Quarter,
    Half,
    Whole,
    PrevSection,
    NextSection,
    ToggleMelody,
    ToggleKeys,
    TogglePalette,
    ToggleInspector,
    InspectorChord,
    InspectorSong,
    InspectorOutputs,
    InspectorMixer,
    ZoomIn,
    ZoomOut,
    ZoomReset,
}

impl Command {
    pub const ALL: [Command; 33] = [
        Command::NewSong,
        Command::OpenSong,
        Command::SaveSong,
        Command::SaveSongAs,
        Command::Print,
        Command::Undo,
        Command::Redo,
        Command::SelectAll,
        Command::DuplicateSelection,
        Command::Split,
        Command::Tie,
        Command::CycleSize,
        Command::CycleInversion,
        Command::FindChord,
        Command::InsertRest,
        Command::Sixteenth,
        Command::Eighth,
        Command::Quarter,
        Command::Half,
        Command::Whole,
        Command::PrevSection,
        Command::NextSection,
        Command::ToggleMelody,
        Command::ToggleKeys,
        Command::TogglePalette,
        Command::ToggleInspector,
        Command::InspectorChord,
        Command::InspectorSong,
        Command::InspectorOutputs,
        Command::InspectorMixer,
        Command::ZoomIn,
        Command::ZoomOut,
        Command::ZoomReset,
    ];

    /// The name saved in settings.
    pub fn id(self) -> &'static str {
        match self {
            Command::NewSong => "new_song",
            Command::OpenSong => "open_song",
            Command::SaveSong => "save_song",
            Command::SaveSongAs => "save_song_as",
            Command::Print => "print",
            Command::Undo => "undo",
            Command::Redo => "redo",
            Command::SelectAll => "select_all",
            Command::DuplicateSelection => "duplicate",
            Command::Split => "split",
            Command::Tie => "tie",
            Command::CycleSize => "cycle_size",
            Command::CycleInversion => "cycle_inversion",
            Command::FindChord => "find_chord",
            Command::InsertRest => "rest",
            Command::Sixteenth => "dur_sixteenth",
            Command::Eighth => "dur_eighth",
            Command::Quarter => "dur_quarter",
            Command::Half => "dur_half",
            Command::Whole => "dur_whole",
            Command::PrevSection => "prev_section",
            Command::NextSection => "next_section",
            Command::ToggleMelody => "show_melody",
            Command::ToggleKeys => "show_keys",
            Command::TogglePalette => "show_palette",
            Command::ToggleInspector => "show_inspector",
            Command::InspectorChord => "inspector_chord",
            Command::InspectorSong => "inspector_song",
            Command::InspectorOutputs => "inspector_outputs",
            Command::InspectorMixer => "inspector_mixer",
            Command::ZoomIn => "zoom_in",
            Command::ZoomOut => "zoom_out",
            Command::ZoomReset => "zoom_reset",
        }
    }

    pub fn from_id(id: &str) -> Option<Command> {
        Command::ALL.into_iter().find(|c| c.id() == id)
    }

    pub fn label(self) -> &'static str {
        match self {
            Command::NewSong => "New song",
            Command::OpenSong => "Open song",
            Command::SaveSong => "Save song",
            Command::SaveSongAs => "Save song as",
            Command::Print => "Print sheet music",
            Command::Undo => "Undo",
            Command::Redo => "Redo",
            Command::SelectAll => "Select the whole section",
            Command::DuplicateSelection => "Duplicate the selection",
            Command::Split => "Split the chord",
            Command::Tie => "Tie chords with the same root",
            Command::CycleSize => "Cycle the chord size",
            Command::CycleInversion => "Cycle the inversion",
            Command::FindChord => "Open the chord finder",
            Command::InsertRest => "Insert a rest",
            Command::Sixteenth => "Sixteenth note length",
            Command::Eighth => "Eighth note length",
            Command::Quarter => "Quarter note length",
            Command::Half => "Half note length",
            Command::Whole => "Whole note length",
            Command::PrevSection => "Previous section",
            Command::NextSection => "Next section",
            Command::ToggleMelody => "Show or hide the melody lane",
            Command::ToggleKeys => "Show or hide the piano and fretboard",
            Command::TogglePalette => "Show or hide the chord palette",
            Command::ToggleInspector => "Show or hide the inspector",
            Command::InspectorChord => "Inspector: Chord tab",
            Command::InspectorSong => "Inspector: Song tab",
            Command::InspectorOutputs => "Inspector: Outputs tab",
            Command::InspectorMixer => "Inspector: Mixer tab",
            Command::ZoomIn => "Zoom in",
            Command::ZoomOut => "Zoom out",
            Command::ZoomReset => "Zoom to 100%",
        }
    }

    /// The group it is listed under.
    pub fn group(self) -> &'static str {
        match self {
            Command::NewSong
            | Command::OpenSong
            | Command::SaveSong
            | Command::SaveSongAs
            | Command::Print => "File",
            Command::Undo
            | Command::Redo
            | Command::SelectAll
            | Command::DuplicateSelection
            | Command::Split
            | Command::Tie
            | Command::CycleSize
            | Command::CycleInversion
            | Command::FindChord
            | Command::InsertRest => "Editing",
            Command::Sixteenth
            | Command::Eighth
            | Command::Quarter
            | Command::Half
            | Command::Whole => "Note length",
            Command::PrevSection | Command::NextSection => "Sections",
            _ => "View",
        }
    }

    pub const GROUPS: [&'static str; 5] = ["File", "Editing", "Note length", "Sections", "View"];

    /// Commands for files belong to the standalone app: a plugin's host owns them.
    pub fn standalone_only(self) -> bool {
        self.group() == "File"
    }

    /// Whether holding Shift with the key adds to the length instead of setting it.
    pub fn shift_adds(self) -> bool {
        self.group() == "Note length"
    }

    /// Commands that only make sense with the chord staff focused.
    pub fn staff_only(self) -> bool {
        matches!(
            self,
            Command::SelectAll
                | Command::DuplicateSelection
                | Command::Split
                | Command::Tie
                | Command::CycleSize
                | Command::CycleInversion
                | Command::FindChord
        )
    }
}

/// A key and the modifiers held with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Binding {
    /// Command on macOS, Ctrl elsewhere.
    pub cmd: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: Key,
}

impl Binding {
    pub fn new(cmd: bool, shift: bool, alt: bool, key: Key) -> Binding {
        Binding {
            cmd,
            shift,
            alt,
            key,
        }
    }

    /// `Cmd+Shift+S`, `Alt+3`, `F7`, `Z`.
    pub fn parse(text: &str) -> Option<Binding> {
        let mut b = Binding::new(false, false, false, Key::A);
        let mut key = None;
        for part in text.split('+').map(str::trim) {
            // A trailing `+` is the plus key itself: `Cmd++` splits to an empty last part.
            match part.to_ascii_lowercase().as_str() {
                "cmd" | "ctrl" | "command" => b.cmd = true,
                "shift" => b.shift = true,
                "alt" | "option" => b.alt = true,
                "" => key = Some(Key::Plus),
                _ => key = Some(Key::from_name(part)?),
            }
        }
        b.key = key?;
        Some(b)
    }

    /// As saved.
    pub fn save(&self) -> String {
        let mut s = String::new();
        if self.cmd {
            s += "Cmd+";
        }
        if self.shift {
            s += "Shift+";
        }
        if self.alt {
            s += "Alt+";
        }
        s += self.key.name();
        s
    }

    /// As shown to people, for the platform.
    pub fn text(&self) -> String {
        let key = key_label(self.key);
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

    /// A binding that works anywhere in the window: it has Command or Alt, or is a function
    /// key. A plain key only works with the staff or melody grid focused, so typing in a
    /// text box is never taken for a shortcut.
    pub fn is_global(&self) -> bool {
        self.cmd || self.alt || is_function_key(self.key)
    }

    /// The key, Plus and Equals being one key (Plus is Shift and Equals on most keyboards).
    fn same_key(&self, key: Key) -> bool {
        let plus = |k: Key| matches!(k, Key::Plus | Key::Equals);
        self.key == key || (plus(self.key) && plus(key))
    }

    pub fn matches(&self, key: Key, m: &Modifiers) -> bool {
        let shift_free = matches!(self.key, Key::Plus | Key::Equals);
        self.same_key(key)
            && self.cmd == (m.command || m.ctrl)
            && self.alt == m.alt
            && (shift_free || self.shift == m.shift)
    }

    /// The same key with Shift as an extra, for lengths that Shift adds to.
    fn matches_with_shift(&self, key: Key, m: &Modifiers) -> bool {
        m.shift
            && !self.shift
            && self.same_key(key)
            && self.cmd == (m.command || m.ctrl)
            && self.alt == m.alt
    }

    /// A key that stays the same in every preset, so cannot be given to a command.
    pub fn reserved(&self) -> bool {
        if self.cmd || self.alt {
            return false;
        }
        matches!(
            self.key,
            Key::Num1
                | Key::Num2
                | Key::Num3
                | Key::Num4
                | Key::Num5
                | Key::Num6
                | Key::Num7
                | Key::ArrowLeft
                | Key::ArrowRight
                | Key::ArrowUp
                | Key::ArrowDown
                | Key::Delete
                | Key::Backspace
                | Key::Enter
                | Key::Escape
                | Key::Space
                | Key::Tab
                | Key::C
                | Key::X
                | Key::V
        )
    }

    /// Whether the system menu bar on macOS can carry it: Command with a letter, digit or
    /// punctuation key.
    pub fn native(&self) -> bool {
        self.cmd && !self.alt && self.menu_char().is_some()
    }

    /// The key as one character, in lower case (function keys as the private-use characters
    /// AppKit uses for them).
    pub fn menu_char(&self) -> Option<char> {
        let name = self.key.name();
        let mut cs = name.chars();
        let (first, rest) = (cs.next()?, cs.next());
        if rest.is_none() && first.is_ascii_alphanumeric() {
            return Some(first.to_ascii_lowercase());
        }
        Some(match self.key {
            Key::Num0 => '0',
            Key::Num1 => '1',
            Key::Num2 => '2',
            Key::Num3 => '3',
            Key::Num4 => '4',
            Key::Num5 => '5',
            Key::Num6 => '6',
            Key::Num7 => '7',
            Key::Num8 => '8',
            Key::Num9 => '9',
            Key::Comma => ',',
            Key::Period => '.',
            Key::Plus | Key::Equals => '+',
            Key::Minus => '-',
            Key::Slash => '/',
            Key::Semicolon => ';',
            k => return function_number(k).map(|n| char::from_u32(0xF703 + n).unwrap_or(' ')),
        })
    }
}

fn function_number(k: Key) -> Option<u32> {
    Some(match k {
        Key::F1 => 1,
        Key::F2 => 2,
        Key::F3 => 3,
        Key::F4 => 4,
        Key::F5 => 5,
        Key::F6 => 6,
        Key::F7 => 7,
        Key::F8 => 8,
        Key::F9 => 9,
        Key::F10 => 10,
        Key::F11 => 11,
        Key::F12 => 12,
        _ => return None,
    })
}

pub fn is_function_key(k: Key) -> bool {
    function_number(k).is_some()
}

fn key_label(k: Key) -> String {
    match k {
        Key::Num0 => "0",
        Key::Num1 => "1",
        Key::Num2 => "2",
        Key::Num3 => "3",
        Key::Num4 => "4",
        Key::Num5 => "5",
        Key::Num6 => "6",
        Key::Num7 => "7",
        Key::Num8 => "8",
        Key::Num9 => "9",
        Key::Comma => ",",
        Key::Period => ".",
        Key::Plus | Key::Equals => "+",
        Key::Minus => "-",
        Key::Slash => "/",
        Key::Semicolon => ";",
        k => return k.name().to_string(),
    }
    .to_string()
}

/// The keys you changed, on top of a preset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShortcutPrefs {
    /// A preset's id.
    pub preset: String,
    /// A command's id, and the bindings it has now (empty: none).
    pub custom: BTreeMap<String, Vec<String>>,
}

impl Default for ShortcutPrefs {
    fn default() -> Self {
        ShortcutPrefs {
            preset: "numerals".into(),
            custom: BTreeMap::new(),
        }
    }
}

pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub note: &'static str,
    /// The commands whose keys differ from Numerals' own.
    binds: &'static [(Command, &'static [&'static str])],
}

use Command as C;

/// Numerals' own keys: every command has its keys here.
const BASE: &[(Command, &[&str])] = &[
    (C::NewSong, &["Cmd+N"]),
    (C::OpenSong, &["Cmd+O"]),
    (C::SaveSong, &["Cmd+S"]),
    (C::SaveSongAs, &["Cmd+Shift+S"]),
    (C::Print, &["Cmd+P"]),
    (C::Undo, &["Cmd+Z", "Z"]),
    (C::Redo, &["Cmd+Shift+Z", "Shift+Z", "Cmd+Y"]),
    (C::SelectAll, &["A", "Cmd+A"]),
    (C::DuplicateSelection, &["Shift+D"]),
    (C::Split, &["Slash"]),
    (C::Tie, &["G"]),
    (C::CycleSize, &["E"]),
    (C::CycleInversion, &["I"]),
    (C::FindChord, &["8"]),
    (C::InsertRest, &["0"]),
    (C::Sixteenth, &["H"]),
    (C::Eighth, &["J"]),
    (C::Quarter, &["K"]),
    (C::Half, &["L"]),
    (C::Whole, &["Semicolon"]),
    (C::PrevSection, &["Shift+PageUp"]),
    (C::NextSection, &["Shift+PageDown"]),
    (C::ToggleMelody, &["Cmd+1"]),
    (C::ToggleKeys, &["Cmd+2"]),
    (C::TogglePalette, &["Cmd+3"]),
    (C::ToggleInspector, &["Cmd+4", "P"]),
    (C::InspectorChord, &["Cmd+Shift+C"]),
    (C::InspectorSong, &["Cmd+Shift+I"]),
    (C::InspectorOutputs, &["Cmd+Shift+O"]),
    (C::InspectorMixer, &["Cmd+Shift+M"]),
    (C::ZoomIn, &["Cmd+Plus"]),
    (C::ZoomOut, &["Cmd+Minus"]),
    (C::ZoomReset, &["Cmd+0"]),
];

pub const PRESETS: &[Preset] = &[
    Preset {
        id: "numerals",
        name: "Numerals",
        note: "Numerals' own shortcuts.",
        binds: &[],
    },
    Preset {
        id: "fl",
        name: "FL Studio",
        note: "Panels on the function keys (F5 to F10 open FL's windows), Ctrl+B to duplicate, \
               Ctrl+Q for the chord finder.",
        binds: &[
            (C::Redo, &["Cmd+Shift+Z", "Cmd+Y"]),
            (C::DuplicateSelection, &["Cmd+B"]),
            (C::SelectAll, &["Cmd+A"]),
            (C::Split, &["Cmd+Alt+S"]),
            (C::ToggleMelody, &["F7"]),
            (C::ToggleKeys, &["F8"]),
            (C::TogglePalette, &["F6"]),
            (C::ToggleInspector, &["F5", "P"]),
            (C::InspectorMixer, &["F9"]),
            (C::InspectorOutputs, &["F10"]),
            (C::FindChord, &["Cmd+Q"]),
        ],
    },
    Preset {
        id: "bitwig",
        name: "Bitwig Studio",
        note: "Panels on Alt+1 to Alt+6 like Bitwig's panel toggles, Ctrl+D to duplicate, \
               Ctrl+E to split.",
        binds: &[
            (C::Redo, &["Cmd+Shift+Z", "Cmd+Y"]),
            (C::DuplicateSelection, &["Cmd+D"]),
            (C::SelectAll, &["Cmd+A"]),
            (C::Split, &["Cmd+E"]),
            (C::ToggleKeys, &["Alt+3"]),
            (C::ToggleMelody, &["Alt+6"]),
            (C::TogglePalette, &["Alt+1"]),
            (C::ToggleInspector, &["Alt+2", "P"]),
            (C::InspectorMixer, &["Alt+5"]),
            (C::InspectorOutputs, &["Alt+4"]),
        ],
    },
    Preset {
        id: "ableton",
        name: "Ableton Live",
        note: "Ctrl+D to duplicate, Ctrl+E to split, plain + and - to zoom, Ctrl+Alt+B for \
               the browser (here the palette).",
        binds: &[
            (C::Redo, &["Cmd+Shift+Z", "Cmd+Y"]),
            (C::DuplicateSelection, &["Cmd+D"]),
            (C::SelectAll, &["Cmd+A"]),
            (C::Split, &["Cmd+E"]),
            (C::TogglePalette, &["Cmd+Alt+B"]),
            (C::ToggleInspector, &["Cmd+Alt+I", "P"]),
            (C::ToggleMelody, &["Cmd+Alt+L"]),
            (C::ZoomIn, &["Cmd+Plus", "Plus"]),
            (C::ZoomOut, &["Cmd+Minus", "Minus"]),
        ],
    },
    Preset {
        id: "logic",
        name: "Logic Pro",
        note: "Command+T to split at the cursor, Command+R to repeat (duplicate).",
        binds: &[
            (C::Redo, &["Cmd+Shift+Z", "Cmd+Y"]),
            (C::DuplicateSelection, &["Cmd+R"]),
            (C::SelectAll, &["Cmd+A"]),
            (C::Split, &["Cmd+T"]),
            (C::ToggleKeys, &["Cmd+Alt+K"]),
            (C::ToggleInspector, &["I", "Cmd+4"]),
            (C::CycleInversion, &["Shift+I"]),
            (C::ToggleMelody, &["Cmd+Alt+P"]),
            (C::TogglePalette, &["Cmd+Alt+Y"]),
        ],
    },
    Preset {
        id: "reaper",
        name: "REAPER",
        note: "S to split, Ctrl+Alt+S to save as, Ctrl+P is Preferences in REAPER so Print has \
               no key.",
        binds: &[
            (C::SaveSongAs, &["Cmd+Alt+S"]),
            (C::Print, &[]),
            (C::Redo, &["Cmd+Shift+Z", "Cmd+Y"]),
            (C::Split, &["S"]),
            (C::Tie, &["Cmd+G"]),
            (C::SelectAll, &["Cmd+A"]),
            (C::DuplicateSelection, &["Cmd+D"]),
            (C::ToggleKeys, &["Alt+K"]),
            (C::ZoomIn, &["Plus", "Cmd+Plus"]),
            (C::ZoomOut, &["Minus", "Cmd+Minus"]),
        ],
    },
    Preset {
        id: "cubase",
        name: "Cubase",
        note: "Alt+X to split, Ctrl+D to duplicate, Ctrl+Alt+S to save as, function keys \
               for panels.",
        binds: &[
            (C::SaveSongAs, &["Cmd+Alt+S"]),
            (C::Redo, &["Cmd+Shift+Z", "Cmd+Y"]),
            (C::Split, &["Alt+X"]),
            (C::DuplicateSelection, &["Cmd+D"]),
            (C::SelectAll, &["Cmd+A"]),
            (C::ToggleKeys, &["F4"]),
            (C::ToggleInspector, &["Alt+I", "P"]),
            (C::InspectorMixer, &["F3"]),
            (C::ToggleMelody, &["Cmd+E"]),
        ],
    },
    Preset {
        id: "studioone",
        name: "Studio One",
        note: "Ctrl+B to split, Ctrl+D to duplicate, function keys for panels.",
        binds: &[
            (C::Redo, &["Cmd+Shift+Z", "Cmd+Y"]),
            (C::Split, &["Cmd+B"]),
            (C::DuplicateSelection, &["Cmd+D"]),
            (C::SelectAll, &["Cmd+A"]),
            (C::TogglePalette, &["F5"]),
            (C::ToggleInspector, &["F4", "P"]),
            (C::InspectorMixer, &["F3"]),
            (C::ToggleMelody, &["F2"]),
        ],
    },
];

pub fn preset(id: &str) -> &'static Preset {
    PRESETS.iter().find(|p| p.id == id).unwrap_or(&PRESETS[0])
}

fn parse_all(list: &[&str]) -> Vec<Binding> {
    list.iter().filter_map(|s| Binding::parse(s)).collect()
}

/// The keys of a preset: every command's bindings.
pub fn preset_bindings(id: &str) -> BTreeMap<Command, Vec<Binding>> {
    let mut map: BTreeMap<Command, Vec<Binding>> =
        BASE.iter().map(|(c, keys)| (*c, parse_all(keys))).collect();
    for (c, keys) in preset(id).binds {
        map.insert(*c, parse_all(keys));
    }
    map
}

/// What each command's keys are now: the preset's, and your changes.
#[derive(Debug, Clone, PartialEq)]
pub struct Keymap {
    map: BTreeMap<Command, Vec<Binding>>,
}

impl Default for Keymap {
    fn default() -> Self {
        Keymap::build(&ShortcutPrefs::default())
    }
}

impl Keymap {
    pub fn build(prefs: &ShortcutPrefs) -> Keymap {
        let mut map = preset_bindings(&prefs.preset);
        for (id, list) in &prefs.custom {
            if let Some(c) = Command::from_id(id) {
                map.insert(c, list.iter().filter_map(|s| Binding::parse(s)).collect());
            }
        }
        Keymap { map }
    }

    pub fn bindings(&self, cmd: Command) -> &[Binding] {
        self.map.get(&cmd).map_or(&[], Vec::as_slice)
    }

    /// Every command with each of its bindings.
    pub fn entries(&self) -> impl Iterator<Item = (Command, Binding)> + '_ {
        self.map
            .iter()
            .flat_map(|(c, list)| list.iter().map(|b| (*c, *b)))
    }

    /// The command for a key press, and whether Shift was held as an extra (adding to a length
    /// rather than setting it).
    pub fn lookup(&self, key: Key, m: &Modifiers) -> Option<(Command, bool)> {
        if let Some((c, _)) = self.entries().find(|(_, b)| b.matches(key, m)) {
            return Some((c, false));
        }
        self.entries()
            .find(|(c, b)| c.shift_adds() && b.matches_with_shift(key, m))
            .map(|(c, _)| (c, true))
    }

    /// The command that has this binding, if any.
    pub fn owner(&self, b: &Binding) -> Option<Command> {
        self.entries().find(|(_, o)| o == b).map(|(c, _)| c)
    }
}

/// Take a key press matching `b` out of this frame's input. True if there was one.
pub fn consume(ctx: &egui::Context, b: &Binding) -> bool {
    ctx.input_mut(|i| {
        let at = i.events.iter().position(|e| {
            matches!(e, egui::Event::Key { key, pressed: true, modifiers, .. } if b.matches(*key, modifiers))
        });
        at.map(|n| i.events.remove(n)).is_some()
    })
}

/// The bindings to save for `cmd` so it ends up with `list`: nothing at all if that is the
/// preset's own.
pub fn set_bindings(prefs: &mut ShortcutPrefs, cmd: Command, list: &[Binding]) {
    let base = preset_bindings(&prefs.preset);
    if base.get(&cmd).map(Vec::as_slice) == Some(list) {
        prefs.custom.remove(cmd.id());
    } else {
        prefs.custom.insert(
            cmd.id().to_string(),
            list.iter().map(Binding::save).collect(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mods(cmd: bool, shift: bool, alt: bool) -> Modifiers {
        Modifiers {
            command: cmd,
            ctrl: cmd,
            shift,
            alt,
            ..Default::default()
        }
    }

    #[test]
    fn bindings_round_trip() {
        for s in [
            "Cmd+Shift+S",
            "Alt+3",
            "F7",
            "Z",
            "Cmd+Plus",
            "Shift+PageUp",
        ] {
            let b = Binding::parse(s).unwrap_or_else(|| panic!("{s}"));
            assert_eq!(Binding::parse(&b.save()), Some(b), "{s}");
        }
        assert_eq!(Binding::parse("Cmd++").unwrap().key, Key::Plus);
        assert!(Binding::parse("Cmd+Nonsense").is_none());
    }

    #[test]
    fn every_key_name_round_trips() {
        for k in Key::ALL {
            assert_eq!(Key::from_name(k.name()), Some(*k), "{k:?}");
        }
    }

    #[test]
    fn every_preset_parses_and_has_no_clashes() {
        for p in PRESETS {
            let map = preset_bindings(p.id);
            for c in Command::ALL {
                let want = if p.id == "numerals" || !p.binds.iter().any(|(x, _)| *x == c) {
                    BASE.iter().find(|(x, _)| *x == c).unwrap().1.len()
                } else {
                    p.binds.iter().find(|(x, _)| *x == c).unwrap().1.len()
                };
                assert_eq!(map[&c].len(), want, "{} {:?} did not parse", p.id, c);
            }
            let km = Keymap::build(&ShortcutPrefs {
                preset: p.id.into(),
                ..Default::default()
            });
            let all: Vec<_> = km.entries().collect();
            for (i, (ca, a)) in all.iter().enumerate() {
                assert!(!a.reserved(), "{}: {ca:?} uses a reserved key", p.id);
                for (cb, b) in &all[i + 1..] {
                    assert!(a != b, "{}: {ca:?} and {cb:?} share {a:?}", p.id);
                }
            }
        }
    }

    #[test]
    fn lookup_matches_modifiers_exactly() {
        let km = Keymap::default();
        assert_eq!(
            km.lookup(Key::Z, &mods(true, false, false)),
            Some((C::Undo, false))
        );
        assert_eq!(
            km.lookup(Key::Z, &mods(false, false, false)),
            Some((C::Undo, false))
        );
        assert_eq!(
            km.lookup(Key::Z, &mods(false, true, false)),
            Some((C::Redo, false))
        );
        assert_eq!(km.lookup(Key::Z, &mods(false, false, true)), None);
        // Shift with a length key adds to it.
        assert_eq!(
            km.lookup(Key::H, &mods(false, true, false)),
            Some((C::Sixteenth, true))
        );
        assert_eq!(
            km.lookup(Key::H, &mods(false, false, false)),
            Some((C::Sixteenth, false))
        );
        // Zoom in is on Plus whichever way the keyboard reports it.
        assert_eq!(
            km.lookup(Key::Equals, &mods(true, false, false)),
            Some((C::ZoomIn, false))
        );
        assert_eq!(
            km.lookup(Key::Plus, &mods(true, true, false)),
            Some((C::ZoomIn, false))
        );
    }

    #[test]
    fn custom_bindings_replace_the_presets() {
        let mut p = ShortcutPrefs::default();
        let b = Binding::parse("Cmd+Alt+G").unwrap();
        set_bindings(&mut p, C::Tie, &[b]);
        let km = Keymap::build(&p);
        assert_eq!(km.bindings(C::Tie), &[b]);
        assert_eq!(km.lookup(Key::G, &mods(false, false, false)), None);
        // Setting it back to the preset's own leaves nothing saved.
        set_bindings(&mut p, C::Tie, &[Binding::parse("G").unwrap()]);
        assert!(p.custom.is_empty());
    }

    #[test]
    fn plain_keys_are_not_global() {
        assert!(!Binding::parse("Z").unwrap().is_global());
        assert!(!Binding::parse("Shift+D").unwrap().is_global());
        assert!(Binding::parse("F7").unwrap().is_global());
        assert!(Binding::parse("Alt+1").unwrap().is_global());
    }

    #[test]
    fn ids_are_unique_and_round_trip() {
        for c in Command::ALL {
            assert_eq!(Command::from_id(c.id()), Some(c));
        }
        assert!(Binding::parse("1").unwrap().reserved());
    }
}
