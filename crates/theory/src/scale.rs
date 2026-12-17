//! Modes, keys, and note spelling.
//!
//! Pitch classes are `0..=11` with C = 0. Letters are `0..=6` for C D E F G A B.

use serde::{Deserialize, Serialize};
use std::fmt;

/// The nine supported scales. Every mode is seven notes, given as semitone offsets from the tonic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Mode {
    #[default]
    Major,
    Minor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Locrian,
    HarmonicMinor,
    PhrygianDominant,
}

impl Mode {
    /// All modes, in display order. This order also breaks ties when the parser looks for the
    /// closest mode to borrow from.
    pub const ALL: [Mode; 9] = [
        Mode::Major,
        Mode::Minor,
        Mode::Dorian,
        Mode::Phrygian,
        Mode::Lydian,
        Mode::Mixolydian,
        Mode::Locrian,
        Mode::HarmonicMinor,
        Mode::PhrygianDominant,
    ];

    /// Semitone offsets of the seven scale degrees from the tonic.
    pub const fn offsets(self) -> [u8; 7] {
        match self {
            Mode::Major => [0, 2, 4, 5, 7, 9, 11],
            Mode::Minor => [0, 2, 3, 5, 7, 8, 10],
            Mode::Dorian => [0, 2, 3, 5, 7, 9, 10],
            Mode::Phrygian => [0, 1, 3, 5, 7, 8, 10],
            Mode::Lydian => [0, 2, 4, 6, 7, 9, 11],
            Mode::Mixolydian => [0, 2, 4, 5, 7, 9, 10],
            Mode::Locrian => [0, 1, 3, 5, 6, 8, 10],
            Mode::HarmonicMinor => [0, 2, 3, 5, 7, 8, 11],
            Mode::PhrygianDominant => [0, 1, 4, 5, 7, 8, 10],
        }
    }

    /// Human-readable name.
    pub const fn name(self) -> &'static str {
        match self {
            Mode::Major => "Major",
            Mode::Minor => "Minor",
            Mode::Dorian => "Dorian",
            Mode::Phrygian => "Phrygian",
            Mode::Lydian => "Lydian",
            Mode::Mixolydian => "Mixolydian",
            Mode::Locrian => "Locrian",
            Mode::HarmonicMinor => "Harmonic Minor",
            Mode::PhrygianDominant => "Phrygian Dominant",
        }
    }

    /// The suffix used by the chord parser to borrow from this mode, as in `i7dor`.
    pub const fn suffix(self) -> &'static str {
        match self {
            Mode::Major => "maj",
            Mode::Minor => "min",
            Mode::Dorian => "dor",
            Mode::Phrygian => "phr",
            Mode::Lydian => "lyd",
            Mode::Mixolydian => "mix",
            Mode::Locrian => "loc",
            Mode::HarmonicMinor => "hmin",
            Mode::PhrygianDominant => "pdom",
        }
    }

    /// Whether the mode's tonic triad has a major third. Used to pick tonic spellings.
    pub const fn has_major_third(self) -> bool {
        self.offsets()[2] == 4
    }

    /// Number of scale degrees whose pitch differs from `other`. Used to find the closest mode.
    pub fn distance(self, other: Mode) -> usize {
        let a = self.offsets();
        let b = other.offsets();
        a.iter().zip(b.iter()).filter(|(x, y)| x != y).count()
    }

    /// The mode's identifier as used by the Hooktheory Trends API `scale` parameter.
    pub const fn api_name(self) -> &'static str {
        match self {
            Mode::Major => "major",
            Mode::Minor => "minor",
            Mode::Dorian => "dorian",
            Mode::Phrygian => "phrygian",
            Mode::Lydian => "lydian",
            Mode::Mixolydian => "mixolydian",
            Mode::Locrian => "locrian",
            Mode::HarmonicMinor => "harmonicMinor",
            Mode::PhrygianDominant => "phrygianDominant",
        }
    }
}

impl fmt::Display for Mode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A key: a tonic pitch class and a mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Key {
    /// Tonic pitch class, `0..=11`, C = 0.
    pub tonic: u8,
    pub mode: Mode,
}

impl Default for Key {
    fn default() -> Self {
        Key {
            tonic: 0,
            mode: Mode::Major,
        }
    }
}

