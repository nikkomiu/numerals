//! Headless sequencer tests with a fake host transport.

use numerals_model::{BarBeat, Content, MelodyNote, PlayMode, Song, edit};
use numerals_sequencer::{
    Audition, BlockInfo, ClockSource, HostTransport, NoteOut, Sequencer, Snapshot,
};
use numerals_theory::{Chord, Key, Mode, voice};
use std::collections::HashMap;

const SR: f64 = 48_000.0;
const BLOCK: u32 = 512;

/// C major, I V vi IV, one bar each, chords and bass lanes both on.
fn song() -> Song {
    let mut s = Song::default();
    s.lanes[1].midi_out = true;
    let sec = s.active_mut();
    sec.key = Key::new(0, Mode::Major);
    for (i, d) in [1, 5, 6, 4].into_iter().enumerate() {
        edit::insert(
            sec,
            i as u32 * edit::WHOLE,
            edit::WHOLE,
            Content::Chord(Chord::diatonic(d)),
        );
    }
    s
}

struct Host {
    seq: Sequencer,
    snap: Snapshot,
    pos: f64,
    tempo: f64,
    playing: bool,
    sample: u64,
    /// (absolute sample, event)
    log: Vec<(u64, NoteOut)>,
    preview_playing: bool,
    time_sig: Option<(i32, i32)>,
    give_transport: bool,
    /// Automated settings, applied to every block.
    info: BlockInfo,
}

impl Host {
    fn new(song: &Song) -> Self {
        Host {
            seq: Sequencer::new(),
            snap: Snapshot::compile(song, 1),
            pos: 0.0,
            tempo: 120.0,
            playing: true,
            sample: 0,
            log: Vec::new(),
            preview_playing: false,
            time_sig: Some((4, 4)),
            give_transport: true,
            info: BlockInfo::default(),
        }
    }

    fn block(&mut self) -> numerals_sequencer::Status {
        let t = HostTransport {
            playing: self.playing,
            tempo: self.give_transport.then_some(self.tempo),
            pos_beats: self.give_transport.then_some(self.pos),
            time_sig: self.time_sig,
        };
        let info = BlockInfo {
            frames: BLOCK,
            sample_rate: SR,
            chord_octave: 0,
            melody_octave: 0,
            bass_octave: 0,
            velocity: 80.0 / 127.0,
            preview_playing: self.preview_playing,
            ..self.info
        };
        let base = self.sample;
        let log = &mut self.log;
        let status = self.seq.process(&self.snap, &t, &info, &mut |e| {
            assert!(e.frame < BLOCK);
            log.push((base + e.frame as u64, e));
        });
        self.sample += BLOCK as u64;
        if self.playing {
            self.pos += BLOCK as f64 * self.tempo / 60.0 / SR;
        }
        status
    }

    fn run_until_sample(&mut self, s: u64) {
        while self.sample < s {
            self.block();
        }
    }

    fn ons_at(&self, sample: u64) -> Vec<u8> {
        let mut v: Vec<u8> = self
            .log
            .iter()
            .filter(|(s, e)| *s == sample && e.on)
            .map(|(_, e)| e.key)
            .collect();
        v.sort();
        v
    }

    fn offs_at(&self, sample: u64) -> Vec<u8> {
        let mut v: Vec<u8> = self
            .log
            .iter()
            .filter(|(s, e)| *s == sample && !e.on)
            .map(|(_, e)| e.key)
            .collect();
        v.sort();
        v
    }
}

fn notes_of(key: Key, degree: u8) -> Vec<u8> {
    let v = voice(&key, &Chord::diatonic(degree), 0, 0).unwrap();
    let mut n: Vec<u8> = v.notes().to_vec();
    n.push(v.bass.unwrap());
    n.sort();
    n
}

fn beat_sample(beat: f64, tempo: f64) -> u64 {
    (beat * 60.0 / tempo * SR).round() as u64
}

