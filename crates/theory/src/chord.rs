//! Chord descriptions and the rules that turn them into tones, labels, and symbols.

use crate::scale::{Key, Mode, accidental_str, spell};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// How many thirds are stacked.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
pub enum ChordSize {
    #[default]
    Triad,
    Seventh,
    Ninth,
    Eleventh,
    Thirteenth,
}

impl ChordSize {
    pub const ALL: [ChordSize; 5] = [
        ChordSize::Triad,
        ChordSize::Seventh,
        ChordSize::Ninth,
        ChordSize::Eleventh,
        ChordSize::Thirteenth,
    ];

    /// The next size in the triad, 7, 9, 11, 13 cycle.
    pub fn cycle(self) -> Self {
        match self {
            ChordSize::Triad => ChordSize::Seventh,
            ChordSize::Seventh => ChordSize::Ninth,
            ChordSize::Ninth => ChordSize::Eleventh,
            ChordSize::Eleventh => ChordSize::Thirteenth,
            ChordSize::Thirteenth => ChordSize::Triad,
        }
    }

    pub const fn digits(self) -> &'static str {
        match self {
            ChordSize::Triad => "",
            ChordSize::Seventh => "7",
            ChordSize::Ninth => "9",
            ChordSize::Eleventh => "11",
            ChordSize::Thirteenth => "13",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            ChordSize::Triad => "Triad",
            ChordSize::Seventh => "7th",
            ChordSize::Ninth => "9th",
            ChordSize::Eleventh => "11th",
            ChordSize::Thirteenth => "13th",
        }
    }
}

/// Suspension: replaces the third.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Sus {
    #[default]
    None,
    Sus2,
    Sus4,
}

/// Which chord is applied to the target degree in a secondary chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SecondaryKind {
    /// V of the target.
    V,
    /// IV of the target.
    IV,
    /// vii° of the target.
    VIIDim,
}

impl SecondaryKind {
    pub const ALL: [SecondaryKind; 3] =
        [SecondaryKind::V, SecondaryKind::IV, SecondaryKind::VIIDim];

    /// Degree of the temporary key the chord is built on.
    pub const fn degree(self) -> u8 {
        match self {
            SecondaryKind::V => 5,
            SecondaryKind::IV => 4,
            SecondaryKind::VIIDim => 7,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            SecondaryKind::V => "V/",
            SecondaryKind::IV => "IV/",
            SecondaryKind::VIIDim => "vii°/",
        }
    }
}

/// A secondary chord: `kind` of the key whose tonic is `target` (a degree of the current key).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Secondary {
    pub kind: SecondaryKind,
    /// Target degree, `1..=7`.
    pub target: u8,
}

/// Added tones without the 7th.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct Adds {
    #[serde(default)]
    pub nine: bool,
    #[serde(default)]
    pub eleven: bool,
    #[serde(default)]
    pub thirteen: bool,
}

impl Adds {
    pub fn any(&self) -> bool {
        self.nine || self.eleven || self.thirteen
    }
}

/// Chromatic alterations of chord tones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct Alterations {
    #[serde(default)]
    pub flat5: bool,
    #[serde(default)]
    pub sharp5: bool,
    #[serde(default)]
    pub flat9: bool,
    #[serde(default)]
    pub sharp9: bool,
    #[serde(default)]
    pub sharp11: bool,
    #[serde(default)]
    pub flat13: bool,
}

impl Alterations {
    pub fn any(&self) -> bool {
        self.flat5 || self.sharp5 || self.flat9 || self.sharp9 || self.sharp11 || self.flat13
    }
}

/// A chord described by scale degree. This is what the song stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Chord {
    /// Scale degree, `1..=7`.
    pub degree: u8,
    /// Chromatic shift of the whole chord, `-1..=1`. Used only when no mode provides the chord.
    #[serde(default)]
    pub root_alter: i8,
    /// Build from the scale of this mode on the same tonic.
    #[serde(default)]
    pub borrowed_from: Option<Mode>,
    /// Build in a temporary key, such as V/ii.
    #[serde(default)]
    pub secondary: Option<Secondary>,
    #[serde(default)]
    pub size: ChordSize,
    #[serde(default)]
    pub sus: Sus,
    #[serde(default)]
    pub omit3: bool,
    #[serde(default)]
    pub omit5: bool,
    #[serde(default)]
    pub adds: Adds,
    #[serde(default)]
    pub alterations: Alterations,
    /// `0..=3`. The 3rd inversion needs a 7th chord or larger.
    #[serde(default)]
    pub inversion: u8,
}

