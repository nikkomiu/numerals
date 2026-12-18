//! Numerals: a CLAP plugin that builds chord progressions by scale degree and plays them to
//! other tracks as MIDI.
//!
//! Threads: the editor owns edits and publishes immutable snapshots; the audio thread plays the
//! newest snapshot and is the only thread that talks to the host's event queues. Playback never
//! depends on the editor window.

use host::{EditorState, RepaintNotifier};
use nice_plug::prelude::*;
use numerals_model::PlayMode;
use numerals_sequencer::{
    BlockInfo, HostTransport, MAX_INPUT_EVENTS, NoteOut, Sequencer, Snapshot,
};
use std::sync::Arc;
use std::sync::atomic::Ordering;

pub mod app;
#[cfg(all(target_os = "macos", feature = "app-store"))]
mod bookmarks;
mod editor;
#[cfg(embedded)]
pub mod embedded;
pub mod fonts;
mod fsio;
pub mod host;
pub mod library;
pub mod look;
pub mod midi_profile;
mod notes;
pub mod packs;
pub mod prefs;
mod shared;
pub mod shortcuts;
mod soundfont;
mod synth;
pub mod update;

use shared::{
    AUDITION_QUEUE, AuditionMsg, INPUT_QUEUE, InputMsg, Shared, SongState, SongStore, Status,
};
use synth::PreviewSynth;

/// Host-visible, automatable parameters. Everything else is song state.
#[derive(Params)]
pub struct NumeralsParams {
    #[id = "chord_oct"]
    pub chord_octave: IntParam,
    #[id = "bass_oct"]
    pub bass_octave: IntParam,
    #[id = "melody_oct"]
    pub melody_octave: IntParam,
    #[id = "velocity"]
    pub velocity: IntParam,
    #[id = "preview_vol"]
    pub preview_volume: FloatParam,

    /// Which section plays: 0 follows the section open in the editor, 1 and up pick one.
    #[id = "section"]
    pub section: IntParam,
    /// Where the song starts on the host timeline, added to each section's own start.
    #[id = "start_bars"]
    pub start_bars: IntParam,
    #[id = "start_beats"]
    pub start_beats: IntParam,
    /// Preview level of each lane, on top of the mixer's own level.
    #[id = "chord_lvl"]
    pub chord_level: FloatParam,
    #[id = "bass_lvl"]
    pub bass_level: FloatParam,
    #[id = "melody_lvl"]
    pub melody_level: FloatParam,
    #[id = "piano_lvl"]
    pub piano_level: FloatParam,
    /// A muted lane plays nothing, on MIDI or in the preview.
    #[id = "chord_mute"]
    pub chord_mute: BoolParam,
    #[id = "bass_mute"]
    pub bass_mute: BoolParam,
    #[id = "melody_mute"]
    pub melody_mute: BoolParam,
    #[id = "piano_mute"]
    pub piano_mute: BoolParam,

    /// The song, stored in the host project as versioned JSON.
    #[persist = "song"]
    pub song: SongState,

    /// Which panels are shown, saved with the host project.
    #[persist = "ui"]
    pub ui: prefs::PrefsState,
}

/// A lane level: 0 dB is the mixer's own level, down to silence at -60 dB.
fn lane_level(name: &str) -> FloatParam {
    FloatParam::new(
        name,
        1.0,
        FloatRange::Skewed {
            min: util::db_to_gain(-60.0),
            max: util::db_to_gain(0.0),
            factor: FloatRange::gain_skew_factor(-60.0, 0.0),
        },
    )
    .with_smoother(SmoothingStyle::Logarithmic(30.0))
    .with_unit(" dB")
    .with_value_to_string(formatters::v2s_f32_gain_to_db(1))
    .with_string_to_value(formatters::s2v_f32_gain_to_db())
}

