//! MIDI controller profiles.
//!
//! A profile describes one kind of controller as data: how to find its MIDI ports, what to
//! send when connecting and disconnecting, how to light its pads, and which of its controls do
//! what by default (its *bindings*). Profiles are JSON: the ones that ship with Numerals are in
//! `assets/midi/`, and your own go in the `midi-profiles` folder of the settings folder.
//!
//! A binding links a control (a CC or a note on a channel) to an [`Action`]. Like a DAW's MIDI
//! settings, bindings can be re-learned and edited per profile; the edits are saved with the
//! preferences and replace the profile's own list.
//!
//! This module has no GUI or MIDI-port code, so mapping can be tested on its own.

use numerals_model::Lane;
use serde::{Deserialize, Serialize};

/// Most chord pads a profile can bind.
pub const MAX_PADS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Cc,
    Note,
}

/// One control on a controller: a CC or a note, on a channel (`1..=16`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Source {
    pub kind: Kind,
    pub channel: u8,
    pub number: u8,
}

impl Source {
    pub fn cc(channel: u8, number: u8) -> Self {
        Source {
            kind: Kind::Cc,
            channel,
            number,
        }
    }

    pub fn note(channel: u8, number: u8) -> Self {
        Source {
            kind: Kind::Note,
            channel,
            number,
        }
    }

    /// Text for lists: `CC 7 · Ch 16` or `Note C3 · Ch 1`.
    pub fn describe(&self) -> String {
        match self.kind {
            Kind::Cc => format!("CC {} · Ch {}", self.number, self.channel),
            Kind::Note => format!("Note {} · Ch {}", note_name(self.number), self.channel),
        }
    }
}

/// A note's name with middle C (60) as C3, as most controllers and DAWs show it.
pub fn note_name(n: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!("{}{}", NAMES[(n % 12) as usize], (n / 12) as i32 - 2)
}

/// A message from a controller, with the channel as `1..=16`. A note-off is a note with value 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Message {
    pub source: Source,
    pub value: u8,
}

impl Message {
    /// Read a raw MIDI message. Anything but notes and CCs is `None`.
    pub fn parse(raw: &[u8]) -> Option<Message> {
        let (&status, rest) = raw.split_first()?;
        let channel = (status & 0x0F) + 1;
        let (kind, number, value) = match (status & 0xF0, rest) {
            (0x90, &[n, v]) => (Kind::Note, n, v),
            (0x80, &[n, _]) => (Kind::Note, n, 0),
            (0xB0, &[n, v]) => (Kind::Cc, n, v),
            _ => return None,
        };
        (number < 128 && value < 128).then_some(Message {
            source: Source {
                kind,
                channel,
                number,
            },
            value,
        })
    }
}

/// What a control does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// A lane's preview level.
    LaneLevel(Lane),
    /// A lane's preview pan.
    LanePan(Lane),
    /// Turn a lane's preview sound on or off.
    LaneSound(Lane),
    OutputVolume,
    /// How hard chords and bass are played.
    Velocity,
    PlayStop,
    RecordArm,
    PrevSection,
    NextSection,
    CursorLeft,
    CursorRight,
    /// Play (and, with Record armed, write) the chord on pad `0..MAX_PADS`.
    Pad(u8),
}

impl Action {
    /// Whether the action takes a value (a fader or knob) rather than a press.
    pub fn continuous(&self) -> bool {
        matches!(
            self,
            Action::LaneLevel(_) | Action::LanePan(_) | Action::OutputVolume | Action::Velocity
        )
    }

    /// Whether the action is one of the pads, which the pads switch governs.
    pub fn is_pad(&self) -> bool {
        matches!(self, Action::Pad(_))
    }

    /// Whether the action changes the mixer: the faders and knobs switch governs these.
    pub fn is_mixer(&self) -> bool {
        matches!(
            self,
            Action::LaneLevel(_) | Action::LanePan(_) | Action::LaneSound(_) | Action::OutputVolume
        )
    }

    pub fn label(&self) -> String {
        match self {
            Action::LaneLevel(l) => format!("{} level", l.name()),
            Action::LanePan(l) => format!("{} pan", l.name()),
            Action::LaneSound(l) => format!("{} sound on/off", l.name()),
            Action::OutputVolume => "Output volume".into(),
            Action::Velocity => "Velocity".into(),
            Action::PlayStop => "Play / stop".into(),
            Action::RecordArm => "Record on/off".into(),
            Action::PrevSection => "Previous section".into(),
            Action::NextSection => "Next section".into(),
            Action::CursorLeft => "Cursor left".into(),
            Action::CursorRight => "Cursor right".into(),
            Action::Pad(i) => format!("Chord pad {}", i + 1),
        }
    }

