//! The song data: plain data with no plugin types.

use numerals_theory::{Chord, Key};
use serde::{Deserialize, Serialize};

/// Ticks per quarter note. Triplets (320) and sixteenths (240) are exact.
pub const TICKS_PER_QUARTER: u32 = 960;

/// Allowed beats per bar.
pub const METERS: [u8; 7] = [2, 3, 4, 5, 6, 9, 12];

/// Tempo range when unlinked.
pub const MIN_TEMPO: f32 = 30.0;
pub const MAX_TEMPO: f32 = 300.0;

/// Most bars a section may have.
pub const MAX_BARS: u32 = 256;

/// Stable identifier for a section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SectionId(pub u32);

/// Whether a section loops or plays once from its host start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum PlayMode {
    #[default]
    Loop,
    Once,
}

/// A position on the host timeline. Both fields are 1-based, as hosts display them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BarBeat {
    pub bar: u32,
    pub beat: u32,
}

impl Default for BarBeat {
    fn default() -> Self {
        BarBeat { bar: 1, beat: 1 }
    }
}

impl BarBeat {
    /// Position in quarter-note beats, given the host's bar length in quarter notes and the
    /// length of one host beat in quarter notes.
    pub fn to_quarters(self, bar_quarters: f64, beat_quarters: f64) -> f64 {
        (self.bar.max(1) - 1) as f64 * bar_quarters + (self.beat.max(1) - 1) as f64 * beat_quarters
    }
}

/// What an event holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Content {
    Rest,
    Chord(Chord),
}

impl Content {
    pub fn chord(&self) -> Option<&Chord> {
        match self {
            Content::Chord(c) => Some(c),
            Content::Rest => None,
        }
    }
}

/// One chord or rest in a section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChordEvent {
    /// Ticks from the section start.
    pub start_tick: u32,
    pub length_ticks: u32,
    pub content: Content,
}

impl ChordEvent {
    pub fn end_tick(&self) -> u32 {
        self.start_tick + self.length_ticks
    }
}

/// Lowest and highest melody step (scale degrees from the tonic of the reference octave).
pub const MIN_STEP: i16 = -21;
pub const MAX_STEP: i16 = 27;

/// One melody note, written by scale degree so it follows the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MelodyNote {
    /// Ticks from the section start.
    pub start_tick: u32,
    pub length_ticks: u32,
    /// Scale degrees from the tonic: 0 is degree 1, 7 is degree 1 an octave up.
    pub step: i16,
    /// Chromatic shift, `-1..=1`.
    #[serde(default)]
    pub alter: i8,
    /// MIDI velocity, `1..=127`.
    pub velocity: u8,
}

impl MelodyNote {
    pub fn end_tick(&self) -> u32 {
        self.start_tick + self.length_ticks
    }
}

/// A section: a key, a meter, a length, a host start, its chords, and its melody.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Section {
    pub id: SectionId,
    pub name: String,
    pub key: Key,
    pub beats_per_bar: u8,
    pub bars: u32,
    pub host_start: BarBeat,
    pub play_mode: PlayMode,
    /// Sorted by start, never overlapping. Gaps are allowed.
    pub chords: Vec<ChordEvent>,
    /// Sorted by start, then step. Notes may overlap (the melody lane is polyphonic), but two
    /// notes of the same pitch never do.
    #[serde(default)]
    pub melody: Vec<MelodyNote>,
}

impl Section {
    pub fn new(id: SectionId, name: impl Into<String>) -> Self {
        Section {
            id,
            name: name.into(),
            key: Key::default(),
            beats_per_bar: 4,
            bars: 4,
            host_start: BarBeat::default(),
            play_mode: PlayMode::Loop,
            chords: Vec::new(),
            melody: Vec::new(),
        }
    }

    pub fn ticks_per_bar(&self) -> u32 {
        self.beats_per_bar as u32 * TICKS_PER_QUARTER
    }

    pub fn len_ticks(&self) -> u32 {
        self.bars * self.ticks_per_bar()
    }

