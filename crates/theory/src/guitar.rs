//! Guitar fingerings: playable chord shapes and single-note positions.
//!
//! [`chord_shapes`] searches the neck for shapes a hand can actually play. Each shape has at
//! most one note per string, spans at most four frets, needs at most four fingers (a barre counts
//! as one), and has the chord's bass note lowest. Shapes are ranked by how easy they are to play
//! and how complete they sound, best first.
//!
//! [`place_note`] picks one position for a single note (a bass or melody note), close to a fret
//! the hand is already at.

use crate::chord::{BuiltChord, ToneRole};

/// Standard tuning, low to high: E2 A2 D3 G3 B3 E4.
pub const STANDARD: [u8; 6] = [40, 45, 50, 55, 59, 64];
/// The highest fret a shape or note may use.
pub const MAX_FRET: u8 = 15;
/// The widest stretch, in frets, from the lowest to the highest fretted note.
const MAX_SPAN: u8 = 3;
/// How many shapes [`chord_shapes`] keeps.
const KEEP: usize = 24;

/// An index-finger barre across strings `from..=to` (string indices, low E is 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Barre {
    pub fret: u8,
    pub from: u8,
    pub to: u8,
}

/// A chord shape. Strings are indexed low E (0) to high E (5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shape {
    /// The fret on each string: `None` is muted, `Some(0)` is open.
    pub frets: [Option<u8>; 6],
    /// The finger on each string: 1 (index) to 4 (little), 0 for open or muted.
    pub fingers: [u8; 6],
    pub barre: Option<Barre>,
}

impl Shape {
    /// The lowest fretted fret, or 0 for an all-open shape.
    pub fn base_fret(&self) -> u8 {
        self.frets
            .iter()
            .flatten()
            .filter(|&&f| f > 0)
            .min()
            .copied()
            .unwrap_or(0)
    }

    /// The MIDI notes it sounds, low string first.
    pub fn pitches(&self, tuning: &[u8; 6]) -> Vec<u8> {
        (0..6)
            .filter_map(|s| self.frets[s].map(|f| tuning[s] + f))
            .collect()
    }

    /// Chord-box notation, low string first: `x32010`. Frets above 9 are written in brackets.
    pub fn notation(&self) -> String {
        self.frets
            .iter()
            .map(|f| match f {
                None => "x".to_string(),
                Some(f) if *f > 9 => format!("({f})"),
                Some(f) => f.to_string(),
            })
            .collect()
    }
}

/// What a shape must contain, from the chord's tones.
struct Needs {
    /// Pitch classes the chord has.
    all: u16,
    /// Pitch classes every shape must have.
    required: u16,
    /// The bass pitch class: the shape's lowest note.
    bass: u8,
    fifth: Option<u8>,
    root: u8,
}

fn needs(chord: &BuiltChord) -> Option<Needs> {
    let pcs = chord.pitch_classes();
    let bass = *pcs.first()?;
    let pc = |semis: i16| (chord.root_pc as i16 + semis).rem_euclid(12) as u8;
    let mut all = 0u16;
    for &p in &pcs {
        all |= 1 << p;
    }
    let mut fifth = None;
    let mut required = 1u16 << bass;
    let big = all.count_ones() > 4;
    let top_ext = chord
        .tones
        .iter()
        .filter(|t| {
            matches!(
                t.role,
                ToneRole::Ninth | ToneRole::Eleventh | ToneRole::Thirteenth
            )
        })
        .map(|t| t.semis)
        .max();
    for t in &chord.tones {
        let p = pc(t.semis);
        let need = match t.role {
            ToneRole::Fifth => {
                fifth = Some(p);
                false
            }
            // Big chords may drop the root (the bass is required anyway) and lower extensions.
            ToneRole::Root => !big,
            ToneRole::Ninth | ToneRole::Eleventh | ToneRole::Thirteenth => {
                !big || Some(t.semis) == top_ext
            }
            _ => true,
        };
        if need {
            required |= 1 << p;
        }
    }
    // A chord that is only a root and fifth (no third) needs both.
    if all.count_ones() <= 2 {
        required = all;
    }
    Some(Needs {
        all,
        required,
        bass,
        fifth,
        root: chord.root_pc,
    })
}

