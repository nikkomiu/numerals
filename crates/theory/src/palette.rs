//! Static palette data: popular chords and common progressions, written in parser syntax.

use crate::chord::Chord;
use crate::parse::parse_chord;
use crate::scale::{Key, Mode};

/// Commonly used chords, most common first. Written for keys whose tonic triad is major.
pub const POPULAR_MAJOR: &[&str] = &[
    "I", "V", "vi", "IV", "ii", "iii", "V7", "ii7", "vi7", "IV7", "I7", "bVII", "iv", "V/V",
    "V/vi", "V7/ii", "I64", "V6", "I6", "bVI", "bIII", "Isus4", "Vsus4", "IVadd9", "Iadd9", "iii7",
    "viio", "V9", "ii9", "IV/IV",
];

/// Commonly used chords, most common first. Written for keys whose tonic triad is minor.
pub const POPULAR_MINOR: &[&str] = &[
    "i", "VI", "III", "VII", "iv", "v", "V", "V7", "iio", "i7", "iv7", "VI7", "III7", "VII7",
    "ii%7", "IV", "bII", "i64", "V6", "isus4", "iadd9", "VIadd9", "v7", "#viio", "V/III", "V7/iv",
    "i6", "iv6", "VIsus2", "III+",
];

/// Progressions written for this mode's family (major or minor tonic triad) whose every chord
/// exists in, or can be borrowed into, the mode.
pub fn progressions(mode: Mode) -> Vec<&'static Progression> {
    let minor = !mode.has_major_third();
    let key = Key::new(0, mode);
    PROGRESSIONS
        .iter()
        .filter(|p| p.minor == minor && crate::parse::parse_progression(&key, p.chords).is_ok())
        .collect()
}

/// The popular chord list for a mode: the major or minor list, keeping only entries that exist
/// in this mode (or can be borrowed into it). Parsing is relative, so the tonic does not matter.
pub fn popular(mode: Mode) -> Vec<&'static str> {
    let list = if mode.has_major_third() {
        POPULAR_MAJOR
    } else {
        POPULAR_MINOR
    };
    let key = Key::new(0, mode);
    list.iter()
        .copied()
        .filter(|s| parse_chord(&key, s).is_ok())
        .collect()
}

/// A named progression preset.
#[derive(Debug, Clone, Copy)]
pub struct Progression {
    pub name: &'static str,
    pub chords: &'static str,
    /// Written for keys whose tonic triad is minor.
    pub minor: bool,
}

/// Common progressions. Each chord takes one bar when inserted.
pub const PROGRESSIONS: &[Progression] = &[
    Progression {
        name: "Pop",
        chords: "I V vi IV",
        minor: false,
    },
    Progression {
        name: "Pop (minor start)",
        chords: "vi IV I V",
        minor: false,
    },
    Progression {
        name: "Doo-wop",
        chords: "I vi IV V",
        minor: false,
    },
    Progression {
        name: "Jazz ii–V–I",
        chords: "ii7 V7 I7",
        minor: false,
    },
    Progression {
        name: "Blues turnaround",
        chords: "I IV I V",
        minor: false,
    },
    Progression {
        name: "Three chord",
        chords: "I IV V IV",
        minor: false,
    },
    Progression {
        name: "Canon",
        chords: "I V vi iii IV I IV V",
        minor: false,
    },
    Progression {
        name: "Mixolydian rock",
        chords: "I bVII IV I",
        minor: false,
    },
    Progression {
        name: "Minor pop",
        chords: "i VI III VII",
        minor: true,
    },
    Progression {
        name: "Andalusian",
        chords: "i VII VI V",
        minor: true,
    },
    Progression {
        name: "Minor plagal",
        chords: "i iv i V",
        minor: true,
    },
    Progression {
        name: "Circle",
        chords: "vi ii V I",
        minor: false,
    },
    Progression {
        name: "Borrowed iv",
        chords: "I IV iv I",
        minor: false,
    },
    Progression {
        name: "Epic",
        chords: "i VI VII i",
        minor: true,
    },
    Progression {
        name: "Dorian vamp",
        chords: "i IV i IV",
        minor: true,
    },
    Progression {
        name: "Modal vamp",
        chords: "i VII i VII",
        minor: true,
    },
    Progression {
        name: "Minor rock",
        chords: "i VII VI VII",
        minor: true,
    },
    Progression {
        name: "Minor descent",
        chords: "i v iv i",
        minor: true,
    },
    Progression {
        name: "Lydian lift",
        chords: "I II I II",
        minor: false,
    },
];