/// Every on has a matching off, no key is turned on twice without an off between, events are
/// in time order, and, if `silent_at_end`, nothing is left sounding.
fn check_no_hangs(log: &[(u64, NoteOut)], silent_at_end: bool) {
    let mut sounding: HashMap<(u8, u8), i32> = HashMap::new();
    let mut last = 0;
    for (s, e) in log {
        assert!(*s >= last, "events out of order at sample {s}");
        last = *s;
        let k = (e.channel, e.key);
        if e.on {
            assert!(!sounding.contains_key(&k), "double note-on {:?} at {s}", k);
            sounding.insert(k, e.note_id);
        } else {
            let id = sounding.remove(&k);
            assert_eq!(id, Some(e.note_id), "note-off without on {:?} at {s}", k);
        }
    }
    if silent_at_end {
        assert!(sounding.is_empty(), "hanging notes: {sounding:?}");
    }
}

#[test]
fn chord_boundary_mid_block() {
    let s = song();
    let key = s.active().key;
    let mut h = Host::new(&s);
    // Bar 2 starts at beat 4 = sample 96000, which is 187.5 blocks in: mid-block.
    let boundary = beat_sample(4.0, 120.0);
    assert_ne!(boundary % BLOCK as u64, 0);
    h.run_until_sample(boundary + BLOCK as u64);
    assert_eq!(h.ons_at(0), notes_of(key, 1));
    assert_eq!(h.offs_at(boundary), notes_of(key, 1));
    assert_eq!(h.ons_at(boundary), notes_of(key, 5));
    // At the boundary sample, offs come first.
    let at: Vec<bool> = h
        .log
        .iter()
        .filter(|(s, _)| *s == boundary)
        .map(|(_, e)| e.on)
        .collect();
    assert!(at.iter().position(|on| *on).unwrap() > at.iter().rposition(|on| !*on).unwrap());
    check_no_hangs(&h.log, false);
}

#[test]
fn channels_follow_lanes() {
    let mut s = song();
    s.lanes[0].channel = 3;
    s.lanes[1].channel = 10;
    let mut h = Host::new(&s);
    h.run_until_sample(BLOCK as u64);
    let ons: Vec<&NoteOut> = h.log.iter().filter(|(_, e)| e.on).map(|(_, e)| e).collect();
    assert_eq!(ons.len(), 4);
    assert!(
        ons.iter()
            .filter(|e| e.lane == numerals_model::Lane::Chords)
            .all(|e| e.channel == 2)
    );
    assert!(
        ons.iter()
            .filter(|e| e.lane == numerals_model::Lane::Bass)
            .all(|e| e.channel == 9 && e.key == 36)
    );
}

#[test]
fn loop_wraps() {
    let s = song();
    let key = s.active().key;
    let mut h = Host::new(&s);
    let wrap = beat_sample(16.0, 120.0);
    h.run_until_sample(wrap + 2 * BLOCK as u64);
    // At the wrap, IV ends and I starts again.
    assert_eq!(h.offs_at(wrap), notes_of(key, 4));
    assert_eq!(h.ons_at(wrap), notes_of(key, 1));
    check_no_hangs(&h.log, false);
}

#[test]
fn play_once_stops_after_the_section() {
    let mut s = song();
    s.active_mut().play_mode = PlayMode::Once;
    let mut h = Host::new(&s);
    let end = beat_sample(16.0, 120.0);
    h.run_until_sample(end + 20 * BLOCK as u64);
    assert!(h.log.iter().all(|(t, e)| !e.on || *t < end));
    check_no_hangs(&h.log, true);
}

#[test]
fn host_start_offsets_the_section() {
    let mut s = song();
    s.active_mut().host_start = BarBeat { bar: 3, beat: 1 };
    let key = s.active().key;
    let mut h = Host::new(&s);
    let start = beat_sample(8.0, 120.0);
    h.run_until_sample(start + BLOCK as u64);
    assert!(h.log.iter().all(|(t, _)| *t >= start));
    assert_eq!(h.ons_at(start), notes_of(key, 1));
}

