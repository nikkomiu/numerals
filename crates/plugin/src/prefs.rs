//! Editor layout preferences: which panels are shown, the palette tab, and zoom. The plugin
//! saves them with the host project; the standalone app saves them in its settings file.

use nice_plug::params::persist::PersistentField;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiPrefs {
    /// The chord inspector on the right.
    pub inspector: bool,
    /// The chord palette dock at the bottom.
    pub palette: bool,
    /// The output lanes (MIDI channels, octaves, preview).
    pub outputs: bool,
    /// The melody grid above the chord staff.
    pub melody: bool,
    /// The MIDI-input readout and record controls.
    pub midi_in: bool,
    pub palette_tab: PaletteTab,
    pub zoom: f32,
    /// Show palette chords on a Launchkey's pads.
    pub pads: bool,
    /// The pads follow the palette tab (Chords or Popular) instead of always showing Chords.
    pub pads_follow: bool,
    /// Scroll sideways the other way (trackpads and tilt wheels).
    pub invert_scroll_x: bool,
    /// Scroll up and down the other way.
    pub invert_scroll_y: bool,
}

impl Default for UiPrefs {
    fn default() -> Self {
        UiPrefs {
            inspector: true,
            palette: true,
            outputs: false,
            melody: true,
            midi_in: true,
            palette_tab: PaletteTab::Chords,
            zoom: 1.0,
            pads: false,
            pads_follow: false,
            invert_scroll_x: false,
            invert_scroll_y: false,
        }
    }
}

/// Shared preferences with a change counter, so the editor can tell when the host loaded new
/// ones and the standalone app can tell when to save.
#[derive(Default)]
pub struct PrefsStore {
    prefs: Mutex<UiPrefs>,
    version: AtomicU64,
}

impl PrefsStore {
    pub fn get(&self) -> UiPrefs {
        self.prefs.lock().clone()
    }

    pub fn set(&self, p: UiPrefs) {
        let mut cur = self.prefs.lock();
        if *cur != p {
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
