//! The sequencer: one call per audio block turns a transport position into note events.
//!
//! Real-time rules: no allocation, no locking, no blocking. All storage is fixed-size and lives
//! in [`Sequencer`].

use crate::snapshot::{CompiledSection, LaneOut, Snapshot};
use numerals_model::{LANES, Lane, PlayMode};
use numerals_theory::Voicing;

/// Most notes that can sound at once (two lanes of a 13th chord plus auditions, with room).
pub const MAX_SOUNDING: usize = 64;
/// Most events one block can produce.
pub const MAX_BLOCK_EVENTS: usize = 512;
/// Most MIDI input notes taken per block.
pub const MAX_INPUT_EVENTS: usize = 128;

/// Something to audition from the editor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Audition {
    /// A chord on the chord and bass lanes.
    Chord(Voicing),
    /// One melody note (MIDI key before the melody octave) on the melody lane.
    Note(i16),
    /// A key of the on-screen piano, played as it is through the piano's output
    /// ([`Snapshot::piano_lane`]).
    Piano(u8),
}

const EPS: f64 = 1e-9;

/// One note event for the plugin layer to send as MIDI and/or to the preview synth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteOut {
    /// Sample offset within the block.
    pub frame: u32,
    pub on: bool,
    pub lane: Lane,
    /// 0..=15.
    pub channel: u8,
    pub key: u8,
    /// 0.0..=1.0.
    pub velocity: f32,
    pub note_id: i32,
    /// Send to the host's note output.
    pub midi: bool,
    /// Play through the preview synth.
    pub audio: bool,
}

/// What the host gives us this block. Every field the host may leave out is an `Option`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HostTransport {
    pub playing: bool,
    pub tempo: Option<f64>,
    /// Song position in quarter notes.
    pub pos_beats: Option<f64>,
    /// Time signature (numerator, denominator).
    pub time_sig: Option<(i32, i32)>,
}

/// Per-block settings from parameters and the GUI.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockInfo {
    pub frames: u32,
    pub sample_rate: f64,
    pub chord_octave: i8,
    pub bass_octave: i8,
    pub melody_octave: i8,
    /// 0.0..=1.0.
    pub velocity: f32,
    /// The editor's own play button, used when unlinked.
    pub preview_playing: bool,
    /// Play this section (by index) instead of the one open in the editor. An index past the
    /// last section is ignored.
    pub section: Option<usize>,
    /// Shift every section's start on the host timeline later by this many host bars...
    pub start_bars: u32,
    /// ...and this many host beats. Only used when following the host's transport.
    pub start_beats: u32,
    /// Silence a lane (chords, bass, melody, piano): its notes stop and none start.
    pub muted: [bool; LANES],
}

impl Default for BlockInfo {
    fn default() -> Self {
        BlockInfo {
            frames: 0,
            sample_rate: 48_000.0,
            chord_octave: 0,
            bass_octave: 0,
            melody_octave: 0,
            velocity: 80.0 / 127.0,
            preview_playing: false,
            section: None,
            start_bars: 0,
            start_beats: 0,
            muted: [false; LANES],
        }
    }
}

/// Where the clock came from this block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClockSource {
    #[default]
    Host,
    /// Unlinked: the song's own tempo and the editor's play button.
    Internal,
    /// Linked, but the host gave no tempo or position, so we behave as unlinked.
    NoTransport,
}

/// State reported back to the GUI after each block.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Status {
    pub source: ClockSource,
    pub playing: bool,
    pub tempo: f64,
    /// Position in the active section at block start, in quarter notes.
    pub section_beat: Option<f64>,
    /// Host position at block start, in quarter notes.
    pub host_beat: Option<f64>,
    /// Host time signature, if given.
    pub time_sig: Option<(i32, i32)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    /// From the sequence; the value is the event index in the active section.
    Sequence(u32),
    /// From the melody; the value is the note index in the active section.
    Melody(u32),
    Audition,
    /// Echo of a note from the MIDI input; the value is the input key.
    Input(u8),
}

impl Source {
    fn sequenced(self) -> bool {
        matches!(self, Source::Sequence(_) | Source::Melody(_))
    }
}

#[derive(Debug, Clone, Copy)]
struct Sounding {
    source: Source,
    lane: Lane,
    channel: u8,
    key: u8,
    note_id: i32,
    midi: bool,
    audio: bool,
}

/// The sequencer state. Create once, call [`Sequencer::process`] every block.
pub struct Sequencer {
    sounding: [Option<Sounding>; MAX_SOUNDING],
    events: [NoteOut; MAX_BLOCK_EVENTS],
    n_events: usize,
    next_note_id: i32,

