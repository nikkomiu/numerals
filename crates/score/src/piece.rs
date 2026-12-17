//! The song as notation: sections of measures, each with chord marks and, per staff, a list of
//! notes and rests with written durations, spelled pitches and ties.

use crate::{GuitarMode, Options};
use numerals_model::{Content, Section, Song, TICKS_PER_QUARTER};
use numerals_theory::guitar::{STANDARD, chord_shapes};
use numerals_theory::scale::LETTER_PCS;
use numerals_theory::{Chord, Key, build, label, step_spelling, symbol, voice};

/// A written pitch: letter (0 = C .. 6 = B), accidental in semitones, octave (C4 = middle C).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pitch {
    pub letter: u8,
    pub alter: i8,
    pub octave: i16,
}

impl Pitch {
    /// Diatonic position: 7 per octave.
    pub fn diatonic(&self) -> i16 {
        self.octave * 7 + self.letter as i16
    }

    pub fn midi(&self) -> i16 {
        (self.octave + 1) * 12 + LETTER_PCS[self.letter as usize] as i16 + self.alter as i16
    }

    /// Spell a MIDI note with a given letter.
    pub fn with_letter(midi: i16, letter: u8) -> Pitch {
        let mut alter = (midi.rem_euclid(12) - LETTER_PCS[letter as usize] as i16).rem_euclid(12);
        if alter > 6 {
            alter -= 12;
        }
        let natural = midi - alter;
        Pitch {
            letter,
            alter: alter as i8,
            octave: natural.div_euclid(12) - 1,
        }
    }

    /// Spell a MIDI note from the key's scale, or with sharps (flats in flat keys) outside it.
    pub fn in_key(midi: i16, key: &Key) -> Pitch {
        let pc = midi.rem_euclid(12) as u8;
        for d in 1..=7u8 {
            if key.degree_pc(d) == pc {
                return Pitch::with_letter(midi, (key.tonic_letter() + d - 1) % 7);
            }
        }
        let flats = key_signature(key) < 0;
        let letter = (0..7u8)
            .find(|&l| {
                let target = if flats { (pc + 1) % 12 } else { (pc + 11) % 12 };
                LETTER_PCS[l as usize] == target
            })
            .unwrap_or(0);
        Pitch::with_letter(midi, letter)
    }
}

/// Sharps (positive) or flats (negative) in a key's signature.
pub fn key_signature(key: &Key) -> i8 {
    let mut n = 0i8;
    for d in 1..=7u8 {
        let letter = (key.tonic_letter() + d - 1) % 7;
        let p = Pitch::with_letter(60 + key.degree_pc(d) as i16, letter);
        n += p.alter.signum();
    }
    n
}

/// A key's accidental for each letter.
pub fn key_alters(key: &Key) -> [i8; 7] {
    let mut out = [0; 7];
    for d in 1..=7u8 {
        let letter = (key.tonic_letter() + d - 1) % 7;
        out[letter as usize] = Pitch::with_letter(60 + key.degree_pc(d) as i16, letter).alter;
    }
    out
}

/// One string and fret of a tab chord: string 0 is low E.
pub type TabNote = (u8, u8);

/// A note, chord or rest on one staff.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// Ticks from the measure start.
    pub start: u32,
    /// Written length in ticks: one of the plain or dotted values.
    pub dur: u32,
    /// Empty for a rest.
    pub notes: Vec<Pitch>,
    /// For tab staves: the frets, instead of pitches.
    pub tab: Vec<TabNote>,
    /// Tied to the next event on this staff.
    pub tie: bool,
}