impl Chord {
    /// The plain diatonic triad on a degree.
    pub const fn diatonic(degree: u8) -> Self {
        Chord {
            degree,
            root_alter: 0,
            borrowed_from: None,
            secondary: None,
            size: ChordSize::Triad,
            sus: Sus::None,
            omit3: false,
            omit5: false,
            adds: Adds {
                nine: false,
                eleven: false,
                thirteen: false,
            },
            alterations: Alterations {
                flat5: false,
                sharp5: false,
                flat9: false,
                sharp9: false,
                sharp11: false,
                flat13: false,
            },
            inversion: 0,
        }
    }

    /// Highest inversion this chord allows.
    pub fn max_inversion(&self) -> u8 {
        if self.size >= ChordSize::Seventh {
            3
        } else {
            2
        }
    }

    /// Next inversion in the cycle, respecting [`Chord::max_inversion`].
    pub fn cycle_inversion(&self) -> u8 {
        if self.inversion >= self.max_inversion() {
            0
        } else {
            self.inversion + 1
        }
    }
}

/// Errors from chord building.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TheoryError {
    #[error("scale degree {0} is out of range 1-7")]
    InvalidDegree(u8),
    #[error("secondary target degree {0} is out of range 1-7")]
    InvalidTarget(u8),
    #[error("root alteration {0} is out of range -1..=1")]
    InvalidRootAlter(i8),
    #[error("inversion {inversion} needs a chord with more notes (this one has {notes})")]
    InvalidInversion { inversion: u8, notes: usize },
    #[error("a 3rd inversion needs a 7th chord or larger")]
    ThirdInversionNeedsSeventh,
}

/// Quality of the underlying triad, before suspensions and omissions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TriadQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    /// Any other third and fifth combination, such as a major triad with a flat 5.
    Other,
}

impl TriadQuality {
    pub fn from_intervals(third: i16, fifth: i16) -> Self {
        match (third, fifth) {
            (4, 7) => TriadQuality::Major,
            (3, 7) => TriadQuality::Minor,
            (3, 6) => TriadQuality::Diminished,
            (4, 8) => TriadQuality::Augmented,
            _ => TriadQuality::Other,
        }
    }

    pub fn is_upper_case(self) -> bool {
        matches!(
            self,
            TriadQuality::Major | TriadQuality::Augmented | TriadQuality::Other
        )
    }
}

/// What a tone is in the chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToneRole {
    Root,
    Third,
    Sus2,
    Sus4,
    Fifth,
    Seventh,
    Ninth,
    Eleventh,
    Thirteenth,
}

/// One chord tone in root position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tone {
    pub role: ToneRole,
    /// Semitones above the root.
    pub semis: i16,
    /// Letter steps above the root letter, for spelling.
    pub letter_steps: u8,
}

/// A chord resolved against a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuiltChord {
    pub root_pc: u8,
    pub root_letter: u8,
    /// Root-position tones, ascending.
    pub tones: Vec<Tone>,
    pub inversion: u8,
    pub triad: TriadQuality,
    /// Semitones from root to the 7th, if the chord has one.
    pub seventh: Option<i16>,
}

impl BuiltChord {
    /// Tones in sounding order, bottom to top, after the inversion is applied.
    /// Each entry is (semitones above the root-position root, letter steps).
    pub fn voiced(&self) -> Vec<(i16, u8)> {
        let n = self.inversion as usize;
        let mut out: Vec<(i16, u8)> = self
            .tones
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let up = if i < n { 12 } else { 0 };
                (t.semis + up, t.letter_steps)
            })
            .collect();
        out.sort_by_key(|(s, _)| *s);
        // A suspension can land on the same pitch as an extension (sus2 and the 9th after an
        // inversion). Sound it once.
        out.dedup_by_key(|(s, _)| *s);
        out
    }

    /// Spelled note names, bottom to top.
    pub fn spelled(&self) -> Vec<String> {
        self.voiced()
            .into_iter()
            .map(|(semis, steps)| {
                let pc = (self.root_pc as i16 + semis).rem_euclid(12) as u8;
                spell(self.root_letter + steps, pc)
            })
            .collect()
    }

    /// Pitch classes, bottom to top.
    pub fn pitch_classes(&self) -> Vec<u8> {
        self.voiced()
            .into_iter()
            .map(|(semis, _)| (self.root_pc as i16 + semis).rem_euclid(12) as u8)
            .collect()
    }
}

/// The scale a chord is built from: tonic pitch class, tonic letter, mode, and the degree.
struct BuildContext {
    tonic: u8,
    tonic_letter: u8,
    mode: Mode,
    degree: u8,
}