impl NumeralsParams {
    fn new(store: Arc<SongStore>, prefs: Arc<prefs::PrefsStore>) -> Self {
        NumeralsParams {
            chord_octave: IntParam::new("Chord octave", 0, IntRange::Linear { min: -2, max: 2 }),
            bass_octave: IntParam::new("Bass octave", 0, IntRange::Linear { min: -2, max: 2 }),
            melody_octave: IntParam::new("Melody octave", 0, IntRange::Linear { min: -2, max: 2 }),
            velocity: IntParam::new("Velocity", 80, IntRange::Linear { min: 1, max: 127 }),
            preview_volume: FloatParam::new(
                "Preview volume",
                util::db_to_gain(-12.0),
                FloatRange::Skewed {
                    min: util::db_to_gain(-60.0),
                    max: util::db_to_gain(0.0),
                    factor: FloatRange::gain_skew_factor(-60.0, 0.0),
                },
            )
            .with_smoother(SmoothingStyle::Logarithmic(30.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_gain_to_db(1))
            .with_string_to_value(formatters::s2v_f32_gain_to_db()),
            section: IntParam::new("Section", 0, IntRange::Linear { min: 0, max: 64 })
                .with_value_to_string(Arc::new(|v| match v {
                    0 => "Editor".to_string(),
                    n => format!("Section {n}"),
                }))
                .with_string_to_value(Arc::new(|s| {
                    let s = s.trim().to_lowercase();
                    if s == "editor" {
                        Some(0)
                    } else {
                        s.trim_start_matches("section").trim().parse().ok()
                    }
                })),
            start_bars: IntParam::new(
                "Start offset (bars)",
                0,
                IntRange::Linear { min: 0, max: 255 },
            ),
            start_beats: IntParam::new(
                "Start offset (beats)",
                0,
                IntRange::Linear { min: 0, max: 11 },
            ),
            chord_level: lane_level("Chords level"),
            bass_level: lane_level("Bass level"),
            melody_level: lane_level("Melody level"),
            piano_level: lane_level("Piano level"),
            chord_mute: BoolParam::new("Chords mute", false),
            bass_mute: BoolParam::new("Bass mute", false),
            melody_mute: BoolParam::new("Melody mute", false),
            piano_mute: BoolParam::new("Piano mute", false),
            song: SongState(store),
            ui: prefs::PrefsState(prefs),
        }
    }
}

/// Most audio-relevant note events per block (matches the sequencer's limit).
const MAX_AUDIO_EVENTS: usize = numerals_sequencer::engine::MAX_BLOCK_EVENTS;

pub struct Numerals {
    params: Arc<NumeralsParams>,
    shared: Arc<Shared>,
    editor_state: Arc<EditorState>,
    repaint: RepaintNotifier,

    snapshot_rx: triple_buffer::Output<Snapshot>,
    audition_rx: rtrb::Consumer<AuditionMsg>,
    input_tx: rtrb::Producer<InputMsg>,
    /// MIDI input notes this block: (frame, on, key, velocity).
    input_events: [(u32, bool, u8, f32); MAX_INPUT_EVENTS],
    /// How many of `input_events` are filled this block.
    n_input: usize,
    sequencer: Sequencer,
    synth: PreviewSynth,
    /// Lanes that use a sound-pack instrument play here instead of `synth`.
    pack: soundfont::PackPlayer,
    sample_rate: f32,
    /// Events for the preview synth this block: (frame, on, lane, key, channel, note id,
    /// velocity).
    audio_events: [(u32, bool, usize, u8, u8, i32, f32); MAX_AUDIO_EVENTS],
    last_status: numerals_sequencer::Status,