impl Key {
    pub const fn new(tonic: u8, mode: Mode) -> Self {
        Key {
            tonic: tonic % 12,
            mode,
        }
    }

    /// Pitch class of a scale degree (1-based). Degrees past 7 wrap.
    pub fn degree_pc(&self, degree: u8) -> u8 {
        let idx = (degree.max(1) - 1) as usize % 7;
        (self.tonic + self.mode.offsets()[idx]) % 12
    }

    /// The letter (0 = C .. 6 = B) used to spell this key's tonic.
    pub fn tonic_letter(&self) -> u8 {
        tonic_spelling(self.tonic, self.mode).0
    }

    /// The tonic's spelled name, such as `E♭`.
    pub fn tonic_name(&self) -> String {
        let (letter, acc) = tonic_spelling(self.tonic, self.mode);
        format!("{}{}", LETTERS[letter as usize], accidental_str(acc))
    }

    /// Display name such as `C Major`.
    pub fn name(&self) -> String {
        format!("{} {}", self.tonic_name(), self.mode.name())
    }
}

/// Letter names.
pub const LETTERS: [char; 7] = ['C', 'D', 'E', 'F', 'G', 'A', 'B'];
/// Natural pitch class of each letter.
pub const LETTER_PCS: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];

/// Tonic spelling as (letter, accidental), where accidental is in semitones (-1 flat, +1 sharp).
///
/// Keys whose tonic triad is major use the usual major-key names (D♭, E♭, F♯, A♭, B♭); the
/// others use the usual minor-key names (C♯, E♭, F♯, G♯, B♭).
pub fn tonic_spelling(tonic: u8, mode: Mode) -> (u8, i8) {
    // (letter, accidental) per pitch class
    const MAJOR: [(u8, i8); 12] = [
        (0, 0),
        (1, -1),
        (1, 0),
        (2, -1),
        (2, 0),
        (3, 0),
        (3, 1),
        (4, 0),
        (5, -1),
        (5, 0),
        (6, -1),
        (6, 0),
    ];
    const MINOR: [(u8, i8); 12] = [
        (0, 0),
        (0, 1),
        (1, 0),
        (2, -1),
        (2, 0),
        (3, 0),
        (3, 1),
        (4, 0),
        (4, 1),
        (5, 0),
        (6, -1),
        (6, 0),
    ];
    let table = if mode.has_major_third() {
        &MAJOR
    } else {
        &MINOR
    };
    table[(tonic % 12) as usize]
}

/// Accidental symbol for a semitone offset.
pub fn accidental_str(acc: i8) -> &'static str {
    match acc {
        -2 => "𝄫",
        -1 => "♭",
        0 => "",
        1 => "♯",
        2 => "𝄪",
        _ => "?",
    }
}

/// Spell a pitch class on a given letter, returning e.g. `C♯`.
pub fn spell(letter: u8, pc: u8) -> String {
    let letter = letter % 7;
    let natural = LETTER_PCS[letter as usize] as i16;
    let mut diff = (pc as i16 - natural).rem_euclid(12);
    if diff > 6 {
        diff -= 12;
    }
    format!("{}{}", LETTERS[letter as usize], accidental_str(diff as i8))
}

/// Pitch class names using sharps for display where no letter context exists.
pub const PC_NAMES: [&str; 12] = [
    "C",
    "C♯/D♭",
    "D",
    "E♭",
    "E",
    "F",
    "F♯/G♭",
    "G",
    "A♭",
    "A",
    "B♭",
    "B",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spelling() {
        assert_eq!(spell(0, 1), "C♯");
        assert_eq!(spell(1, 1), "D♭");
        assert_eq!(spell(6, 10), "B♭");
        assert_eq!(spell(5, 8), "A♭");
        assert_eq!(Key::new(3, Mode::Major).tonic_name(), "E♭");
        assert_eq!(Key::new(1, Mode::Minor).tonic_name(), "C♯");
    }

    #[test]
    fn degree_pcs() {
        let k = Key::new(0, Mode::Major);
        assert_eq!(k.degree_pc(5), 7);
        assert_eq!(k.degree_pc(8), 0);
    }

    #[test]
    fn mode_distance() {
        assert_eq!(Mode::Major.distance(Mode::Major), 0);
        assert_eq!(Mode::Major.distance(Mode::Mixolydian), 1);
        assert_eq!(Mode::Major.distance(Mode::Minor), 3);
    }
}