fn context(key: &Key, chord: &Chord) -> Result<BuildContext, TheoryError> {
    if !(1..=7).contains(&chord.degree) {
        return Err(TheoryError::InvalidDegree(chord.degree));
    }
    if !(-1..=1).contains(&chord.root_alter) {
        return Err(TheoryError::InvalidRootAlter(chord.root_alter));
    }
    if let Some(sec) = chord.secondary {
        if !(1..=7).contains(&sec.target) {
            return Err(TheoryError::InvalidTarget(sec.target));
        }
        Ok(BuildContext {
            tonic: key.degree_pc(sec.target),
            tonic_letter: (key.tonic_letter() + sec.target - 1) % 7,
            mode: Mode::Major,
            degree: sec.kind.degree(),
        })
    } else {
        Ok(BuildContext {
            tonic: key.tonic,
            tonic_letter: key.tonic_letter(),
            mode: chord.borrowed_from.unwrap_or(key.mode),
            degree: chord.degree,
        })
    }
}

/// Semitones of scale index `idx` (0-based, may exceed 6) above the tonic.
fn offset(mode: Mode, idx: usize) -> i16 {
    mode.offsets()[idx % 7] as i16 + 12 * (idx / 7) as i16
}

/// Quality of the plain diatonic triad on a degree of a key.
pub fn diatonic_triad(key: &Key, degree: u8) -> TriadQuality {
    let idx0 = (degree.clamp(1, 7) - 1) as usize;
    let m = key.mode;
    let third = offset(m, idx0 + 2) - offset(m, idx0);
    let fifth = offset(m, idx0 + 4) - offset(m, idx0);
    TriadQuality::from_intervals(third, fifth)
}

/// Resolve a chord against a key.
pub fn build(key: &Key, chord: &Chord) -> Result<BuiltChord, TheoryError> {
    let ctx = context(key, chord)?;
    let m = ctx.mode;
    let idx0 = (ctx.degree - 1) as usize;
    let interval = |step: usize| offset(m, idx0 + step) - offset(m, idx0);
    let alt = &chord.alterations;

    let natural_third = interval(2);
    let mut fifth = interval(4);
    if alt.flat5 {
        fifth -= 1;
    }
    if alt.sharp5 {
        fifth += 1;
    }
    let triad = TriadQuality::from_intervals(natural_third, fifth);

    let mut tones = Vec::with_capacity(7);
    tones.push(Tone {
        role: ToneRole::Root,
        semis: 0,
        letter_steps: 0,
    });

    if !chord.omit3 {
        match chord.sus {
            Sus::None => tones.push(Tone {
                role: ToneRole::Third,
                semis: natural_third,
                letter_steps: 2,
            }),
            Sus::Sus2 => tones.push(Tone {
                role: ToneRole::Sus2,
                semis: interval(1),
                letter_steps: 1,
            }),
            Sus::Sus4 => tones.push(Tone {
                role: ToneRole::Sus4,
                semis: interval(3),
                letter_steps: 3,
            }),
        }
    }
    if !chord.omit5 {
        tones.push(Tone {
            role: ToneRole::Fifth,
            semis: fifth,
            letter_steps: 4,
        });
    }

    let mut seventh = None;
    if chord.size >= ChordSize::Seventh {
        let s = interval(6);
        seventh = Some(s);
        tones.push(Tone {
            role: ToneRole::Seventh,
            semis: s,
            letter_steps: 6,
        });
    }
    if chord.size >= ChordSize::Ninth || chord.adds.nine || alt.flat9 || alt.sharp9 {
        let mut s = interval(8);
        if alt.flat9 {
            s -= 1;
        }
        if alt.sharp9 {
            s += 1;
        }
        tones.push(Tone {
            role: ToneRole::Ninth,
            semis: s,
            letter_steps: 8,
        });
    }
    if chord.size >= ChordSize::Eleventh || chord.adds.eleven || alt.sharp11 {
        let mut s = interval(10);
        if alt.sharp11 {
            s += 1;
        }
        tones.push(Tone {
            role: ToneRole::Eleventh,
            semis: s,
            letter_steps: 10,
        });
    }
    if chord.size >= ChordSize::Thirteenth || chord.adds.thirteen || alt.flat13 {
        let mut s = interval(12);
        if alt.flat13 {
            s -= 1;
        }
        tones.push(Tone {
            role: ToneRole::Thirteenth,
            semis: s,
            letter_steps: 12,
        });
    }
    tones.sort_by_key(|t| t.semis);

    if chord.inversion == 3 && chord.size < ChordSize::Seventh {
        return Err(TheoryError::ThirdInversionNeedsSeventh);
    }
    if chord.inversion as usize >= tones.len() || chord.inversion > 3 {
        return Err(TheoryError::InvalidInversion {
            inversion: chord.inversion,
            notes: tones.len(),
        });
    }

    let root_pc =
        (ctx.tonic as i16 + offset(m, idx0) + chord.root_alter as i16).rem_euclid(12) as u8;
    let root_letter = (ctx.tonic_letter + idx0 as u8) % 7;

    Ok(BuiltChord {
        root_pc,
        root_letter,
        tones,
        inversion: chord.inversion,
        triad,
        seventh,
    })
}

