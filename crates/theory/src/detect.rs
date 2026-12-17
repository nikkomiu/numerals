//! Naming played notes: which chord, by scale degree, a set of MIDI notes is in a key.
//!
//! The search tries chord descriptions from simplest to most unusual (diatonic, then borrowed,
//! then secondary, then chromatic) and keeps the cheapest whose pitch classes match the notes
//! exactly. The lowest note picks the inversion. The answer is a normal [`Chord`], so it gets the
//! same labels as the staff and can be inserted into the song.

use crate::chord::{Alterations, Chord, ChordSize, Secondary, SecondaryKind, Sus, build};
use crate::chord::{label, symbol};
use crate::scale::{Key, Mode};

/// A chord found from played notes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detected {
    pub chord: Chord,
    /// Roman numeral, such as `V7/vi` or `IV64`.
    pub label: String,
    /// Chord symbol, such as `E7` or `F/C`.
    pub symbol: String,
}

/// Name the chord formed by `notes` (MIDI note numbers, any order) in `key`. Needs at least
/// three distinct pitch classes, or two for a power chord. Returns `None` when nothing matches.
pub fn detect(key: &Key, notes: &[u8]) -> Option<Detected> {
    let mask = notes.iter().fold(0u16, |m, &n| m | 1 << (n % 12));
    let count = mask.count_ones();
    if !(2..=7).contains(&count) {
        return None;
    }
    let bass_pc = notes.iter().min().map(|&n| n % 12)?;

    let mut best: Option<(u32, Chord)> = None;
    for (base, base_cost) in roots(key) {
        for (shape, shape_cost) in shapes() {
            let mut c = base;
            c.size = shape.size;
            c.sus = shape.sus;
            c.omit3 = shape.omit3;
            c.omit5 = shape.omit5;
            c.adds.nine = shape.add9;
            c.alterations = shape.alterations;
            let cost = base_cost + shape_cost;
            if best.as_ref().is_some_and(|(b, _)| *b <= cost) {
                continue;
            }
            let Ok(built) = build(key, &c) else {
                continue;
            };
            let pcs = built.pitch_classes();
            let chord_mask = pcs.iter().fold(0u16, |m, &p| m | 1 << p);
            if chord_mask != mask || pcs.len() != count as usize {
                continue;
            }
            // Find the inversion that puts the played bass at the bottom.
            let mut found = None;
            for inv in 0..=c.max_inversion() {
                let mut ci = c;
                ci.inversion = inv;
                if let Ok(b) = build(key, &ci)
                    && b.pitch_classes().first() == Some(&bass_pc)
                {
                    found = Some(ci);
                    break;
                }
            }
            // A bass the chord cannot express (such as the 9th) costs a little and shows root
            // position.
            let (chord, extra) = match found {
                Some(ci) => (ci, 0),
                None => (c, 6),
            };
            let total = cost + extra;
            if best.as_ref().is_none_or(|(b, _)| total < *b) {
                best = Some((total, chord));
            }
        }
    }

    let (_, chord) = best?;
    Some(Detected {
        label: label(key, &chord).ok()?,
        symbol: symbol(key, &chord).ok()?,
        chord,
    })
}

/// Every root context with its cost: diatonic, borrowed, secondary, then chromatic.
fn roots(key: &Key) -> Vec<(Chord, u32)> {
    let mut out = Vec::with_capacity(120);
    for degree in 1..=7 {
        out.push((Chord::diatonic(degree), 0));
    }
    for mode in Mode::ALL {
        if mode == key.mode {
            continue;
        }
        let cost = 10 + key.mode.distance(mode) as u32;
        for degree in 1..=7 {
            let mut c = Chord::diatonic(degree);
            c.borrowed_from = Some(mode);
            out.push((c, cost));
        }
    }
    for kind in SecondaryKind::ALL {
        let cost = match kind {
            SecondaryKind::V => 12,
            SecondaryKind::VIIDim => 16,
            SecondaryKind::IV => 18,
        };
        for target in 2..=7 {
            let mut c = Chord::diatonic(target);
            c.secondary = Some(Secondary { kind, target });
            out.push((c, cost));
        }
    }
    for degree in 1..=7 {
        for alter in [-1, 1] {
            let mut c = Chord::diatonic(degree);
            c.root_alter = alter;
            out.push((c, 30));
        }
    }
    out
}

