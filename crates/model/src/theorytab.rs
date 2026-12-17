//! Import from the JSON that Theory Tab puts on the clipboard when you copy a selection.
//!
//! Only the classic top-level `notes`, `chords` and `keys` arrays are read; any other fields
//! (such as a `modern` copy of the same data) are ignored. Beats are 1-based quarter notes.
//!
//! ```json
//! {"notes":[{"beat":1,"duration":1,"sd":"5","octave":0,"isRest":false}],
//!  "chords":[{"beat":1,"duration":4,"root":1,"type":5,"inversion":0,"applied":0,
//!             "adds":[],"omits":[],"alterations":[],"suspensions":[],"borrowed":"",
//!             "isRest":false}],
//!  "keys":[{"beat":1,"scale":"major","tonic":"C"}]}
//! ```
//!
//! Notes and chords are positioned relative to the first beat of the clip, so pasting puts the
//! clip's start at the cursor.

use crate::edit;
use crate::song::{
    ChordEvent, Content, MAX_STEP, MIN_STEP, MelodyNote, Section, TICKS_PER_QUARTER,
};
use crate::text::parse_key;
use numerals_theory::{Chord, ChordSize, Key, Mode, Secondary, SecondaryKind, Sus};
use serde_json::Value;
use thiserror::Error;

/// Velocity given to imported notes, which carry none.
pub const IMPORT_VELOCITY: u8 = 96;

#[derive(Debug, Error, PartialEq)]
pub enum ImportError {
    #[error("not valid JSON: {0}")]
    Json(String),
    #[error("not Theory Tab data (no notes or chords)")]
    NotTheoryTab,
    #[error("the clip is empty")]
    Empty,
}

/// A parsed clip, positioned from tick 0.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Import {
    /// The clip's first key, if it carries one that can be read.
    pub key: Option<Key>,
    pub chords: Vec<ChordEvent>,
    pub notes: Vec<MelodyNote>,
    /// Ticks from the start of the clip to the end of its last event.
    pub len_ticks: u32,
}

/// Cheap check on clipboard text before trying to parse it.
pub fn looks_like(text: &str) -> bool {
    let t = text.trim_start();
    t.starts_with('{') && (t.contains("\"notes\"") || t.contains("\"chords\""))
}

fn ticks(beats: f64) -> u32 {
    (beats * TICKS_PER_QUARTER as f64).round().max(0.0) as u32
}

fn num(v: &Value, field: &str) -> Option<f64> {
    v.get(field)?.as_f64()
}

fn list<'a>(v: &'a Value, field: &str) -> &'a [Value] {
    v.get(field)
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
}

/// Tokens of an array whose items may be numbers or strings, lowercased.
fn tokens(v: &Value, field: &str) -> Vec<String> {
    list(v, field)
        .iter()
        .map(|x| match x {
            Value::String(s) => s.to_lowercase(),
            other => other.to_string(),
        })
        .collect()
}

/// A scale degree with an optional `b`/`#` prefix: `"5"`, `"b3"`, `"#4"`.
fn parse_sd(sd: &str) -> Option<(u8, i8)> {
    let sd = sd.trim();
    let (alter, rest) = if let Some(r) = sd.strip_prefix(['b', '♭']) {
        (-1, r)
    } else if let Some(r) = sd.strip_prefix(['#', '♯']) {
        (1, r)
    } else {
        (0, sd)
    };
    let d: u8 = rest.parse().ok()?;
    (1..=7).contains(&d).then_some((d, alter))
}

fn mode_named(name: &str) -> Option<Mode> {
    let want = name.trim().to_lowercase();
    Mode::ALL
        .into_iter()
        .find(|m| m.name().to_lowercase() == want)
}

fn parse_chord(v: &Value, key_mode: Option<Mode>) -> Option<Chord> {
    let root = num(v, "root")? as i64;
    let mut c = Chord::diatonic(root.clamp(1, 7) as u8);
    c.size = match num(v, "type").map(|t| t as i64) {
        Some(7) => ChordSize::Seventh,
        Some(9) => ChordSize::Ninth,
        Some(11) => ChordSize::Eleventh,
        Some(13) => ChordSize::Thirteenth,
        _ => ChordSize::Triad,
    };
    let applied = num(v, "applied").unwrap_or(0.0) as i64;
    if (1..=7).contains(&applied) {
        let kind = match c.degree {
            4 => SecondaryKind::IV,
            7 => SecondaryKind::VIIDim,
            _ => SecondaryKind::V,
        };
        let target = applied as u8;
        c.secondary = Some(Secondary { kind, target });
        // As in the text format: the degree whose letter matches the chord's root.
        c.degree = (target - 1 + kind.degree() - 1) % 7 + 1;
    } else if let Some(m) = v
        .get("borrowed")
        .and_then(Value::as_str)
        .and_then(mode_named)
        && Some(m) != key_mode
    {
        c.borrowed_from = Some(m);
    }
    for s in tokens(v, "suspensions") {
        c.sus = match s.trim_start_matches("sus") {
            "2" => Sus::Sus2,
            "4" => Sus::Sus4,
            _ => c.sus,
        };
    }
    for o in tokens(v, "omits") {
        match o.as_str() {
            "3" => c.omit3 = true,
            "5" => c.omit5 = true,
            _ => {}
        }
    }
    for a in tokens(v, "adds") {
        match a.as_str() {
            "9" => c.adds.nine = true,
            "11" => c.adds.eleven = true,
            "13" => c.adds.thirteen = true,
            _ => {}
        }
    }
    for a in tokens(v, "alterations") {
        match a.replace('♭', "b").replace('♯', "#").as_str() {
            "b5" => c.alterations.flat5 = true,
            "#5" => c.alterations.sharp5 = true,
            "b9" => c.alterations.flat9 = true,
            "#9" => c.alterations.sharp9 = true,
            "#11" => c.alterations.sharp11 = true,
            "b13" => c.alterations.flat13 = true,
            _ => {}
        }
    }
    c.inversion = (num(v, "inversion").unwrap_or(0.0).max(0.0) as u8).min(c.max_inversion());
    Some(c)
}