    last_end: Option<f64>,
    last_version: Option<u64>,
    last_active: usize,
    last_offset: (u32, u32),
    last_muted: [bool; LANES],
    last_source: ClockSource,
    internal_beat: f64,
    internal_running: bool,
    last_tempo: f64,

    /// The section end fell on the last block's boundary; flush at this block's frame 0.
    wrap_pending: bool,

    pending_audition: Option<(Audition, Option<f64>)>,
    input: [(u32, bool, u8, f32); MAX_INPUT_EVENTS],
    n_input: usize,
    pending_audition_stop: bool,
    audition_frames_left: Option<u64>,
}

impl Default for Sequencer {
    fn default() -> Self {
        Sequencer::new()
    }
}

const EMPTY_EVENT: NoteOut = NoteOut {
    frame: 0,
    on: false,
    lane: Lane::Chords,
    channel: 0,
    key: 0,
    velocity: 0.0,
    note_id: 0,
    midi: false,
    audio: false,
};

impl Sequencer {
    pub fn new() -> Self {
        Sequencer {
            sounding: [None; MAX_SOUNDING],
            events: [EMPTY_EVENT; MAX_BLOCK_EVENTS],
            n_events: 0,
            next_note_id: 1,
            last_end: None,
            last_version: None,
            last_active: 0,
            last_offset: (0, 0),
            last_muted: [false; LANES],
            last_source: ClockSource::Host,
            internal_beat: 0.0,
            internal_running: false,
            last_tempo: 120.0,
            wrap_pending: false,
            pending_audition: None,
            input: [(0, false, 0, 0.0); MAX_INPUT_EVENTS],
            n_input: 0,
            pending_audition_stop: false,
            audition_frames_left: None,
        }
    }

    /// Start auditioning at the next block's frame 0. With `beats`, it stops after that many
    /// quarter notes; without, it holds until [`Sequencer::audition_stop`].
    pub fn audition_start(&mut self, what: Audition, beats: Option<f64>) {
        self.pending_audition = Some((what, beats));
    }

    /// Queue a note from the MIDI input for the next [`Sequencer::process`] call. When the
    /// snapshot has input echo on, it is played through the melody lane at `frame`.
    pub fn input_note(&mut self, frame: u32, on: bool, key: u8, velocity: f32) {
        if self.n_input < MAX_INPUT_EVENTS {
            self.input[self.n_input] = (frame, on, key.min(127), velocity);
            self.n_input += 1;
        }
    }

    /// Stop any audition at the next block's frame 0.
    pub fn audition_stop(&mut self) {
        self.pending_audition = None;
        self.pending_audition_stop = true;
    }

    /// Number of notes currently sounding.
    pub fn sounding_count(&self) -> usize {
        self.sounding.iter().filter(|s| s.is_some()).count()
    }

    /// Turn every note off now, for deactivation. Events go straight to `out`.
    pub fn panic(&mut self, out: &mut impl FnMut(NoteOut)) {
        self.n_events = 0;
        self.flush(0, |_| true);
        self.audition_frames_left = None;
        self.last_end = None;
        self.emit(out);
    }