    /// Every action, in the order a list shows them.
    pub fn all() -> Vec<Action> {
        let mut v = Vec::new();
        for l in Lane::ALL {
            v.push(Action::LaneLevel(l));
        }
        for l in Lane::ALL {
            v.push(Action::LanePan(l));
        }
        for l in Lane::ALL {
            v.push(Action::LaneSound(l));
        }
        v.extend([
            Action::OutputVolume,
            Action::Velocity,
            Action::PlayStop,
            Action::RecordArm,
            Action::PrevSection,
            Action::NextSection,
            Action::CursorLeft,
            Action::CursorRight,
        ]);
        v.extend((0..MAX_PADS as u8).map(Action::Pad));
        v
    }
}

/// How a control's value is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// The value is the position, `0..=127`: a fader, or a knob that sends where it is.
    #[default]
    Absolute,
    /// An endless encoder: `1..=63` turns up, `65..=127` turns down (two's complement).
    RelativeTwos,
    /// An endless encoder around 64: above it turns up, below it turns down.
    RelativeOffset,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Absolute, Mode::RelativeTwos, Mode::RelativeOffset];

    pub fn name(self) -> &'static str {
        match self {
            Mode::Absolute => "Absolute",
            Mode::RelativeTwos => "Relative (±)",
            Mode::RelativeOffset => "Relative (64)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Binding {
    pub source: Source,
    pub action: Action,
    #[serde(default)]
    pub mode: Mode,
}

/// What a message does to an action.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fire {
    /// Move to this position, `0.0..=1.0`.
    Set(f32),
    /// Move by this fraction of the whole range (negative turns down).
    Nudge(f32),
    Press,
    Release,
}

/// The ticks of an endless encoder it takes to cover the whole range.
const ENCODER_STEPS: f32 = 64.0;

/// What `msg` does under `bindings`, in order.
pub fn resolve(bindings: &[Binding], msg: Message) -> Vec<(Action, Fire)> {
    bindings
        .iter()
        .filter(|b| b.source == msg.source)
        .map(|b| {
            let v = msg.value as i32;
            let fire = if !b.action.continuous() {
                if v > 0 { Fire::Press } else { Fire::Release }
            } else {
                match b.mode {
                    Mode::Absolute => Fire::Set(v as f32 / 127.0),
                    Mode::RelativeTwos => {
                        let d = if v < 64 { v } else { v - 128 };
                        Fire::Nudge(d as f32 / ENCODER_STEPS)
                    }
                    Mode::RelativeOffset => Fire::Nudge((v - 64) as f32 / ENCODER_STEPS),
                }
            };
            (b.action, fire)
        })
        .collect()
}

/// A field of a pad-light message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Field {
    /// The control's number (a pad's note, a button's CC).
    Id,
    R,
    G,
    B,
    /// The model byte, from [`LedSpec::variants`].
    Sku,
}

/// One byte of a light message: a fixed value or a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Tok {
    Byte(u8),
    Field(Field),
}

/// A model of a controller family that changes one byte of the light message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Variant {
    /// Matches a port name containing this text (any case).
    pub contains: String,
    pub sku: u8,
}

/// How to light a pad: the SysEx or other message to send, with colour fields `0..=127`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedSpec {
    pub template: Vec<Tok>,
    #[serde(default)]
    pub variants: Vec<Variant>,
    #[serde(default)]
    pub default_sku: u8,
}

impl LedSpec {
    /// The model byte for a port.
    pub fn sku_for(&self, port: &str) -> u8 {
        let p = port.to_ascii_lowercase();
        self.variants
            .iter()
            .find(|v| p.contains(&v.contains.to_ascii_lowercase()))
            .map_or(self.default_sku, |v| v.sku)
    }

    /// The message that lights control `id` in `rgb`.
    pub fn message(&self, sku: u8, id: u8, rgb: [u8; 3]) -> Vec<u8> {
        self.template
            .iter()
            .map(|t| match *t {
                Tok::Byte(b) => b,
                Tok::Field(Field::Id) => id,
                Tok::Field(Field::R) => rgb[0],
                Tok::Field(Field::G) => rgb[1],
                Tok::Field(Field::B) => rgb[2],
                Tok::Field(Field::Sku) => sku,
            })
            .collect()
    }
}

/// A message that tells us which layout the pads are on: only one of them is ours to light.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayoutWatch {
    pub source: Source,
    /// The value that means the pads are on the layout we use.
    pub ours: u8,
}