    editor: Option<editor::NumeralsEditor>,
}

impl Default for Numerals {
    fn default() -> Self {
        let (store, snapshot_rx) = SongStore::new();
        let (audition_tx, audition_rx) = rtrb::RingBuffer::new(AUDITION_QUEUE);
        let (input_tx, input_rx) = rtrb::RingBuffer::new(INPUT_QUEUE);
        let prefs = Arc::new(prefs::PrefsStore::default());
        // The settings file is shared with the standalone app. A project the host restores
        // replaces these with the ones it saved.
        prefs.set(app::saved_prefs());
        let shared = Arc::new(Shared {
            store: store.clone(),
            status: Status::default(),
            preview_playing: Default::default(),
            audition_tx: parking_lot::Mutex::new(audition_tx),
            held: Default::default(),
            input_listen: Default::default(),
            input_rx: parking_lot::Mutex::new(input_rx),
            prefs: prefs.clone(),
            standalone: Default::default(),
            sample_rate: Default::default(),
            sound_slot: Default::default(),
        });
        let params = Arc::new(NumeralsParams::new(store, prefs));
        let editor_state = editor::default_state();
        let repaint = RepaintNotifier::new();
        let editor = Some(editor::NumeralsEditor::new(shared.clone(), params.clone()));
        Numerals {
            params,
            shared,
            editor_state,
            repaint,
            snapshot_rx,
            audition_rx,
            input_tx,
            input_events: [(0, false, 0, 0.0); MAX_INPUT_EVENTS],
            n_input: 0,
            sequencer: Sequencer::new(),
            synth: PreviewSynth::new(48_000.0),
            pack: Default::default(),
            sample_rate: 48_000.0,
            audio_events: [(0, false, 0, 0, 0, 0, 0.0); MAX_AUDIO_EVENTS],
            last_status: Default::default(),
            editor,
        }
    }
}

impl Numerals {
    /// Set the sample rate and the largest block `run_block` will be given.
    pub fn prepare(&mut self, sample_rate: f32, max_block: u32) {
        self.sample_rate = sample_rate;
        self.synth.set_sample_rate(sample_rate);
        self.pack.prepare(max_block.max(64) as usize);
        // The editor rebuilds the pack's synthesizer for this rate.
        self.shared
            .sample_rate
            .store(sample_rate.round() as u32, Ordering::Relaxed);
    }

    /// Take one note from a MIDI input: track held keys, echo it through the melody lane and
    /// keep it for the editor. Call before `run_block`, in the order the notes arrived.
    pub fn note_input(&mut self, frame: u32, on: bool, key: u8, vel: f32) {
        self.shared.held.set(key, on);
        self.sequencer.input_note(frame, on, key, vel);
        if self.n_input < MAX_INPUT_EVENTS {
            self.input_events[self.n_input] = (frame, on, key, vel);
            self.n_input += 1;
        }
    }

