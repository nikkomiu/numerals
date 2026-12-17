//! The Find Chord parser: relative chord names such as `I vi IV9 I64 iiadd9`, `bVI`, `#ivo`,
//! `i7dor`, `V7/ii`, or a numeric root such as `1`.
//!
//! Grammar (case matters for Roman numerals):
//!
//! ```text
//! chord     = [accidental] root [mark] [figure] {modifier} ["/" target]
//! accidental= "b" | "#" | "♭" | "♯"
//! root      = roman | "1".."7"
//! mark      = "o" | "°" | "+" | "ø" | "%"
//! figure    = "7" | "9" | "11" | "13" | "6" | "64" | "65" | "43" | "42"
//! modifier  = "(9)" | "(11)" | "(13)"    (size of an inverted extended chord: I65(9))
//!           | "sus2" | "sus4" | "sus" | "add9" | "add11" | "add13" | "no3" | "no5"
//!           | "b5" | "#5" | "b9" | "#9" | "#11" | "b13" | mode-suffix
//! target    = roman ["o" | "°"] | "1".."7"
//! ```
//!
//! An uppercase numeral asks for a major triad, lowercase for minor, `o` for diminished, `+` for
//! augmented, and `ø` for half-diminished. A numeric root takes whatever the key gives. When the
//! asked-for chord is not in the key, it is borrowed from the closest mode on the same tonic.

use crate::chord::{
    Chord, ChordSize, Secondary, SecondaryKind, Sus, TriadQuality, build, diatonic_triad,
};
use crate::scale::{Key, Mode};
use thiserror::Error;

/// Parser errors.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ParseError {
    #[error("empty chord")]
    Empty,
    #[error("expected a Roman numeral or a degree 1-7 in `{0}`")]
    ExpectedRoot(String),
    #[error("mixed upper and lower case in numeral `{0}`")]
    MixedCase(String),
    #[error("unknown figure `{0}`")]
    UnknownFigure(String),
    #[error("unexpected text `{rest}` in `{input}`")]
    Unexpected { input: String, rest: String },
    #[error("only V/, IV/ and vii°/ secondary chords are supported, not `{0}`")]
    UnsupportedSecondary(String),
    #[error("`{0}` is not in this key or any mode on its tonic")]
    NotInAnyMode(String),
    #[error("`{0}` cannot be built: {1}")]
    Theory(String, String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    None,
    Dim,
    Aug,
    HalfDim,
}

#[derive(Debug, Clone, Copy)]
enum Root {
    Roman { degree: u8, upper: bool },
    Numeric(u8),
}

impl Root {
    fn degree(self) -> u8 {
        match self {
            Root::Roman { degree, .. } | Root::Numeric(degree) => degree,
        }
    }
}

fn normalize(s: &str) -> String {
    s.trim()
        .replace('♭', "b")
        .replace('♯', "#")
        .replace('°', "o")
        .replace('ø', "%")
}

const ROMANS: [(&str, u8); 7] = [
    ("VII", 7),
    ("VI", 6),
    ("V", 5),
    ("IV", 4),
    ("III", 3),
    ("II", 2),
    ("I", 1),
];

/// Read a root at the start of `s`. Returns the root and the bytes consumed.
fn read_root(s: &str) -> Result<Option<(Root, usize)>, ParseError> {
    let bytes = s.as_bytes();
    if let Some(&c) = bytes.first()
        && (b'1'..=b'7').contains(&c)
    {
        return Ok(Some((Root::Numeric(c - b'0'), 1)));
    }
    for (pat, degree) in ROMANS {
        if s.len() >= pat.len() {
            let head = &s[..pat.len()];
            if head.eq_ignore_ascii_case(pat) {
                let upper = head == pat;
                let lower = head == pat.to_lowercase();
                if !upper && !lower {
                    return Err(ParseError::MixedCase(head.to_string()));
                }
                return Ok(Some((Root::Roman { degree, upper }, pat.len())));
            }
        }
    }
    Ok(None)
}

const MODIFIERS: [&str; 18] = [
    "(9)", "(11)", "(13)", "sus2", "sus4", "sus", "add9", "add11", "add13", "no3", "no5", "b13",
    "b5", "#5", "b9", "#9", "#11", "omit3",
];