#[test]
fn tempo_change_keeps_the_beat() {
    let s = song();
    let key = s.active().key;
    let mut h = Host::new(&s);
    // Play two beats at 120, then switch to 90 BPM mid-bar.
    h.run_until_sample(beat_sample(2.0, 120.0));
    let switch_sample = h.sample;
    let switch_beat = h.pos;
    h.tempo = 90.0;
    let boundary = switch_sample + ((4.0 - switch_beat) * 60.0 / 90.0 * SR).round() as u64;
    h.run_until_sample(boundary + BLOCK as u64);
    let on = h
        .log
        .iter()
        .find(|(t, e)| *t > switch_sample && e.on && notes_of(key, 5).contains(&e.key))
        .unwrap()
        .0;
    assert!(
        (on as i64 - boundary as i64).abs() <= 1,
        "V at {on}, expected {boundary}"
    );
    check_no_hangs(&h.log, false);
}

#[test]
fn seek_flushes_and_chases() {
    let s = song();
    let key = s.active().key;
    let mut h = Host::new(&s);
    h.run_until_sample(10 * BLOCK as u64);
    let seek_at = h.sample;
    h.pos = 9.0; // middle of bar 3 (vi)
    h.block();
    assert_eq!(h.offs_at(seek_at), notes_of(key, 1));
    assert_eq!(h.ons_at(seek_at), notes_of(key, 6));
    check_no_hangs(&h.log, false);
}

#[test]
fn stop_flushes_everything() {
    let s = song();
    let mut h = Host::new(&s);
    h.run_until_sample(50 * BLOCK as u64);
    h.playing = false;
    h.block();
    h.block();
    assert_eq!(h.seq.sounding_count(), 0);
    check_no_hangs(&h.log, true);
}

#[test]
fn song_edit_and_section_switch_flush() {
    let mut s = song();
    let mut h = Host::new(&s);
    h.run_until_sample(5 * BLOCK as u64);
    s.add_section();
    h.snap = Snapshot::compile(&s, 2);
    h.block();
    // The new section is empty: everything stops and nothing restarts.
    assert_eq!(h.seq.sounding_count(), 0);
    check_no_hangs(&h.log, true);
}

#[test]
fn unlinked_uses_internal_clock() {
    let mut s = song();
    s.linked = false;
    s.unlinked_tempo_bpm = 60.0;
    let key = s.active().key;
    let mut h = Host::new(&s);
    h.playing = false; // host stopped
    h.run_until_sample(4 * BLOCK as u64);
    assert!(h.log.is_empty());
    h.preview_playing = true;
    let start = h.sample;
    let st = h.block();
    assert_eq!(st.source, ClockSource::Internal);
    assert_eq!(h.ons_at(start), notes_of(key, 1));
    h.run_until_sample(start + beat_sample(4.0, 60.0) + BLOCK as u64);
    assert_eq!(h.ons_at(start + beat_sample(4.0, 60.0)), notes_of(key, 5));
    h.preview_playing = false;
    h.block();
    check_no_hangs(&h.log, true);
}

#[test]
fn linked_without_transport_reports_it() {
    let s = song();
    let mut h = Host::new(&s);
    h.give_transport = false;
    let st = h.block();
    assert_eq!(st.source, ClockSource::NoTransport);
    assert!(h.log.is_empty());
}

#[test]
fn audition_lasts_one_beat_while_stopped() {
    let s = song();
    let key = s.active().key;
    let mut h = Host::new(&s);
    h.playing = false;
    let v = voice(&key, &Chord::diatonic(4), 0, 0).unwrap();
    h.seq.audition_start(Audition::Chord(v), Some(1.0));
    let start = h.sample;
    h.run_until_sample(start + beat_sample(1.0, 120.0) + 2 * BLOCK as u64);
    assert_eq!(h.ons_at(start), notes_of(key, 4));
    assert_eq!(h.offs_at(start + beat_sample(1.0, 120.0)), notes_of(key, 4));
    check_no_hangs(&h.log, true);
}

#[test]
fn audition_held_then_released() {
    let s = song();
    let key = s.active().key;
    let mut h = Host::new(&s);
    h.playing = false;
    h.seq.audition_start(
        Audition::Chord(voice(&key, &Chord::diatonic(2), 0, 0).unwrap()),
        None,
    );
    h.run_until_sample(100 * BLOCK as u64);
    assert_eq!(h.seq.sounding_count(), 4);
    h.seq.audition_stop();
    h.block();
    check_no_hangs(&h.log, true);
}

