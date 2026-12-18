//! Standard MIDI File export: format 1, one conductor track with tempo and time signature, and
//! one track per lane (chords, bass, melody).

use numerals_model::{Content, Lane, PARTS, Song, TICKS_PER_QUARTER};
use numerals_theory::{melody_pitch, voice};

/// Settings for an export.
#[derive(Debug, Clone, Copy)]
pub struct ExportOptions {
    pub tempo_bpm: f64,
    pub chord_octave: i8,
    pub bass_octave: i8,
    pub melody_octave: i8,
    /// 1..=127.
    pub velocity: u8,
}

/// Export the given sections (by index, in order) back to back.
pub fn export(song: &Song, sections: &[usize], opts: &ExportOptions) -> Vec<u8> {
    let tpq = TICKS_PER_QUARTER;

    // Conductor track: name, tempo, and a time signature at each section start.
    let mut conductor: Vec<(u32, Vec<u8>)> = Vec::new();
    let info = &song.info;
    // The copyright notice comes first in the first track.
    if !info.copyright.trim().is_empty() {
        conductor.push((0, meta(0x02, info.copyright.trim().as_bytes())));
    }
    let title = match info.title.trim() {
        "" => "Numerals",
        t => t,
    };
    conductor.push((0, meta(0x03, title.as_bytes())));
    for (name, value) in info.lines() {
        if !matches!(name, "Title" | "Copyright") {
            conductor.push((0, meta(0x01, format!("{name}: {value}").as_bytes())));
        }
    }
    let usec_per_quarter = (60_000_000.0 / opts.tempo_bpm.clamp(1.0, 1000.0)).round() as u32;
    conductor.push((0, meta(0x51, &usec_per_quarter.to_be_bytes()[1..])));

    let mut lane_events: [Vec<(u32, bool, u8, u8)>; PARTS] = Default::default();
    let mut offset = 0u32;
    let mut last_meter = 0u8;
    for &i in sections {
        let Some(sec) = song.sections.get(i) else {
            continue;
        };
        if sec.beats_per_bar != last_meter {
            // beats_per_bar / 4, 24 clocks per click, 8 thirty-seconds per quarter.
            conductor.push((offset, meta(0x58, &[sec.beats_per_bar, 2, 24, 8])));
            last_meter = sec.beats_per_bar;
        }
        conductor.push((offset, meta(0x06, sec.name.as_bytes())));
        for e in &sec.chords {
            let Content::Chord(c) = e.content else {
                continue;
            };
            let Ok(v) = voice(&sec.key, &c, 0, 0) else {
                continue;
            };
            let (on, off) = (offset + e.start_tick, offset + e.end_tick());
            for &n in v.notes() {
                if let Some(k) = shift(n, opts.chord_octave) {
                    lane_events[0].push((on, true, k, opts.velocity));
                    lane_events[0].push((off, false, k, 0));
                }
            }
            if let Some(b) = v.bass.and_then(|b| shift(b, opts.bass_octave)) {
                lane_events[1].push((on, true, b, opts.velocity));
                lane_events[1].push((off, false, b, 0));
            }
        }
        for n in &sec.melody {
            if n.start_tick >= sec.play_len_ticks() {
                continue;
            }
            let k = melody_pitch(&sec.key, n.step, n.alter) + 12 * opts.melody_octave as i16;
            if let Ok(k) = u8::try_from(k)
                && k <= 127
            {
                let end = n.end_tick().min(sec.play_len_ticks());
                lane_events[2].push((offset + n.start_tick, true, k, n.velocity));
                lane_events[2].push((offset + end, false, k, 0));
            }
        }
        offset += sec.play_len_ticks();
    }

    let mut out = Vec::new();
    out.extend_from_slice(b"MThd");
    out.extend_from_slice(&6u32.to_be_bytes());
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&(1 + PARTS as u16).to_be_bytes());
    out.extend_from_slice(&(tpq as u16).to_be_bytes());

    conductor.sort_by_key(|(t, _)| *t);
    write_track(&mut out, conductor, offset);

    for lane in Lane::PARTS {
        let cfg = song.lane(lane);
        let ch = cfg.channel.clamp(1, 16) - 1;
        let mut evs = std::mem::take(&mut lane_events[lane.index()]);
        // Offs before ons at the same tick.
        evs.sort_by_key(|(t, on, k, _)| (*t, *on, *k));
        let mut track: Vec<(u32, Vec<u8>)> = vec![(0, meta(0x03, lane.name().as_bytes()))];
        for (t, on, k, vel) in evs {
            let status = if on { 0x90 } else { 0x80 } | ch;
            track.push((t, vec![status, k, vel.min(127)]));
        }
        write_track(&mut out, track, offset);
    }
    out
}

fn shift(note: u8, octave: i8) -> Option<u8> {
    let n = note as i16 + 12 * octave as i16;
    (0..=127).contains(&n).then_some(n as u8)
}

fn meta(kind: u8, data: &[u8]) -> Vec<u8> {
    let mut v = vec![0xFF, kind];
    write_vlq(&mut v, data.len() as u32);
    v.extend_from_slice(data);
    v
}

fn write_vlq(out: &mut Vec<u8>, mut value: u32) {
    let mut buf = [0u8; 5];
    let mut i = 4;
    buf[i] = (value & 0x7F) as u8;
    value >>= 7;
    while value > 0 {
        i -= 1;
        buf[i] = ((value & 0x7F) as u8) | 0x80;
        value >>= 7;
    }
    out.extend_from_slice(&buf[i..]);
}

fn write_track(out: &mut Vec<u8>, events: Vec<(u32, Vec<u8>)>, end_tick: u32) {
    let mut data = Vec::new();
    let mut now = 0u32;
    for (t, bytes) in events {
        write_vlq(&mut data, t.saturating_sub(now));
        now = now.max(t);
        data.extend_from_slice(&bytes);
    }
    write_vlq(&mut data, end_tick.saturating_sub(now));
    data.extend_from_slice(&[0xFF, 0x2F, 0x00]);
    out.extend_from_slice(b"MTrk");
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(&data);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vlq() {
        let mut v = Vec::new();
        write_vlq(&mut v, 0);
        write_vlq(&mut v, 0x7F);
        write_vlq(&mut v, 0x80);
        write_vlq(&mut v, 0x0FFF_FFFF);
        assert_eq!(v, [0x00, 0x7F, 0x81, 0x00, 0xFF, 0xFF, 0xFF, 0x7F]);
    }
}