    /// Run the sequencer and the preview sounds for one block, filling `channels` (left and
    /// right) with audio. `send` gets each note that goes out as MIDI. This is what the plugin's
    /// `process` and the Android app's audio callback both run.
    pub fn run_block(
        &mut self,
        channels: &mut [&mut [f32]],
        frames: u32,
        host: HostTransport,
        send: &mut dyn FnMut(&NoteOut),
    ) {
        // Auditions from the editor.
        while let Ok(msg) = self.audition_rx.pop() {
            match msg {
                AuditionMsg::Start { what, beats } => self.sequencer.audition_start(what, beats),
                AuditionMsg::Stop => self.sequencer.audition_stop(),
            }
        }

        let snap = self.snapshot_rx.read();
        // The standalone wrapper reports a transport that always plays, so the app ignores it
        // and runs from its own play button and tempo.
        let host = if self.shared.standalone.load(Ordering::Relaxed) {
            HostTransport::default()
        } else {
            host
        };
        let info = BlockInfo {
            frames,
            sample_rate: self.sample_rate as f64,
            chord_octave: self.params.chord_octave.value() as i8,
            bass_octave: self.params.bass_octave.value() as i8,
            melody_octave: self.params.melody_octave.value() as i8,
            velocity: self.params.velocity.value() as f32 / 127.0,
            preview_playing: self.shared.preview_playing.load(Ordering::Relaxed),
            // 0 follows the editor; 1 and up are section numbers.
            section: (self.params.section.value() as usize).checked_sub(1),
            start_bars: self.params.start_bars.value() as u32,
            start_beats: self.params.start_beats.value() as u32,
            muted: [
                self.params.chord_mute.value(),
                self.params.bass_mute.value(),
                self.params.melody_mute.value(),
                self.params.piano_mute.value(),
            ],
        };

        let audio_events = &mut self.audio_events;
        let mut n_audio = 0usize;
        let status = self
            .sequencer
            .process(snap, &host, &info, &mut |e: NoteOut| {
                if e.midi {
                    send(&e);
                }
                if e.audio && n_audio < MAX_AUDIO_EVENTS {
                    audio_events[n_audio] = (
                        e.frame,
                        e.on,
                        e.lane.index(),
                        e.key,
                        e.channel,
                        e.note_id,
                        e.velocity,
                    );
                    n_audio += 1;
                }
            });

        // Render the preview synth and the sound pack, split at each event.
        let gain = self.params.preview_volume.smoothed.next_step(frames);
        let mut lane_gains = self.shared.prefs.levels.get();
        lane_gains[0] *= self.params.chord_level.smoothed.next_step(frames);
        lane_gains[1] *= self.params.bass_level.smoothed.next_step(frames);
        lane_gains[2] *= self.params.melody_level.smoothed.next_step(frames);
        lane_gains[3] *= self.params.piano_level.smoothed.next_step(frames);
        self.pack.poll(&self.shared.sound_slot);
        let sounds: [numerals_model::Sound; numerals_model::LANES] =
            std::array::from_fn(|i| snap.lanes[i].sound);
        let lane_pans = self.shared.prefs.pans.get();
        self.pack.sync(sounds, lane_gains, lane_pans);
        for ch in channels.iter_mut() {
            ch.fill(0.0);
        }
        if channels.len() >= 2 {
            let (l, r) = channels.split_at_mut(1);
            let (left, right) = (&mut *l[0], &mut *r[0]);
            let mut pos = 0usize;
            for &(frame, on, lane, key, channel, id, vel) in &self.audio_events[..n_audio] {
                let f = (frame as usize).min(frames as usize);
                self.synth
                    .render(left, right, pos, f, gain, lane_gains, lane_pans);
                self.pack.render(left, right, pos, f, gain);
                pos = f;
                if on {
                    if self.pack.plays(sounds[lane]) {
                        self.pack.note_on(lane, key, vel);
                    } else {
                        self.synth.note_on(lane, key, channel, id, vel);
                    }
                } else {
                    // Both, in case the lane's sound changed while the note held.
                    self.synth.note_off(key, channel, id);
                    self.pack.note_off(lane, key);
                }
            }
            self.synth.render(
                left,
                right,
                pos,
                frames as usize,
                gain,
                lane_gains,
                lane_pans,
            );
            self.pack.render(left, right, pos, frames as usize, gain);
        }

        let n_input = std::mem::take(&mut self.n_input);
        // Input notes for the editor, placed in the active section.
        if self.shared.input_listen.load(Ordering::Relaxed) {
            let sec = snap.active_section();
            let bpf = status.tempo / 60.0 / self.sample_rate as f64;
            for &(frame, on, key, vel) in &self.input_events[..n_input] {
                let beat = match (status.playing, status.section_beat, sec) {
                    (true, Some(b), Some(sec)) => {
                        let b = b + frame as f64 * bpf;
                        match sec.play_mode {
                            PlayMode::Loop => b.rem_euclid(sec.len),
                            PlayMode::Once if b < sec.len => b,
                            PlayMode::Once => f64::NAN,
                        }
                    }
                    _ => f64::NAN,
                };
                let _ = self.input_tx.push(InputMsg {
                    on,
                    key,
                    velocity: (vel * 127.0).round().clamp(1.0, 127.0) as u8,
                    beat,
                    section: sec.map_or(0, |s| s.id),
                });
            }
        }

        self.shared.status.store(&status);
        if (status != self.last_status || n_input > 0) && self.editor_state.is_open() {
            self.repaint.request_repaint();
        }
        self.last_status = status;
    }
}

#[cfg(not(embedded))]
impl Plugin for Numerals {
    const NAME: &'static str = "Numerals";
    const VENDOR: &'static str = "Numerals contributors";
    const URL: &'static str = env!("CARGO_PKG_REPOSITORY");
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];

    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;
    const MIDI_OUTPUT: MidiConfig = MidiConfig::Basic;

