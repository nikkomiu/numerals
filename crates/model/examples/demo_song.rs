//! Print a demo song as JSON: a verse and a chorus with a melody. Used for the screenshots in
//! the docs. `cargo run -p numerals-model --example demo_song > demo.numerals`

use numerals_model::{MelodyNote, Song, text, to_json};
use numerals_theory::Key;

fn main() {
    let text = "\
[Verse] key: E major, 4/4
I V/vi vi IV
ii:2 V:2 I64:2 V7:2 I IV

[Chorus] key: E major, 4/4
vi IV I V
bVI:2 bVII:2 Isus4:2 I:2
";
    let sections = text::parse_text(text, Key::default(), 4).expect("demo text parses");
    let mut song = Song {
        linked: false,
        unlinked_tempo_bpm: 96.0,
        ..Song::default()
    };
    text::add_sections(&mut song, &sections);
    song.sections.remove(0);
    song.active_section = song.sections[0].id;

    // A short melody over the verse: (beat, beats, step, alter).
    let tune: &[(f32, f32, i16, i8)] = &[
        (0.0, 1.0, 4, 0),
        (1.0, 0.5, 5, 0),
        (1.5, 0.5, 4, 0),
        (2.0, 2.0, 2, 0),
        (4.0, 1.0, 4, 0),
        (5.0, 1.0, 6, 0),
        (6.0, 2.0, 4, 1),
        (8.0, 1.5, 7, 0),
        (9.5, 0.5, 6, 0),
        (10.0, 2.0, 5, 0),
        (12.0, 1.0, 3, 0),
        (13.0, 1.0, 4, 0),
        (14.0, 2.0, 5, 0),
        (16.0, 1.0, 4, 0),
        (17.0, 1.0, 3, 0),
        (18.0, 2.0, 1, 0),
        (20.0, 2.0, 2, 0),
        (22.0, 2.0, 4, 0),
        (24.0, 4.0, 0, 0),
    ];
    let s = &mut song.sections[0];
    for &(beat, beats, step, alter) in tune {
        s.add_note(MelodyNote {
            start_tick: (beat * 960.0) as u32,
            length_ticks: (beats * 960.0) as u32,
            step,
            alter,
            velocity: 100,
        });
    }
    println!("{}", to_json(&song));
}
