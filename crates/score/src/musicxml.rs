//! MusicXML 4.0 (partwise) export of a [`Piece`]: a melody part, a piano part on two staves,
//! and a guitar part on a staff, a tab staff, or both, with chord symbols on the first part.

use crate::piece::{Clef, Event, Piece, Pitch, key_signature};
use numerals_model::TICKS_PER_QUARTER;
use numerals_theory::guitar::STANDARD;
use numerals_theory::scale::LETTERS;
use numerals_theory::{Mode, TriadQuality, build};
use std::fmt::Write as _;

/// Ticks per MusicXML division: sixteenths are the shortest value.
const DIV_TICKS: u32 = TICKS_PER_QUARTER / 4;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn note_type(dur: u32) -> (&'static str, bool) {
    let q = TICKS_PER_QUARTER;
    match dur {
        d if d >= 4 * q => ("whole", false),
        d if d >= 3 * q => ("half", true),
        d if d >= 2 * q => ("half", false),
        d if d >= 3 * q / 2 => ("quarter", true),
        d if d >= q => ("quarter", false),
        d if d >= 3 * q / 4 => ("eighth", true),
        d if d >= q / 2 => ("eighth", false),
        _ => ("16th", false),
    }
}

/// A part: its name and the staves (indices into the piece's staves) it is made of.
struct Part {
    name: &'static str,
    staves: Vec<usize>,
}

fn parts(piece: &Piece) -> Vec<Part> {
    let mut out: Vec<Part> = Vec::new();
    let mut k = 0;
    while k < piece.staves.len() {
        let st = &piece.staves[k];
        if st.brace_next && k + 1 < piece.staves.len() {
            out.push(Part {
                name: st.name,
                staves: vec![k, k + 1],
            });
            k += 2;
        } else {
            out.push(Part {
                name: if st.name.is_empty() {
                    "Guitar"
                } else {
                    st.name
                },
                staves: vec![k],
            });
            k += 1;
        }
    }
    out
}

fn clef_xml(c: Clef, number: usize) -> String {
    let n = format!(" number=\"{number}\"");
    match c {
        Clef::Treble => format!("<clef{n}><sign>G</sign><line>2</line></clef>"),
        Clef::Bass => format!("<clef{n}><sign>F</sign><line>4</line></clef>"),
        Clef::Treble8vb => format!(
            "<clef{n}><sign>G</sign><line>2</line><clef-octave-change>-1</clef-octave-change></clef>"
        ),
        Clef::Tab => format!("<clef{n}><sign>TAB</sign><line>5</line></clef>"),
    }
}

fn pitch_xml(p: &Pitch) -> String {
    let alter = if p.alter != 0 {
        format!("<alter>{}</alter>", p.alter)
    } else {
        String::new()
    };
    format!(
        "<pitch><step>{}</step>{alter}<octave>{}</octave></pitch>",
        LETTERS[p.letter as usize], p.octave
    )
}

fn harmony_xml(mark: &crate::piece::ChordMark) -> Option<String> {
    let (key, chord) = mark.chord?;
    let b = build(&key, &chord).ok()?;
    let root = Pitch::with_letter(60 + b.root_pc as i16, b.root_letter);
    let seventh = b.seventh;
    let has = |semis: i16| b.tones.iter().any(|t| t.semis == semis);
    let kind = if chord.sus != numerals_theory::Sus::None {
        if has(2) {
            "suspended-second"
        } else {
            "suspended-fourth"
        }
    } else {
        match (b.triad, seventh) {
            (TriadQuality::Major, None) => "major",
            (TriadQuality::Major, Some(11)) => "major-seventh",
            (TriadQuality::Major, Some(_)) => "dominant",
            (TriadQuality::Minor, None) => "minor",
            (TriadQuality::Minor, Some(11)) => "major-minor",
            (TriadQuality::Minor, Some(_)) => "minor-seventh",
            (TriadQuality::Diminished, None) => "diminished",
            (TriadQuality::Diminished, Some(9)) => "diminished-seventh",
            (TriadQuality::Diminished, Some(_)) => "half-diminished",
            (TriadQuality::Augmented, None) => "augmented",
            (TriadQuality::Augmented, Some(_)) => "augmented-seventh",
            (TriadQuality::Other, _) => "other",
        }
    };
    let root_name: String = numerals_theory::scale::spell(b.root_letter, b.root_pc);
    let text = mark
        .symbol
        .strip_prefix(&root_name)
        .unwrap_or("")
        .to_string();
    let alter = |a: i8| {
        if a != 0 {
            format!("<root-alter>{a}</root-alter>")
        } else {
            String::new()
        }
    };
    let mut s = format!(
        "<harmony><root><root-step>{}</root-step>{}</root><kind text=\"{}\">{kind}</kind>",
        LETTERS[root.letter as usize],
        alter(root.alter),
        esc(&text)
    );
    if b.inversion > 0
        && let Some(&(semis, steps)) = b.voiced().first()
    {
        let bass = Pitch::with_letter(
            60 + (b.root_pc as i16 + semis).rem_euclid(12),
            (b.root_letter + steps) % 7,
        );
        let ba = if bass.alter != 0 {
            format!("<bass-alter>{}</bass-alter>", bass.alter)
        } else {
            String::new()
        };
        let _ = write!(
            s,
            "<bass><bass-step>{}</bass-step>{ba}</bass>",
            LETTERS[bass.letter as usize]
        );
    }
    s.push_str("</harmony>");
    Some(s)
}