    type Editor = nice_plug_egui::EguiEditor<editor::NumeralsEditor>;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        let app = self.editor.take()?;
        editor::create(self.editor_state.clone(), self.repaint.clone(), app)
    }

    fn activate(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        context: &mut impl ActivateContext<Self>,
    ) -> bool {
        if context.plugin_api() == PluginApi::Standalone
            && !self.shared.standalone.swap(true, Ordering::AcqRel)
        {
            app::restore_session(&self.shared);
        }
        self.prepare(buffer_config.sample_rate, buffer_config.max_buffer_size);
        true
    }

    fn reset(&mut self) {
        self.synth.reset();
        self.pack.reset();
        self.sequencer = Sequencer::new();
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let frames = buffer.samples() as u32;

        // MIDI input: track held keys, echo through the melody lane, and keep for the editor.
        self.n_input = 0;
        while let Some(event) = context.next_event() {
            let (frame, on, key, vel) = match event {
                NoteEvent::NoteOn {
                    timing,
                    key,
                    velocity,
                    ..
                } => (timing, velocity > 0.0, key, velocity),
                NoteEvent::NoteOff { timing, key, .. } => (timing, false, key, 0.0),
                _ => continue,
            };
            // A wildcard key (any note) has no pitch to track.
            let Some(key) = key.number() else { continue };
            self.note_input(frame, on, key, vel);
        }

        let t = context.transport();
        let host = HostTransport {
            playing: t.playing,
            tempo: t.tempo,
            pos_beats: t.pos_beats(),
            time_sig: match (t.time_sig_numerator, t.time_sig_denominator) {
                (Some(n), Some(d)) => Some((n, d)),
                _ => None,
            },
        };
        self.run_block(buffer.as_slice(), frames, host, &mut |e| {
            send_note(context, e)
        });

        // Keep processing while silent: the sequence must run with no audio input.
        ProcessStatus::KeepAlive
    }

    fn deactivate(&mut self) {
        // Nothing can reach the host after deactivation; drop sounding notes so a restart is
        // clean.
        self.sequencer = Sequencer::new();
        self.synth.reset();
        self.pack.reset();
        self.shared.held.clear();
    }
}

#[cfg(not(embedded))]
fn send_note<P: Plugin>(context: &mut impl ProcessContext<P>, e: &NoteOut) {
    use nice_plug::midi::{Channel, Key, VoiceID};
    let voice_id = VoiceID::ID(e.note_id);
    let channel = Channel::Number(e.channel);
    let key = Key::Number(e.key);
    let event = if e.on {
        NoteEvent::NoteOn {
            timing: e.frame,
            voice_id,
            channel,
            key,
            velocity: e.velocity,
        }
    } else {
        NoteEvent::NoteOff {
            timing: e.frame,
            voice_id,
            channel,
            key,
            velocity: 0.0,
        }
    };
    // A full host queue drops the event; nothing else can be done on the audio thread.
    let _ = context.try_send_event(event);
}

#[cfg(not(embedded))]
impl ClapPlugin for Numerals {
    const CLAP_ID: &'static str = "io.github.nikkomiu.numerals";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("Build chord progressions by scale degree and play them to other tracks as MIDI");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Synthesizer,
        ClapFeature::Stereo,
        ClapFeature::Utility,
    ];
}

#[cfg(not(embedded))]
nice_export_clap!(Numerals);
