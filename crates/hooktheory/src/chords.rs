//! Turning Hooktheory chord identifiers into Numerals chords.
//!
//! A node carries a display string (`chord_HTML`, such as `I<sup>6</sup>` or `V<sup>7</sup>/vi`)
//! and an identifier in scale-degree notation (`chord_ID`, such as `16`, `27`, `b7`, `5/6`).
//! Both are relative to the requested scale. The display string keeps the numeral's case, so it
//! is tried first; the identifier is the fallback.

use crate::api::Node;
use numerals_theory::{Chord, Key, ParseError, parse_chord};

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
}