/// Read a clip. Events that cannot be read are skipped.
pub fn parse(text: &str) -> Result<Import, ImportError> {
    let root: Value = serde_json::from_str(text).map_err(|e| ImportError::Json(e.to_string()))?;
    let (notes, chords) = (list(&root, "notes"), list(&root, "chords"));
    if root.get("notes").is_none() && root.get("chords").is_none() {
        return Err(ImportError::NotTheoryTab);
    }
    let key = list(&root, "keys").first().and_then(|k| {
        let tonic = k.get("tonic")?.as_str()?;
        let scale = k.get("scale").and_then(Value::as_str).unwrap_or("major");
        parse_key(&format!("{tonic} {scale}"))
    });

    // The clip starts at its earliest event, so a copy that begins mid-song pastes at the cursor.
    let first = notes
        .iter()
        .chain(chords)
        .filter_map(|e| num(e, "beat"))
        .fold(f64::INFINITY, f64::min);
    if !first.is_finite() {
        return Err(ImportError::Empty);
    }
    let at = |beat: f64| ticks(beat - first);

    let mut imp = Import {
        key,
        ..Import::default()
    };
    for c in chords {
        let (Some(beat), Some(dur)) = (num(c, "beat"), num(c, "duration")) else {
            continue;
        };
        let length_ticks = ticks(dur);
        if length_ticks == 0 {
            continue;
        }
        let rest = c.get("isRest").and_then(Value::as_bool).unwrap_or(false);
        let content = if rest {
            Content::Rest
        } else {
            match parse_chord(c, key.map(|k| k.mode)) {
                Some(ch) => Content::Chord(ch),
                None => continue,
            }
        };
        imp.chords.push(ChordEvent {
            start_tick: at(beat),
            length_ticks,
            content,
        });
    }
    imp.chords.sort_by_key(|e| e.start_tick);
    // Chords never overlap in a section: trim each to the start of the next.
    for i in 1..imp.chords.len() {
        let next = imp.chords[i].start_tick;
        let prev = &mut imp.chords[i - 1];
        if prev.end_tick() > next {
            prev.length_ticks = next.saturating_sub(prev.start_tick);
        }
    }
    imp.chords.retain(|e| e.length_ticks > 0);

    for n in notes {
        if n.get("isRest").and_then(Value::as_bool).unwrap_or(false) {
            continue;
        }
        let (Some(beat), Some(dur)) = (num(n, "beat"), num(n, "duration")) else {
            continue;
        };
        let Some((degree, alter)) = n.get("sd").and_then(Value::as_str).and_then(parse_sd) else {
            continue;
        };
        let length_ticks = ticks(dur);
        let octave = num(n, "octave").unwrap_or(0.0) as i16;
        let step = (degree as i16 - 1) + 7 * octave;
        if length_ticks == 0 || !(MIN_STEP..=MAX_STEP).contains(&step) {
            continue;
        }
        imp.notes.push(MelodyNote {
            start_tick: at(beat),
            length_ticks,
            step,
            alter,
            velocity: IMPORT_VELOCITY,
        });
    }
    imp.notes.sort_by_key(|n| (n.start_tick, n.step));

    imp.len_ticks = imp
        .chords
        .iter()
        .map(ChordEvent::end_tick)
        .chain(imp.notes.iter().map(MelodyNote::end_tick))
        .max()
        .unwrap_or(0);
    if imp.len_ticks == 0 {
        return Err(ImportError::Empty);
    }
    Ok(imp)
}

