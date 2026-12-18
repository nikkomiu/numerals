//! An immutable, pre-voiced copy of the song for the audio thread. Built on the GUI or main
//! thread (it allocates); the audio thread only reads it.

use numerals_model::{BarBeat, Content, LANES, Lane, PlayMode, Song, TICKS_PER_QUARTER};
use numerals_theory::{Voicing, melody_pitch, voice};

/// One chord, in quarter-note beats from its section start, voiced at octave offset 0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompiledEvent {
    pub start: f64,
    pub end: f64,
    pub voicing: Voicing,
}

/// One melody note, in quarter-note beats from its section start, at octave offset 0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompiledNote {
    pub start: f64,
    pub end: f64,
    /// MIDI note before the melody octave parameter. May be out of range; dropped when played.
    pub key: i16,
    /// 0.0..=1.0.
    pub velocity: f32,
}

/// A section ready to play.
#[derive(Debug, Clone, PartialEq)]
pub struct CompiledSection {
    pub id: u32,
    /// Length in quarter-note beats.
    pub len: f64,
    pub beats_per_bar: u8,
    pub host_start: BarBeat,
    pub play_mode: PlayMode,
    /// Sorted, non-overlapping. Rests are left out.
    pub events: Vec<CompiledEvent>,
    /// Sorted by start. Notes past the section end are left out.
    pub melody: Vec<CompiledNote>,
}

/// Output settings for one lane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LaneOut {
    pub midi_out: bool,
    /// 0..=15.
    pub channel: u8,
    pub audio: bool,
    /// The lane's sound when a sound pack is loaded.
    pub sound: numerals_model::Sound,
}

/// Everything the audio thread needs to play the song.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    /// Increases with every new snapshot, so the audio thread can tell when the song changed.
    pub version: u64,
    pub sections: Vec<CompiledSection>,
    pub active: usize,
    pub linked: bool,
    /// Song tempo for unlinked play.
    pub tempo: f64,
    pub lanes: [LaneOut; LANES],
    /// The lane the on-screen piano plays through.
    pub piano_lane: Lane,
    /// Play the plugin's MIDI input through the melody lane.
    pub echo_input: bool,
}

impl Default for Snapshot {
    fn default() -> Self {
        Snapshot::compile(&Song::default(), 0)
    }
}

impl Snapshot {
    /// Compile a song. Chords that fail to build are skipped (they cannot be entered through the
    /// editor, but a hand-edited state blob could contain one).
    pub fn compile(song: &Song, version: u64) -> Self {
        let q = TICKS_PER_QUARTER as f64;
        let sections = song
            .sections
            .iter()
            .map(|s| CompiledSection {
                id: s.id.0,
                len: s.play_len_ticks() as f64 / q,
                beats_per_bar: s.beats_per_bar,
                host_start: s.host_start,
                play_mode: s.play_mode,
                events: s
                    .chords
                    .iter()
                    .filter_map(|e| match e.content {
                        Content::Rest => None,
                        Content::Chord(c) => voice(&s.key, &c, 0, 0).ok().map(|v| CompiledEvent {
                            start: e.start_tick as f64 / q,
                            end: e.end_tick() as f64 / q,
                            voicing: v,
                        }),
                    })
                    .collect(),
                melody: s
                    .melody
                    .iter()
                    .filter(|n| n.start_tick < s.play_len_ticks() && n.length_ticks > 0)
                    .map(|n| CompiledNote {
                        start: n.start_tick as f64 / q,
                        end: n.end_tick().min(s.play_len_ticks()) as f64 / q,
                        key: melody_pitch(&s.key, n.step, n.alter),
                        velocity: n.velocity as f32 / 127.0,
                    })
                    .collect(),
            })
            .collect();
        let lane = |l: Lane| {
            let c = song.lane(l);
            LaneOut {
                midi_out: c.midi_out,
                sound: c.sound(),
                channel: c.channel.clamp(1, 16) - 1,
                audio: c.audio_preview,
            }
        };
        Snapshot {
            version,
            sections,
            active: song.active_index(),
            linked: song.linked,
            tempo: song.unlinked_tempo_bpm as f64,
            lanes: Lane::ALL.map(lane),
            piano_lane: song.piano_lane(),
            echo_input: song.echo_input,
        }
    }

    pub fn active_section(&self) -> Option<&CompiledSection> {
        self.sections.get(self.active)
    }
}
