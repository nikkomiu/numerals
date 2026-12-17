//! Turning Hooktheory chord identifiers into Numerals chords.
//!
//! A node carries a display string (`chord_HTML`, such as `I<sup>6</sup>` or `V<sup>7</sup>/vi`)
//! and an identifier in scale-degree notation (`chord_ID`, such as `16`, `27`, `b7`, `5/6`).
//! Both are relative to the requested scale. The display string keeps the numeral's case, so it
//! is tried first; the identifier is the fallback.

use crate::api::Node;
use numerals_theory::{Chord, ChordSize, Key, ParseError, build, parse_chord};

/// Strip HTML tags and decode the entities that appear in chord names.
pub fn html_to_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    let mut s = out
        .replace("&#9837;", "b")
        .replace("&flat;", "b")
        .replace("&#9839;", "#")
        .replace("&sharp;", "#")
        .replace("&#176;", "o")
        .replace("&deg;", "o")
        .replace("&#248;", "%")
        .replace("&oslash;", "%")
        .replace("&#216;", "%")
        .replace("&amp;", "&")
        .replace("&nbsp;", "")
        .replace(' ', "");
    s = s
        .replace('♭', "b")
        .replace('♯', "#")
        .replace('°', "o")
        .replace('ø', "%");
    s
}

/// Convert one node to a chord in `key`.
pub fn node_chord(key: &Key, node: &Node) -> Result<Chord, ParseError> {
    let text = html_to_text(&node.chord_html);
    if !text.is_empty()
        && let Ok(c) = parse_chord(key, &text)
    {
        return Ok(c);
    }
    parse_chord(key, &node.chord_id)
}

/// The Hooktheory chord identifier for a chord in `key`, such as `1`, `6`, `27`, `b7`, `164`
/// or `57/2`, or `None` if it cannot be built.
///
/// Hooktheory's identifiers carry the root degree (with `b` or `#` when the root is not the
/// key's own degree), the size (`7`, `9`, `11`, `13`), the inversion and an applied target. They
/// do not carry added tones, alterations, omissions or suspensions, so those are left out and
/// the identifier names the nearest plain chord. Inversions above a 7th chord are dropped too.
pub fn chord_id(key: &Key, chord: &Chord) -> Option<String> {
    let built = build(key, chord).ok()?;
    let mut id = String::new();
    let degree = match chord.secondary {
        Some(sec) => sec.kind.degree(),
        None => {
            let mut diff =
                (built.root_pc as i16 - key.degree_pc(chord.degree) as i16).rem_euclid(12);
            if diff > 6 {
                diff -= 12;
            }
            match diff {
                0 => {}
                -1 => id.push('b'),
                1 => id.push('#'),
                _ => return None,
            }
            chord.degree
        }
    };
    id.push_str(&degree.to_string());
    let inversion = match (chord.size, chord.inversion) {
        (_, 0) => "",
        (ChordSize::Triad, 1) => "6",
        (ChordSize::Triad, 2) => "64",
        (ChordSize::Seventh, 1) => "65",
        (ChordSize::Seventh, 2) => "43",
        (ChordSize::Seventh, 3) => "42",
        _ => "",
    };
    if inversion.is_empty() {
        id.push_str(chord.size.digits());
    } else {
        // `65`, `43` and `42` already say seventh; a triad's `6` and `64` say none.
        id.push_str(inversion);
    }
    if let Some(sec) = chord.secondary {
        id.push('/');
        id.push_str(&sec.target.to_string());
    }
    Some(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use numerals_theory::{Mode, label};

    fn node(id: &str, html: &str) -> Node {
        Node {
            chord_id: id.into(),
            chord_html: html.into(),
            probability: 0.0,
            child_path: id.into(),
        }
    }

    #[test]
    fn html_forms() {
        let k = Key::new(0, Mode::Major);
        let cases = [
            ("1", "I", "I"),
            ("16", "I<sup>6</sup>", "I6"),
            ("164", "I<sup>6</sup><sub>4</sub>", "I64"),
            ("27", "ii<sup>7</sup>", "ii7"),
            ("b7", "&#9837;VII", "♭VII"),
            ("5/6", "V/vi", "V/vi"),
            ("57/2", "V<sup>7</sup>/ii", "V7/ii"),
            ("7", "vii&deg;", "vii°"),
        ];
        for (id, html, want) in cases {
            let c = node_chord(&k, &node(id, html)).unwrap_or_else(|e| panic!("{html}: {e}"));
            assert_eq!(label(&k, &c).unwrap(), want, "{html}");
        }
    }

    #[test]
    fn falls_back_to_id() {
        let k = Key::new(0, Mode::Major);
        let c = node_chord(&k, &node("27", "")).unwrap();
        assert_eq!(label(&k, &c).unwrap(), "ii7");
        let c = node_chord(&k, &node("b7", "<span>??</span>")).unwrap();
        assert_eq!(label(&k, &c).unwrap(), "♭VII");
    }

    #[test]
    fn ids_round_trip() {
        let k = Key::new(0, Mode::Major);
        for text in [
            "I", "vi", "V7", "I64", "I6", "V65", "V43", "V42", "bVII", "ii9", "V7/vi", "V/ii",
            "IV13",
        ] {
            let c = numerals_theory::parse_chord(&k, text).unwrap();
            let id = chord_id(&k, &c).unwrap_or_else(|| panic!("no id for {text}"));
            let back =
                node_chord(&k, &node(&id, "")).unwrap_or_else(|e| panic!("{text} -> {id}: {e}"));
            assert_eq!(
                label(&k, &back).unwrap(),
                label(&k, &c).unwrap(),
                "{text} -> {id}"
            );
        }
        let c = numerals_theory::parse_chord(&k, "V7/vi").unwrap();
        assert_eq!(chord_id(&k, &c).unwrap(), "57/6");
        let c = numerals_theory::parse_chord(&k, "bVII").unwrap();
        assert_eq!(chord_id(&k, &c).unwrap(), "b7");
    }
}