const ROMAN: [&str; 7] = ["I", "II", "III", "IV", "V", "VI", "VII"];

fn numeral(degree: u8, upper: bool) -> String {
    let n = ROMAN[(degree.clamp(1, 7) - 1) as usize];
    if upper {
        n.to_string()
    } else {
        n.to_lowercase()
    }
}

fn quality_mark(triad: TriadQuality, seventh: Option<i16>) -> &'static str {
    match (triad, seventh) {
        (TriadQuality::Diminished, Some(10)) => "ø",
        (TriadQuality::Diminished, _) => "°",
        (TriadQuality::Augmented, _) => "+",
        _ => "",
    }
}

fn figure(chord: &Chord) -> &'static str {
    match (chord.size, chord.inversion) {
        (size, 0) => size.digits(),
        (ChordSize::Triad, 1) => "6",
        (ChordSize::Triad, _) => "64",
        (_, 1) => "65",
        (_, 2) => "43",
        (_, _) => "42",
    }
}

fn modifier_suffix(chord: &Chord, out: &mut String) {
    match chord.sus {
        Sus::None => {}
        Sus::Sus2 => out.push_str("sus2"),
        Sus::Sus4 => out.push_str("sus4"),
    }
    if chord.adds.nine && chord.size < ChordSize::Ninth {
        out.push_str("add9");
    }
    if chord.adds.eleven && chord.size < ChordSize::Eleventh {
        out.push_str("add11");
    }
    if chord.adds.thirteen && chord.size < ChordSize::Thirteenth {
        out.push_str("add13");
    }
    let a = &chord.alterations;
    for (on, s) in [
        (a.flat5, "♭5"),
        (a.sharp5, "♯5"),
        (a.flat9, "♭9"),
        (a.sharp9, "♯9"),
        (a.sharp11, "♯11"),
        (a.flat13, "♭13"),
    ] {
        if on {
            out.push_str(s);
        }
    }
    if chord.omit3 {
        out.push_str("no3");
    }
    if chord.omit5 {
        out.push_str("no5");
    }
}

/// Roman numeral label with figured bass, such as `V7/ii`, `I64`, or `♭VI`.
pub fn label(key: &Key, chord: &Chord) -> Result<String, TheoryError> {
    let built = build(key, chord)?;
    let mut out = String::new();

    if chord.secondary.is_none() {
        let expected = key.degree_pc(chord.degree) as i16;
        let mut diff = (built.root_pc as i16 - expected).rem_euclid(12);
        if diff > 6 {
            diff -= 12;
        }
        out.push_str(accidental_str(diff as i8));
    }

    let ctx_degree = chord
        .secondary
        .map(|s| s.kind.degree())
        .unwrap_or(chord.degree);
    out.push_str(&numeral(ctx_degree, built.triad.is_upper_case()));
    out.push_str(quality_mark(built.triad, built.seventh));
    out.push_str(figure(chord));
    if chord.inversion > 0 && chord.size > ChordSize::Seventh {
        // Inverted extended chords keep their size: I65(9).
        out.push('(');
        out.push_str(chord.size.digits());
        out.push(')');
    }
    modifier_suffix(chord, &mut out);

    if let Some(sec) = chord.secondary {
        let tq = diatonic_triad(key, sec.target);
        out.push('/');
        out.push_str(&numeral(sec.target, tq.is_upper_case()));
        if tq == TriadQuality::Diminished {
            out.push('°');
        }
    }
    Ok(out)
}

