//! Numerals song model: plain data, edit operations, undo, and versioned serialization.
//! No plugin or GUI types live here.

pub mod edit;
pub mod history;
pub mod song;
pub mod state;
pub mod text;
pub mod theorytab;

pub use history::History;
pub use song::{
    BarBeat, ChordEvent, Content, CustomProgression, LANES, Lane, LaneConfig, MAX_BARS, MAX_STEP,
    MAX_TEMPO, METERS, MIN_STEP, MIN_TEMPO, MelodyNote, PARTS, PlayMode, Section, SectionId, Song,
    SongInfo, Sound, TICKS_PER_QUARTER,
};
pub use state::{SCHEMA_VERSION, StateError, from_json, to_json};
