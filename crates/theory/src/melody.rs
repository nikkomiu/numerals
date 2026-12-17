//! Melody notes written by scale degree.
//!
//! A melody note is a *step*: the number of scale degrees from the tonic of the reference
//! octave. Step 0 is degree 1, step 7 is degree 1 an octave up, and step -1 is degree 7 an
//! octave down. A note may also be raised or lowered a semitone (`alter`), for chromatic notes.
//! Because notes are stored by degree, they follow the key: changing the key moves them.

use crate::scale::{Key, LETTER_PCS, LETTERS, accidental_str};

/// MIDI note of the C that starts the reference octave. Degree 1 at step 0 sits in 60..=71.
pub const MELODY_BASE: i16 = 60;

/// Scale degree (`1..=7`) of a step.
pub fn degree_of_step(step: i16) -> u8 {
    (step.rem_euclid(7) + 1) as u8
}

/// Octave of a step relative to the reference octave.
pub fn octave_of_step(step: i16) -> i16 {
    step.div_euclid(7)
}

/// MIDI note number of a melody step in a key, before any octave parameter. May fall outside
/// 0..=127; callers drop such notes.
pub fn melody_pitch(key: &Key, step: i16, alter: i8) -> i16 {
    let degree = degree_of_step(step);
    let offset = key.mode.offsets()[(degree - 1) as usize] as i16;
    MELODY_BASE + key.tonic as i16 + 12 * octave_of_step(step) + offset + alter as i16
}

/// How a melody step is spelled in a key: its letter (`0` = C .. `6` = B), accidental in
/// semitones, and octave number, with middle C (MIDI 60) in octave `middle_c` (4 in scientific
/// pitch notation, 3 or 5 in some DAWs). `shift` is the melody lane's octave setting.
pub fn step_spelling(key: &Key, step: i16, shift: i8, middle_c: i8) -> (u8, i8, i16) {
    let degree = degree_of_step(step);
    let letter = (key.tonic_letter() + degree - 1) % 7;
    let pitch = melody_pitch(key, step, 0) + 12 * shift as i16;
    let mut acc = (pitch.rem_euclid(12) - LETTER_PCS[letter as usize] as i16).rem_euclid(12);
    if acc > 6 {
        acc -= 12;
    }
    // The octave of the letter, so B♯ and C♭ count with the B and C they are written as.
    let natural = pitch - acc;
    let octave = natural.div_euclid(12) - 5 + middle_c as i16;
    (letter, acc as i8, octave)
}

/// A step's note name without its octave, such as `F♯`.
pub fn step_name(key: &Key, step: i16) -> String {
    let (letter, acc, _) = step_spelling(key, step, 0, 4);
    format!("{}{}", LETTERS[letter as usize], accidental_str(acc))
}

/// The step and alteration that spell a MIDI note in a key.
///
/// Notes in the scale get no alteration. A note between two degrees is written as the degree
/// above lowered (♭3, ♭6, ♭7), except a tritone above the tonic in a scale whose 4th is
/// perfect, which is written ♯4.
pub fn step_of_pitch(key: &Key, midi: i16) -> (i16, i8) {
    let rel = midi - MELODY_BASE - key.tonic as i16;
    let octave = rel.div_euclid(12);
    let pc = rel.rem_euclid(12);
    let offs = key.mode.offsets();
    if let Some(i) = offs.iter().position(|&o| o as i16 == pc) {
        return (octave * 7 + i as i16, 0);
    }
    // pc is never 0 here (the tonic is always in the scale), so a lower degree exists.
    let below = offs.iter().rposition(|&o| (o as i16) < pc).unwrap_or(0);
    let above = below + 1;
    let above_pc = if above == 7 { 12 } else { offs[above] as i16 };
    let sharp = pc - offs[below] as i16 == 1;
    let flat = above_pc - pc == 1;
    let prefer_sharp = below == 3 && offs[3] == 5 && pc == 6;
    if sharp && (prefer_sharp || !flat) {
        (octave * 7 + below as i16, 1)
    } else {
        (octave * 7 + above as i16, -1)
    }
}

/// Label for a melody note, such as `5`, `♭3`, or `♯4`.
pub fn step_label(step: i16, alter: i8) -> String {
    format!("{}{}", accidental_str(alter), degree_of_step(step))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scale::Mode;

    #[test]
    fn steps_and_pitches() {
        let c = Key::new(0, Mode::Major);
        assert_eq!(melody_pitch(&c, 0, 0), 60);
        assert_eq!(melody_pitch(&c, 2, 0), 64);
        assert_eq!(melody_pitch(&c, 7, 0), 72);
        assert_eq!(melody_pitch(&c, -1, 0), 59);
        assert_eq!(melody_pitch(&c, 2, -1), 63);
        let a_minor = Key::new(9, Mode::Minor);
        assert_eq!(melody_pitch(&a_minor, 2, 0), 72);
        assert_eq!(degree_of_step(-1), 7);
        assert_eq!(octave_of_step(-1), -1);
    }

    #[test]
    fn step_spellings() {
        use crate::Mode;
        let e = Key::new(4, Mode::Major);
        // E major from step 0: E4 F♯4 G♯4 A4 B4 C♯5 D♯5, then E5.
        let names: Vec<String> = (0..8).map(|s| step_name(&e, s)).collect();
        assert_eq!(names, ["E", "F♯", "G♯", "A", "B", "C♯", "D♯", "E"]);
        assert_eq!(step_spelling(&e, 0, 0, 4), (2, 0, 4));
        assert_eq!(step_spelling(&e, 5, 0, 4), (0, 1, 5));
        // Middle C named C3, and the lane an octave down.
        assert_eq!(step_spelling(&e, 5, -1, 3), (0, 1, 3));
        let c = Key::new(0, Mode::Major);
        assert_eq!(step_spelling(&c, 0, 0, 4), (0, 0, 4));
        assert_eq!(step_spelling(&c, -1, 0, 4), (6, 0, 3));
        // F♯ major spells its 7th E♯: it sounds as F5 and is written E♯5.
        let fs = Key::new(6, Mode::Major);
        assert_eq!(step_name(&fs, 6), "E♯");
        assert_eq!(step_spelling(&fs, 6, 0, 4).2, 5);
    }

    #[test]
    fn spelling_round_trips() {
        for mode in Mode::ALL {
            for tonic in 0..12 {
                let key = Key::new(tonic, mode);
                for midi in 30..100 {
                    let (step, alter) = step_of_pitch(&key, midi);
                    assert!((-1..=1).contains(&alter));
                    assert_eq!(melody_pitch(&key, step, alter), midi, "{key:?} {midi}");
                }
            }
        }
    }

    #[test]
    fn chromatic_spelling() {
        let c = Key::new(0, Mode::Major);
        let label = |m| {
            let (s, a) = step_of_pitch(&c, m);
            step_label(s, a)
        };
        assert_eq!(label(61), "♭2");
        assert_eq!(label(63), "♭3");
        assert_eq!(label(66), "♯4");
        assert_eq!(label(68), "♭6");
        assert_eq!(label(70), "♭7");
        assert_eq!(label(67), "5");
    }
}
