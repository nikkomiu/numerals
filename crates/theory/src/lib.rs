//! Numerals music theory engine.
//!
//! A standalone library with no audio or plugin dependencies. It turns a key and a chord
//! description into notes and labels:
//!
//! - [`scale`]: modes, keys, and note spelling.
//! - [`chord`]: chord descriptions, building, Roman numeral labels, and chord symbols.
//! - [`parse`]: the Find Chord parser for relative chord names.
//! - [`voicing`]: MIDI voicing for the chord and bass lanes.
//! - [`palette`]: static popular-chord and progression lists.
//! - [`melody`]: melody notes written by scale degree.
//! - [`detect`]: naming played notes as a chord in a key.
//! - [`guitar`]: playable guitar chord shapes and note positions.

pub mod chord;
pub mod detect;
pub mod guitar;
pub mod melody;
pub mod palette;
pub mod parse;
pub mod scale;
pub mod voicing;

pub use chord::{
    Adds, Alterations, BuiltChord, Chord, ChordSize, Secondary, SecondaryKind, Sus, TheoryError,
    TriadQuality, build, diatonic_triad, label, symbol,
};
pub use detect::{Detected, detect};
pub use melody::{
    MELODY_BASE, degree_of_step, melody_pitch, octave_of_step, step_label, step_name,
    step_of_pitch, step_spelling,
};
pub use parse::{ParseError, parse_chord, parse_progression};
pub use scale::{Key, Mode};
pub use voicing::{MAX_CHORD_NOTES, Voicing, voice};