/// Playable shapes for a chord, best first. Empty if the chord has no notes.
pub fn chord_shapes(chord: &BuiltChord, tuning: &[u8; 6]) -> Vec<Shape> {
    let Some(n) = needs(chord) else {
        return Vec::new();
    };
    let mut found: Vec<(f32, Shape)> = Vec::new();
    let mut frets = [None; 6];
    for pos in 1..=(MAX_FRET - MAX_SPAN) {
        search(&n, tuning, pos, 0, &mut frets, &mut found);
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Shape> = Vec::new();
    for (_, s) in found {
        if !out.iter().any(|o| o.frets == s.frets) {
            out.push(s);
            if out.len() == KEEP {
                break;
            }
        }
    }
    out
}

/// Try every choice on string `s` and up, with fretted notes in `pos..=pos+MAX_SPAN`.
fn search(
    n: &Needs,
    tuning: &[u8; 6],
    pos: u8,
    s: usize,
    frets: &mut [Option<u8>; 6],
    found: &mut Vec<(f32, Shape)>,
) {
    if s == 6 {
        if let Some(shape) = check(n, tuning, frets) {
            // Shapes that use no fret of this window are found from the window they belong to.
            let lo = shape.base_fret();
            if lo == pos || (lo == 0 && pos == 1) {
                let score = score(n, tuning, &shape);
                found.push((score, shape));
            }
        }
        return;
    }
    frets[s] = None;
    search(n, tuning, pos, s + 1, frets, found);
    let open = tuning[s];
    let has = |f: u8| n.all & (1 << ((open + f) % 12)) != 0;
    if has(0) {
        frets[s] = Some(0);
        search(n, tuning, pos, s + 1, frets, found);
    }
    for f in pos..=(pos + MAX_SPAN).min(MAX_FRET) {
        if has(f) {
            frets[s] = Some(f);
            search(n, tuning, pos, s + 1, frets, found);
        }
    }
    frets[s] = None;
}

/// The shape for these frets if a hand can play it and it sounds the chord.
fn check(n: &Needs, tuning: &[u8; 6], frets: &[Option<u8>; 6]) -> Option<Shape> {
    let sounding: Vec<usize> = (0..6).filter(|&s| frets[s].is_some()).collect();
    let (&low, &high) = (sounding.first()?, sounding.last()?);
    if sounding.len() < 3.min(n.all.count_ones() as usize).max(2) || sounding.len() < 3 {
        return None;
    }
    // The bass note is the lowest one.
    if (tuning[low] + frets[low]?) % 12 != n.bass {
        return None;
    }
    // At most one string muted between sounding ones, and at most one muted on top.
    let inner = (low..=high).filter(|&s| frets[s].is_none()).count();
    if inner > 1 || 5 - high > 1 {
        return None;
    }
    let mut have = 0u16;
    for &s in &sounding {
        have |= 1 << ((tuning[s] + frets[s]?) % 12);
    }
    if have & n.required != n.required {
        return None;
    }
    fingers(frets)
}

/// Assign fingers, with an index barre only where four fingers aren't enough without one.
/// `None` if it needs more than four.
fn fingers(frets: &[Option<u8>; 6]) -> Option<Shape> {
    assign(frets, false).or_else(|| assign(frets, true))
}

fn assign(frets: &[Option<u8>; 6], use_barre: bool) -> Option<Shape> {
    let fretted: Vec<(usize, u8)> = (0..6)
        .filter_map(|s| frets[s].filter(|&f| f > 0).map(|f| (s, f)))
        .collect();
    let mut shape = Shape {
        frets: *frets,
        fingers: [0; 6],
        barre: None,
    };
    let Some(lo) = fretted.iter().map(|&(_, f)| f).min() else {
        return (!use_barre).then_some(shape);
    };
    let hi = fretted.iter().map(|&(_, f)| f).max().unwrap_or(lo);
    if hi - lo > MAX_SPAN {
        return None;
    }
    let mut last = 0u8;
    if use_barre {
        let at_lo: Vec<usize> = fretted
            .iter()
            .filter(|&&(_, f)| f == lo)
            .map(|&(s, _)| s)
            .collect();
        // Two or more strings at the lowest fret, and nothing between them open or muted (the
        // finger would stop or sound it).
        let (a, b) = (*at_lo.first()?, *at_lo.last()?);
        if at_lo.len() < 2 || !(a..=b).all(|s| frets[s].is_some_and(|f| f >= lo)) {
            return None;
        }
        shape.barre = Some(Barre {
            fret: lo,
            from: a as u8,
            to: b as u8,
        });
        for &s in &at_lo {
            shape.fingers[s] = 1;
        }
        last = 1;
    }
    let mut rest: Vec<(usize, u8)> = fretted
        .iter()
        .copied()
        .filter(|&(s, _)| shape.fingers[s] == 0)
        .collect();
    rest.sort_by_key(|&(s, f)| (f, s));
    for (s, f) in rest {
        let finger = (last + 1).max(1 + f - lo);
        if finger > 4 {
            return None;
        }
        shape.fingers[s] = finger;
        last = finger;
    }
    Some(shape)
}

/// Lower is easier and fuller.
fn score(n: &Needs, tuning: &[u8; 6], shape: &Shape) -> f32 {
    let sounding = shape.frets.iter().flatten().count() as f32;
    let used = shape.fingers.iter().copied().max().unwrap_or(0) as f32;
    let lo = shape.base_fret();
    let hi = shape.frets.iter().flatten().copied().max().unwrap_or(0);
    let span = if lo == 0 { 0 } else { hi - lo } as f32;
    let first = shape.frets.iter().position(|f| f.is_some()).unwrap_or(0);
    let last = shape.frets.iter().rposition(|f| f.is_some()).unwrap_or(5);
    let inner = (first..=last).filter(|&s| shape.frets[s].is_none()).count() as f32;
    let opens_high = if hi > 5 {
        shape.frets.iter().filter(|f| **f == Some(0)).count() as f32
    } else {
        0.0
    };
    let mut have = 0u16;
    for (s, f) in shape.frets.iter().enumerate() {
        if let Some(f) = f {
            have |= 1 << ((tuning[s] + f) % 12);
        }
    }
    let missing = |pc: Option<u8>| match pc {
        Some(p) if have & (1 << p) == 0 => 1.0,
        _ => 0.0,
    };
    used + lo.saturating_sub(3) as f32 * 0.25
        + (span - 2.0).max(0.0) * 0.8
        + inner * 3.0
        + (5 - last) as f32 * 1.2
        + (6.0 - sounding) * 1.2
        + if sounding <= 3.0 { 1.5 } else { 0.0 }
        + opens_high * 0.6
        + if shape.barre.is_some() { 0.8 } else { 0.0 }
        + missing(n.fifth) * 0.7
        + missing(Some(n.root)) * 1.5
}

/// One position for a single MIDI note: `(string, fret)`, string 0 is low E.
///
/// Prefers frets close to `anchor` and strings in `strings` (low and high, inclusive). A note
/// outside the neck's range is moved by octaves until it fits.
pub fn place_note(
    pitch: i16,
    tuning: &[u8; 6],
    anchor: u8,
    strings: (usize, usize),
) -> Option<(usize, u8)> {
    let lowest = tuning[0] as i16;
    let highest = tuning[5] as i16 + MAX_FRET as i16;
    let mut p = pitch;
    while p < lowest {
        p += 12;
    }
    while p > highest {
        p -= 12;
    }
    let mut best: Option<(f32, usize, u8)> = None;
    for (s, &open) in tuning.iter().enumerate() {
        let f = p - open as i16;
        if !(0..=MAX_FRET as i16).contains(&f) {
            continue;
        }
        let f = f as u8;
        let dist = if f == 0 {
            // Open strings are always in reach near the nut.
            if anchor <= 4 { 0.0 } else { anchor as f32 }
        } else {
            (f as f32 - anchor as f32 - 1.0).abs()
        };
        let off = if s < strings.0 {
            (strings.0 - s) as f32
        } else if s > strings.1 {
            (s - strings.1) as f32
        } else {
            0.0
        };
        let cost = dist + off * 2.5;
        if best.is_none_or(|b| cost < b.0) {
            best = Some((cost, s, f));
        }
    }
    best.map(|(_, s, f)| (s, f))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chord::{Chord, ChordSize, build};
    use crate::scale::{Key, Mode};

    fn shapes(tonic: u8, chord: Chord) -> Vec<Shape> {
        let k = Key::new(tonic, Mode::Major);
        chord_shapes(&build(&k, &chord).unwrap(), &STANDARD)
    }

    fn playable(s: &Shape) {
        let fretted: Vec<u8> = s
            .frets
            .iter()
            .flatten()
            .copied()
            .filter(|&f| f > 0)
            .collect();
        if let (Some(lo), Some(hi)) = (fretted.iter().min(), fretted.iter().max()) {
            assert!(hi - lo <= MAX_SPAN, "{}", s.notation());
        }
        assert!(s.fingers.iter().all(|&f| f <= 4), "{}", s.notation());
        for st in 0..6 {
            assert_eq!(
                s.fingers[st] == 0,
                matches!(s.frets[st], None | Some(0)),
                "{}",
                s.notation()
            );
        }
    }

    #[test]
    fn open_chords_come_first() {
        // C major in C: x32010.
        assert_eq!(shapes(0, Chord::diatonic(1))[0].notation(), "x32010");
        // G major in G: 320003 or 320033.
        let g = shapes(7, Chord::diatonic(1))[0].notation();
        assert!(g == "320003" || g == "320033", "{g}");
        // E major in E: 022100.
        assert_eq!(shapes(4, Chord::diatonic(1))[0].notation(), "022100");
        // A minor (vi in C): x02210.
        assert_eq!(shapes(0, Chord::diatonic(6))[0].notation(), "x02210");
    }

    #[test]
    fn shapes_are_playable_and_have_the_bass_lowest() {
        for tonic in 0..12 {
            for degree in 1..=7 {
                for size in [ChordSize::Triad, ChordSize::Seventh, ChordSize::Ninth] {
                    for inversion in 0..=1 {
                        let mut c = Chord::diatonic(degree);
                        c.size = size;
                        c.inversion = inversion;
                        let k = Key::new(tonic, Mode::Major);
                        let b = build(&k, &c).unwrap();
                        let all = chord_shapes(&b, &STANDARD);
                        assert!(!all.is_empty(), "{tonic} {degree} {size:?} {inversion}");
                        let bass = b.pitch_classes()[0];
                        for s in &all {
                            playable(s);
                            assert_eq!(s.pitches(&STANDARD)[0] % 12, bass, "{}", s.notation());
                            let strings_with_notes = s.frets.iter().flatten().count();
                            assert!(strings_with_notes >= 3);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn f_major_barre_has_one_index_finger() {
        let all = shapes(5, Chord::diatonic(1));
        let full = all
            .iter()
            .find(|s| s.notation() == "133211")
            .expect("F barre");
        assert_eq!(full.barre.map(|b| (b.fret, b.from, b.to)), Some((1, 0, 5)));
        assert_eq!(full.fingers, [1, 3, 4, 2, 1, 1]);
    }

    #[test]
    fn places_notes_near_the_anchor() {
        // A3 (57) near fret 5: 5th fret... D string 7 or G string 2; anchor 5 picks D string 7.
        assert_eq!(place_note(57, &STANDARD, 5, (0, 5)), Some((2, 7)));
        // Low notes below the neck move up an octave: C1 (24) -> C3 on the A string.
        assert_eq!(place_note(24, &STANDARD, 0, (0, 2)), Some((1, 3)));
    }
}