#[cfg(test)]
mod tests {
    #[test]
    fn popular_rows_start_with_the_diatonic_triads() {
        use crate::label;
        for mode in Mode::ALL {
            let key = Key::new(0, mode);
            let rows = popular_rows(mode);
            assert_eq!(
                rows[0].chords,
                (1..=7).map(Chord::diatonic).collect::<Vec<_>>()
            );
            // Every popular chord appears once.
            let n: usize = rows.iter().map(|r| r.chords.len()).sum();
            let mut all: Vec<Chord> = popular(mode)
                .iter()
                .filter_map(|s| parse_chord(&key, s).ok())
                .collect();
            all.extend((1..=7).map(Chord::diatonic));
            all.sort_by_key(|c| format!("{c:?}"));
            all.dedup();
            assert_eq!(n, all.len(), "{mode:?}");
        }
        let key = Key::new(0, Mode::Major);
        let names: Vec<Vec<String>> = popular_rows(Mode::Major)
            .iter()
            .map(|r| r.chords.iter().map(|c| label(&key, c).unwrap()).collect())
            .collect();
        assert_eq!(names[0], ["I", "ii", "iii", "IV", "V", "vi", "vii°"]);
        assert!(names.iter().any(|r| r.contains(&"♭VII".to_string())));
    }

    #[test]
    fn chord_rows_major_and_minor() {
        use crate::label;
        let names = |mode: Mode| -> Vec<(String, Vec<String>)> {
            let key = Key::new(0, mode);
            chord_rows(mode)
                .into_iter()
                .map(|r| {
                    (
                        r.name.to_string(),
                        r.chords.iter().map(|c| label(&key, c).unwrap()).collect(),
                    )
                })
                .collect()
        };
        let major = names(Mode::Major);
        assert_eq!(major[0].1, ["I", "ii", "iii", "IV", "V", "vi", "vii°"]);
        assert_eq!(major[1].1, ["♭III", "iv", "♭VI", "♭VII"]);
        assert_eq!(major[2].1, ["V/ii", "V/iii", "V/IV", "V/V", "V/vi"]);
        assert_eq!(major[3].1.len(), 7);
        let minor = names(Mode::Minor);
        assert_eq!(minor[0].1, ["i", "ii°", "III", "iv", "v", "VI", "VII"]);
        assert_eq!(minor[1].1, ["I", "♭II", "IV", "V"]);
        for mode in Mode::ALL {
            let rows = chord_rows(mode);
            assert!(rows.len() >= 3, "{mode:?}");
            assert_eq!(rows[0].chords.len(), 7);
        }
    }

    use super::*;
    use crate::parse::parse_progression;

    #[test]
    fn every_popular_entry_parses_in_every_mode() {
        for mode in Mode::ALL {
            for tonic in 0..12 {
                let k = Key::new(tonic, mode);
                let list = popular(mode);
                assert!(
                    list.len() >= 20,
                    "{} has only {} popular chords",
                    k.name(),
                    list.len()
                );
                for s in list {
                    parse_chord(&k, s).unwrap_or_else(|e| panic!("{s} in {}: {e}", k.name()));
                }
            }
        }
    }

    #[test]
    fn every_progression_parses_in_its_modes() {
        for mode in Mode::ALL {
            let k = Key::new(0, mode);
            let list = progressions(mode);
            assert!(
                list.len() >= 3,
                "{} has only {} progressions",
                k.name(),
                list.len()
            );
            for p in list {
                parse_progression(&k, p.chords)
                    .unwrap_or_else(|e| panic!("{} in {}: {e}", p.name, k.name()));
            }
        }
    }
}

/// One row of the fixed chord layout.
#[derive(Debug, Clone, PartialEq)]
pub struct ChordRow {
    pub name: &'static str,
    pub chords: Vec<Chord>,
}

