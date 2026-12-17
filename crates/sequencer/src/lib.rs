//! Numerals sequencer. Beat range in, note events out. No CLAP or GUI types.
//!
//! - [`snapshot`]: the immutable, pre-voiced song the audio thread plays.
//! - [`engine`]: the per-block sequencer with a table of sounding notes, so none can hang.
//! - [`midi_file`]: Standard MIDI File export.
//! - [`midi_import`]: Standard MIDI File import, reading chords back by scale degree.

pub mod engine;
pub mod midi_file;
pub mod midi_import;
pub mod snapshot;

pub use engine::{
    Audition, BlockInfo, ClockSource, HostTransport, MAX_INPUT_EVENTS, NoteOut, Sequencer, Status,
};
pub use snapshot::{CompiledEvent, CompiledNote, CompiledSection, LaneOut, Snapshot};