fn event_xml(
    out: &mut String,
    e: &Event,
    staff: usize,
    clef: Clef,
    tied_in: bool,
    key: &numerals_theory::Key,
) {
    let dur = e.dur / DIV_TICKS;
    let (ty, dot) = note_type(e.dur);
    let dot = if dot { "<dot/>" } else { "" };
    let staff_xml = format!("<staff>{staff}</staff>");
    if e.is_rest() {
        let _ = write!(
            out,
            "<note><rest/><duration>{dur}</duration><type>{ty}</type>{dot}{staff_xml}</note>"
        );
        return;
    }
    let mut ties = String::new();
    let mut tied = String::new();
    if tied_in {
        ties.push_str("<tie type=\"stop\"/>");
        tied.push_str("<tied type=\"stop\"/>");
    }
    if e.tie {
        ties.push_str("<tie type=\"start\"/>");
        tied.push_str("<tied type=\"start\"/>");
    }
    if clef == Clef::Tab {
        for (i, &(string, fret)) in e.tab.iter().enumerate() {
            let chord = if i > 0 { "<chord/>" } else { "" };
            let p = Pitch::in_key((STANDARD[string as usize] + fret) as i16, key);
            let _ = write!(
                out,
                "<note>{chord}{}<duration>{dur}</duration>{ties}<type>{ty}</type>{dot}{staff_xml}<notations>{tied}<technical><string>{}</string><fret>{fret}</fret></technical></notations></note>",
                pitch_xml(&p),
                6 - string
            );
        }
        return;
    }
    for (i, p) in e.notes.iter().enumerate() {
        let chord = if i > 0 { "<chord/>" } else { "" };
        let notations = if tied.is_empty() {
            String::new()
        } else {
            format!("<notations>{tied}</notations>")
        };
        let _ = write!(
            out,
            "<note>{chord}{}<duration>{dur}</duration>{ties}<type>{ty}</type>{dot}{staff_xml}{notations}</note>",
            pitch_xml(p)
        );
    }
}

