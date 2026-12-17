//! Standard MIDI File import: read a file's harmony back as chords by scale degree.
//!
//! - A track whose name contains "melody" becomes the melody lane.
//! - Every other note (drums on channel 10 left out) counts toward the harmony. The timeline is
//!   cut wherever notes start or stop, each piece is named as a chord in the key, and
//!   neighbors naming the same chord are joined. Pieces that name no chord (a single note of an
//!   arpeggio, say) extend the chord before them.
//! - The key is found from how long each pitch class sounds (major and minor profiles), unless
//!   one is given.
//! - Files written by Numerals read back as the same chords.

use numerals_model::{
    ChordEvent, Content, METERS, MelodyNote, Section, SectionId, TICKS_PER_QUARTER, edit,
    song::MAX_BARS,
};
use numerals_theory::{Key, Mode, detect, step_of_pitch};
use thiserror::Error;

#[derive(Debug, Error, PartialEq)]
pub enum ImportError {
    #[error("not a MIDI file: {0}")]
    Parse(String),
    #[error("SMPTE-timed MIDI files are not supported")]
    Timecode,
    #[error("the file has no notes")]
    NoNotes,
}

#[derive(Debug, Clone, Copy)]
struct Note {
    start: u32,
    end: u32,
    key: u8,
    vel: u8,
}

/// Settings for an import.
#[derive(Debug, Clone, Copy, Default)]
pub struct ImportOptions {
    /// Key to read the chords in. `None` finds it from the notes.
    pub key: Option<Key>,
    /// Melody octave parameter in use, so the melody lands in the same octave it was written.
    pub melody_octave: i8,
}

/// The result of an import.
#[derive(Debug, Clone)]
pub struct Imported {
    /// The section, with id 0: give it a real id when adding it to a song.
    pub section: Section,
    /// The key was found from the notes rather than given.
    pub key_detected: bool,
    /// The file was longer than a section may be and was cut.
    pub truncated: bool,
}

/// Read a MIDI file into one section named `name`.
pub fn import(bytes: &[u8], name: &str, opts: &ImportOptions) -> Result<Imported, ImportError> {
    let smf = midly::Smf::parse(bytes).map_err(|e| ImportError::Parse(e.to_string()))?;
    let tpq = match smf.header.timing {
        midly::Timing::Metrical(t) => t.as_int().max(1) as u64,
        midly::Timing::Timecode(..) => return Err(ImportError::Timecode),
    };
    let to_ticks = |t: u64| (t * TICKS_PER_QUARTER as u64 / tpq).min(u32::MAX as u64) as u32;

    let mut harmony: Vec<Note> = Vec::new();
    let mut melody: Vec<Note> = Vec::new();
    let mut meter: Option<u8> = None;
    for track in &smf.tracks {
        let mut now = 0u64;
        let mut is_melody = false;
        let mut open: Vec<(u8, u8, u64, u8)> = Vec::new(); // (channel, key, start, vel)
        let mut notes: Vec<Note> = Vec::new();
        for ev in track {
            now += ev.delta.as_int() as u64;
            match ev.kind {
                midly::TrackEventKind::Meta(midly::MetaMessage::TrackName(n)) => {
                    is_melody |= String::from_utf8_lossy(n).to_lowercase().contains("melody");
                }
                midly::TrackEventKind::Meta(midly::MetaMessage::TimeSignature(num, den, ..)) => {
                    if meter.is_none() && den == 2 && METERS.contains(&num) {
                        meter = Some(num);
                    }
                }
                midly::TrackEventKind::Midi { channel, message } => {
                    let ch = channel.as_int();
                    let (key, on, vel) = match message {
                        midly::MidiMessage::NoteOn { key, vel } => {
                            (key.as_int(), vel.as_int() > 0, vel.as_int())
                        }
                        midly::MidiMessage::NoteOff { key, .. } => (key.as_int(), false, 0),
                        _ => continue,
                    };
                    if ch == 9 {
                        continue; // drums
                    }
                    if let Some(i) = open.iter().position(|o| o.0 == ch && o.1 == key) {
                        let (_, k, start, v) = open.remove(i);
                        notes.push(Note {
                            start: to_ticks(start),
                            end: to_ticks(now),
                            key: k,
                            vel: v,
                        });
                    }
                    if on {
                        open.push((ch, key, now, vel));
                    }
                }
                _ => {}
            }
        }
        for (_, k, start, v) in open {
            notes.push(Note {
                start: to_ticks(start),
                end: to_ticks(now),
                key: k,
                vel: v,
            });
        }
        notes.retain(|n| n.end > n.start);
        if is_melody {
            melody.extend(notes);
        } else {
            harmony.extend(notes);
        }
    }
    if harmony.is_empty() && melody.is_empty() {
        return Err(ImportError::NoNotes);
    }

    let (key, key_detected) = match opts.key {
        Some(k) => (k, false),
        None => (find_key(harmony.iter().chain(&melody)), true),
    };

    let mut s = Section::new(SectionId(0), name);
    s.key = key;
    s.beats_per_bar = meter.unwrap_or(4);
    let tpb = s.ticks_per_bar();
    let end = harmony
        .iter()
        .chain(&melody)
        .map(|n| n.end)
        .max()
        .unwrap_or(0);
    let bars = end.div_ceil(tpb).max(1);
    let truncated = bars > MAX_BARS;
    s.bars = bars.min(MAX_BARS);
    let len = s.len_ticks();

    s.chords = chords_from(&harmony, &key, len);
    for n in &melody {
        let snap = |t: u32| (t + edit::SIXTEENTH / 2) / edit::SIXTEENTH * edit::SIXTEENTH;
        let a = snap(n.start);
        let b = snap(n.end).max(a + edit::SIXTEENTH);
        if a >= len {
            continue;
        }
        let (step, alter) = step_of_pitch(&key, n.key as i16 - 12 * opts.melody_octave as i16);
        s.add_note(MelodyNote {
            start_tick: a,
            length_ticks: b.min(len) - a,
            step,
            alter,
            velocity: n.vel.max(1),
        });
    }
    s.sanitize();
    Ok(Imported {
        section: s,
        key_detected,
        truncated,
    })
}