#[test]
fn long_random_session_never_hangs() {
    let mut s = song();
    let mut h = Host::new(&s);
    let mut rng = 12345u64;
    let mut next = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    for step in 0..3000 {
        match next() % 40 {
            0 => h.playing = !h.playing,
            1 => h.pos = (next() % 64) as f64 * 0.37,
            2 => h.tempo = 40.0 + (next() % 200) as f64,
            3 => {
                s.active_mut().play_mode = if next() % 2 == 0 {
                    PlayMode::Loop
                } else {
                    PlayMode::Once
                };
                h.snap = Snapshot::compile(&s, step + 10);
            }
            4 => h.seq.audition_start(
                Audition::Chord(voice(&s.active().key, &Chord::diatonic(3), 0, 0).unwrap()),
                Some(0.5),
            ),
            5 => h.seq.audition_stop(),
            6 => {
                let start = (next() % 60) as u32 * 240;
                s.active_mut().add_note(MelodyNote {
                    start_tick: start,
                    length_ticks: 240 * (1 + (next() % 8) as u32),
                    step: (next() % 10) as i16 - 3,
                    alter: 0,
                    velocity: 90,
                });
                h.snap = Snapshot::compile(&s, step + 10);
            }
            7 => h.seq.input_note(
                (next() % 512) as u32,
                next() % 2 == 0,
                60 + (next() % 5) as u8,
                0.7,
            ),
            8 => h.seq.audition_start(Audition::Note(64), Some(0.25)),
            _ => {}
        }
        h.block();
    }
    h.playing = false;
    h.seq.audition_stop();
    for k in 60..65 {
        h.seq.input_note(0, false, k, 0.0);
    }
    h.block();
    h.block();
    check_no_hangs(&h.log, true);
}

fn melody_song() -> Song {
    let mut s = song();
    let sec = s.active_mut();
    // Degrees 3, 5 and an octave-up 1 on beats 1, 2 and 3 of bar 1, each a quarter note.
    for (i, step) in [2, 4, 7].into_iter().enumerate() {
        sec.add_note(MelodyNote {
            start_tick: i as u32 * 960,
            length_ticks: 960,
            step,
            alter: 0,
            velocity: 100,
        });
    }
    s
}

#[test]
fn melody_plays_on_its_own_channel() {
    let s = melody_song();
    let mut h = Host::new(&s);
    h.run_until_sample(beat_sample(4.0, 120.0));
    let melody: Vec<(u64, bool, u8, u8)> = h
        .log
        .iter()
        .filter(|(_, e)| e.lane == numerals_model::Lane::Melody)
        .map(|(t, e)| (*t, e.on, e.key, e.channel))
        .collect();
    let b = |x| beat_sample(x, 120.0);
    assert_eq!(
        melody,
        vec![
            (0, true, 64, 2),
            (b(1.0), false, 64, 2),
            (b(1.0), true, 67, 2),
            (b(2.0), false, 67, 2),
            (b(2.0), true, 72, 2),
            (b(3.0), false, 72, 2),
        ]
    );
    check_no_hangs(&h.log, false);
}

#[test]
fn melody_follows_the_key_and_chases_on_seek() {
    let mut s = melody_song();
    s.active_mut().key = Key::new(2, Mode::Minor);
    let mut h = Host::new(&s);
    h.pos = 1.5;
    h.block();
    // D minor, degree 5 = A4 (69), already sounding at the seek point.
    assert!(
        h.log
            .iter()
            .any(|(t, e)| *t == 0 && e.on && e.lane == numerals_model::Lane::Melody && e.key == 69)
    );
}

#[test]
fn input_echoes_through_the_melody_lane() {
    let mut s = song();
    let mut h = Host::new(&s);
    h.playing = false;
    h.seq.input_note(10, true, 62, 0.5);
    h.block();
    h.seq.input_note(20, false, 62, 0.0);
    h.block();
    let echoed: Vec<(u64, bool, u8, u8)> = h
        .log
        .iter()
        .map(|(t, e)| (*t, e.on, e.key, e.channel))
        .collect();
    assert_eq!(
        echoed,
        vec![(10, true, 62, 2), (BLOCK as u64 + 20, false, 62, 2)]
    );

    // With echo off, input is not played, and a held note is let go.
    h.seq.input_note(0, true, 65, 0.5);
    h.block();
    s.echo_input = false;
    h.snap = Snapshot::compile(&s, 2);
    h.block();
    h.seq.input_note(0, true, 67, 0.5);
    h.block();
    assert!(!h.log.iter().any(|(_, e)| e.key == 67));
    check_no_hangs(&h.log, true);
}