/// A controller with a screen we can write to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Screen {
    LaunchkeyMk4,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    /// Short text under the name in lists: what it is and what is special about it.
    #[serde(default)]
    pub note: String,
    /// How to find the ports: a port matches a rule when its name contains every text in it
    /// (any case); it matches the profile when it matches any rule. No rules: the port is
    /// chosen by hand.
    #[serde(default)]
    pub ports: Vec<Vec<String>>,
    /// Raw messages sent on connecting, and on disconnecting.
    #[serde(default)]
    pub init: Vec<Vec<u8>>,
    #[serde(default)]
    pub exit: Vec<Vec<u8>>,
    #[serde(default)]
    pub led: Option<LedSpec>,
    #[serde(default)]
    pub layout: Option<LayoutWatch>,
    #[serde(default)]
    pub screen: Option<Screen>,
    #[serde(default)]
    pub bindings: Vec<Binding>,
}

impl Profile {
    /// Whether a port's name is one of this profile's.
    pub fn matches_port(&self, name: &str) -> bool {
        let n = name.to_ascii_lowercase();
        self.ports.iter().any(|rule| {
            !rule.is_empty() && rule.iter().all(|t| n.contains(&t.to_ascii_lowercase()))
        })
    }

    /// Whether the profile finds its own ports (otherwise the user picks one).
    pub fn auto(&self) -> bool {
        !self.ports.is_empty()
    }
}

const BUILTIN: [&str; 4] = [
    include_str!("../assets/midi/launchkey-mk4.json"),
    include_str!("../assets/midi/akai-mpk-mini.json"),
    include_str!("../assets/midi/korg-nanokontrol2.json"),
    include_str!("../assets/midi/generic.json"),
];

/// The profiles that ship with Numerals.
pub fn builtin() -> Vec<Profile> {
    BUILTIN
        .iter()
        .map(|t| serde_json::from_str(t).expect("a built-in MIDI profile is valid JSON"))
        .collect()
}

/// The folder for your own profiles.
pub fn user_dir() -> std::path::PathBuf {
    crate::app::config_dir().join("midi-profiles")
}

/// Every profile: the built-in ones, then those in `dir` (files that do not read are skipped).
/// A profile in `dir` with the id of a built-in one replaces it.
pub fn load_all(dir: &std::path::Path) -> Vec<Profile> {
    let mut all = builtin();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return all;
    };
    let mut files: Vec<_> = rd
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    for f in files {
        let Ok(text) = std::fs::read_to_string(&f) else {
            continue;
        };
        let Ok(p) = serde_json::from_str::<Profile>(&text) else {
            continue;
        };
        match all.iter().position(|x| x.id == p.id) {
            Some(i) => all[i] = p,
            None => all.push(p),
        }
    }
    all
}