/// A fixed layout of chords for a mode, in rows that are always in the same place: the seven
/// diatonic triads first, then the common colour chords grouped by kind. Within a row, chords go
/// in scale-degree order.
pub fn chord_rows(mode: Mode) -> Vec<ChordRow> {
    use crate::chord::{ChordSize, Secondary, SecondaryKind, TriadQuality, build, diatonic_triad};
    let key = Key::new(0, mode);
    let pcs = |c: &Chord| {
        build(&key, c).ok().map(|b| {
            let mut v = b.pitch_classes();
            v.sort_unstable();
            v
        })
    };

    let triads: Vec<Chord> = (1..=7).map(Chord::diatonic).collect();
    let diatonic_sets: Vec<_> = triads.iter().filter_map(pcs).collect();

    // Borrowed chords: from the parallel minor for major-third modes, from the parallel major
    // (and the Neapolitan) for minor-third modes. Leave out any this mode already has.
    let borrowed_names: &[&str] = if mode.has_major_third() {
        &["bIII", "iv", "bVI", "bVII"]
    } else {
        &["I", "bII", "IV", "V"]
    };
    let mut borrowed: Vec<Chord> = borrowed_names
        .iter()
        .filter_map(|s| parse_chord(&key, s).ok())
        .filter(|c| pcs(c).is_some_and(|p| !diatonic_sets.contains(&p)))
        .collect();
    borrowed.sort_by_key(|c| (c.degree, c.root_alter));

    // Secondary dominants of every major or minor diatonic triad other than the tonic.
    let secondary: Vec<Chord> = (2..=7u8)
        .filter(|&d| {
            matches!(
                diatonic_triad(&key, d),
                TriadQuality::Major | TriadQuality::Minor
            )
        })
        .map(|target| Chord {
            degree: (target - 1 + 4) % 7 + 1,
            secondary: Some(Secondary {
                kind: SecondaryKind::V,
                target,
            }),
            ..Chord::diatonic(1)
        })
        .filter(|c| build(&key, c).is_ok())
        .collect();

    let sevenths: Vec<Chord> = (1..=7)
        .map(|d| Chord {
            size: ChordSize::Seventh,
            ..Chord::diatonic(d)
        })
        .filter(|c| build(&key, c).is_ok())
        .collect();

    [
        ("Diatonic", triads),
        ("Borrowed", borrowed),
        ("Secondary dominants", secondary),
        ("Sevenths", sevenths),
    ]
    .into_iter()
    .filter(|(_, c)| !c.is_empty())
    .map(|(name, chords)| ChordRow { name, chords })
    .collect()
}

/// The popular chords for a mode in rows: the seven diatonic triads first, then the rest of the
/// popular list grouped by kind, each row in scale-degree order. Empty rows are left out.
pub fn popular_rows(mode: Mode) -> Vec<ChordRow> {
    use crate::chord::{ChordSize, Sus};
    let key = Key::new(0, mode);
    let mut rows: Vec<ChordRow> = [
        "Diatonic",
        "Sevenths and extensions",
        "Inversions",
        "Suspended and added",
        "Borrowed",
        "Secondary",
    ]
    .into_iter()
    .map(|name| ChordRow {
        name,
        chords: Vec::new(),
    })
    .collect();
    rows[0].chords = (1..=7).map(Chord::diatonic).collect();
    for s in popular(mode) {
        let Ok(c) = parse_chord(&key, s) else {
            continue;
        };
        let row = if c.secondary.is_some() {
            5
        } else if c.borrowed_from.is_some() || c.root_alter != 0 {
            4
        } else if c.sus != Sus::None || c.adds.nine || c.adds.eleven || c.adds.thirteen {
            3
        } else if c.inversion > 0 {
            2
        } else if c.size != ChordSize::Triad {
            1
        } else {
            0
        };
        if !rows[row].chords.contains(&c) {
            rows[row].chords.push(c);
        }
    }
    for r in rows.iter_mut().skip(1) {
        r.chords.sort_by_key(|c| {
            (
                c.secondary.map_or(c.degree, |s| s.target),
                c.root_alter,
                c.size as u8,
                c.inversion,
            )
        });
    }
    rows.retain(|r| !r.chords.is_empty());
    rows
}