/// Parse one chord in a key.
pub fn parse_chord(key: &Key, input: &str) -> Result<Chord, ParseError> {
    let norm = normalize(input);
    if norm.is_empty() {
        return Err(ParseError::Empty);
    }
    let mut s: &str = &norm;

    // Accidental prefix.
    let mut acc: i8 = 0;
    if let Some(rest) = s.strip_prefix('b')
        && matches!(read_root(rest), Ok(Some(_)))
    {
        acc = -1;
        s = rest;
    } else if let Some(rest) = s.strip_prefix('#') {
        acc = 1;
        s = rest;
    }

    let (root, used) = read_root(s)?.ok_or_else(|| ParseError::ExpectedRoot(input.to_string()))?;
    s = &s[used..];

    // Quality mark.
    let mut mark = Mark::None;
    if let Some(rest) = s.strip_prefix('o') {
        mark = Mark::Dim;
        s = rest;
    } else if let Some(rest) = s.strip_prefix('+') {
        mark = Mark::Aug;
        s = rest;
    } else if let Some(rest) = s.strip_prefix('%') {
        mark = Mark::HalfDim;
        s = rest;
    }

    // Figure.
    let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
    s = &s[digits.len()..];
    let (mut size, inversion) = match digits.as_str() {
        "" => (ChordSize::Triad, 0),
        "7" => (ChordSize::Seventh, 0),
        "9" => (ChordSize::Ninth, 0),
        "11" => (ChordSize::Eleventh, 0),
        "13" => (ChordSize::Thirteenth, 0),
        "6" => (ChordSize::Triad, 1),
        "64" => (ChordSize::Triad, 2),
        "65" => (ChordSize::Seventh, 1),
        "43" => (ChordSize::Seventh, 2),
        "42" | "2" => (ChordSize::Seventh, 3),
        other => return Err(ParseError::UnknownFigure(other.to_string())),
    };
    if mark == Mark::HalfDim && size == ChordSize::Triad {
        size = ChordSize::Seventh;
    }

    let mut chord = Chord::diatonic(root.degree());
    chord.size = size;
    chord.inversion = inversion;

    // Modifiers and mode suffix.
    let mut explicit_mode: Option<Mode> = None;
    'outer: while !s.is_empty() && !s.starts_with('/') {
        let lower = s.to_ascii_lowercase();
        for m in MODIFIERS {
            if lower.starts_with(m) {
                match m {
                    "(9)" | "(11)" | "(13)" => {
                        if chord.size != ChordSize::Seventh || chord.inversion == 0 {
                            return Err(ParseError::Unexpected {
                                input: input.to_string(),
                                rest: s.to_string(),
                            });
                        }
                        chord.size = match m {
                            "(9)" => ChordSize::Ninth,
                            "(11)" => ChordSize::Eleventh,
                            _ => ChordSize::Thirteenth,
                        };
                    }
                    "sus2" => chord.sus = Sus::Sus2,
                    "sus4" | "sus" => chord.sus = Sus::Sus4,
                    "add9" => chord.adds.nine = true,
                    "add11" => chord.adds.eleven = true,
                    "add13" => chord.adds.thirteen = true,
                    "no3" | "omit3" => chord.omit3 = true,
                    "no5" => chord.omit5 = true,
                    "b5" => chord.alterations.flat5 = true,
                    "#5" => chord.alterations.sharp5 = true,
                    "b9" => chord.alterations.flat9 = true,
                    "#9" => chord.alterations.sharp9 = true,
                    "#11" => chord.alterations.sharp11 = true,
                    "b13" => chord.alterations.flat13 = true,
                    _ => unreachable!(),
                }
                s = &s[m.len()..];
                continue 'outer;
            }
        }
        for mode in Mode::ALL {
            if lower.starts_with(mode.suffix()) {
                explicit_mode = Some(mode);
                s = &s[mode.suffix().len()..];
                continue 'outer;
            }
        }
        return Err(ParseError::Unexpected {
            input: input.to_string(),
            rest: s.to_string(),
        });
    }

    // Secondary target.
    if let Some(rest) = s.strip_prefix('/') {
        let (target, used) =
            read_root(rest)?.ok_or_else(|| ParseError::ExpectedRoot(input.to_string()))?;
        let mut tail = &rest[used..];
        if let Some(t) = tail.strip_prefix('o') {
            tail = t;
        }
        if !tail.is_empty() {
            return Err(ParseError::Unexpected {
                input: input.to_string(),
                rest: tail.to_string(),
            });
        }
        let kind = match root {
            Root::Roman {
                degree: 5,
                upper: true,
            }
            | Root::Numeric(5) => SecondaryKind::V,
            Root::Roman {
                degree: 4,
                upper: true,
            }
            | Root::Numeric(4) => SecondaryKind::IV,
            Root::Roman {
                degree: 7,
                upper: false,
            }
            | Root::Numeric(7) => SecondaryKind::VIIDim,
            _ => return Err(ParseError::UnsupportedSecondary(input.to_string())),
        };
        let target = target.degree();
        chord.secondary = Some(Secondary { kind, target });
        // Store the degree whose letter matches the root, so the chord takes that degree's color.
        chord.degree = (target - 1 + kind.degree() - 1) % 7 + 1;
        build(key, &chord).map_err(|e| ParseError::Theory(input.to_string(), e.to_string()))?;
        return Ok(chord);
    }

    resolve_mode(key, &mut chord, root, mark, acc, explicit_mode, input)?;
    build(key, &chord).map_err(|e| ParseError::Theory(input.to_string(), e.to_string()))?;
    Ok(chord)
}