/// Chords from notes: cut at every start and end (snapped to eighths), name each piece, join.
fn chords_from(notes: &[Note], key: &Key, len: u32) -> Vec<ChordEvent> {
    let grid = edit::EIGHTH;
    let snap = |t: u32| ((t + grid / 2) / grid * grid).min(len);
    let mut cuts: Vec<u32> = notes
        .iter()
        .flat_map(|n| [snap(n.start), snap(n.end)])
        .chain([0, len])
        .collect();
    cuts.sort_unstable();
    cuts.dedup();

    let mut out: Vec<ChordEvent> = Vec::new();
    for w in cuts.windows(2) {
        let (a, b) = (w[0], w[1]);
        if b <= a {
            continue;
        }
        // Notes sounding for at least half of this piece.
        let keys: Vec<u8> = notes
            .iter()
            .filter(|n| {
                let (s, e) = (snap(n.start), snap(n.end));
                s.max(a) < e.min(b) && (e.min(b) - s.max(a)) * 2 >= b - a
            })
            .map(|n| n.key)
            .collect();
        let content = if keys.is_empty() {
            Some(Content::Rest)
        } else {
            detect(key, &keys).map(|d| Content::Chord(d.chord))
        };
        match (content, out.last_mut()) {
            // Same as before, or nothing recognizable: the previous item goes on.
            (Some(c), Some(last)) if last.content == c && last.end_tick() == a => {
                last.length_ticks += b - a;
            }
            (None, Some(last)) if last.end_tick() == a => last.length_ticks += b - a,
            (Some(c), _) => out.push(ChordEvent {
                start_tick: a,
                length_ticks: b - a,
                content: c,
            }),
            (None, _) => out.push(ChordEvent {
                start_tick: a,
                length_ticks: b - a,
                content: Content::Rest,
            }),
        }
    }
    // Trailing rests carry no information.
    while out.last().is_some_and(|e| e.content == Content::Rest) {
        out.pop();
    }
    out
}