    /// How long the section plays: its length, less a last bar with nothing in it (no chord
    /// and no note), which is the open bar left after a note is moved or deleted. Only the one
    /// bar is left out, and a section always plays at least one bar.
    pub fn play_len_ticks(&self) -> u32 {
        let (len, tpb) = (self.len_ticks(), self.ticks_per_bar());
        if self.bars < 2 {
            return len;
        }
        let from = len - tpb;
        let busy = self
            .chords
            .iter()
            .any(|e| e.end_tick() > from && !matches!(e.content, Content::Rest))
            || self
                .melody
                .iter()
                .any(|n| n.end_tick() > from && n.length_ticks > 0);
        if busy { len } else { from }
    }

    /// Index of the event covering `tick`, if any.
    pub fn event_at(&self, tick: u32) -> Option<usize> {
        self.chords
            .iter()
            .position(|e| e.start_tick <= tick && tick < e.end_tick())
    }

    /// Add a melody note, keeping the list sorted, and return its index. A note of the same
    /// pitch that overlaps it is shortened or removed.
    pub fn add_note(&mut self, note: MelodyNote) -> usize {
        let same = |n: &MelodyNote| n.step == note.step && n.alter == note.alter;
        self.melody.retain(|n| {
            !(same(n) && n.start_tick >= note.start_tick && n.start_tick < note.end_tick())
        });
        for n in &mut self.melody {
            if same(n) && n.start_tick < note.start_tick && n.end_tick() > note.start_tick {
                n.length_ticks = note.start_tick - n.start_tick;
            }
        }
        let i = self
            .melody
            .partition_point(|n| (n.start_tick, n.step) <= (note.start_tick, note.step));
        self.melody.insert(i, note);
        i
    }

    /// Put melody notes in order and repair them.
    pub fn sort_melody(&mut self) {
        let len = self.len_ticks();
        self.melody
            .retain(|n| n.length_ticks > 0 && n.start_tick < len);
        for n in &mut self.melody {
            n.step = n.step.clamp(MIN_STEP, MAX_STEP);
            n.alter = n.alter.clamp(-1, 1);
            n.velocity = n.velocity.clamp(1, 127);
            if n.end_tick() > len {
                n.length_ticks = len - n.start_tick;
            }
        }
        let notes = std::mem::take(&mut self.melody);
        let mut sorted = notes;
        sorted.sort_by_key(|n| (n.start_tick, n.step));
        for n in sorted {
            self.add_note(n);
        }
    }

    /// Put events in order, drop empty ones, trim overlaps, and clamp values. Used after loading.
    pub fn sanitize(&mut self) {
        if !METERS.contains(&self.beats_per_bar) {
            self.beats_per_bar = 4;
        }
        self.bars = self.bars.clamp(1, MAX_BARS);
        self.key.tonic %= 12;
        self.chords.retain(|e| e.length_ticks > 0);
        self.chords.sort_by_key(|e| e.start_tick);
        let mut last_end = 0;
        for e in &mut self.chords {
            if e.start_tick < last_end {
                let shrink = last_end - e.start_tick;
                e.start_tick = last_end;
                e.length_ticks = e.length_ticks.saturating_sub(shrink);
            }
            last_end = last_end.max(e.end_tick());
        }
        self.chords.retain(|e| e.length_ticks > 0);
        let len = self.len_ticks();
        self.chords.retain(|e| e.start_tick < len);
        for e in &mut self.chords {
            if e.end_tick() > len {
                e.length_ticks = len - e.start_tick;
            }
        }
        for e in &mut self.chords {
            if let Content::Chord(c) = &mut e.content {
                c.degree = c.degree.clamp(1, 7);
                c.root_alter = c.root_alter.clamp(-1, 1);
                c.inversion = c.inversion.min(c.max_inversion());
            }
        }
        self.sort_melody();
    }
}

/// Number of output lanes.
pub const LANES: usize = 4;