/// Which triad qualities satisfy the numeral's case and mark.
fn wanted_qualities(key: &Key, root: Root, mark: Mark, acc: i8) -> Option<Vec<TriadQuality>> {
    let degree = root.degree();
    match (root, mark) {
        (_, Mark::Dim) | (_, Mark::HalfDim) => Some(vec![TriadQuality::Diminished]),
        (_, Mark::Aug) => Some(vec![TriadQuality::Augmented]),
        (Root::Numeric(_), Mark::None) => None,
        (Root::Roman { upper, .. }, Mark::None) => {
            let diatonic = diatonic_triad(key, degree);
            let mut q = vec![if upper {
                TriadQuality::Major
            } else {
                TriadQuality::Minor
            }];
            // A plain numeral also accepts the key's own diminished or augmented chord, so that
            // `vii` in major and `III` in harmonic minor mean the diatonic chord.
            if acc == 0 {
                if !upper && diatonic == TriadQuality::Diminished {
                    q.push(TriadQuality::Diminished);
                }
                if upper && diatonic == TriadQuality::Augmented {
                    q.push(TriadQuality::Augmented);
                }
            }
            Some(q)
        }
    }
}

fn resolve_mode(
    key: &Key,
    chord: &mut Chord,
    root: Root,
    mark: Mark,
    acc: i8,
    explicit_mode: Option<Mode>,
    input: &str,
) -> Result<(), ParseError> {
    let degree = root.degree();
    let wanted_pc = (key.degree_pc(degree) as i16 + acc as i16).rem_euclid(12) as u8;

    if let Some(mode) = explicit_mode {
        let mode_pc = Key::new(key.tonic, mode).degree_pc(degree);
        let mut alter = (wanted_pc as i16 - mode_pc as i16).rem_euclid(12);
        if alter > 6 {
            alter -= 12;
        }
        if !(-1..=1).contains(&alter) {
            return Err(ParseError::NotInAnyMode(input.to_string()));
        }
        chord.borrowed_from = if mode == key.mode { None } else { Some(mode) };
        chord.root_alter = alter as i8;
        return Ok(());
    }

    let wanted = wanted_qualities(key, root, mark, acc);
    let wants_seventh = match mark {
        Mark::HalfDim => Some(10),
        Mark::Dim if chord.size >= ChordSize::Seventh => Some(9),
        _ => None,
    };

    let matches = |c: &Chord| -> bool {
        let Ok(b) = build(key, c) else { return false };
        if b.root_pc != wanted_pc {
            return false;
        }
        if let Some(w) = &wanted
            && !w.contains(&b.triad)
        {
            return false;
        }
        if let Some(sev) = wants_seventh
            && b.seventh != Some(sev)
        {
            return false;
        }
        true
    };

    let mut modes: Vec<(usize, usize, Mode)> = Mode::ALL
        .iter()
        .enumerate()
        .map(|(i, m)| (m.distance(key.mode), i, *m))
        .collect();
    modes.sort_by_key(|(d, i, _)| (*d, *i));

    for (_, _, m) in modes {
        let mut c = *chord;
        c.borrowed_from = if m == key.mode { None } else { Some(m) };
        c.root_alter = 0;
        if matches(&c) {
            *chord = c;
            return Ok(());
        }
    }

    // Fall back to shifting the key's own chord chromatically.
    if acc != 0 {
        let mut c = *chord;
        c.borrowed_from = None;
        c.root_alter = acc;
        if matches(&c) {
            *chord = c;
            return Ok(());
        }
    }
    Err(ParseError::NotInAnyMode(input.to_string()))
}

