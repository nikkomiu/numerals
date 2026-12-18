//! Playing lanes through a SoundFont (sound pack) on the audio thread.
//!
//! One [`rustysynth::Synthesizer`] plays all four lanes, each on its own MIDI channel (0 to 3)
//! with its own program. The editor builds the synthesizer (which allocates) and hands it
//! over in a [`SoundSlot`]; the audio thread takes it with `try_lock` and leaves the old one in
//! the slot for the editor to drop, so nothing is allocated or freed while rendering.

use numerals_model::{LANES, Sound};
use parking_lot::Mutex;
use rustysynth::{SoundFont, Synthesizer, SynthesizerSettings};
use std::sync::Arc;

/// The hand-over between the editor and the audio thread.
#[derive(Default)]
pub struct SoundSlot {
    /// A synthesizer to switch to: `Some(None)` turns the pack off.
    pub pending: Option<Option<Box<Synthesizer>>>,
    /// The one switched away from, for the editor to drop.
    pub retired: Option<Box<Synthesizer>>,
}

/// Build a synthesizer for a pack at a sample rate. Allocates: never on the audio thread.
pub fn make_synth(font: &Arc<SoundFont>, sample_rate: f32) -> Option<Box<Synthesizer>> {
    let mut settings = SynthesizerSettings::new(sample_rate.round() as i32);
    settings.maximum_polyphony = 96;
    let mut synth = Synthesizer::new(font, &settings).ok()?;
    synth.set_master_volume(0.6);
    Some(Box::new(synth))
}

const CC: i32 = 0xB0;
const PROGRAM: i32 = 0xC0;
const BANK_MSB: i32 = 0;
const BANK_LSB: i32 = 32;
const VOLUME: i32 = 7;
const PAN: i32 = 10;

/// The audio thread's side.
pub struct PackPlayer {
    synth: Option<Box<Synthesizer>>,
    /// The program each lane's channel is set to.
    programs: [Option<(u16, u8)>; LANES],
    volumes: [i32; LANES],
    pans: [i32; LANES],
    scratch_l: Vec<f32>,
    scratch_r: Vec<f32>,
}

impl Default for PackPlayer {
    fn default() -> Self {
        PackPlayer {
            synth: None,
            programs: [None; LANES],
            volumes: [-1; LANES],
            pans: [-1; LANES],
            scratch_l: Vec::new(),
            scratch_r: Vec::new(),
        }
    }
}

impl PackPlayer {
    /// Size the render buffers. Call from `activate`, not `process`.
    pub fn prepare(&mut self, max_frames: usize) {
        self.scratch_l = vec![0.0; max_frames];
        self.scratch_r = vec![0.0; max_frames];
    }

    /// Take a new synthesizer if the editor left one. Never blocks.
    pub fn poll(&mut self, slot: &Mutex<SoundSlot>) {
        let Some(mut slot) = slot.try_lock() else {
            return;
        };
        if slot.pending.is_none() || slot.retired.is_some() {
            return;
        }
        if let Some(next) = slot.pending.take() {
            slot.retired = std::mem::replace(&mut self.synth, next);
            self.programs = [None; LANES];
            self.volumes = [-1; LANES];
            self.pans = [-1; LANES];
        }
    }

    /// Whether a lane with this sound plays through the pack.
    pub fn plays(&self, sound: Sound) -> bool {
        self.synth.is_some() && sound != Sound::Builtin
    }

    /// Set each lane's program and level.
    pub fn sync(&mut self, sounds: [Sound; LANES], levels: [f32; LANES], pans: [f32; LANES]) {
        let Some(synth) = self.synth.as_mut() else {
            return;
        };
        for lane in 0..LANES {
            let ch = lane as i32;
            if let Sound::Program { bank, program } = sounds[lane]
                && self.programs[lane] != Some((bank, program))
            {
                self.programs[lane] = Some((bank, program));
                synth.process_midi_message(ch, CC, BANK_MSB, (bank >> 7) as i32 & 0x7F);
                synth.process_midi_message(ch, CC, BANK_LSB, bank as i32 & 0x7F);
                synth.process_midi_message(ch, PROGRAM, program as i32, 0);
            }
            let vol = (levels[lane].clamp(0.0, 1.0) * 127.0).round() as i32;
            if self.volumes[lane] != vol {
                self.volumes[lane] = vol;
                synth.process_midi_message(ch, CC, VOLUME, vol);
            }
            let pan = ((pans[lane].clamp(-1.0, 1.0) + 1.0) * 63.5).round() as i32;
            if self.pans[lane] != pan {
                self.pans[lane] = pan;
                synth.process_midi_message(ch, CC, PAN, pan);
            }
        }
    }

    pub fn note_on(&mut self, lane: usize, key: u8, velocity: f32) {
        if let Some(s) = self.synth.as_mut() {
            let v = (velocity * 127.0).round().clamp(1.0, 127.0) as i32;
            s.note_on(lane as i32, key as i32, v);
        }
    }

    pub fn note_off(&mut self, lane: usize, key: u8) {
        if let Some(s) = self.synth.as_mut() {
            s.note_off(lane as i32, key as i32);
        }
    }