/// Number of lanes that play the song's own parts: chords, bass and melody. They come first in
/// [`Lane::ALL`]; the piano after them only plays what you press.
pub const PARTS: usize = 3;

/// The output lanes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Lane {
    Chords,
    Bass,
    Melody,
    /// The on-screen piano. It has no part in the song.
    Piano,
}

impl Lane {
    pub const ALL: [Lane; LANES] = [Lane::Chords, Lane::Bass, Lane::Melody, Lane::Piano];
    pub const PARTS: [Lane; PARTS] = [Lane::Chords, Lane::Bass, Lane::Melody];

    pub const fn index(self) -> usize {
        match self {
            Lane::Chords => 0,
            Lane::Bass => 1,
            Lane::Melody => 2,
            Lane::Piano => 3,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Lane::Chords => "Chords",
            Lane::Bass => "Bass",
            Lane::Melody => "Melody",
            Lane::Piano => "Piano",
        }
    }
}

/// Per-lane output settings. Octave and velocity are host parameters, not song state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaneConfig {
    pub lane: Lane,
    pub midi_out: bool,
    /// MIDI channel shown as 1..=16.
    pub channel: u8,
    /// Play through the built-in preview sound.
    pub audio_preview: bool,
    /// The lane's colour, an index into the editor's lane colours. `None` is the lane's own.
    #[serde(default)]
    pub color: Option<u8>,
    /// What the lane sounds like when a sound pack is loaded. `None` is the lane's default
    /// General MIDI instrument ([`Lane::default_sound`]).
    #[serde(default)]
    pub sound: Option<Sound>,
}

/// A lane's sound: the built-in synth, or a General MIDI instrument from the loaded sound pack.
/// Program numbers are the same in every General MIDI pack, so a song sounds alike with any.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Sound {
    #[default]
    Builtin,
    /// A preset by MIDI bank and program number (0-127).
    Program { bank: u16, program: u8 },
}

impl Lane {
    /// The General MIDI instrument a lane starts with: acoustic grand piano for chords and the
    /// on-screen piano, fingered electric bass for bass, and flute for the melody.
    pub const fn default_sound(self) -> Sound {
        let program = match self {
            Lane::Chords | Lane::Piano => 0,
            Lane::Bass => 33,
            Lane::Melody => 73,
        };
        Sound::Program { bank: 0, program }
    }
}

impl LaneConfig {
    /// The lane's sound, with its default filled in.
    pub fn sound(&self) -> Sound {
        self.sound.unwrap_or(self.lane.default_sound())
    }

    pub fn default_for(lane: Lane) -> Self {
        match lane {
            Lane::Chords => LaneConfig {
                lane,
                midi_out: true,
                channel: 1,
                audio_preview: true,
                color: None,
                sound: None,
            },
            Lane::Bass => LaneConfig {
                lane,
                midi_out: false,
                channel: 2,
                audio_preview: false,
                color: None,
                sound: None,
            },
            Lane::Melody => LaneConfig {
                lane,
                midi_out: true,
                channel: 3,
                audio_preview: true,
                color: None,
                sound: None,
            },
            Lane::Piano => LaneConfig {
                lane,
                midi_out: true,
                channel: 4,
                audio_preview: true,
                color: None,
                sound: None,
            },
        }
    }
}

/// A progression saved by the user, written in numerals relative to the key (`I V vi IV`), so
/// it fits any key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomProgression {
    pub name: String,
    pub chords: String,
}

/// What the song is, beyond its music. Every field is free text and may be empty; printing and
/// exporting include the ones that are filled in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SongInfo {
    pub title: String,
    /// Who wrote it.
    pub author: String,
    pub arranger: String,
    pub genre: String,
    pub copyright: String,
    #[serde(alias = "description")]
    pub subtitle: String,
}