pub fn write(piece: &Piece) -> String {
    let parts = parts(piece);
    let mut out = String::new();
    out.push_str(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>\n<!DOCTYPE score-partwise PUBLIC \"-//Recordare//DTD MusicXML 4.0 Partwise//EN\" \"http://www.musicxml.org/dtds/partwise.dtd\">\n<score-partwise version=\"4.0\">\n",
    );
    if !piece.title.is_empty() {
        let _ = writeln!(
            out,
            "<work><work-title>{}</work-title></work>",
            esc(&piece.title)
        );
    }
    let info = &piece.info;
    out.push_str("<identification>");
    for (kind, name) in [("composer", &info.author), ("arranger", &info.arranger)] {
        if !name.trim().is_empty() {
            let _ = write!(
                out,
                "<creator type=\"{kind}\">{}</creator>",
                esc(name.trim())
            );
        }
    }
    if !info.copyright.trim().is_empty() {
        let _ = write!(out, "<rights>{}</rights>", esc(info.copyright.trim()));
    }
    out.push_str("<encoding><software>Numerals</software></encoding>");
    let extra = [("subtitle", &info.subtitle), ("genre", &info.genre)];
    if extra.iter().any(|(_, v)| !v.trim().is_empty()) {
        out.push_str("<miscellaneous>");
        for (name, value) in extra {
            if !value.trim().is_empty() {
                let _ = write!(
                    out,
                    "<miscellaneous-field name=\"{name}\">{}</miscellaneous-field>",
                    esc(value.trim())
                );
            }
        }
        out.push_str("</miscellaneous>");
    }
    out.push_str("</identification>\n<part-list>\n");
    for (i, p) in parts.iter().enumerate() {
        let _ = writeln!(
            out,
            "<score-part id=\"P{}\"><part-name>{}</part-name></score-part>",
            i + 1,
            esc(p.name)
        );
    }
    out.push_str("</part-list>\n");
    for (pi, part) in parts.iter().enumerate() {
        let _ = writeln!(out, "<part id=\"P{}\">", pi + 1);
        let mut number = 0;
        let mut tied: Vec<bool> = vec![false; part.staves.len()];
        let mut last_key: Option<numerals_theory::Key> = None;
        let mut last_beats = 0;
        for sec in &piece.sections {
            for (mi, m) in sec.measures.iter().enumerate() {
                number += 1;
                let _ = write!(out, "<measure number=\"{number}\">");
                let first = number == 1;
                let key_changed = last_key != Some(sec.key);
                if first || key_changed || last_beats != sec.beats {
                    let _ = write!(out, "<attributes>");
                    if first {
                        let _ = write!(out, "<divisions>4</divisions>");
                    }
                    let mode = if sec.key.mode == Mode::Minor {
                        "minor"
                    } else {
                        "major"
                    };
                    let _ = write!(
                        out,
                        "<key><fifths>{}</fifths><mode>{mode}</mode></key><time><beats>{}</beats><beat-type>4</beat-type></time>",
                        key_signature(&sec.key),
                        sec.beats
                    );
                    if first {
                        if part.staves.len() > 1 {
                            let _ = write!(out, "<staves>{}</staves>", part.staves.len());
                        }
                        for (n, &k) in part.staves.iter().enumerate() {
                            out.push_str(&clef_xml(piece.staves[k].clef, n + 1));
                        }
                        for (n, &k) in part.staves.iter().enumerate() {
                            if piece.staves[k].clef == Clef::Tab {
                                let _ = write!(
                                    out,
                                    "<staff-details number=\"{}\"><staff-lines>6</staff-lines>",
                                    n + 1
                                );
                                for (line, &open) in STANDARD.iter().enumerate() {
                                    let p =
                                        Pitch::with_letter(open as i16, [2u8, 5, 1, 4, 6, 2][line]);
                                    let _ = write!(
                                        out,
                                        "<staff-tuning line=\"{}\"><tuning-step>{}</tuning-step><tuning-octave>{}</tuning-octave></staff-tuning>",
                                        line + 1,
                                        LETTERS[p.letter as usize],
                                        p.octave
                                    );
                                }
                                out.push_str("</staff-details>");
                            }
                        }
                    }
                    out.push_str("</attributes>");
                    last_key = Some(sec.key);
                    last_beats = sec.beats;
                }
                if pi == 0 && mi == 0 && !sec.name.is_empty() {
                    let _ = write!(
                        out,
                        "<direction placement=\"above\"><direction-type><rehearsal>{}</rehearsal></direction-type></direction>",
                        esc(&sec.name)
                    );
                }
                let bar = sec.beats as u32 * TICKS_PER_QUARTER;
                for (n, &k) in part.staves.iter().enumerate() {
                    if n > 0 {
                        let _ = write!(
                            out,
                            "<backup><duration>{}</duration></backup>",
                            bar / DIV_TICKS
                        );
                    }
                    let events = &m.staves[k];
                    for e in events {
                        if pi == 0 && n == 0 {
                            for mark in m.marks.iter().filter(|mk| mk.start == e.start) {
                                if let Some(h) = harmony_xml(mark) {
                                    out.push_str(&h);
                                }
                            }
                        }
                        event_xml(&mut out, e, n + 1, piece.staves[k].clef, tied[n], &sec.key);
                        tied[n] = e.tie;
                    }
                }
                if mi + 1 == sec.measures.len() {
                    out.push_str(
                        "<barline location=\"right\"><bar-style>light-heavy</bar-style></barline>",
                    );
                }
                out.push_str("</measure>\n");
            }
        }
        out.push_str("</part>\n");
    }
    out.push_str("</score-partwise>\n");
    out
}