    /// Process one block.
    pub fn process(
        &mut self,
        snap: &Snapshot,
        host: &HostTransport,
        info: &BlockInfo,
        out: &mut impl FnMut(NoteOut),
    ) -> Status {
        self.n_events = 0;
        let frames = info.frames.max(1);
        let sr = if info.sample_rate > 0.0 {
            info.sample_rate
        } else {
            48_000.0
        };

        // 1. Pick the clock.
        let host_ok = host.tempo.is_some() && host.pos_beats.is_some();
        let source = match (snap.linked, host_ok) {
            (true, true) => ClockSource::Host,
            (true, false) => ClockSource::NoTransport,
            (false, _) => ClockSource::Internal,
        };
        let (playing, tempo, pos) = match source {
            ClockSource::Host => (
                host.playing,
                host.tempo.unwrap_or(120.0).clamp(1.0, 1000.0),
                host.pos_beats.unwrap_or(0.0),
            ),
            _ => {
                if info.preview_playing && !self.internal_running {
                    self.internal_beat = 0.0;
                }
                self.internal_running = info.preview_playing;
                (
                    info.preview_playing,
                    snap.tempo.clamp(1.0, 1000.0),
                    self.internal_beat,
                )
            }
        };
        self.last_tempo = tempo;

        // The section that plays: the automated one, or the one open in the editor.
        let active = info
            .section
            .filter(|&i| i < snap.sections.len())
            .unwrap_or(snap.active);
        let offset = (info.start_bars, info.start_beats);
        // Lanes that are muted play nothing; a lane just muted lets go of its notes.
        let mut lanes = snap.lanes;
        for (i, lane) in lanes.iter_mut().enumerate() {
            if info.muted[i] {
                lane.midi_out = false;
                lane.audio = false;
                if !self.last_muted[i] {
                    self.flush_lane(0, Lane::ALL[i]);
                }
            }
        }
        self.last_muted = info.muted;

        // 2. Song, section, or link changes flush every sequenced note. Moving to another
        //    section or start (as automation does) also picks up what sustains there.
        let moved = self.last_active != active || self.last_offset != offset;
        let changed =
            self.last_version != Some(snap.version) || moved || self.last_source != source;
        if changed {
            self.flush(0, |s| s.sequenced());
            self.last_end = None;
        }
        self.last_version = Some(snap.version);
        self.last_active = active;
        self.last_offset = offset;
        self.last_source = source;

        // 3. Auditions at frame 0.
        if self.pending_audition_stop || self.pending_audition.is_some() {
            self.flush(0, |s| s == Source::Audition);
            self.audition_frames_left = None;
            self.pending_audition_stop = false;
        }
        if let Some((what, beats)) = self.pending_audition.take() {
            match what {
                Audition::Chord(voicing) => {
                    self.start_notes(0, &voicing, Source::Audition, &lanes, info)
                }
                Audition::Note(key) => {
                    self.start_melody_note(0, key, info.velocity, Source::Audition, &lanes, info)
                }
                Audition::Piano(key) => {
                    let lane = snap.piano_lane;
                    let cfg = lanes[lane.index()];
                    if (cfg.midi_out || cfg.audio) && key <= 127 {
                        self.note_on(0, lane, cfg, key, Source::Audition, info.velocity);
                    }
                }
            }
            self.audition_frames_left =
                beats.map(|b| (b.max(0.0) * 60.0 / tempo * sr).round() as u64);
        }
        if let Some(left) = self.audition_frames_left {
            if left < frames as u64 {
                self.flush(left as u32, |s| s == Source::Audition);
                self.audition_frames_left = None;
            } else {
                self.audition_frames_left = Some(left - frames as u64);
            }
        }

        // 4. MIDI input echo through the melody lane. Without echo, notes still sounding are
        //    let go so none hang.
        let n_input = std::mem::take(&mut self.n_input);
        for i in 0..n_input {
            let (frame, on, key, vel) = self.input[i];
            let frame = frame.min(frames - 1);
            self.flush(frame, |s| s == Source::Input(key));
            if on && snap.echo_input {
                let lane = lanes[Lane::Melody.index()];
                if lane.midi_out || lane.audio {
                    self.note_on(frame, Lane::Melody, lane, key, Source::Input(key), vel);
                }
            }
        }
        if !snap.echo_input {
            self.flush(0, |s| matches!(s, Source::Input(_)));
        }

        let (bar_q, beat_q) = match host.time_sig {
            Some((n, d)) if n > 0 && d > 0 => (n as f64 * 4.0 / d as f64, 4.0 / d as f64),
            _ => (4.0, 1.0),
        };

        let mut status = Status {
            source,
            playing,
            tempo,
            section_beat: None,
            host_beat: if source == ClockSource::Host {
                host.pos_beats
            } else {
                None
            },
            time_sig: host.time_sig,
        };

        // 5. Stopped: silence the sequence.
        if !playing {
            self.flush(0, |s| s.sequenced());
            self.last_end = None;
            self.wrap_pending = false;
            self.emit(out);
            return status;
        }

        // 6. Work out this block's beat range. A continuous block starts exactly where the last
        //    one ended, so event boundaries are never missed or played twice.
        let beats_per_frame = tempo / 60.0 / sr;
        let tolerance = beats_per_frame * 2.0 + EPS;
        let mut chase = moved;
        let b0 = match self.last_end {
            Some(e) if (pos - e).abs() <= tolerance => {
                if self.wrap_pending {
                    self.flush(0, |s| s.sequenced());
                }
                e
            }
            _ => {
                // Started, seeked, or looped by the host.
                self.flush(0, |s| s.sequenced());
                chase = true;
                pos
            }
        };
        self.wrap_pending = false;
        let b1 = b0 + frames as f64 * beats_per_frame;

        if let Some(sec) = snap.sections.get(active) {
            let hs = match source {
                ClockSource::Host => {
                    sec.host_start.to_quarters(bar_q, beat_q)
                        + info.start_bars as f64 * bar_q
                        + info.start_beats as f64 * beat_q
                }
                _ => 0.0,
            };
            // The editor shows its own section; a position in another one means nothing there.
            if active == snap.active {
                status.section_beat = section_position(sec, b0 - hs);
            }
            self.run_range(
                sec,
                &lanes,
                info,
                hs,
                b0,
                b1,
                beats_per_frame,
                frames,
                chase,
            );
        }

        self.last_end = Some(b1);
        if source != ClockSource::Host {
            self.internal_beat = b1;
        }
        self.emit(out);
        status
    }

