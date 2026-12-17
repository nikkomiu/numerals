//! State shared between the host's main thread, the editor, and the audio thread.
//!
//! - The editable [`Song`] sits behind a mutex used only by the editor and the host's
//!   save/load calls, never the audio thread.
//! - Every change publishes an immutable [`Snapshot`] through a lock-free triple buffer.
//! - Auditions travel to the audio thread through a lock-free ring buffer.
//! - The audio thread reports transport status back through atomics.

use nice_plug::params::persist::PersistentField;
use numerals_model::{Song, from_json, to_json};
use numerals_sequencer::{Audition, ClockSource, Snapshot};
use parking_lot::Mutex;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU64, Ordering};

/// Messages from the editor to the audio thread. Plain data, no heap.
#[derive(Debug, Clone, Copy)]
pub enum AuditionMsg {
    Start { what: Audition, beats: Option<f64> },
    Stop,
}

/// Capacity of the MIDI input queue to the editor.
pub const INPUT_QUEUE: usize = 1024;

/// A note from the plugin's MIDI input, sent to the editor for recording. Plain data.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputMsg {
    pub on: bool,
    pub key: u8,
    /// 1..=127 for an on.
    pub velocity: u8,
    /// Position in the active section in quarter notes, or NaN when the sequence is not playing
    /// there.
    pub beat: f64,
    /// Id of the section that was active.
    pub section: u32,
}

/// Which MIDI input keys are held, as a 128-bit set the audio thread writes and the editor
/// reads.
#[derive(Default)]
pub struct HeldKeys([AtomicU64; 2]);

impl HeldKeys {
    pub fn set(&self, key: u8, on: bool) {
        let (word, bit) = ((key as usize >> 6) & 1, 1u64 << (key & 63));
        if on {
            self.0[word].fetch_or(bit, Ordering::Relaxed);
        } else {
            self.0[word].fetch_and(!bit, Ordering::Relaxed);
        }
    }

    pub fn clear(&self) {
        self.0[0].store(0, Ordering::Relaxed);
        self.0[1].store(0, Ordering::Relaxed);
    }

    /// The raw set, for change detection.
    pub fn bits(&self) -> u128 {
        (self.0[1].load(Ordering::Relaxed) as u128) << 64
            | self.0[0].load(Ordering::Relaxed) as u128
    }

    /// Held keys, lowest first.
    pub fn keys(bits: u128) -> Vec<u8> {
        (0..128u8).filter(|&k| bits >> k & 1 == 1).collect()
    }
}

pub const AUDITION_QUEUE: usize = 64;

/// The song and its snapshot publisher.
pub struct SongStore {
    song: Mutex<Song>,
    publisher: Mutex<triple_buffer::Input<Snapshot>>,
    version: AtomicU64,
    /// Bumps whenever the song is replaced from outside the editor (a host load).
    generation: AtomicU64,
    load_error: Mutex<Option<String>>,
}

impl SongStore {
    /// Create the store and the audio thread's snapshot reader.
    pub fn new() -> (Arc<Self>, triple_buffer::Output<Snapshot>) {
        let song = Song::default();
        let (input, output) = triple_buffer::triple_buffer(&Snapshot::compile(&song, 0));
        let store = Arc::new(SongStore {
            song: Mutex::new(song),
            publisher: Mutex::new(input),
            version: AtomicU64::new(0),
            generation: AtomicU64::new(0),
            load_error: Mutex::new(None),
        });
        (store, output)
    }

    /// A copy of the current song.
    pub fn song(&self) -> Song {
        self.song.lock().clone()
    }

    /// Edit the song and publish a new snapshot.
    pub fn edit<R>(&self, f: impl FnOnce(&mut Song) -> R) -> R {
        let mut song = self.song.lock();
        let r = f(&mut song);
        self.publish(&song);
        r
    }

    /// Replace the song, as from undo or a host load, and publish.
    pub fn replace(&self, new: Song) {
        let mut song = self.song.lock();
        *song = new;
        self.publish(&song);
    }

    fn publish(&self, song: &Song) {
        let v = self.version.fetch_add(1, Ordering::AcqRel) + 1;
        let snap = Snapshot::compile(song, v);
        self.publisher.lock().write(snap);
    }

    /// Bumps on every edit, undo and load.
    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Acquire)
    }

    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    /// The last load error, if a saved song could not be read.
    pub fn load_error(&self) -> Option<String> {
        self.load_error.lock().clone()
    }

    pub fn clear_load_error(&self) {
        *self.load_error.lock() = None;
    }
}

