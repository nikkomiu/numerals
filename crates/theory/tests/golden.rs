//! Golden test vectors from `tests/vectors/theory.json`, plus an exhaustive diatonic sweep.

use numerals_theory::{
    Chord, ChordSize, Key, Mode, Sus, build, diatonic_triad, label, parse_chord, symbol, voice,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Vector {
    name: String,
    key: Key,
    input: String,
    chord: Chord,
    label: String,
    symbol: String,
    notes: Vec<String>,
    midi: Vec<u8>,
}

fn vectors() -> Vec<Vector> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/vectors/theory.json"
    );
    let text = std::fs::read_to_string(path).expect("read golden vectors");
    serde_json::from_str(&text).expect("parse golden vectors")
}

#[test]
fn there_are_fifteen_vectors() {
    assert_eq!(vectors().len(), 15);
}

#[test]
fn golden_labels() {
    for v in vectors() {
        assert_eq!(label(&v.key, &v.chord).unwrap(), v.label, "{}", v.name);
    }
}

#[test]
fn golden_symbols() {
    for v in vectors() {
        assert_eq!(symbol(&v.key, &v.chord).unwrap(), v.symbol, "{}", v.name);
    }
}

#[test]
fn golden_notes() {
    for v in vectors() {
        assert_eq!(
            build(&v.key, &v.chord).unwrap().spelled(),
            v.notes,
            "{}",
            v.name
        );
    }
}

#[test]
fn golden_midi() {
    for v in vectors() {
        assert_eq!(
            voice(&v.key, &v.chord, 0, 0).unwrap().notes(),
            v.midi.as_slice(),
            "{}",
            v.name
        );
    }
}

#[test]
fn golden_parse() {
    for v in vectors() {
        let parsed = parse_chord(&v.key, &v.input).unwrap_or_else(|e| panic!("{}: {e}", v.name));
        assert_eq!(parsed, v.chord, "{}", v.name);
    }
}

#[test]
fn golden_diatonic_quality_matches_label_case() {
    for v in vectors() {
        if v.chord.borrowed_from.is_none() && v.chord.secondary.is_none() {
            let q = diatonic_triad(&v.key, v.chord.degree);
            let first = v.label.chars().find(|c| c.is_alphabetic()).unwrap();
            assert_eq!(q.is_upper_case(), first.is_uppercase(), "{}", v.name);
        }
    }
}

/// Every diatonic chord of every mode, tonic, size, and inversion resolves, labels, and voices.
#[test]
fn every_diatonic_chord_resolves() {
    let mut count = 0;
    for mode in Mode::ALL {
        for tonic in 0..12 {
            let key = Key::new(tonic, mode);
            for degree in 1..=7 {
                for size in ChordSize::ALL {
                    for sus in [Sus::None, Sus::Sus2, Sus::Sus4] {
                        let mut c = Chord::diatonic(degree);
                        c.size = size;
                        c.sus = sus;
                        for inversion in 0..=c.max_inversion() {
                            c.inversion = inversion;
                            let b = build(&key, &c).unwrap();
                            assert_eq!(b.tones.len(), 3 + size as usize);
                            let l = label(&key, &c).unwrap();
                            assert!(!l.is_empty());
                            symbol(&key, &c).unwrap();
                            let v = voice(&key, &c, 0, 0).unwrap();
                            assert!(!v.notes().is_empty() && v.notes().len() <= b.tones.len());
                            assert!(
                                v.notes().windows(2).all(|w| w[0] < w[1]),
                                "{l} not ascending"
                            );
                            // Labels must round-trip through the parser to the same notes.
                            let ascii = l.replace('♭', "b").replace('♯', "#");
                            if sus == Sus::None {
                                let back = parse_chord(&key, &ascii)
                                    .unwrap_or_else(|e| panic!("{l} in {}: {e}", key.name()));
                                assert_eq!(
                                    build(&key, &back).unwrap().pitch_classes(),
                                    b.pitch_classes(),
                                    "{l} in {}",
                                    key.name()
                                );
                            }
                            count += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(count > 9 * 12 * 7 * 5);
}