    #[allow(clippy::too_many_arguments)]
    fn run_range(
        &mut self,
        sec: &CompiledSection,
        lanes: &[LaneOut; LANES],
        info: &BlockInfo,
        hs: f64,
        b0: f64,
        b1: f64,
        bpf: f64,
        frames: u32,
        chase: bool,
    ) {
        let len = sec.len;
        if len <= EPS {
            return;
        }
        let frame_at = |host_beat: f64| -> u32 {
            let f = ((host_beat - b0) / bpf).round();
            f.clamp(0.0, (frames - 1) as f64) as u32
        };

        let mut cur = b0;
        let mut first = true;
        while cur < b1 - EPS {
            let rel = cur - hs;
            if rel < -EPS {
                // Before the section's host start: nothing plays.
                cur = b1.min(hs);
                first = false;
                continue;
            }
            let rel = rel.max(0.0);
            let pos = match sec.play_mode {
                PlayMode::Loop => rel.rem_euclid(len),
                PlayMode::Once => {
                    if rel >= len - EPS {
                        break;
                    }
                    rel
                }
            };
            let seg = (b1 - cur).min(len - pos);
            let s0 = pos;
            let s1 = pos + seg;
            let seg_start_host = cur;
            let to_host = |sb: f64| seg_start_host + (sb - s0);

            if chase && first {
                for (i, ev) in sec.events.iter().enumerate() {
                    if ev.start < s0 - EPS && s0 < ev.end - EPS {
                        self.start_notes(
                            frame_at(cur),
                            &ev.voicing,
                            Source::Sequence(i as u32),
                            lanes,
                            info,
                        );
                    }
                }
                for (i, n) in sec.melody.iter().enumerate() {
                    if n.start < s0 - EPS && s0 < n.end - EPS {
                        self.start_melody_note(
                            frame_at(cur),
                            n.key,
                            n.velocity,
                            Source::Melody(i as u32),
                            lanes,
                            info,
                        );
                    }
                }
            }
            first = false;

            for (i, ev) in sec.events.iter().enumerate() {
                if ev.start >= s1 - EPS {
                    break;
                }
                if ev.start >= s0 - EPS && ev.start < s1 - EPS {
                    self.start_notes(
                        frame_at(to_host(ev.start)),
                        &ev.voicing,
                        Source::Sequence(i as u32),
                        lanes,
                        info,
                    );
                }
                if ev.end >= s0 - EPS && ev.end < s1 - EPS {
                    let idx = i as u32;
                    self.flush(frame_at(to_host(ev.end)), |s| s == Source::Sequence(idx));
                }
            }

            for (i, n) in sec.melody.iter().enumerate() {
                if n.start >= s1 - EPS {
                    break;
                }
                // A note's end comes before a new note's start at the same frame.
                if n.end >= s0 - EPS && n.end < s1 - EPS {
                    let idx = i as u32;
                    self.flush(frame_at(to_host(n.end)), |s| s == Source::Melody(idx));
                }
            }
            for (i, n) in sec.melody.iter().enumerate() {
                if n.start >= s1 - EPS {
                    break;
                }
                if n.start >= s0 - EPS && n.start < s1 - EPS {
                    self.start_melody_note(
                        frame_at(to_host(n.start)),
                        n.key,
                        n.velocity,
                        Source::Melody(i as u32),
                        lanes,
                        info,
                    );
                }
            }

            if s1 >= len - EPS {
                // Reached the section end: loop jump or the end of a play-once section. If the
                // end falls on this block's last edge, it belongs to the next block's frame 0.
                let f = ((to_host(len) - b0) / bpf).round();
                if f < frames as f64 {
                    self.flush(f.max(0.0) as u32, |s| s.sequenced());
                } else {
                    self.wrap_pending = true;
                }
            }
            cur += seg;
        }
    }