/// The `#[persist]` field: the song serialized as versioned JSON in the host project.
pub struct SongState(pub Arc<SongStore>);

impl<'a> PersistentField<'a, String> for SongState {
    fn set(&self, new_value: String) {
        match from_json(&new_value) {
            Ok(song) => {
                self.0.replace(song);
                self.0.generation.fetch_add(1, Ordering::AcqRel);
                self.0.clear_load_error();
            }
            Err(e) => {
                // Keep the current song untouched.
                *self.0.load_error.lock() = Some(e.to_string());
            }
        }
    }

    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&String) -> R,
    {
        let text = to_json(&self.0.song.lock());
        f(&text)
    }
}

/// Status the audio thread reports to the editor.
#[derive(Default)]
pub struct Status {
    pub playing: AtomicBool,
    /// f64 bits of the position in the active section; NaN when outside it.
    pub section_beat: AtomicU64,
    /// f64 bits of the host position in quarter notes; NaN when unknown.
    pub host_beat: AtomicU64,
    /// f64 bits of the tempo in use.
    pub tempo: AtomicU64,
    /// 0 host, 1 internal, 2 linked without transport.
    pub source: AtomicU8,
    pub time_sig_num: AtomicI32,
    pub time_sig_den: AtomicI32,
    /// Has the audio thread run at least once?
    pub alive: AtomicBool,
}

impl Status {
    pub fn store(&self, s: &numerals_sequencer::Status) {
        self.playing.store(s.playing, Ordering::Relaxed);
        self.section_beat.store(
            s.section_beat.unwrap_or(f64::NAN).to_bits(),
            Ordering::Relaxed,
        );
        self.host_beat
            .store(s.host_beat.unwrap_or(f64::NAN).to_bits(), Ordering::Relaxed);
        self.tempo.store(s.tempo.to_bits(), Ordering::Relaxed);
        let src = match s.source {
            ClockSource::Host => 0,
            ClockSource::Internal => 1,
            ClockSource::NoTransport => 2,
        };
        self.source.store(src, Ordering::Relaxed);
        let (n, d) = s.time_sig.unwrap_or((0, 0));
        self.time_sig_num.store(n, Ordering::Relaxed);
        self.time_sig_den.store(d, Ordering::Relaxed);
        self.alive.store(true, Ordering::Relaxed);
    }

    pub fn section_beat(&self) -> Option<f64> {
        let v = f64::from_bits(self.section_beat.load(Ordering::Relaxed));
        (!v.is_nan()).then_some(v)
    }

    pub fn host_beat(&self) -> Option<f64> {
        let v = f64::from_bits(self.host_beat.load(Ordering::Relaxed));
        (!v.is_nan()).then_some(v)
    }

    pub fn tempo(&self) -> f64 {
        f64::from_bits(self.tempo.load(Ordering::Relaxed))
    }

    pub fn source(&self) -> ClockSource {
        match self.source.load(Ordering::Relaxed) {
            1 => ClockSource::Internal,
            2 => ClockSource::NoTransport,
            _ => ClockSource::Host,
        }
    }

    pub fn time_sig(&self) -> Option<(i32, i32)> {
        let n = self.time_sig_num.load(Ordering::Relaxed);
        let d = self.time_sig_den.load(Ordering::Relaxed);
        (n > 0 && d > 0).then_some((n, d))
    }
}

/// Everything the editor needs, bundled.
pub struct Shared {
    pub store: Arc<SongStore>,
    pub status: Status,
    /// The editor's own play button for unlinked play.
    pub preview_playing: AtomicBool,
    pub audition_tx: Mutex<rtrb::Producer<AuditionMsg>>,
    /// MIDI input keys held right now.
    pub held: HeldKeys,
    /// The editor is open and wants MIDI input notes.
    pub input_listen: AtomicBool,
    pub input_rx: Mutex<rtrb::Consumer<InputMsg>>,
    /// Editor layout preferences.
    pub prefs: Arc<crate::prefs::PrefsStore>,
    /// Running as the standalone app: there is no host transport or host project.
    pub standalone: AtomicBool,
    /// The host's sample rate, rounded; 0 before the first activation.
    pub sample_rate: std::sync::atomic::AtomicU32,
    /// Sound-pack synthesizers on their way to and from the audio thread.
    pub sound_slot: Mutex<crate::soundfont::SoundSlot>,
}

impl Shared {
    pub fn audition(&self, msg: AuditionMsg) {
        // A full queue just drops the audition; it is not worth blocking for.
        let _ = self.audition_tx.lock().push(msg);
    }
}
