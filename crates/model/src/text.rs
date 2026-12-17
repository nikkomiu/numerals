//! A plain-text progression format, easy to read, write, and paste into chat or docs.
//!
//! ```text
//! # Comments start with a hash.
//! [Verse] key: C major, 4/4
//! I V vi IV
//! | ii:2 V:2 | I |
//!
//! [Chorus] key: A minor
//! i VI III VII:2 _:2
//! ```
//!
//! - `[Name]` starts a section. After it, `key: <tonic> <mode>` and a meter such as `3/4` may
//!   follow, separated by commas. Without a header, the whole text is one section in the
//!   default key and meter.
//! - Chords are written relative to the key, as in the chord finder (`V7/vi`, `bVII`, `I64`).
//! - Each chord lasts one bar unless it carries `:beats` (quarter notes, fractions allowed).
//! - `#` followed by a space starts a comment, so sharps such as `C#` and `#iv` still read.
//! - `_` is a rest. Bar lines `|` are only for reading; they do not change lengths.

use crate::song::{
    ChordEvent, Content, MAX_BARS, METERS, Section, SectionId, Song, TICKS_PER_QUARTER,
};
use numerals_theory::{Key, Mode, label, parse_chord};
use std::fmt::Write;
use thiserror::Error;

#[derive(Debug, Error, PartialEq)]
pub enum TextError {
    #[error("line {line}: {msg}")]
    Line { line: usize, msg: String },
    #[error("no chords found")]
    Empty,
}

/// One section read from text, before it is added to a song.
#[derive(Debug, Clone, PartialEq)]
pub struct TextSection {
    pub name: String,
    pub key: Key,
    pub beats_per_bar: u8,
    /// (content, length in ticks), in order.
    pub items: Vec<(Content, u32)>,
}

impl TextSection {
    /// Build a song section with this content.
    pub fn to_section(&self, id: SectionId) -> Section {
        let mut s = Section::new(id, self.name.clone());
        s.key = self.key;
        s.beats_per_bar = self.beats_per_bar;
        let mut t = 0;
        for &(content, len) in &self.items {
            s.chords.push(ChordEvent {
                start_tick: t,
                length_ticks: len,
                content,
            });
            t += len;
        }
        let tpb = s.ticks_per_bar();
        s.bars = t.div_ceil(tpb).clamp(1, MAX_BARS);
        s.sanitize();
        s
    }
}

/// Parse a key such as `C major`, `F# minor`, `Eb dorian`, or `A harmonic minor`.
pub fn parse_key(text: &str) -> Option<Key> {
    let text = text.trim();
    let (tonic, mode) = text
        .split_once(char::is_whitespace)
        .unwrap_or((text, "major"));
    let tonic = tonic.replace('♯', "#").replace('♭', "b");
    let mut chars = tonic.chars();
    let letter = chars.next()?.to_ascii_uppercase();
    let base: i16 = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let mut pc = base;
    for c in chars {
        match c {
            '#' => pc += 1,
            'b' => pc -= 1,
            _ => return None,
        }
    }
    let wanted: String = mode
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let mode = Mode::ALL
        .into_iter()
        .find(|m| m.name().to_lowercase() == wanted || m.suffix() == wanted)?;
    Some(Key::new(pc.rem_euclid(12) as u8, mode))
}

/// Read text into sections. `default_key` and `default_meter` apply where a section does not
/// say.
pub fn parse_text(
    text: &str,
    default_key: Key,
    default_meter: u8,
) -> Result<Vec<TextSection>, TextError> {
    let mut out: Vec<TextSection> = Vec::new();
    let mut cur = TextSection {
        name: String::new(),
        key: default_key,
        beats_per_bar: default_meter,
        items: Vec::new(),
    };
    let mut started = false;
    for (n, raw) in text.lines().enumerate() {
        let line_no = n + 1;
        let err = |msg: String| TextError::Line { line: line_no, msg };
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix('[') {
            let (name, attrs) = rest
                .split_once(']')
                .ok_or_else(|| err("missing ] after the section name".into()))?;
            if started || !cur.items.is_empty() {
                out.push(cur.clone());
            }
            started = true;
            cur = TextSection {
                name: name.trim().to_string(),
                key: cur.key,
                beats_per_bar: cur.beats_per_bar,
                items: Vec::new(),
            };
            for attr in attrs.split(',').map(str::trim).filter(|a| !a.is_empty()) {
                if let Some(k) = attr.strip_prefix("key:") {
                    cur.key =
                        parse_key(k).ok_or_else(|| err(format!("unknown key \"{}\"", k.trim())))?;
                } else if let Some((num, den)) = attr.split_once('/') {
                    let num: u8 = num
                        .trim()
                        .parse()
                        .map_err(|_| err(format!("bad meter \"{attr}\"")))?;
                    if den.trim() != "4" || !METERS.contains(&num) {
                        return Err(err(format!(
                            "meter must be one of 2,3,4,5,6,9,12 over 4, not \"{attr}\""
                        )));
                    }
                    cur.beats_per_bar = num;
                } else {
                    return Err(err(format!("unknown section setting \"{attr}\"")));
                }
            }
            continue;
        }
        let bar = cur.beats_per_bar as u32 * TICKS_PER_QUARTER;
        for tok in line.split(|c: char| c.is_whitespace() || c == '|' || c == ',') {
            if tok.is_empty() {
                continue;
            }
            let (name, len) = match tok.rsplit_once(':') {
                Some((name, beats)) => {
                    let b: f64 = beats
                        .parse()
                        .map_err(|_| err(format!("bad length in \"{tok}\"")))?;
                    let ticks = (b * TICKS_PER_QUARTER as f64).round();
                    if !(1.0..=(bar as f64 * MAX_BARS as f64)).contains(&ticks) {
                        return Err(err(format!("length out of range in \"{tok}\"")));
                    }
                    (name, ticks as u32)
                }
                None => (tok, bar),
            };
            let content = if name == "_" {
                Content::Rest
            } else {
                Content::Chord(
                    parse_chord(&cur.key, name).map_err(|e| err(format!("\"{name}\": {e}")))?,
                )
            };
            cur.items.push((content, len));
        }
    }
    if started || !cur.items.is_empty() {
        out.push(cur);
    }
    out.retain(|s| !s.items.is_empty());
    if out.is_empty() {
        return Err(TextError::Empty);
    }
    Ok(out)
}