    /// Add frames `start..end` into the output at `gain`.
    pub fn render(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        start: usize,
        end: usize,
        gain: f32,
    ) {
        let Some(s) = self.synth.as_mut() else {
            return;
        };
        let end = end.min(left.len()).min(right.len());
        if start >= end {
            return;
        }
        let mut at = start;
        while at < end {
            let n = (end - at).min(self.scratch_l.len());
            if n == 0 {
                return;
            }
            let (l, r) = (&mut self.scratch_l[..n], &mut self.scratch_r[..n]);
            s.render(l, r);
            for i in 0..n {
                left[at + i] += l[i] * gain;
                right[at + i] += r[i] * gain;
            }
            at += n;
        }
    }

    /// Silence everything at once.
    #[cfg_attr(embedded, allow(dead_code))]
    pub fn reset(&mut self) {
        if let Some(s) = self.synth.as_mut() {
            s.note_off_all(true);
        }
    }
}

// The allocation count needs this crate's own global allocator, which the host-safety build
// (`assert_process_allocs`) already sets.
#[cfg(all(test, not(feature = "assert_process_allocs")))]
mod tests {
    //! Plays a real sound pack, given in `NUMERALS_TEST_SF2`:
    //! `NUMERALS_TEST_SF2=path/to/pack.sf2 cargo test -p numerals soundfont -- --ignored`

    use super::*;
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Counts allocations made on a thread while it is watching.
    struct Counting;
    static ALLOCS: AtomicUsize = AtomicUsize::new(0);
    thread_local!(static WATCH: Cell<bool> = const { Cell::new(false) });

    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            if WATCH.try_with(Cell::get).unwrap_or(false) {
                ALLOCS.fetch_add(1, Ordering::Relaxed);
            }
            unsafe { System.alloc(l) }
        }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            if WATCH.try_with(Cell::get).unwrap_or(false) {
                ALLOCS.fetch_add(1, Ordering::Relaxed);
            }
            unsafe { System.dealloc(p, l) }
        }
    }

    #[global_allocator]
    static A: Counting = Counting;

    fn watching<R>(f: impl FnOnce() -> R) -> (R, usize) {
        ALLOCS.store(0, Ordering::Relaxed);
        WATCH.with(|w| w.set(true));
        let r = f();
        WATCH.with(|w| w.set(false));
        (r, ALLOCS.load(Ordering::Relaxed))
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
    }

    #[test]
    #[ignore = "needs a sound pack in NUMERALS_TEST_SF2"]
    fn plays_a_pack_without_allocating() {
        let path = std::env::var("NUMERALS_TEST_SF2").expect("set NUMERALS_TEST_SF2");
        let font = Arc::new(
            SoundFont::new(&mut std::io::BufReader::new(
                std::fs::File::open(path).unwrap(),
            ))
            .unwrap(),
        );
        let rate = 48_000.0;
        let slot = Mutex::new(SoundSlot {
            pending: Some(make_synth(&font, rate)),
            retired: None,
        });
        let mut p = PackPlayer::default();
        p.prepare(512);
        let sounds = [
            Sound::Program {
                bank: 0,
                program: 0,
            },
            Sound::Program {
                bank: 0,
                program: 33,
            },
            Sound::Program {
                bank: 0,
                program: 73,
            },
            Sound::Program {
                bank: 0,
                program: 0,
            },
        ];
        let frames = 512 * 47; // half a second
        let mut left = vec![0.0f32; frames];
        let mut right = vec![0.0f32; frames];

        // Each lane alone, then all four: what the audio thread does, block by block.
        let mut level = |lane: Option<usize>, left: &mut [f32], right: &mut [f32]| {
            left.fill(0.0);
            right.fill(0.0);
            let ((), allocs) = watching(|| {
                p.poll(&slot);
                p.sync(sounds, [1.0; LANES], [0.0; LANES]);
                for l in 0..LANES {
                    if lane.is_none_or(|x| x == l) {
                        p.note_on(l, [60, 40, 72, 64][l], 0.8);
                    }
                }
                for b in 0..frames / 512 {
                    p.render(left, right, b * 512, (b + 1) * 512, 1.0);
                }
                for l in 0..LANES {
                    p.note_off(l, [60, 40, 72, 64][l]);
                }
                p.reset();
                for b in 0..frames / 512 {
                    p.render(left, right, b * 512, (b + 1) * 512, 0.0);
                }
            });
            (rms(left), allocs)
        };
        let mut out = Vec::new();
        for lane in [Some(0), Some(1), Some(2), Some(3), None] {
            let (r, allocs) = level(lane, &mut left, &mut right);
            eprintln!("lane {lane:?}: rms {r:.4}, allocations while playing: {allocs}");
            out.push((r, allocs));
        }
        assert!(p.plays(sounds[0]));
        assert!(slot.lock().pending.is_none(), "the synthesizer was taken");
        for (r, _) in &out {
            assert!(*r > 0.005, "too quiet: {r}");
            assert!(*r < 0.7, "too loud: {r}");
        }
        // Playing allocates nothing, the hand-over included.
        for (_, allocs) in &out {
            assert_eq!(*allocs, 0);
        }
    }
}