/// Split a progression on whitespace, commas, dashes, and bar lines, and parse each chord.
pub fn parse_progression(key: &Key, input: &str) -> Result<Vec<Chord>, ParseError> {
    input
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '|' | '–' | '—'))
        .flat_map(|tok| split_dashes(tok))
        .filter(|t| !t.is_empty())
        .map(|t| parse_chord(key, t))
        .collect()
}

/// Split `I-V-vi-IV` on dashes, but keep a dash that is not between chords.
fn split_dashes(tok: &str) -> Vec<&str> {
    tok.split('-').collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chord::label;

    fn c() -> Key {
        Key::new(0, Mode::Major)
    }

    fn lab(k: &Key, s: &str) -> String {
        label(k, &parse_chord(k, s).unwrap()).unwrap()
    }

    #[test]
    fn spec_examples() {
        let k = c();
        let p = parse_progression(&k, "I vi IV9 I64 iiadd9").unwrap();
        let labels: Vec<String> = p.iter().map(|c| label(&k, c).unwrap()).collect();
        assert_eq!(labels, ["I", "vi", "IV9", "I64", "iiadd9"]);
        assert_eq!(lab(&k, "bVI"), "♭VI");
        assert_eq!(lab(&k, "#ivo"), "♯iv°");
        assert_eq!(lab(&k, "i7dor"), "i7");
        assert_eq!(
            parse_chord(&k, "i7dor").unwrap().borrowed_from,
            Some(Mode::Dorian)
        );
        assert_eq!(lab(&k, "1"), "I");
        assert_eq!(lab(&k, "V7/ii"), "V7/ii");
        assert_eq!(lab(&k, "viio/V"), "vii°/V");
    }

    #[test]
    fn plain_vii_is_diatonic() {
        let k = c();
        let c7 = parse_chord(&k, "vii").unwrap();
        assert_eq!(c7.borrowed_from, None);
        assert_eq!(lab(&k, "vii"), "vii°");
        assert_eq!(lab(&k, "viiø7"), "viiø7");
    }

    #[test]
    fn borrowed_iv_in_major() {
        let k = c();
        let c4 = parse_chord(&k, "iv").unwrap();
        assert!(c4.borrowed_from.is_some());
        let names = build(&k, &c4).unwrap().spelled();
        assert_eq!(names, ["F", "A♭", "C"]);
    }

    #[test]
    fn major_v_in_minor() {
        let k = Key::new(9, Mode::Minor);
        let c5 = parse_chord(&k, "V7").unwrap();
        assert_eq!(c5.borrowed_from, Some(Mode::HarmonicMinor));
        assert_eq!(build(&k, &c5).unwrap().spelled(), ["E", "G♯", "B", "D"]);
    }

    #[test]
    fn numeric_flat_seven() {
        let k = c();
        assert_eq!(lab(&k, "b7"), "♭VII");
    }

    #[test]
    fn errors() {
        let k = c();
        assert!(matches!(parse_chord(&k, ""), Err(ParseError::Empty)));
        assert!(matches!(
            parse_chord(&k, "X"),
            Err(ParseError::ExpectedRoot(_))
        ));
        assert!(matches!(
            parse_chord(&k, "Iv"),
            Err(ParseError::MixedCase(_))
        ));
        assert!(matches!(
            parse_chord(&k, "Ixyz"),
            Err(ParseError::Unexpected { .. })
        ));
        assert!(matches!(
            parse_chord(&k, "I8"),
            Err(ParseError::UnknownFigure(_))
        ));
        assert!(matches!(
            parse_chord(&k, "ii/V"),
            Err(ParseError::UnsupportedSecondary(_))
        ));
    }

    #[test]
    fn dashes() {
        let k = c();
        assert_eq!(parse_progression(&k, "I-V-vi-IV").unwrap().len(), 4);
    }
}