/// Chord symbol such as `Am7`, `F/A`, or `Csus4`.
pub fn symbol(key: &Key, chord: &Chord) -> Result<String, TheoryError> {
    let built = build(key, chord)?;
    let mut out = spell(built.root_letter, built.root_pc);

    let suspended = chord.sus != Sus::None || chord.omit3;
    let base: String = match built.seventh {
        None => {
            if suspended {
                String::new()
            } else {
                match built.triad {
                    TriadQuality::Major => "",
                    TriadQuality::Minor => "m",
                    TriadQuality::Diminished => "dim",
                    TriadQuality::Augmented => "+",
                    TriadQuality::Other => "",
                }
                .to_string()
            }
        }
        Some(sev) => {
            let seventh_str = if suspended {
                if sev == 11 { "maj7" } else { "7" }
            } else {
                match (built.triad, sev) {
                    (TriadQuality::Major, 11) => "maj7",
                    (TriadQuality::Major, _) => "7",
                    (TriadQuality::Minor, 11) => "m(maj7)",
                    (TriadQuality::Minor, _) => "m7",
                    (TriadQuality::Diminished, 9) => "dim7",
                    (TriadQuality::Diminished, _) => "m7♭5",
                    (TriadQuality::Augmented, 11) => "+maj7",
                    (TriadQuality::Augmented, _) => "+7",
                    (TriadQuality::Other, 11) => "maj7",
                    (TriadQuality::Other, _) => "7",
                }
            };
            let ext = chord.size.digits();
            seventh_str.replacen('7', ext, 1)
        }
    };
    out.push_str(&base);

    match chord.sus {
        Sus::None => {}
        Sus::Sus2 => out.push_str("sus2"),
        Sus::Sus4 => out.push_str("sus4"),
    }
    if chord.adds.nine && chord.size < ChordSize::Ninth {
        out.push_str("add9");
    }
    if chord.adds.eleven && chord.size < ChordSize::Eleventh {
        out.push_str("add11");
    }
    if chord.adds.thirteen && chord.size < ChordSize::Thirteenth {
        out.push_str("add13");
    }
    let a = &chord.alterations;
    let mut alts = Vec::new();
    // ♭5 and ♯5 are already implied by dim/aug qualities, so only list them otherwise.
    if a.flat5 && built.triad == TriadQuality::Other {
        alts.push("♭5");
    }
    if a.sharp5 && built.triad == TriadQuality::Other {
        alts.push("♯5");
    }
    for (on, s) in [
        (a.flat9, "♭9"),
        (a.sharp9, "♯9"),
        (a.sharp11, "♯11"),
        (a.flat13, "♭13"),
    ] {
        if on {
            alts.push(s);
        }
    }
    if chord.omit3 && chord.sus == Sus::None {
        alts.push("no3");
    }
    if chord.omit5 {
        alts.push("no5");
    }
    if !alts.is_empty() {
        out.push('(');
        out.push_str(&alts.join(","));
        out.push(')');
    }

    if chord.inversion > 0 {
        let names = built.spelled();
        out.push('/');
        out.push_str(&names[0]);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c_major() -> Key {
        Key::new(0, Mode::Major)
    }

    #[test]
    fn symbols() {
        let k = c_major();
        let mut vi7 = Chord::diatonic(6);
        vi7.size = ChordSize::Seventh;
        assert_eq!(symbol(&k, &vi7).unwrap(), "Am7");
        let mut iv6 = Chord::diatonic(4);
        iv6.inversion = 1;
        assert_eq!(symbol(&k, &iv6).unwrap(), "F/A");
        let mut i7 = Chord::diatonic(1);
        i7.size = ChordSize::Seventh;
        assert_eq!(symbol(&k, &i7).unwrap(), "Cmaj7");
        let mut vii7 = Chord::diatonic(7);
        vii7.size = ChordSize::Seventh;
        assert_eq!(symbol(&k, &vii7).unwrap(), "Bm7♭5");
        assert_eq!(label(&k, &vii7).unwrap(), "viiø7");
        let mut v9 = Chord::diatonic(5);
        v9.size = ChordSize::Ninth;
        assert_eq!(symbol(&k, &v9).unwrap(), "G9");
    }

    #[test]
    fn inversion_rules() {
        let k = c_major();
        let mut c = Chord::diatonic(1);
        c.inversion = 3;
        assert_eq!(build(&k, &c), Err(TheoryError::ThirdInversionNeedsSeventh));
        c.size = ChordSize::Seventh;
        assert_eq!(label(&k, &c).unwrap(), "I42");
        assert_eq!(build(&k, &c).unwrap().spelled(), ["B", "C", "E", "G"]);
    }

    #[test]
    fn cycle_inversion_respects_size() {
        let mut c = Chord::diatonic(1);
        c.inversion = 2;
        assert_eq!(c.cycle_inversion(), 0);
        c.size = ChordSize::Seventh;
        assert_eq!(c.cycle_inversion(), 3);
    }
}
