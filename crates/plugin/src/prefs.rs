//! Editor layout preferences: which panels are shown, the palette tab, and zoom. The plugin
//! saves them with the host project; the standalone app saves them in its settings file.

use nice_plug::params::persist::PersistentField;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PaletteTab {
    /// Every common chord laid out by root degree.
    #[default]
    Chords,
    Popular,
    Find,
    Progressions,
    Hooktheory,
}

/// Piano or fretboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum KeysView {
    #[default]
    Piano,
    Guitar,
}

/// What the keys panel shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeysShow {
    pub playhead: bool,
    pub cursor: bool,
    pub selection: bool,
    pub midi_in: bool,
    pub hover_palette: bool,
    pub hover_main: bool,
    /// Parts: chords, bass, melody.
    pub lanes: [bool; 3],
    /// The part the guitar fretboard shows: 0 chords, 1 bass, 2 melody.
    pub guitar_role: usize,
}

impl Default for KeysShow {
    fn default() -> Self {
        KeysShow {
            playhead: true,
            cursor: true,
            selection: true,
            midi_in: true,
            hover_palette: true,
            hover_main: true,
            lanes: [true; 3],
            guitar_role: 0,
        }
    }
}

/// One value a lane. Settings saved with fewer lanes keep `fill` for the rest.
fn per_lane<'de, D: serde::Deserializer<'de>>(
    d: D,
    fill: f32,
) -> Result<[f32; numerals_model::LANES], D::Error> {
    let saved = Vec::<f32>::deserialize(d)?;
    Ok(std::array::from_fn(|i| {
        saved.get(i).copied().unwrap_or(fill)
    }))
}

fn levels_from<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<[f32; numerals_model::LANES], D::Error> {
    per_lane(d, 1.0)
}

fn pans_from<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<[f32; numerals_model::LANES], D::Error> {
    per_lane(d, 0.0)
}

/// How a palette chord is heard before it is placed. A click always places it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Audition {
    /// Hovering plays the chord.
    #[default]
    Hover,
    /// Right-clicking plays the chord.
    RightClick,
    /// Hovering with Shift held plays the chord.
    ShiftHover,
}

impl Audition {
    pub const ALL: [Audition; 3] = [Audition::Hover, Audition::RightClick, Audition::ShiftHover];

    pub const fn name(self) -> &'static str {
        match self {
            Audition::Hover => "Hover to hear",
            Audition::RightClick => "Right-click to hear",
            Audition::ShiftHover => "Shift + hover to hear",
        }
    }

    /// The palette's hint: how to hear, and that a click places.
    pub const fn hint(self) -> &'static str {
        match self {
            Audition::Hover => "Click to insert at the cursor · hover to hear",
            Audition::RightClick => "Click to insert at the cursor · right-click to hear",
            Audition::ShiftHover => "Click to insert at the cursor · Shift + hover to hear",
        }
    }
}

/// Which MIDI controller profile is used, and what its controls are bound to.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MidiPrefs {
    /// A profile's id, or `None` to find one by the ports that are there.
    pub profile: Option<String>,
    /// The input port for a profile that does not find its own.
    pub port: Option<String>,
    /// Bindings you changed, by profile id. A profile with an entry uses it in place of its own
    /// list.
    pub edits: std::collections::BTreeMap<String, Vec<crate::midi_profile::Binding>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiPrefs {
    /// The chord inspector on the right.
    pub inspector: bool,
    /// Its width, in points.
    pub inspector_width: f32,
    /// The chord palette dock at the bottom.
    pub palette: bool,
    /// The melody grid above the chord staff.
    pub melody: bool,
    pub palette_tab: PaletteTab,
    pub zoom: f32,
    /// Link a MIDI controller: take over its pads, faders and knobs.
    pub link_device: bool,
    /// With a linked controller, show palette chords on its pads and play them from the pads.
    pub pads: bool,
    /// With a linked controller, its faders and knobs set the mixer (levels, pans, sounds).
    pub faders: bool,
    /// Preview level of each lane (chords, bass, melody, piano), `0.0..=1.0`.
    #[serde(deserialize_with = "levels_from")]
    pub levels: [f32; numerals_model::LANES],
    /// Pan of each lane (chords, bass, melody, piano) in the preview, `-1.0` left to `1.0` right.
    #[serde(deserialize_with = "pans_from")]
    pub pans: [f32; numerals_model::LANES],
    /// How palette chords are heard before they are placed.
    pub audition: Audition,
    /// The pads follow the palette tab (Chords or Popular) instead of always showing Chords.
    pub pads_follow: bool,
    /// The octave number of middle C (MIDI 60) in note names: 4 (scientific), 3 or 5.
    pub middle_c: i8,
    /// The keys panel (piano or fretboard) at the bottom.
    pub keys: bool,
    pub keys_view: KeysView,
    pub keys_show: KeysShow,
    /// Hooktheory credentials are saved in the system's secure store ("Remember me"), so sign
    /// in with them when the editor opens. Only this flag is here; the secrets are not.
    pub hooktheory_saved: bool,
    /// The MIDI controller profile and its edited bindings.
    pub midi: MidiPrefs,
    /// The Hooktheory tab's "Songs with this progression" panel on the right is shown.
    pub ht_songs: bool,
    /// Its width, in points.
    pub ht_songs_width: f32,
    /// The look: colours, saturation and brightness, glass opacity, animation speed.
    pub theme: crate::look::Theme,
    /// The sound pack lanes play through (a file name without `.sf2` in the packs folder).
    /// `None` uses the built-in synth for everything.
    pub sound_pack: Option<String>,
    /// Scroll sideways the other way (trackpads and tilt wheels).
    pub invert_scroll_x: bool,
    /// Scroll up and down the other way.
    pub invert_scroll_y: bool,
    /// Holding the right button and dragging over the melody grid deletes the notes it passes
    /// over. Off: a right-click deletes the one note under the pointer.
    pub erase_drag: bool,
    /// Keyboard shortcuts: the preset, and the keys changed from it.
    pub shortcuts: crate::shortcuts::ShortcutPrefs,
    /// How far the melody grid moves for each wheel step, as a multiple of a row.
    pub melody_scroll: f32,
    /// The standalone app looks for a newer release on GitHub when it starts.
    pub check_updates: bool,
    /// The standalone app opens on the welcome screen.
    pub welcome: bool,
    /// The welcome screen shows this version's release notes, fetched from GitHub.
    pub welcome_notes: bool,
}