#[derive(Clone, Copy)]
struct Shape {
    size: ChordSize,
    sus: Sus,
    omit3: bool,
    omit5: bool,
    add9: bool,
    alterations: Alterations,
}

/// Chord shapes with their costs, simplest first.
fn shapes() -> Vec<(Shape, u32)> {
    let plain = Shape {
        size: ChordSize::Triad,
        sus: Sus::None,
        omit3: false,
        omit5: false,
        add9: false,
        alterations: Alterations::default(),
    };
    let mut out = Vec::with_capacity(48);
    for (i, size) in ChordSize::ALL.into_iter().enumerate() {
        let s = Shape { size, ..plain };
        let size_cost = i as u32 * 2;
        out.push((s, size_cost));
        out.push((
            Shape {
                sus: Sus::Sus4,
                ..s
            },
            size_cost + 3,
        ));
        out.push((
            Shape {
                sus: Sus::Sus2,
                ..s
            },
            size_cost + 4,
        ));
        if size >= ChordSize::Seventh {
            out.push((Shape { omit5: true, ..s }, size_cost + 2));
        }
        if size <= ChordSize::Seventh {
            for (flat5, sharp5) in [(true, false), (false, true)] {
                out.push((
                    Shape {
                        alterations: Alterations {
                            flat5,
                            sharp5,
                            ..Alterations::default()
                        },
                        ..s
                    },
                    size_cost + 8,
                ));
            }
        }
    }
    out.push((
        Shape {
            add9: true,
            ..plain
        },
        3,
    ));
    out.push((
        Shape {
            omit3: true,
            ..plain
        },
        4,
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(key: Key, notes: &[u8]) -> Option<String> {
        detect(&key, notes).map(|d| d.label)
    }

    #[test]
    fn diatonic_triads_and_inversions() {
        let c = Key::new(0, Mode::Major);
        assert_eq!(name(c, &[60, 64, 67]).as_deref(), Some("I"));
        assert_eq!(name(c, &[67, 71, 74]).as_deref(), Some("V"));
        assert_eq!(name(c, &[57, 60, 64]).as_deref(), Some("vi"));
        assert_eq!(name(c, &[64, 67, 72]).as_deref(), Some("I6"));
        assert_eq!(name(c, &[55, 60, 64]).as_deref(), Some("I64"));
        assert_eq!(name(c, &[67, 71, 74, 77]).as_deref(), Some("V7"));
    }

    #[test]
    fn borrowed_and_secondary() {
        let c = Key::new(0, Mode::Major);
        // A♭ major in C: ♭VI from the minor scale.
        assert_eq!(name(c, &[56, 60, 63]).as_deref(), Some("♭VI"));
        // E7 in C: V7/vi.
        assert_eq!(name(c, &[64, 68, 71, 74]).as_deref(), Some("V7/vi"));
        // F minor in C: iv.
        assert_eq!(name(c, &[65, 68, 72]).as_deref(), Some("iv"));
    }

    #[test]
    fn symbols_and_rejects() {
        let c = Key::new(0, Mode::Major);
        let d = detect(&c, &[65, 69, 72, 76]).unwrap();
        assert_eq!(d.symbol, "Fmaj7");
        assert!(detect(&c, &[60]).is_none());
        // Power chord.
        assert!(detect(&c, &[55, 62]).is_some());
    }

    #[test]
    fn detected_chord_builds_the_same_notes() {
        let key = Key::new(7, Mode::Minor);
        let notes = [55, 58, 62];
        let d = detect(&key, &notes).unwrap();
        let mut pcs = build(&key, &d.chord).unwrap().pitch_classes();
        pcs.sort();
        let mut want: Vec<u8> = notes.iter().map(|n| n % 12).collect();
        want.sort();
        assert_eq!(pcs, want);
    }
}