/// Write a clip into a section with its start at `at`, growing the section if needed. Chords
/// overwrite what they cover; melody notes are added. If the section was empty, it takes the
/// clip's key. Returns the end tick of the clip.
pub fn apply(section: &mut Section, at: u32, imp: &Import) -> u32 {
    if section.chords.is_empty()
        && section.melody.is_empty()
        && let Some(k) = imp.key
    {
        section.key = k;
    }
    let end = edit::ensure_len(section, at + imp.len_ticks);
    if !imp.chords.is_empty() {
        let chord_end = imp
            .chords
            .iter()
            .map(ChordEvent::end_tick)
            .max()
            .unwrap_or(0);
        edit::paste(section, at, &imp.chords, chord_end);
    }
    for n in &imp.notes {
        let start = at + n.start_tick;
        if start >= end {
            continue;
        }
        section.add_note(MelodyNote {
            start_tick: start,
            length_ticks: n.length_ticks.min(end - start),
            ..*n
        });
    }
    end
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::SectionId;
    use numerals_theory::label;

    const CLIP: &str = r#"{
        "notes":[
            {"beat":2,"duration":1,"sd":"1","octave":0,"isRest":false},
            {"beat":3,"duration":0.5,"sd":"b3","octave":-1,"isRest":false},
            {"beat":3.5,"duration":0.5,"sd":"5","octave":1,"isRest":true}
        ],
        "chords":[
            {"beat":2,"duration":2,"root":1,"type":5,"inversion":0,"applied":0,
             "adds":[],"omits":[],"alterations":[],"suspensions":[],"borrowed":"","isRest":false},
            {"beat":4,"duration":4,"root":5,"type":7,"inversion":1,"applied":6,
             "adds":[],"omits":[],"alterations":[],"suspensions":[],"borrowed":"","isRest":false},
            {"beat":8,"duration":1,"root":1,"type":5,"inversion":0,"applied":0,
             "adds":[],"omits":[],"alterations":[],"suspensions":[],"borrowed":"","isRest":true}
        ],
        "keys":[{"beat":1,"scale":"minor","tonic":"A"}],
        "extra":{"ignored":true}
    }"#;

    #[test]
    fn parses_clip() {
        let imp = parse(CLIP).unwrap();
        let key = imp.key.unwrap();
        assert_eq!(key, Key::new(9, Mode::Minor));
        // Positions are relative to the first event (beat 2).
        assert_eq!(imp.chords.len(), 3);
        assert_eq!(imp.chords[0].start_tick, 0);
        assert_eq!(imp.chords[1].start_tick, 2 * TICKS_PER_QUARTER);
        assert_eq!(imp.chords[2].content, Content::Rest);
        let Content::Chord(c) = imp.chords[1].content else {
            panic!("expected chord")
        };
        assert_eq!(label(&key, &c).unwrap(), "V65/VI");
        // The rest note is skipped; b3 an octave down is step -5 lowered.
        assert_eq!(imp.notes.len(), 2);
        assert_eq!((imp.notes[0].step, imp.notes[0].alter), (0, 0));
        assert_eq!((imp.notes[1].step, imp.notes[1].alter), (-5, -1));
        assert_eq!(imp.len_ticks, 7 * TICKS_PER_QUARTER);
    }

    #[test]
    fn borrowed_and_extensions() {
        let json = r#"{"chords":[{"beat":1,"duration":4,"root":4,"type":9,"inversion":0,
            "applied":0,"adds":[11],"omits":[5],"alterations":["b9"],"suspensions":["4"],
            "borrowed":"major","isRest":false}],
            "keys":[{"beat":1,"scale":"minor","tonic":"C"}]}"#;
        let imp = parse(json).unwrap();
        let Content::Chord(c) = imp.chords[0].content else {
            panic!()
        };
        assert_eq!(c.size, ChordSize::Ninth);
        assert_eq!(c.borrowed_from, Some(Mode::Major));
        assert_eq!(c.sus, Sus::Sus4);
        assert!(c.omit5 && c.adds.eleven && c.alterations.flat9);
    }

    #[test]
    fn rejects_other_text() {
        assert!(matches!(parse("not json"), Err(ImportError::Json(_))));
        assert_eq!(parse(r#"{"x":1}"#), Err(ImportError::NotTheoryTab));
        assert_eq!(
            parse(r#"{"notes":[],"chords":[]}"#),
            Err(ImportError::Empty)
        );
        assert!(looks_like(CLIP));
        assert!(!looks_like("I V vi IV"));
    }

    #[test]
    fn applies_at_cursor() {
        let imp = parse(CLIP).unwrap();
        let mut s = Section::new(SectionId(1), "A");
        let at = 4 * TICKS_PER_QUARTER;
        let end = apply(&mut s, at, &imp);
        assert_eq!(end, at + imp.len_ticks);
        // An empty section takes the clip's key.
        assert_eq!(s.key, Key::new(9, Mode::Minor));
        assert_eq!(s.chords[0].start_tick, at);
        assert_eq!(s.melody[0].start_tick, at);
        assert!(s.len_ticks() >= end);

        // A section with content keeps its key.
        let mut t = Section::new(SectionId(2), "B");
        t.key = Key::new(0, Mode::Major);
        t.chords.push(ChordEvent {
            start_tick: 0,
            length_ticks: TICKS_PER_QUARTER,
            content: Content::Rest,
        });
        apply(&mut t, 0, &imp);
        assert_eq!(t.key, Key::new(0, Mode::Major));
    }
}