impl SongInfo {
    /// The one-line fields that are filled in, with their names.
    pub fn lines(&self) -> Vec<(&'static str, &str)> {
        [
            ("Title", &self.title),
            ("Subtitle", &self.subtitle),
            ("Author", &self.author),
            ("Arranger", &self.arranger),
            ("Genre", &self.genre),
            ("Copyright", &self.copyright),
        ]
        .into_iter()
        .map(|(name, value)| (name, value.trim()))
        .filter(|(_, value)| !value.is_empty())
        .collect()
    }
}

/// The whole song, as stored in the host project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Song {
    pub schema_version: u32,
    /// Order is tab order. Never empty.
    pub sections: Vec<Section>,
    pub active_section: SectionId,
    /// 30..=300, used only when not linked.
    pub unlinked_tempo_bpm: f32,
    /// Follow the host's tempo and transport.
    pub linked: bool,
    pub lanes: [LaneConfig; PARTS],
    /// The on-screen piano's own output. Kept apart from `lanes`, so songs saved before it
    /// (and builds from before it) still load.
    #[serde(default = "default_piano")]
    pub piano: LaneConfig,
    /// The part whose output the on-screen piano plays through instead of its own.
    #[serde(default)]
    pub piano_route: Option<Lane>,
    /// Play notes from the plugin's MIDI input through the melody lane, so what you play is
    /// heard on the melody's track.
    #[serde(default = "yes")]
    pub echo_input: bool,
    /// Next id handed to a new section.
    pub next_section_id: u32,
    /// Progressions saved with this song.
    #[serde(default)]
    pub progressions: Vec<CustomProgression>,
    /// Title, author and the like.
    #[serde(default)]
    pub info: SongInfo,
}

impl Default for Song {
    fn default() -> Self {
        Song {
            schema_version: crate::state::SCHEMA_VERSION,
            sections: vec![Section::new(SectionId(1), "A")],
            active_section: SectionId(1),
            unlinked_tempo_bpm: 120.0,
            linked: true,
            lanes: [
                LaneConfig::default_for(Lane::Chords),
                LaneConfig::default_for(Lane::Bass),
                LaneConfig::default_for(Lane::Melody),
            ],
            piano: default_piano(),
            piano_route: None,
            echo_input: true,
            next_section_id: 2,
            progressions: Vec::new(),
            info: SongInfo::default(),
        }
    }
}

impl Song {
    pub fn active_index(&self) -> usize {
        self.sections
            .iter()
            .position(|s| s.id == self.active_section)
            .unwrap_or(0)
    }

    pub fn active(&self) -> &Section {
        &self.sections[self.active_index()]
    }

    pub fn active_mut(&mut self) -> &mut Section {
        let i = self.active_index();
        &mut self.sections[i]
    }

    pub fn lane(&self, lane: Lane) -> &LaneConfig {
        match lane {
            Lane::Piano => &self.piano,
            _ => &self.lanes[lane.index()],
        }
    }

    pub fn lane_mut(&mut self, lane: Lane) -> &mut LaneConfig {
        match lane {
            Lane::Piano => &mut self.piano,
            _ => &mut self.lanes[lane.index()],
        }
    }

    /// The lane whose output the on-screen piano plays through.
    pub fn piano_lane(&self) -> Lane {
        self.piano_route.unwrap_or(Lane::Piano)
    }

    /// Add a section after the active one, copying its key and meter, and make it active.
    pub fn add_section(&mut self) -> SectionId {
        let id = SectionId(self.next_section_id);
        self.next_section_id += 1;
        let template = self.active().clone();
        let mut s = Section::new(id, section_name(self.sections.len()));
        s.key = template.key;
        s.beats_per_bar = template.beats_per_bar;
        let i = self.active_index();
        self.sections.insert(i + 1, s);
        self.active_section = id;
        id
    }

    /// Remove the active section. The last section cannot be removed.
    pub fn remove_active_section(&mut self) -> bool {
        if self.sections.len() <= 1 {
            return false;
        }
        let i = self.active_index();
        self.sections.remove(i);
        let j = i.min(self.sections.len() - 1);
        self.active_section = self.sections[j].id;
        true
    }

