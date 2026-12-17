//! Turning chords into MIDI note numbers.

use crate::chord::{Chord, TheoryError, build};
use crate::scale::Key;

/// The most notes a chord can have (a 13th chord has seven).
pub const MAX_CHORD_NOTES: usize = 8;

/// MIDI note of the C that starts the root octave. Root-position roots sit in 48..=59, C4 = 60.
pub const ROOT_OCTAVE_BASE: i16 = 48;

/// A chord voiced as MIDI notes. Plain data with no heap allocation, so the audio thread can copy
/// it freely.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Voicing {
    notes: [u8; MAX_CHORD_NOTES],
    len: u8,
    /// The bass lane's note: the lowest chord note, an octave below the chord.
    pub bass: Option<u8>,
}

impl Voicing {
    /// Chord-lane notes, bottom to top.
    pub fn notes(&self) -> &[u8] {
        &self.notes[..self.len as usize]
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// Voice a chord as closed MIDI notes.
///
/// The root of a root-position chord sits in octave 3 (MIDI 48-59), moved by `chord_octave`
/// octaves. The bass note is the lowest chord note one octave down, moved by `bass_octave`.
/// Notes that fall outside 0..=127 are dropped.
pub fn voice(
    key: &Key,
    chord: &Chord,
    chord_octave: i8,
    bass_octave: i8,
) -> Result<Voicing, TheoryError> {
    let built = build(key, chord)?;
    let root = ROOT_OCTAVE_BASE + built.root_pc as i16;
    let mut v = Voicing::default();
    let mut lowest: Option<i16> = None;
    for (semis, _) in built.voiced() {
        let base = root + semis;
        lowest = Some(lowest.map_or(base, |l: i16| l.min(base)));
        let n = base + 12 * chord_octave as i16;
        if (0..=127).contains(&n) && (v.len as usize) < MAX_CHORD_NOTES {
            v.notes[v.len as usize] = n as u8;
            v.len += 1;
        }
    }
    if let Some(low) = lowest {
        let b = low - 12 + 12 * bass_octave as i16;
        if (0..=127).contains(&b) {
            v.bass = Some(b as u8);
        }
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chord::ChordSize;
    use crate::scale::Mode;

    #[test]
    fn c_major_root_octave() {
        let k = Key::new(0, Mode::Major);
        let v = voice(&k, &Chord::diatonic(1), 0, 0).unwrap();
        assert_eq!(v.notes(), &[48, 52, 55]);
        assert_eq!(v.bass, Some(36));
    }

    #[test]
    fn inversion_moves_bass() {
        let k = Key::new(0, Mode::Major);
        let mut c = Chord::diatonic(1);
        c.inversion = 1;
        let v = voice(&k, &c, 0, 0).unwrap();
        assert_eq!(v.notes(), &[52, 55, 60]);
        assert_eq!(v.bass, Some(40));
    }

    #[test]
    fn octave_offsets() {
        let k = Key::new(9, Mode::Minor);
        let mut c = Chord::diatonic(1);
        c.size = ChordSize::Seventh;
        let v = voice(&k, &c, 1, -1).unwrap();
        assert_eq!(v.notes(), &[69, 72, 76, 79]);
        assert_eq!(v.bass, Some(33));
    }
}