impl Default for UiPrefs {
    fn default() -> Self {
        UiPrefs {
            inspector: true,
            inspector_width: 290.0,
            palette: true,
            melody: true,
            palette_tab: PaletteTab::Chords,
            zoom: 1.0,
            link_device: false,
            pads: true,
            faders: true,
            levels: [1.0; numerals_model::LANES],
            pans: [0.0; numerals_model::LANES],
            audition: Audition::Hover,
            pads_follow: false,
            middle_c: 4,
            hooktheory_saved: false,
            midi: MidiPrefs::default(),
            ht_songs: false,
            ht_songs_width: 280.0,
            keys: true,
            keys_view: KeysView::Piano,
            keys_show: KeysShow::default(),
            sound_pack: None,
            theme: crate::look::Theme::default(),
            invert_scroll_x: false,
            erase_drag: true,
            shortcuts: Default::default(),
            invert_scroll_y: false,
            melody_scroll: 0.35,
            check_updates: true,
            welcome: true,
            welcome_notes: true,
        }
    }
}

/// Shared preferences with a change counter, so the editor can tell when the host loaded new
/// ones and the standalone app can tell when to save.
#[derive(Default)]
pub struct PrefsStore {
    prefs: Mutex<UiPrefs>,
    version: AtomicU64,
    /// The lane levels again, for the audio thread, which must not lock.
    pub levels: LaneLevels,
    pub pans: LanePans,
}

impl PrefsStore {
    pub fn get(&self) -> UiPrefs {
        self.prefs.lock().clone()
    }

    pub fn set(&self, p: UiPrefs) {
        let mut cur = self.prefs.lock();
        if *cur != p {
            self.levels.set(p.levels);
            self.pans.set(p.pans);
            *cur = p;
            self.version.fetch_add(1, Ordering::AcqRel);
        }
    }

    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Acquire)
    }
}

/// The `#[persist]` field for the preferences.
pub struct PrefsState(pub Arc<PrefsStore>);

impl<'a> PersistentField<'a, String> for PrefsState {
    fn set(&self, new_value: String) {
        if let Ok(p) = serde_json::from_str::<UiPrefs>(&new_value) {
            self.0.set(p);
        }
    }

    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&String) -> R,
    {
        let text = serde_json::to_string(&*self.0.prefs.lock()).unwrap_or_default();
        f(&text)
    }
}

/// Per-lane preview levels, `0.0..=1.0`, shared with the audio thread without locking.
pub struct LaneLevels([AtomicU32; numerals_model::LANES]);

impl Default for LaneLevels {
    fn default() -> Self {
        LaneLevels(std::array::from_fn(|_| AtomicU32::new(1f32.to_bits())))
    }
}

impl LaneLevels {
    pub fn get(&self) -> [f32; numerals_model::LANES] {
        std::array::from_fn(|i| f32::from_bits(self.0[i].load(Ordering::Relaxed)))
    }

    pub fn set(&self, levels: [f32; numerals_model::LANES]) {
        for (a, v) in self.0.iter().zip(levels) {
            a.store(v.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        }
    }
}

/// Per-lane preview pans, `-1.0..=1.0`, shared with the audio thread without locking.
#[derive(Default)]
pub struct LanePans([AtomicU32; numerals_model::LANES]);

impl LanePans {
    pub fn get(&self) -> [f32; numerals_model::LANES] {
        std::array::from_fn(|i| f32::from_bits(self.0[i].load(Ordering::Relaxed)))
    }

    pub fn set(&self, pans: [f32; numerals_model::LANES]) {
        for (a, v) in self.0.iter().zip(pans) {
            a.store(v.clamp(-1.0, 1.0).to_bits(), Ordering::Relaxed);
        }
    }
}

/// Left and right gains for a pan, keeping the loudness the same across the range (the centre
/// is 3 dB down on each side).
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let a = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    (a.cos(), a.sin())
}

#[cfg(test)]
mod pan_tests {
    use super::*;

    #[test]
    fn pan_law() {
        let (l, r) = pan_gains(0.0);
        assert!((l - r).abs() < 1e-6 && (l * l + r * r - 1.0).abs() < 1e-6);
        assert!(pan_gains(-1.0).1.abs() < 1e-6);
        assert!(pan_gains(1.0).0.abs() < 1e-6);
    }
}