/// Add parsed sections after the active one, named uniquely, and make the first one active.
pub fn add_sections(song: &mut Song, sections: &[TextSection]) -> Vec<SectionId> {
    let at = song.active_index() + 1;
    let ids: Vec<SectionId> = sections
        .iter()
        .enumerate()
        .map(|(i, t)| insert_section_at(song, at + i, t.to_section(SectionId(0))))
        .collect();
    if let Some(first) = ids.first() {
        song.active_section = *first;
    }
    ids
}

/// Add a section after the active one with a fresh id and a unique name, and make it active.
pub fn insert_section(song: &mut Song, section: Section) -> SectionId {
    let at = song.active_index() + 1;
    let id = insert_section_at(song, at, section);
    song.active_section = id;
    id
}

fn insert_section_at(song: &mut Song, at: usize, mut s: Section) -> SectionId {
    let id = SectionId(song.next_section_id);
    song.next_section_id += 1;
    s.id = id;
    if s.name.is_empty() || song.sections.iter().any(|x| x.name == s.name) {
        s.name = unique_name(
            song,
            if s.name.is_empty() {
                "Imported"
            } else {
                &s.name
            },
        );
    }
    song.sections.insert(at.min(song.sections.len()), s);
    id
}

/// Cut a comment: `#` at the start of the line or after a space, followed by a space or the
/// end of the line.
fn strip_comment(line: &str) -> &str {
    let b = line.as_bytes();
    for (i, &c) in b.iter().enumerate() {
        if c == b'#'
            && (i == 0 || b[i - 1].is_ascii_whitespace())
            && b.get(i + 1).is_none_or(|n| n.is_ascii_whitespace())
        {
            return &line[..i];
        }
    }
    line
}

fn unique_name(song: &Song, base: &str) -> String {
    (1..)
        .map(|i| {
            if i == 1 {
                base.to_string()
            } else {
                format!("{base} {i}")
            }
        })
        .find(|n| !song.sections.iter().any(|s| &s.name == n))
        .unwrap_or_else(|| base.to_string())
}

/// Write sections as text.
pub fn to_text(song: &Song, sections: &[usize]) -> String {
    let mut out = String::from("# Numerals progression\n");
    // Comments, so the text still reads back.
    for (name, value) in song.info.lines() {
        for (i, line) in value.lines().enumerate() {
            let _ = match i {
                0 => writeln!(out, "# {name}: {line}"),
                _ => writeln!(out, "#   {line}"),
            };
        }
    }
    for &i in sections {
        let Some(s) = song.sections.get(i) else {
            continue;
        };
        let bar = s.ticks_per_bar();
        let _ = writeln!(
            out,
            "\n[{}] key: {}, {}/4",
            s.name.replace(['[', ']'], ""),
            s.key.name(),
            s.beats_per_bar
        );
        let mut line = String::new();
        let mut t = 0u32;
        let mut bar_start = 0u32;
        let push = |tok: String, line: &mut String| {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(&tok);
        };
        for e in &s.chords {
            if e.start_tick > t {
                push(len_token("_", e.start_tick - t, bar), &mut line);
            }
            let name = match e.content {
                Content::Rest => "_".to_string(),
                Content::Chord(c) => label(&s.key, &c).unwrap_or_else(|_| "?".into()),
            };
            push(len_token(&name, e.length_ticks, bar), &mut line);
            t = e.end_tick();
            // Break lines every four bars for readability.
            if t - bar_start >= bar * 4 {
                let _ = writeln!(out, "{line}");
                line.clear();
                bar_start = t;
            }
        }
        if !line.is_empty() {
            let _ = writeln!(out, "{line}");
        }
    }
    out
}

