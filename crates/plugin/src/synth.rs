//! A small polyphonic preview synth for auditioning: two detuned band-limited saws through a
//! one-pole low-pass, with a simple envelope. Not a sound-design feature. Real-time safe: fixed
//! voice array, no allocation.

use numerals_model::LANES;
const VOICES: usize = 24;

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Off,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Clone, Copy)]
struct Voice {
    stage: Stage,
    /// The lane it plays for (an index into the lane gains).
    lane: usize,
    key: u8,
    channel: u8,
    note_id: i32,
    velocity: f32,
    phase: [f32; 2],
    inc: [f32; 2],
    env: f32,
    lp: f32,
    age: u64,
}

const SILENT: Voice = Voice {
    stage: Stage::Off,
    lane: 0,
    key: 0,
    channel: 0,
    note_id: 0,
    velocity: 0.0,
    phase: [0.0; 2],
    inc: [0.0; 2],
    env: 0.0,
    lp: 0.0,
    age: 0,
};

pub struct PreviewSynth {
    voices: [Voice; VOICES],
    sample_rate: f32,
    clock: u64,
    attack_step: f32,
    decay_coef: f32,
    release_coef: f32,
    lp_coef: f32,
}

const SUSTAIN: f32 = 0.6;

impl PreviewSynth {
    pub fn new(sample_rate: f32) -> Self {
        let mut s = PreviewSynth {
            voices: [SILENT; VOICES],
            sample_rate: 48_000.0,
            clock: 0,
            attack_step: 0.0,
            decay_coef: 0.0,
            release_coef: 0.0,
            lp_coef: 0.0,
        };
        s.set_sample_rate(sample_rate);
        s
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        let sr = if sr > 0.0 { sr } else { 48_000.0 };
        self.sample_rate = sr;
        self.attack_step = 1.0 / (0.005 * sr);
        self.decay_coef = (-1.0 / (0.25 * sr)).exp();
        self.release_coef = (-1.0 / (0.15 * sr)).exp();
        let cutoff = 2_400.0f32;
        self.lp_coef = 1.0 - (-2.0 * std::f32::consts::PI * cutoff / sr).exp();
    }

    #[cfg_attr(target_os = "android", allow(dead_code))]
    pub fn reset(&mut self) {
        self.voices = [SILENT; VOICES];
    }

    pub fn note_on(&mut self, lane: usize, key: u8, channel: u8, note_id: i32, velocity: f32) {
        self.clock += 1;
        let slot = self
            .voices
            .iter()
            .position(|v| v.stage == Stage::Off)
            .or_else(|| {
                self.voices
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, v)| v.age)
                    .map(|(i, _)| i)
            })
            .unwrap_or(0);
        let freq = 440.0 * 2f32.powf((key as f32 - 69.0) / 12.0);
        let inc = freq / self.sample_rate;
        self.voices[slot] = Voice {
            stage: Stage::Attack,
            lane: lane.min(LANES - 1),
            key,
            channel,
            note_id,
            velocity: velocity.clamp(0.0, 1.0),
            phase: [0.0, 0.37],
            inc: [inc * 0.997, inc * 1.003],
            env: 0.0,
            lp: 0.0,
            age: self.clock,
        };
    }

    pub fn note_off(&mut self, key: u8, channel: u8, note_id: i32) {
        for v in &mut self.voices {
            if v.stage != Stage::Off
                && v.stage != Stage::Release
                && v.key == key
                && v.channel == channel
                && (v.note_id == note_id || note_id == 0)
            {
                v.stage = Stage::Release;
            }
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| v.stage != Stage::Off).count()
    }

    /// Add `frames` samples into `left` and `right` starting at `start`, at the overall
    /// `gain` and each voice's lane gain.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        start: usize,
        end: usize,
        gain: f32,
        lane_gains: [f32; LANES],
        lane_pans: [f32; LANES],
    ) {
        let end = end.min(left.len()).min(right.len());
        if start >= end {
            return;
        }
        for v in &mut self.voices {
            if v.stage == Stage::Off {
                continue;
            }
            let gain = gain * lane_gains[v.lane];
            let (pl, pr) = crate::prefs::pan_gains(lane_pans[v.lane]);
            // Centre keeps its level: the pan law's centre is 3 dB down on each side.
            let (pl, pr) = (pl * std::f32::consts::SQRT_2, pr * std::f32::consts::SQRT_2);
            for i in start..end {
                match v.stage {
                    Stage::Attack => {
                        v.env += self.attack_step;
                        if v.env >= 1.0 {
                            v.env = 1.0;
                            v.stage = Stage::Decay;
                        }
                    }
                    Stage::Decay => {
                        v.env = SUSTAIN + (v.env - SUSTAIN) * self.decay_coef;
                        if v.env - SUSTAIN < 1e-4 {
                            v.stage = Stage::Sustain;
                        }
                    }
                    Stage::Sustain => {}
                    Stage::Release => {
                        v.env *= self.release_coef;
                        if v.env < 1e-4 {
                            v.stage = Stage::Off;
                            v.env = 0.0;
                            break;
                        }
                    }
                    Stage::Off => break,
                }
                let mut s = 0.0;
                for o in 0..2 {
                    s += saw(v.phase[o], v.inc[o]);
                    v.phase[o] += v.inc[o];
                    if v.phase[o] >= 1.0 {
                        v.phase[o] -= 1.0;
                    }
                }
                v.lp += self.lp_coef * (s * 0.5 - v.lp);
                let out = v.lp * v.env * v.velocity * gain * 0.2;
                left[i] += out * pl;
                right[i] += out * pr;
            }
        }
    }
}

/// Band-limited saw with polyBLEP.
fn saw(phase: f32, inc: f32) -> f32 {
    let mut v = 2.0 * phase - 1.0;
    if phase < inc {
        let t = phase / inc;
        v -= t + t - t * t - 1.0;
    } else if phase > 1.0 - inc {
        let t = (phase - 1.0) / inc;
        v -= t * t + t + t + 1.0;
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plays_and_releases() {
        let mut s = PreviewSynth::new(48_000.0);
        let mut l = vec![0.0; 4800];
        let mut r = vec![0.0; 4800];
        s.note_on(0, 60, 0, 1, 0.8);
        s.render(&mut l, &mut r, 0, 4800, 1.0, [1.0; LANES], [0.0; LANES]);
        assert!(l.iter().any(|x| x.abs() > 0.01));
        assert!(l.iter().all(|x| x.is_finite() && x.abs() < 1.0));
        s.note_off(60, 0, 1);
        for _ in 0..20 {
            l.fill(0.0);
            r.fill(0.0);
            s.render(&mut l, &mut r, 0, 4800, 1.0, [1.0; LANES], [0.0; LANES]);
        }
        assert_eq!(s.active_voices(), 0);
    }

    #[test]
    fn steals_oldest_when_full() {
        let mut s = PreviewSynth::new(48_000.0);
        for k in 0..30 {
            s.note_on(0, 40 + k, 0, k as i32 + 1, 0.5);
        }
        assert_eq!(s.active_voices(), VOICES);
    }
}