    /// Move the active section by `delta` places in tab order.
    pub fn move_active_section(&mut self, delta: i32) {
        let i = self.active_index() as i32;
        let j = (i + delta).clamp(0, self.sections.len() as i32 - 1);
        if i != j {
            let s = self.sections.remove(i as usize);
            self.sections.insert(j as usize, s);
        }
    }

    /// Move the section at `from` so it sits at `to` in tab order (indices into `sections`,
    /// `to` counted before the move). Out-of-range indices are ignored.
    pub fn move_section(&mut self, from: usize, to: usize) {
        let n = self.sections.len();
        if from >= n || to > n {
            return;
        }
        let s = self.sections.remove(from);
        let to = if to > from { to - 1 } else { to };
        self.sections.insert(to.min(n - 1), s);
    }

    /// Select the next (`+1`) or previous (`-1`) section tab.
    pub fn step_active_section(&mut self, delta: i32) {
        let n = self.sections.len() as i32;
        let i = (self.active_index() as i32 + delta).rem_euclid(n);
        self.active_section = self.sections[i as usize].id;
    }

    /// Clamp every value into range and repair structure. Used after loading.
    pub fn sanitize(&mut self) {
        if self.sections.is_empty() {
            self.sections
                .push(Section::new(SectionId(self.next_section_id.max(1)), "A"));
        }
        for s in &mut self.sections {
            s.sanitize();
        }
        let max_id = self.sections.iter().map(|s| s.id.0).max().unwrap_or(0);
        self.next_section_id = self.next_section_id.max(max_id + 1);
        if !self.sections.iter().any(|s| s.id == self.active_section) {
            self.active_section = self.sections[0].id;
        }
        if !self.unlinked_tempo_bpm.is_finite() {
            self.unlinked_tempo_bpm = 120.0;
        }
        self.unlinked_tempo_bpm = self.unlinked_tempo_bpm.clamp(MIN_TEMPO, MAX_TEMPO);
        for lane in Lane::ALL {
            let cfg = self.lane_mut(lane);
            cfg.lane = lane;
            cfg.channel = cfg.channel.clamp(1, 16);
        }
        if self.piano_route == Some(Lane::Piano) {
            self.piano_route = None;
        }
    }
}

fn yes() -> bool {
    true
}

fn default_piano() -> LaneConfig {
    LaneConfig::default_for(Lane::Piano)
}

/// Default section names: A, B, C, ... Z, then S27, S28, ...
fn section_name(index: usize) -> String {
    if index < 26 {
        ((b'A' + index as u8) as char).to_string()
    } else {
        format!("S{}", index + 1)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_empty_last_bar_does_not_play() {
        let mut sec = Song::default().active().clone();
        sec.bars = 4;
        let tpb = sec.ticks_per_bar();
        // Nothing at all: the last bar is left out, but only that one.
        assert_eq!(sec.play_len_ticks(), 3 * tpb);
        // A note in the last bar brings it back.
        sec.add_note(MelodyNote {
            start_tick: 3 * tpb,
            length_ticks: 240,
            step: 0,
            alter: 0,
            velocity: 90,
        });
        assert_eq!(sec.play_len_ticks(), 4 * tpb);
        // One bar always plays.
        sec.bars = 1;
        sec.melody.clear();
        assert_eq!(sec.play_len_ticks(), tpb);
    }

    use super::*;

    #[test]
    fn move_section_reorders_tabs() {
        let mut song = Song::default();
        song.add_section();
        song.add_section();
        let ids = |s: &Song| s.sections.iter().map(|x| x.id.0).collect::<Vec<_>>();
        let start = ids(&song);
        // First to the end.
        song.move_section(0, 3);
        assert_eq!(ids(&song), vec![start[1], start[2], start[0]]);
        // Last back to the front.
        song.move_section(2, 0);
        assert_eq!(ids(&song), start);
        // Out of range does nothing.
        song.move_section(5, 0);
        assert_eq!(ids(&song), start);
    }
}