/// The profile to use for the ports present: the chosen one, or (with `chosen` `None`) the
/// first that finds one of `inputs`.
pub fn pick<'a>(
    profiles: &'a [Profile],
    chosen: Option<&str>,
    inputs: &[String],
) -> Option<&'a Profile> {
    match chosen {
        Some(id) => profiles.iter().find(|p| p.id == id),
        None => profiles
            .iter()
            .find(|p| p.auto() && inputs.iter().any(|n| p.matches_port(n))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lk() -> Profile {
        builtin()
            .into_iter()
            .find(|p| p.id == "launchkey-mk4")
            .unwrap()
    }

    #[test]
    fn builtins_load() {
        let all = builtin();
        assert!(all.len() >= 4);
        let ids: Vec<_> = all.iter().map(|p| p.id.as_str()).collect();
        assert!(ids.contains(&"launchkey-mk4") && ids.contains(&"generic"));
        for p in &all {
            for b in &p.bindings {
                if let Action::Pad(i) = b.action {
                    assert!((i as usize) < MAX_PADS, "{}", p.name);
                }
                assert!((1..=16).contains(&b.source.channel), "{}", p.name);
            }
        }
    }

    #[test]
    fn parses_messages() {
        assert_eq!(
            Message::parse(&[0x90, 0x61, 100]),
            Some(Message {
                source: Source::note(1, 0x61),
                value: 100
            })
        );
        assert_eq!(Message::parse(&[0x80, 0x61, 9]).unwrap().value, 0);
        assert_eq!(
            Message::parse(&[0xBF, 5, 64]),
            Some(Message {
                source: Source::cc(16, 5),
                value: 64
            })
        );
        assert_eq!(Message::parse(&[0xE0, 0, 64]), None);
        assert_eq!(Message::parse(&[0xB0, 1]), None);
        assert_eq!(Message::parse(&[]), None);
    }

    #[test]
    fn launchkey_pads_and_faders() {
        let p = lk();
        let press = Message::parse(&[0x90, 0x61, 100]).unwrap();
        assert_eq!(
            resolve(&p.bindings, press),
            vec![(Action::Pad(1), Fire::Press)]
        );
        let release = Message::parse(&[0x90, 0x72, 0]).unwrap();
        assert_eq!(
            resolve(&p.bindings, release),
            vec![(Action::Pad(10), Fire::Release)]
        );
        let fader = Message::parse(&[0xBF, 0x05, 127]).unwrap();
        assert_eq!(
            resolve(&p.bindings, fader),
            vec![(Action::LaneLevel(Lane::Chords), Fire::Set(1.0))]
        );
        let master = Message::parse(&[0xBF, 0x0D, 0]).unwrap();
        assert_eq!(
            resolve(&p.bindings, master),
            vec![(Action::OutputVolume, Fire::Set(0.0))]
        );
        let button = Message::parse(&[0xBF, 0x26, 127]).unwrap();
        assert_eq!(
            resolve(&p.bindings, button),
            vec![(Action::LaneSound(Lane::Bass), Fire::Press)]
        );
        // Another channel is another control.
        assert!(resolve(&p.bindings, Message::parse(&[0x91, 0x61, 100]).unwrap()).is_empty());
    }

    #[test]
    fn relative_encoders() {
        let b = |mode| {
            [Binding {
                source: Source::cc(1, 10),
                action: Action::Velocity,
                mode,
            }]
        };
        let m = |v| Message::parse(&[0xB0, 10, v]).unwrap();
        let nudge = |mode, v| match resolve(&b(mode), m(v))[0].1 {
            Fire::Nudge(d) => d,
            other => panic!("{other:?}"),
        };
        assert!(nudge(Mode::RelativeTwos, 1) > 0.0);
        assert!(nudge(Mode::RelativeTwos, 127) < 0.0);
        assert_eq!(
            nudge(Mode::RelativeTwos, 127),
            -nudge(Mode::RelativeTwos, 1)
        );
        assert!(nudge(Mode::RelativeOffset, 65) > 0.0);
        assert!(nudge(Mode::RelativeOffset, 63) < 0.0);
        assert_eq!(nudge(Mode::RelativeOffset, 64), 0.0);
    }

    #[test]
    fn buttons_ignore_mode() {
        let b = [Binding {
            source: Source::note(10, 36),
            action: Action::PlayStop,
            mode: Mode::RelativeTwos,
        }];
        let on = Message::parse(&[0x99, 36, 90]).unwrap();
        assert_eq!(resolve(&b, on), vec![(Action::PlayStop, Fire::Press)]);
    }

    #[test]
    fn ports_and_picking() {
        let all = builtin();
        let l = lk();
        assert!(l.matches_port("Launchkey MK4 49 DAW Out"));
        assert!(l.matches_port("MIDIIN2 (Launchkey MK4 37)"));
        assert!(l.matches_port("MIDIOUT2 (Launchkey MK4 37)"));
        assert!(!l.matches_port("Launchkey MK4 49 MIDI Out"));
        assert!(!l.matches_port("IAC Driver Bus 1"));
        let ports = vec!["IAC Driver Bus 1".to_string(), "MPK mini 3".to_string()];
        assert_eq!(pick(&all, None, &ports).unwrap().id, "akai-mpk-mini");
        assert_eq!(pick(&all, Some("generic"), &ports).unwrap().id, "generic");
        assert!(pick(&all, None, &["IAC Driver Bus 1".to_string()]).is_none());
        assert!(pick(&all, Some("nope"), &ports).is_none());
    }

    #[test]
    fn led_messages() {
        let led = lk().led.unwrap();
        assert_eq!(led.sku_for("Launchkey MK4 37 DAW Out"), 0x14);
        assert_eq!(led.sku_for("Launchkey Mini MK4 DAW Out"), 0x13);
        assert_eq!(
            led.message(0x14, 0x61, [1, 2, 3]),
            vec![
                0xF0, 0x00, 0x20, 0x29, 0x02, 0x14, 0x01, 0x43, 0x61, 1, 2, 3, 0xF7
            ]
        );
    }

    #[test]
    fn profiles_round_trip_and_user_files_win() {
        let p = lk();
        let back: Profile = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(p, back);

        let dir = std::env::temp_dir().join(format!("numerals-midi-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut mine = p.clone();
        mine.name = "Mine".into();
        std::fs::write(dir.join("a.json"), serde_json::to_string(&mine).unwrap()).unwrap();
        std::fs::write(dir.join("broken.json"), "{").unwrap();
        std::fs::write(
            dir.join("b.json"),
            r#"{"id":"x","name":"X","ports":[["x"]]}"#,
        )
        .unwrap();
        let all = load_all(&dir);
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(
            all.iter().find(|q| q.id == "launchkey-mk4").unwrap().name,
            "Mine"
        );
        assert!(all.iter().any(|q| q.id == "x"));
    }

    #[test]
    fn note_names() {
        assert_eq!(note_name(60), "C3");
        assert_eq!(note_name(36), "C1");
        assert_eq!(Source::cc(16, 7).describe(), "CC 7 · Ch 16");
    }
}