    fn start_notes(
        &mut self,
        frame: u32,
        v: &Voicing,
        source: Source,
        lanes: &[LaneOut; LANES],
        info: &BlockInfo,
    ) {
        let chord_lane = lanes[Lane::Chords.index()];
        if chord_lane.midi_out || chord_lane.audio {
            for &n in v.notes() {
                let key = n as i16 + 12 * info.chord_octave as i16;
                if (0..=127).contains(&key) {
                    self.note_on(
                        frame,
                        Lane::Chords,
                        chord_lane,
                        key as u8,
                        source,
                        info.velocity,
                    );
                }
            }
        }
        let bass_lane = lanes[Lane::Bass.index()];
        if (bass_lane.midi_out || bass_lane.audio)
            && let Some(b) = v.bass
        {
            let key = b as i16 + 12 * info.bass_octave as i16;
            if (0..=127).contains(&key) {
                self.note_on(
                    frame,
                    Lane::Bass,
                    bass_lane,
                    key as u8,
                    source,
                    info.velocity,
                );
            }
        }
    }

    fn start_melody_note(
        &mut self,
        frame: u32,
        key: i16,
        velocity: f32,
        source: Source,
        lanes: &[LaneOut; LANES],
        info: &BlockInfo,
    ) {
        let lane = lanes[Lane::Melody.index()];
        let key = key + 12 * info.melody_octave as i16;
        if (lane.midi_out || lane.audio) && (0..=127).contains(&key) {
            self.note_on(frame, Lane::Melody, lane, key as u8, source, velocity);
        }
    }

    fn note_on(
        &mut self,
        frame: u32,
        lane: Lane,
        cfg: LaneOut,
        key: u8,
        source: Source,
        velocity: f32,
    ) {
        // The same key on the same channel and lane must not stack: end the old note first.
        for i in 0..MAX_SOUNDING {
            if let Some(s) = self.sounding[i]
                && s.channel == cfg.channel
                && s.key == key
                && s.lane == lane
            {
                self.push_off(frame, s);
                self.sounding[i] = None;
            }
        }
        let Some(slot) = self.sounding.iter().position(|s| s.is_none()) else {
            return; // Full: drop the note rather than risk a hang.
        };
        let note_id = self.next_note_id;
        self.next_note_id = self.next_note_id.wrapping_add(1).max(1);
        let s = Sounding {
            source,
            lane,
            channel: cfg.channel,
            key,
            note_id,
            midi: cfg.midi_out,
            audio: cfg.audio,
        };
        self.sounding[slot] = Some(s);
        self.push(NoteOut {
            frame,
            on: true,
            lane,
            channel: s.channel,
            key,
            velocity: velocity.clamp(0.0, 1.0),
            note_id,
            midi: s.midi,
            audio: s.audio,
        });
    }

    fn flush_lane(&mut self, frame: u32, lane: Lane) {
        for i in 0..MAX_SOUNDING {
            if let Some(s) = self.sounding[i]
                && s.lane == lane
            {
                self.push_off(frame, s);
                self.sounding[i] = None;
            }
        }
    }

    fn flush(&mut self, frame: u32, which: impl Fn(Source) -> bool) {
        for i in 0..MAX_SOUNDING {
            if let Some(s) = self.sounding[i]
                && which(s.source)
            {
                self.push_off(frame, s);
                self.sounding[i] = None;
            }
        }
    }

    fn push_off(&mut self, frame: u32, s: Sounding) {
        self.push(NoteOut {
            frame,
            on: false,
            lane: s.lane,
            channel: s.channel,
            key: s.key,
            velocity: 0.0,
            note_id: s.note_id,
            midi: s.midi,
            audio: s.audio,
        });
    }

    fn push(&mut self, e: NoteOut) {
        if self.n_events < MAX_BLOCK_EVENTS {
            self.events[self.n_events] = e;
            self.n_events += 1;
        }
    }

    /// Emit this block's events sorted by frame. A stable insertion sort keeps the order events
    /// were produced in, which already puts a note's off before a retriggered on.
    fn emit(&mut self, out: &mut impl FnMut(NoteOut)) {
        let n = self.n_events;
        for i in 1..n {
            let mut j = i;
            while j > 0 && self.events[j - 1].frame > self.events[j].frame {
                self.events.swap(j - 1, j);
                j -= 1;
            }
        }
        for e in &self.events[..n] {
            out(*e);
        }
        self.n_events = 0;
    }
}

/// Position within a section for a position relative to its host start.
fn section_position(sec: &CompiledSection, rel: f64) -> Option<f64> {
    if rel < 0.0 || sec.len <= 0.0 {
        return None;
    }
    match sec.play_mode {
        PlayMode::Loop => Some(rel.rem_euclid(sec.len)),
        PlayMode::Once => (rel < sec.len).then_some(rel),
    }
}