impl Event {
    pub fn is_rest(&self) -> bool {
        self.notes.is_empty() && self.tab.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clef {
    Treble,
    Bass,
    /// Treble, sounding an octave lower (guitar).
    Treble8vb,
    Tab,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Staff {
    pub name: &'static str,
    pub clef: Clef,
    /// Joined to the next staff with a brace (the piano's right hand).
    pub brace_next: bool,
}

/// A chord name over the music.
#[derive(Debug, Clone, PartialEq)]
pub struct ChordMark {
    pub start: u32,
    pub symbol: String,
    pub numeral: String,
    pub chord: Option<(Key, Chord)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Measure {
    pub marks: Vec<ChordMark>,
    /// Per staff, in the order of [`Piece::staves`].
    pub staves: Vec<Vec<Event>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SectionScore {
    pub name: String,
    pub key: Key,
    pub beats: u8,
    pub measures: Vec<Measure>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub title: String,
    /// The song's author and the like; empty when they are left off.
    pub info: numerals_model::SongInfo,
    pub staves: Vec<Staff>,
    pub sections: Vec<SectionScore>,
}

/// Written values, longest first: whole, dotted half, half, dotted quarter, quarter, dotted
/// eighth, eighth, sixteenth.
const Q: u32 = TICKS_PER_QUARTER;
pub const VALUES: [u32; 8] = [4 * Q, 3 * Q, 2 * Q, 3 * Q / 2, Q, 3 * Q / 4, Q / 2, Q / 4];

/// Split a length into written values, longest first. Anything shorter than a sixteenth is
/// dropped.
fn split(len: u32) -> Vec<u32> {
    let mut out = Vec::new();
    let mut left = len;
    while left >= Q / 4 {
        let v = *VALUES.iter().find(|&&v| v <= left).unwrap_or(&(Q / 4));
        out.push(v);
        left -= v;
    }
    out
}

/// What sounds on one staff: (start, end, content) spans in section ticks, sorted, not
/// overlapping. `None` content is a rest.
type Spans<T> = Vec<(u32, u32, Option<T>)>;

/// Cut spans at bar lines and into written values, filling gaps with rests.
fn to_measures<T: Clone>(
    spans: &Spans<T>,
    bars: u32,
    bar: u32,
    make: impl Fn(&T) -> (Vec<Pitch>, Vec<TabNote>),
) -> Vec<Vec<Event>> {
    let mut out: Vec<Vec<Event>> = vec![Vec::new(); bars as usize];
    let mut filled: Spans<T> = Vec::new();
    let mut t = 0;
    for (s, e, c) in spans {
        let (s, e) = ((*s).max(t), (*e).min(bars * bar));
        if s >= e {
            continue;
        }
        if s > t {
            filled.push((t, s, None));
        }
        filled.push((s, e, c.clone()));
        t = e;
    }
    if t < bars * bar {
        filled.push((t, bars * bar, None));
    }
    for (s, e, c) in filled {
        let (notes, tab) = c.as_ref().map(&make).unwrap_or_default();
        let mut at = s;
        while at < e {
            let m = at / bar;
            let piece_end = e.min((m + 1) * bar);
            let parts = split(piece_end - at);
            let n = parts.len();
            for (i, d) in parts.into_iter().enumerate() {
                let rest = notes.is_empty() && tab.is_empty();
                out[m as usize].push(Event {
                    start: at - m * bar,
                    dur: d,
                    notes: notes.clone(),
                    tab: tab.clone(),
                    tie: !rest && (i + 1 < n || piece_end < e),
                });
                at += d;
            }
            at = at.max(piece_end);
        }
    }
    out
}

fn chord_spans(sec: &Section) -> Spans<Chord> {
    sec.chords
        .iter()
        .map(|e| {
            let c = match e.content {
                Content::Chord(c) => Some(c),
                Content::Rest => None,
            };
            (e.start_tick, e.end_tick(), c)
        })
        .collect()
}

/// Chord and bass notes spelled from the chord's own letters, split between the hands at middle
/// C: (right hand, left hand).
fn piano_notes(key: &Key, c: &Chord, opts: &Options) -> (Vec<Pitch>, Vec<Pitch>) {
    let (Ok(b), Ok(v)) = (
        build(key, c),
        voice(key, c, opts.chord_octave, opts.bass_octave),
    ) else {
        return (Vec::new(), Vec::new());
    };
    let letters: Vec<u8> = b
        .voiced()
        .iter()
        .map(|(_, steps)| (b.root_letter + steps) % 7)
        .collect();
    let chord: Vec<Pitch> = v
        .notes()
        .iter()
        .zip(&letters)
        .map(|(&m, &l)| Pitch::with_letter(m as i16, l))
        .collect();
    let mut lh: Vec<Pitch> = v
        .bass
        .zip(letters.first())
        .map(|(m, &l)| vec![Pitch::with_letter(m as i16, l)])
        .unwrap_or_default();
    let (rh, low): (Vec<Pitch>, Vec<Pitch>) = chord.into_iter().partition(|p| p.midi() >= 60);
    lh.extend(low);
    lh.sort_by_key(|p| p.midi());
    lh.dedup();
    (rh, lh)
}

/// The chord's best guitar shape as frets and as written pitches (an octave above sounding).
fn guitar_notes(key: &Key, c: &Chord) -> (Vec<Pitch>, Vec<TabNote>) {
    let Ok(b) = build(key, c) else {
        return (Vec::new(), Vec::new());
    };
    let Some(shape) = chord_shapes(&b, &STANDARD).into_iter().next() else {
        return (Vec::new(), Vec::new());
    };
    let letters: Vec<(u8, u8)> = b
        .voiced()
        .iter()
        .map(|(semis, steps)| {
            (
                (b.root_pc as i16 + semis).rem_euclid(12) as u8,
                (b.root_letter + steps) % 7,
            )
        })
        .collect();
    let mut pitches = Vec::new();
    let mut tab = Vec::new();
    for (s, f) in shape.frets.iter().enumerate() {
        if let Some(f) = f {
            let midi = (STANDARD[s] + f) as i16 + 12;
            let pc = midi.rem_euclid(12) as u8;
            let p = letters
                .iter()
                .find(|(p, _)| *p == pc)
                .map(|&(_, l)| Pitch::with_letter(midi, l))
                .unwrap_or_else(|| Pitch::in_key(midi, key));
            pitches.push(p);
            tab.push((s as u8, *f));
        }
    }
    pitches.sort_by_key(|p| p.midi());
    pitches.dedup();
    (pitches, tab)
}

/// Melody notes as spans: notes starting together are one chord, cut off where the next onset
/// begins (the staff shows one voice).
fn melody_spans(sec: &Section, opts: &Options) -> Spans<Vec<Pitch>> {
    let mut out: Spans<Vec<Pitch>> = Vec::new();
    let notes = &sec.melody;
    let mut i = 0;
    while i < notes.len() {
        let start = notes[i].start_tick;
        let mut j = i;
        let mut end = 0;
        let mut pitches = Vec::new();
        while j < notes.len() && notes[j].start_tick == start {
            end = end.max(notes[j].end_tick());
            let (letter, alter, octave) =
                step_spelling(&sec.key, notes[j].step, opts.melody_octave, 4);
            let mut p = Pitch {
                letter,
                alter,
                octave,
            };
            // A chromatic note: spell the altered pitch on the same letter.
            if notes[j].alter != 0 {
                p.alter += notes[j].alter;
            }
            pitches.push(p);
            j += 1;
        }
        if let Some(next) = notes.get(j) {
            end = end.min(next.start_tick);
        }
        pitches.sort_by_key(|p| p.midi());
        pitches.dedup();
        if let Some(last) = out.last_mut()
            && last.1 > start
        {
            last.1 = start;
        }
        out.push((start, end, Some(pitches)));
        i = j;
    }
    out
}

/// Build the notation for a song.
pub fn piece(song: &Song, opts: &Options) -> Piece {
    let mut staves = Vec::new();
    if opts.melody {
        staves.push(Staff {
            name: "Melody",
            clef: Clef::Treble,
            brace_next: false,
        });
    }
    if opts.piano {
        staves.push(Staff {
            name: "Piano",
            clef: Clef::Treble,
            brace_next: true,
        });
        staves.push(Staff {
            name: "",
            clef: Clef::Bass,
            brace_next: false,
        });
    }
    if matches!(opts.guitar, GuitarMode::Staff | GuitarMode::StaffAndTab) {
        staves.push(Staff {
            name: "Guitar",
            clef: Clef::Treble8vb,
            brace_next: opts.guitar == GuitarMode::StaffAndTab,
        });
    }
    if matches!(opts.guitar, GuitarMode::Tab | GuitarMode::StaffAndTab) {
        staves.push(Staff {
            name: if opts.guitar == GuitarMode::Tab {
                "Guitar"
            } else {
                ""
            },
            clef: Clef::Tab,
            brace_next: false,
        });
    }
    let sections: Vec<&Section> = if opts.all_sections {
        song.sections.iter().collect()
    } else {
        vec![song.active()]
    };
    let sections = sections
        .into_iter()
        .map(|sec| {
            let bar = sec.ticks_per_bar();
            let bars = sec.bars.max(1);
            let chords = chord_spans(sec);
            let key = sec.key;
            let mut per_staff: Vec<Vec<Vec<Event>>> = Vec::new();
            if opts.melody {
                per_staff.push(to_measures(&melody_spans(sec, opts), bars, bar, |p| {
                    (p.clone(), Vec::new())
                }));
            }
            if opts.piano {
                per_staff.push(to_measures(&chords, bars, bar, |c| {
                    (piano_notes(&key, c, opts).0, Vec::new())
                }));
                per_staff.push(to_measures(&chords, bars, bar, |c| {
                    (piano_notes(&key, c, opts).1, Vec::new())
                }));
            }
            if matches!(opts.guitar, GuitarMode::Staff | GuitarMode::StaffAndTab) {
                per_staff.push(to_measures(&chords, bars, bar, |c| {
                    (guitar_notes(&key, c).0, Vec::new())
                }));
            }
            if matches!(opts.guitar, GuitarMode::Tab | GuitarMode::StaffAndTab) {
                per_staff.push(to_measures(&chords, bars, bar, |c| {
                    (Vec::new(), guitar_notes(&key, c).1)
                }));
            }
            let measures = (0..bars)
                .map(|m| {
                    let marks = sec
                        .chords
                        .iter()
                        .filter(|e| e.start_tick / bar == m)
                        .filter_map(|e| match e.content {
                            Content::Chord(c) => Some(ChordMark {
                                start: e.start_tick - m * bar,
                                symbol: symbol(&key, &c).unwrap_or_default(),
                                numeral: label(&key, &c).unwrap_or_default(),
                                chord: Some((key, c)),
                            }),
                            Content::Rest => None,
                        })
                        .collect();
                    Measure {
                        marks,
                        staves: per_staff.iter().map(|s| s[m as usize].clone()).collect(),
                    }
                })
                .collect();
            SectionScore {
                name: sec.name.clone(),
                key,
                beats: sec.beats_per_bar,
                measures,
            }
        })
        .collect();
    Piece {
        title: opts.title.clone(),
        info: if opts.details {
            song.info.clone()
        } else {
            Default::default()
        },
        staves,
        sections,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use numerals_theory::Mode;

    #[test]
    fn splits_into_written_values() {
        assert_eq!(split(4 * Q), vec![4 * Q]);
        assert_eq!(split(5 * Q), vec![4 * Q, Q]);
        assert_eq!(split(3 * Q), vec![3 * Q]);
        assert_eq!(split(Q / 2 + Q / 4), vec![3 * Q / 4]);
    }

    #[test]
    fn key_signatures() {
        assert_eq!(key_signature(&Key::new(0, Mode::Major)), 0);
        assert_eq!(key_signature(&Key::new(7, Mode::Major)), 1);
        assert_eq!(key_signature(&Key::new(5, Mode::Major)), -1);
        assert_eq!(key_signature(&Key::new(9, Mode::Minor)), 0);
        assert_eq!(key_signature(&Key::new(4, Mode::Major)), 4);
        assert_eq!(key_signature(&Key::new(3, Mode::Major)), -3);
    }

    #[test]
    fn spells_with_letters() {
        let p = Pitch::with_letter(61, 1); // D♭4
        assert_eq!((p.letter, p.alter, p.octave), (1, -1, 4));
        let p = Pitch::with_letter(60, 6); // B♯3
        assert_eq!((p.letter, p.alter, p.octave), (6, 1, 3));
        assert_eq!(p.midi(), 60);
    }

    #[test]
    fn long_chords_are_tied_across_bars() {
        let spans: Spans<Chord> = vec![(0, 6 * Q, Some(Chord::diatonic(1)))];
        let m = to_measures(&spans, 2, 4 * Q, |_| {
            (vec![Pitch::with_letter(60, 0)], vec![])
        });
        assert_eq!(m[0].len(), 1);
        assert!(m[0][0].tie);
        assert_eq!(m[1][0].dur, 2 * Q);
        assert!(!m[1][0].tie);
        assert!(m[1][1].is_rest());
    }
}
