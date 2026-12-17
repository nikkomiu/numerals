//! Numerals song model: plain data, edit operations, undo, and versioned serialization.
//! No plugin or GUI types live here.

pub mod edit;
pub mod history;
pub mod song;
pub mod state;
pub mod text;

pub use history::History;
pub use song::{
    BarBeat, ChordEvent, Content, LANES, Lane, LaneConfig, MAX_STEP, MAX_TEMPO, METERS, MIN_STEP,
    MIN_TEMPO, MelodyNote, PlayMode, Section, SectionId, Song, TICKS_PER_QUARTER,
};
pub use state::{SCHEMA_VERSION, StateError, from_json, to_json};