/// The major or minor key whose profile best matches how long each pitch class sounds
/// (Krumhansl-Kessler profiles).
fn find_key<'a>(notes: impl Iterator<Item = &'a Note>) -> Key {
    const MAJOR: [f64; 12] = [
        6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
    ];
    const MINOR: [f64; 12] = [
        6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
    ];
    let mut w = [0f64; 12];
    for n in notes {
        w[(n.key % 12) as usize] += (n.end - n.start) as f64;
    }
    let corr = |profile: &[f64; 12], tonic: usize| {
        let mx = w.iter().sum::<f64>() / 12.0;
        let mp = profile.iter().sum::<f64>() / 12.0;
        let (mut num, mut dx, mut dp) = (0.0, 0.0, 0.0);
        for i in 0..12 {
            let x = w[(i + tonic) % 12] - mx;
            let p = profile[i] - mp;
            num += x * p;
            dx += x * x;
            dp += p * p;
        }
        if dx == 0.0 {
            0.0
        } else {
            num / (dx * dp).sqrt()
        }
    };
    let mut best = (f64::MIN, Key::default());
    for tonic in 0..12 {
        for (mode, profile) in [(Mode::Major, &MAJOR), (Mode::Minor, &MINOR)] {
            let c = corr(profile, tonic);
            if c > best.0 + 1e-9 {
                best = (c, Key::new(tonic as u8, mode));
            }
        }
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::midi_file::{ExportOptions, export};
    use numerals_model::{Song, edit as ed};
    use numerals_theory::{Chord, label};

    fn song(key: Key, degrees: &[u8]) -> Song {
        let mut s = Song::default();
        let sec = s.active_mut();
        sec.key = key;
        for (i, d) in degrees.iter().enumerate() {
            ed::insert(
                sec,
                i as u32 * ed::WHOLE,
                ed::WHOLE,
                Content::Chord(Chord::diatonic(*d)),
            );
        }
        sec.add_note(MelodyNote {
            start_tick: 0,
            length_ticks: 960,
            step: 2,
            alter: 0,
            velocity: 100,
        });
        s
    }

    fn opts() -> ExportOptions {
        ExportOptions {
            tempo_bpm: 120.0,
            chord_octave: 0,
            bass_octave: 0,
            melody_octave: 0,
            velocity: 100,
        }
    }

    #[test]
    fn numerals_export_reads_back() {
        let key = Key::new(7, Mode::Major);
        let mut s = song(key, &[1, 5, 6, 4]);
        s.lanes[1].midi_out = true;
        let bytes = export(&s, &[0], &opts());
        let imp = import(&bytes, "Back", &ImportOptions::default()).unwrap();
        assert!(imp.key_detected);
        assert_eq!(imp.section.key, key);
        let labels: Vec<String> = imp
            .section
            .chords
            .iter()
            .map(|e| label(&key, e.content.chord().unwrap()).unwrap())
            .collect();
        assert_eq!(labels, ["I", "V", "vi", "IV"]);
        assert!(
            imp.section
                .chords
                .iter()
                .all(|e| e.length_ticks == ed::WHOLE)
        );
        assert_eq!(imp.section.bars, 4);
        assert_eq!(imp.section.melody.len(), 1);
        assert_eq!(imp.section.melody[0].step, 2);
    }

    #[test]
    fn given_key_is_used() {
        let s = song(Key::new(0, Mode::Major), &[6, 4, 1, 5]);
        let bytes = export(&s, &[0], &opts());
        let a_minor = Key::new(9, Mode::Minor);
        let imp = import(
            &bytes,
            "x",
            &ImportOptions {
                key: Some(a_minor),
                melody_octave: 0,
            },
        )
        .unwrap();
        assert!(!imp.key_detected);
        let first = imp.section.chords[0].content.chord().copied().unwrap();
        assert_eq!(label(&a_minor, &first).unwrap(), "i");
    }

    #[test]
    fn rejects_garbage_and_empty() {
        assert!(matches!(
            import(b"nope", "x", &ImportOptions::default()),
            Err(ImportError::Parse(_))
        ));
        let empty = export(&Song::default(), &[0], &opts());
        assert_eq!(
            import(&empty, "x", &ImportOptions::default()).unwrap_err(),
            ImportError::NoNotes
        );
    }
}