fn len_token(name: &str, ticks: u32, bar: u32) -> String {
    if ticks == bar {
        name.to_string()
    } else {
        let beats = ticks as f64 / TICKS_PER_QUARTER as f64;
        let b = format!("{beats:.3}");
        let b = b.trim_end_matches('0').trim_end_matches('.');
        format!("{name}:{b}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use numerals_theory::{build, palette};

    #[test]
    fn details_are_comments_that_read_back() {
        let mut song = Song::default();
        song.info.title = "Lift".into();
        song.info.subtitle = "Two\nlines".into();
        let t = to_text(&song, &[0]);
        assert!(t.contains("# Title: Lift\n# Subtitle: Two\n#   lines\n"));
        assert_eq!(
            parse_text(&t, Key::default(), 4).map(|s| s.len()),
            Err(TextError::Empty)
        );
    }

    #[test]
    fn keys() {
        assert_eq!(parse_key("C major"), Some(Key::new(0, Mode::Major)));
        assert_eq!(parse_key("f# minor"), Some(Key::new(6, Mode::Minor)));
        assert_eq!(parse_key("E♭ Dorian"), Some(Key::new(3, Mode::Dorian)));
        assert_eq!(
            parse_key("A harmonic minor"),
            Some(Key::new(9, Mode::HarmonicMinor))
        );
        assert_eq!(parse_key("G"), Some(Key::new(7, Mode::Major)));
        assert_eq!(parse_key("H major"), None);
    }

    #[test]
    fn parses_sections_lengths_and_rests() {
        let text = "# demo\n[Verse] key: C major, 4/4\nI V vi IV\n| ii:2 V:2 | I |\n\n[Chorus] key: A minor, 3/4\ni VI:1.5 _:1.5\n";
        let s = parse_text(text, Key::default(), 4).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].name, "Verse");
        assert_eq!(s[0].items.len(), 7);
        assert_eq!(s[0].items[4].1, 1920);
        assert_eq!(s[0].items[6].1, 3840);
        assert_eq!(s[1].key, Key::new(9, Mode::Minor));
        assert_eq!(s[1].beats_per_bar, 3);
        assert_eq!(s[1].items[0].1, 2880);
        assert_eq!(s[1].items[2], (Content::Rest, 1440));
        let sec = s[1].to_section(SectionId(9));
        assert_eq!(sec.bars, 2);
    }

    #[test]
    fn sharps_are_not_comments() {
        let s = parse_text(
            "[B] key: C# minor # the bridge\n#iv i VI # end",
            Key::default(),
            4,
        )
        .unwrap();
        assert_eq!(s[0].key, Key::new(1, Mode::Minor));
        assert_eq!(s[0].items.len(), 3);
        assert_eq!(strip_comment("# all"), "");
        assert_eq!(strip_comment("I #"), "I ");
    }

    #[test]
    fn headerless_text_uses_defaults() {
        let s = parse_text("I IV V", Key::new(2, Mode::Major), 3).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].key, Key::new(2, Mode::Major));
        assert_eq!(s[0].items[0].1, 2880);
    }

    #[test]
    fn errors_name_the_line() {
        let e = parse_text("[A]\nI V\nI Q", Key::default(), 4).unwrap_err();
        assert!(matches!(e, TextError::Line { line: 3, .. }), "{e:?}");
        assert_eq!(
            parse_text("# nothing", Key::default(), 4),
            Err(TextError::Empty)
        );
        assert!(parse_text("[A] 7/8\nI", Key::default(), 4).is_err());
    }

    /// Every popular chord, in every mode, written and read back sounds the same.
    #[test]
    fn round_trip_keeps_the_sound() {
        for mode in Mode::ALL {
            let key = Key::new(4, mode);
            let mut song = Song::default();
            let s = song.active_mut();
            s.key = key;
            s.bars = 64;
            let mut t = 0;
            for p in palette::popular(mode) {
                let c = parse_chord(&key, p).unwrap();
                s.chords.push(ChordEvent {
                    start_tick: t,
                    length_ticks: 960,
                    content: Content::Chord(c),
                });
                t += 960;
            }
            let text = to_text(&song, &[0]);
            let back = parse_text(&text, Key::default(), 4)
                .unwrap_or_else(|e| panic!("{mode:?}: {e}\n{text}"));
            let orig = &song.sections[0].chords;
            assert_eq!(back[0].items.len(), orig.len(), "{mode:?}");
            for (e, (c, len)) in orig.iter().zip(&back[0].items) {
                assert_eq!(*len, e.length_ticks);
                let (Content::Chord(a), Content::Chord(b)) = (e.content, *c) else {
                    panic!()
                };
                let mut pa = build(&key, &a).unwrap().pitch_classes();
                let mut pb = build(&back[0].key, &b).unwrap().pitch_classes();
                pa.sort();
                pb.sort();
                assert_eq!(pa, pb, "{mode:?} {}", label(&key, &a).unwrap());
            }
        }
    }

    #[test]
    fn add_sections_names_uniquely() {
        let mut song = Song::default();
        let parsed = parse_text("[A]\nI", Key::default(), 4).unwrap();
        add_sections(&mut song, &parsed);
        assert_eq!(song.sections.len(), 2);
        assert_eq!(song.sections[1].name, "A 2");
        assert_eq!(song.active_section, song.sections[1].id);
    }
}