/// Two sections: the editor's (chords I V vi IV) and a second with a single vi chord.
fn two_sections() -> (Song, Key) {
    let mut s = song();
    let key = s.active().key;
    s.add_section();
    let sec = s.active_mut();
    sec.key = key;
    edit::insert(sec, 0, edit::WHOLE, Content::Chord(Chord::diatonic(6)));
    s.step_active_section(-1);
    (s, key)
}

#[test]
fn automated_section_plays_instead_of_the_editors() {
    let (s, key) = two_sections();
    let mut h = Host::new(&s);
    h.info.section = Some(1);
    h.block();
    let first: Vec<u8> = h
        .log
        .iter()
        .filter(|(_, e)| e.on)
        .map(|(_, e)| e.key)
        .collect();
    let mut want = notes_of(key, 6);
    want.dedup();
    assert!(
        first.iter().all(|k| want.contains(k)),
        "{first:?} vs {want:?}"
    );
    // Out of range falls back to the editor's section.
    let mut h = Host::new(&s);
    h.info.section = Some(9);
    h.block();
    assert_eq!(h.ons_at(0), notes_of(key, 1));
}

#[test]
fn automated_section_switch_during_play_does_not_hang() {
    let (s, _) = two_sections();
    let mut h = Host::new(&s);
    h.run_until_sample(5 * BLOCK as u64);
    h.info.section = Some(1);
    h.run_until_sample(10 * BLOCK as u64);
    h.info.section = None;
    h.run_until_sample(15 * BLOCK as u64);
    h.playing = false;
    h.block();
    check_no_hangs(&h.log, true);
}

#[test]
fn start_offset_shifts_the_section() {
    let s = song();
    let key = s.active().key;
    let mut h = Host::new(&s);
    h.info.start_bars = 1;
    h.info.start_beats = 2;
    // 4 + 2 beats in.
    let start = beat_sample(6.0, 120.0);
    h.run_until_sample(start + BLOCK as u64);
    assert!(h.log.iter().all(|(t, _)| *t >= start));
    assert_eq!(h.ons_at(start), notes_of(key, 1));
}

#[test]
fn muting_a_lane_releases_and_silences_it() {
    let s = song();
    let mut h = Host::new(&s);
    h.run_until_sample(3 * BLOCK as u64);
    assert!(h.seq.sounding_count() > 0);
    h.info.muted = [true; 4];
    h.block();
    assert_eq!(h.seq.sounding_count(), 0);
    let n = h.log.len();
    h.run_until_sample(beat_sample(10.0, 120.0));
    assert_eq!(h.log.len(), n, "a muted lane plays nothing");
    check_no_hangs(&h.log, true);
}

#[test]
fn the_piano_plays_through_its_own_lane_or_the_one_it_is_routed_to() {
    use numerals_model::Lane;
    for route in [None, Some(Lane::Bass), Some(Lane::Melody)] {
        let mut song = numerals_model::Song {
            piano_route: route,
            ..Default::default()
        };
        // The bass lane is off by default; turn it on so the route can be heard.
        song.lane_mut(Lane::Bass).midi_out = true;
        let snap = numerals_sequencer::Snapshot::compile(&song, 1);
        let mut seq = numerals_sequencer::Sequencer::new();
        let info = numerals_sequencer::BlockInfo {
            frames: 64,
            bass_octave: 1,
            melody_octave: 1,
            ..Default::default()
        };
        seq.audition_start(Audition::Piano(60), None);
        let mut out = Vec::new();
        seq.process(&snap, &Default::default(), &info, &mut |e| out.push(e));
        let lane = route.unwrap_or(Lane::Piano);
        assert_eq!(out.len(), 1);
        // The pressed key sounds as it is, whatever the lane's octave.
        assert_eq!((out[0].lane, out[0].key), (lane, 60));
        assert_eq!(out[0].channel, song.lane(lane).channel - 1);
    }
}
