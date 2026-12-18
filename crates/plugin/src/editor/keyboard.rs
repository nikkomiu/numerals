//! The keys panel at the bottom: a piano (C1 to C8) or a guitar fretboard showing which notes
//! sound and why.
//!
//! - **Playhead**: while playing, the notes sounding at the playhead, filled in their lane's
//!   colour. **Cursor**: while stopped, the same for the chord and melody under the cursor.
//! - **Selection**: the selected chords or melody note, ringed in their lane's colour.
//! - **MIDI in**: keys held on a MIDI keyboard, marked with a white dot.
//! - **Hover**: what a hovered palette chord, or a hovered chord block or melody row in the main
//!   area, would play, ringed in that area's hover colour.
//!
//! A toolbar on the left switches between piano and guitar and turns each of these, and each
//! lane, on and off.
//!
//! The guitar shows one part at a time (chords, bass or melody), each note at one real
//! position. Chords use a playable shape from [`numerals_theory::guitar`] with its fingers,
//! barre and muted strings; the arrows beside the neck step through other shapes. Bass and
//! melody notes are placed near where the hand already is.

use super::NumeralsEditor;
use super::icons::{self, Icon};
use super::theme::*;
use egui::{Color32, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use numerals_model::{Content, Lane, Song, TICKS_PER_QUARTER};
use numerals_theory::guitar::{STANDARD, Shape, chord_shapes, place_note};
use numerals_theory::{Chord, Key, build, melody_pitch, symbol, voice};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::prefs::KeysView;
use crate::shared::AuditionMsg;
use numerals_sequencer::Audition;

/// Something hovered in the main area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MainHover {
    Chord(Chord),
    /// A melody row or note: scale step and alteration.
    Step(i16, i8),
}

/// What was hovered during a frame, reported by the widgets as they draw.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Hovered {
    pub palette: Option<Chord>,
    pub main: Option<MainHover>,
    /// Where the hovered chord block sits in the section, in ticks: start and end.
    pub main_span: Option<(u32, u32)>,
}

fn hover_id() -> egui::Id {
    egui::Id::unique("numerals_keys_hover")
}

/// Report a palette chord under the pointer.
pub fn hover_palette(ctx: &egui::Context, chord: Chord) {
    ctx.data_mut(|d| {
        let mut h: Hovered = d.get_temp(hover_id()).unwrap_or_default();
        h.palette = Some(chord);
        d.insert_temp(hover_id(), h);
    });
}

/// Report a chord block or melody row under the pointer.
pub fn hover_main(ctx: &egui::Context, what: MainHover) {
    ctx.data_mut(|d| {
        let mut h: Hovered = d.get_temp(hover_id()).unwrap_or_default();
        h.main = Some(what);
        d.insert_temp(hover_id(), h);
    });
}

/// Report the hovered chord block's place in the section.
pub fn hover_main_span(ctx: &egui::Context, start: u32, end: u32) {
    ctx.data_mut(|d| {
        let mut h: Hovered = d.get_temp(hover_id()).unwrap_or_default();
        h.main_span = Some((start, end));
        d.insert_temp(hover_id(), h);
    });
}

/// Take what was hovered last frame (the panel draws before the main area does).
pub fn take_hovered(ctx: &egui::Context) -> Hovered {
    ctx.data_mut(|d| d.remove_temp::<Hovered>(hover_id()))
        .unwrap_or_default()
}

// Marks on one key, as bits.
const FILL: u16 = 1; // << lane
const RING: u16 = 1 << 3; // << lane
const MIDI: u16 = 1 << 6;
const HOVER_P: u16 = 1 << 7;
const HOVER_M: u16 = 1 << 8;

type Marks = [u16; 128];

fn mark(marks: &mut Marks, key: i16, bit: u16) {
    if (0..128).contains(&key) {
        marks[key as usize] |= bit;
    }
}

const LOWEST: u8 = 24; // C1
const HIGHEST: u8 = 108; // C8
const TOOLBAR_W: f32 = 96.0;
/// Kept short: phones are held sideways, where height is scarce.
pub const PANEL_H: f32 = 108.0;
/// Open strings, low to high: E2 A2 D3 G3 B3 E4.
const STRINGS: [u8; 6] = STANDARD;
const FRETS: u8 = numerals_theory::guitar::MAX_FRET;
/// Marks by position: string (low E first), then fret.
type FretMarks = [[u16; FRETS as usize + 1]; 6];
/// The column beside the neck with the chord name and the shape arrows.
const INFO_W: f32 = 84.0;
const STRING_NAMES: [&str; 6] = ["E", "A", "D", "G", "B", "e"];

/// What a cached shape list was found for.
type ShapeKey = (Key, Chord);

/// The guitar view's state: shapes found so far, and which shape is shown.
#[derive(Default)]
pub struct GuitarState {
    cache: Vec<(ShapeKey, Arc<Vec<Shape>>)>,
    /// The chord the chosen shape belongs to; another chord starts again at the best shape.
    alt_for: Option<(Key, Chord)>,
    alt: usize,
    /// The fret the melody hand is at, so the line stays in one place on the neck.
    melody_anchor: u8,
}

impl GuitarState {
    fn shapes(&mut self, key: &Key, c: &Chord) -> Arc<Vec<Shape>> {
        if let Some((_, s)) = self.cache.iter().find(|(k, _)| *k == (*key, *c)) {
            return s.clone();
        }
        let s = Arc::new(
            build(key, c)
                .map(|b| chord_shapes(&b, &STANDARD))
                .unwrap_or_default(),
        );
        if self.cache.len() >= 48 {
            self.cache.remove(0);
        }
        self.cache.push(((*key, *c), s.clone()));
        s
    }
}

/// What the fretboard draws.
#[derive(Default)]
struct GuitarView {
    marks: Option<Box<FretMarks>>,
    /// The shape being played (chords part), for fingers, barre and muted strings.
    main: Option<Shape>,
    title: String,
    sub: String,
    /// Shape number and count, for the arrows.
    alts: Option<(usize, usize)>,
}

fn fret_mark(marks: &mut FretMarks, (s, f): (usize, u8), bit: u16) {
    if s < 6 && f <= FRETS {
        marks[s][f as usize] |= bit;
    }
}

fn shape_marks(marks: &mut FretMarks, shape: &Shape, bit: u16) {
    for (s, f) in shape.frets.iter().enumerate() {
        if let Some(f) = f {
            fret_mark(marks, (s, *f), bit);
        }
    }
}

impl NumeralsEditor {
    /// The chord and melody notes at `tick` of the open section, by lane.
    fn notes_at(&self, song: &Song, tick: u32, melody_tick: u32) -> Vec<(i16, Lane)> {
        let sec = song.active();
        let mut out = Vec::new();
        if let Some(i) = sec.event_at(tick)
            && let Content::Chord(c) = sec.chords[i].content
        {
            out.extend(self.chord_notes(&sec.key, &c));
        }
        let oct = self.params.melody_octave.value() as i16;
        for n in &sec.melody {
            if n.start_tick <= melody_tick && melody_tick < n.end_tick() {
                out.push((
                    melody_pitch(&sec.key, n.step, n.alter) + 12 * oct,
                    Lane::Melody,
                ));
            }
        }
        out
    }

    /// A chord's chord-lane and bass-lane notes, with the lanes' octaves.
    fn chord_notes(&self, key: &Key, c: &Chord) -> Vec<(i16, Lane)> {
        let Ok(v) = voice(key, c, 0, 0) else {
            return Vec::new();
        };
        let co = self.params.chord_octave.value() as i16;
        let bo = self.params.bass_octave.value() as i16;
        let mut out: Vec<(i16, Lane)> = v
            .notes()
            .iter()
            .map(|&n| (n as i16 + 12 * co, Lane::Chords))
            .collect();
        if let Some(b) = v.bass {
            out.push((b as i16 + 12 * bo, Lane::Bass));
        }
        out
    }

    /// The chord and melody notes heard now: at the playhead while playing, at the cursor while
    /// stopped, each only if its toggle is on.
    fn now_parts(&self, song: &Song) -> (Option<Chord>, Vec<i16>) {
        let show = self.prefs.keys_show;
        let sec = song.active();
        let playing = self.shared.status.playing.load(Ordering::Relaxed);
        let (t, mt) = if playing {
            match self.shared.status.section_beat() {
                Some(beat) if show.playhead => {
                    let t = (beat * TICKS_PER_QUARTER as f64).max(0.0) as u32;
                    (t, t)
                }
                _ => return (None, Vec::new()),
            }
        } else if show.cursor {
            (self.cursor, self.melody_cursor)
        } else {
            return (None, Vec::new());
        };
        let chord = sec.event_at(t).and_then(|i| match sec.chords[i].content {
            Content::Chord(c) => Some(c),
            _ => None,
        });
        let oct = self.params.melody_octave.value() as i16;
        let melody = sec
            .melody
            .iter()
            .filter(|n| n.start_tick <= mt && mt < n.end_tick())
            .map(|n| melody_pitch(&sec.key, n.step, n.alter) + 12 * oct)
            .collect();
        (chord, melody)
    }

    /// The first selected chord, if any.
    fn selected_chord(&self, song: &Song) -> Option<Chord> {
        let (a, b) = self.selection?;
        song.active()
            .chords
            .iter()
            .filter(|e| e.start_tick < b && a < e.end_tick())
            .find_map(|e| match e.content {
                Content::Chord(c) => Some(c),
                _ => None,
            })
    }

    fn bass_pitch(&self, key: &Key, c: &Chord) -> Option<i16> {
        let v = voice(key, c, 0, 0).ok()?;
        Some(v.bass? as i16 + 12 * self.params.bass_octave.value() as i16)
    }

    /// The fretboard's marks for the part it shows.
    fn guitar_view(&mut self, song: &Song) -> GuitarView {
        let show = self.prefs.keys_show;
        let role = show.guitar_role.min(2);
        let key = song.active().key;
        let (now_chord, now_melody) = self.now_parts(song);
        let selected = if show.selection {
            self.selected_chord(song)
        } else {
            None
        };
        let hover_p = self.keys_hover.palette.filter(|_| show.hover_palette);
        let hover_m = self.keys_hover.main.filter(|_| show.hover_main);
        let mut marks: Box<FretMarks> = Box::new([[0; FRETS as usize + 1]; 6]);
        let mut v = GuitarView::default();
        let mut anchor = 0u8;
        let fill = FILL << role;
        let ring = RING << role;
        match role {
            0 => {
                // The chord sounding (or under the cursor) is filled; failing that, the
                // selected chord is shown as rings, with its shape and arrows beside the neck.
                let (main_chord, main_bit) = match (now_chord, selected) {
                    (Some(c), _) => (Some(c), fill),
                    (None, Some(c)) => (Some(c), ring),
                    (None, None) => (None, fill),
                };
                if let Some(c) = main_chord {
                    let shapes = self.guitar.shapes(&key, &c);
                    if self.guitar.alt_for != Some((key, c)) {
                        self.guitar.alt_for = Some((key, c));
                        self.guitar.alt = 0;
                    }
                    let i = self.guitar.alt.min(shapes.len().saturating_sub(1));
                    v.title = symbol(&key, &c).unwrap_or_default();
                    if let Some(shape) = shapes.get(i) {
                        shape_marks(&mut marks, shape, main_bit);
                        anchor = shape.base_fret();
                        v.sub = shape.notation();
                        v.alts = Some((i, shapes.len()));
                        v.main = Some(shape.clone());
                    } else {
                        v.sub = "No shape".into();
                    }
                }
                let mut ring_best = |marks: &mut FretMarks, c: Chord, bit: u16| {
                    if let Some(s) = self.guitar.shapes(&key, &c).first() {
                        shape_marks(marks, s, bit);
                    }
                };
                if let Some(c) = selected.filter(|c| Some(*c) != main_chord) {
                    ring_best(&mut marks, c, ring);
                }
                if let Some(c) = hover_p {
                    ring_best(&mut marks, c, HOVER_P);
                }
                if let Some(MainHover::Chord(c)) = hover_m {
                    ring_best(&mut marks, c, HOVER_M);
                }
            }
            1 => {
                let place = |p: i16| place_note(p, &STANDARD, 1, (0, 2));
                let (main_chord, main_bit) = match (now_chord, selected) {
                    (Some(c), _) => (Some(c), fill),
                    (None, Some(c)) => (Some(c), ring),
                    (None, None) => (None, fill),
                };
                if let Some(c) = main_chord
                    && let Some(p) = self.bass_pitch(&key, &c)
                    && let Some(at) = place(p)
                {
                    fret_mark(&mut marks, at, main_bit);
                    v.title = symbol(&key, &c).unwrap_or_default();
                    v.sub = format!("{} fret {}", STRING_NAMES[at.0], at.1);
                    anchor = at.1.saturating_sub(1);
                }
                let ring_bass = |marks: &mut FretMarks, c: Chord, bit: u16| {
                    if let Some(at) = self.bass_pitch(&key, &c).and_then(place) {
                        fret_mark(marks, at, bit);
                    }
                };
                if let Some(c) = selected.filter(|c| Some(*c) != main_chord) {
                    ring_bass(&mut marks, c, ring);
                }
                if let Some(c) = hover_p {
                    ring_bass(&mut marks, c, HOVER_P);
                }
                if let Some(MainHover::Chord(c)) = hover_m {
                    ring_bass(&mut marks, c, HOVER_M);
                }
            }
            _ => {
                if self.guitar.melody_anchor == 0 {
                    self.guitar.melody_anchor = 5;
                }
                let oct = self.params.melody_octave.value() as i16;
                let sec = song.active();
                let mut hand = self.guitar.melody_anchor;
                for p in &now_melody {
                    if let Some(at) = place_note(*p, &STANDARD, hand, (2, 5)) {
                        fret_mark(&mut marks, at, fill);
                        v.title = "Melody".into();
                        v.sub = format!("{} fret {}", STRING_NAMES[at.0], at.1);
                        if at.1 > 0 {
                            hand = at.1.saturating_sub(1).max(1);
                        }
                    }
                }
                self.guitar.melody_anchor = hand;
                anchor = hand;
                if show.selection
                    && let Some(n) = self.melody_sel
                {
                    let p = melody_pitch(&sec.key, n.step, n.alter) + 12 * oct;
                    if let Some(at) = place_note(p, &STANDARD, hand, (2, 5)) {
                        fret_mark(&mut marks, at, ring);
                    }
                }
                if let Some(MainHover::Step(step, alter)) = hover_m {
                    let p = melody_pitch(&sec.key, step, alter) + 12 * oct;
                    if let Some(at) = place_note(p, &STANDARD, hand, (2, 5)) {
                        fret_mark(&mut marks, at, HOVER_M);
                    }
                }
            }
        }
        if show.midi_in {
            for k in crate::shared::HeldKeys::keys(self.shared.held.bits()) {
                if let Some(at) = place_note(k as i16, &STANDARD, anchor, (0, 5)) {
                    fret_mark(&mut marks, at, MIDI);
                }
            }
        }
        v.marks = Some(marks);
        v
    }

    fn keys_marks(&self, song: &Song) -> Marks {
        let show = self.prefs.keys_show;
        let mut marks = [0u16; 128];
        let lane_on = |l: Lane| show.lanes[l.index()];
        let sec = song.active();
        let playing = self.shared.status.playing.load(Ordering::Relaxed);
        let q = TICKS_PER_QUARTER as f64;
        if playing {
            if show.playhead
                && let Some(beat) = self.shared.status.section_beat()
            {
                let t = (beat * q).max(0.0) as u32;
                for (k, l) in self.notes_at(song, t, t) {
                    if lane_on(l) {
                        mark(&mut marks, k, FILL << l.index());
                    }
                }
            }
        } else if show.cursor {
            for (k, l) in self.notes_at(song, self.cursor, self.melody_cursor) {
                if lane_on(l) {
                    mark(&mut marks, k, FILL << l.index());
                }
            }
        }
        if show.selection {
            if let Some((a, b)) = self.selection {
                for e in sec
                    .chords
                    .iter()
                    .filter(|e| e.start_tick < b && a < e.end_tick())
                {
                    if let Content::Chord(c) = e.content {
                        for (k, l) in self.chord_notes(&sec.key, &c) {
                            if lane_on(l) {
                                mark(&mut marks, k, RING << l.index());
                            }
                        }
                    }
                }
            }
            if let Some(n) = self.melody_sel
                && lane_on(Lane::Melody)
            {
                let oct = self.params.melody_octave.value() as i16;
                let k = melody_pitch(&sec.key, n.step, n.alter) + 12 * oct;
                mark(&mut marks, k, RING << Lane::Melody.index());
            }
        }
        if show.midi_in {
            for k in crate::shared::HeldKeys::keys(self.shared.held.bits()) {
                mark(&mut marks, k as i16, MIDI);
            }
        }
        let hover_chord = |marks: &mut Marks, c: &Chord, bit: u16| {
            for (k, l) in self.chord_notes(&sec.key, c) {
                if lane_on(l) {
                    mark(marks, k, bit);
                }
            }
        };
        if show.hover_palette
            && let Some(c) = self.keys_hover.palette
        {
            hover_chord(&mut marks, &c, HOVER_P);
        }
        if show.hover_main {
            match self.keys_hover.main {
                Some(MainHover::Chord(c)) => hover_chord(&mut marks, &c, HOVER_M),
                Some(MainHover::Step(step, alter)) if lane_on(Lane::Melody) => {
                    let oct = self.params.melody_octave.value() as i16;
                    mark(
                        &mut marks,
                        melody_pitch(&sec.key, step, alter) + 12 * oct,
                        HOVER_M,
                    );
                }
                _ => {}
            }
        }
        marks
    }

    /// The keys panel: its toolbar, then the piano or the fretboard.
    pub(super) fn keys_panel(&mut self, ui: &mut Ui, song: &Song) {
        let colors: [Color32; 3] = std::array::from_fn(|i| lane_color(song.lane(Lane::ALL[i])));
        let full = ui.available_rect_before_wrap();
        let (bar, area) = full.split_left_right_at_x(full.min.x + TOOLBAR_W);
        ui.painter().line_segment(
            [
                pos2(bar.max.x, bar.min.y + 6.0),
                pos2(bar.max.x, bar.max.y - 6.0),
            ],
            Stroke::new(1.0, border()),
        );
        let mut bar_ui = ui.new_child(egui::UiBuilder::new().max_rect(bar.shrink2(vec2(6.0, 5.0))));
        self.keys_toolbar(&mut bar_ui, &colors);
        let area = area.shrink2(vec2(10.0, 8.0));
        ui.allocate_rect(full, Sense::hover());
        match self.prefs.keys_view {
            KeysView::Piano => {
                let marks = self.keys_marks(song);
                let pressed = self.piano_play(ui, area);
                piano(
                    &ui.painter_at(area),
                    area,
                    &marks,
                    &colors,
                    self.prefs.middle_c,
                    pressed,
                )
            }
            KeysView::Guitar => {
                let view = self.guitar_view(song);
                let (neck, info) = area.split_left_right_at_x(area.max.x - INFO_W);
                if let Some(marks) = &view.marks {
                    let role = self.prefs.keys_show.guitar_role.min(2);
                    // Room above and below for the rings around the outer strings.
                    fretboard(
                        &ui.painter_at(neck.expand2(vec2(0.0, 7.0))),
                        neck.with_max_x(neck.max.x - 10.0),
                        marks,
                        &colors,
                        view.main.as_ref(),
                        colors[role],
                    );
                }
                self.guitar_info(ui, info, &view);
            }
        }
    }

    /// Play the piano with the mouse: press a key, or drag across keys. Returns the key held.
    fn piano_play(&mut self, ui: &mut Ui, area: Rect) -> Option<u8> {
        let id = egui::Id::unique("numerals_piano_play");
        let resp = ui.interact(area, id, Sense::click_and_drag());
        let held: Option<u8> = ui.data(|d| d.get_temp(id));
        let down = resp.is_pointer_button_down_on();
        let now = if down {
            ui.input(|i| i.pointer.interact_pos())
                .and_then(|p| piano_key_at(area, p))
        } else {
            None
        };
        if now != held {
            match now {
                Some(k) => {
                    let oct = self.params.melody_octave.value() as i16;
                    self.shared.audition(AuditionMsg::Start {
                        what: Audition::Note(k as i16 - 12 * oct),
                        beats: None,
                    });
                }
                None => self.stop_audition(),
            }
            ui.data_mut(|d| match now {
                Some(k) => {
                    d.insert_temp(id, k);
                }
                None => d.remove::<u8>(id),
            });
        }
        now
    }

    /// The column beside the neck: the chord, its shape, and arrows to step through shapes.
    fn guitar_info(&mut self, ui: &mut Ui, r: Rect, view: &GuitarView) {
        let p = ui.painter_at(r);
        p.text(
            pos2(r.center().x, r.min.y + 14.0),
            egui::Align2::CENTER_CENTER,
            &view.title,
            egui::FontId::proportional(15.0),
            text(),
        );
        p.text(
            pos2(r.center().x, r.min.y + 34.0),
            egui::Align2::CENTER_CENTER,
            &view.sub,
            egui::FontId::monospace(10.5),
            text_muted(),
        );
        let Some((i, n)) = view.alts else {
            return;
        };
        let y = r.min.y + 62.0;
        p.text(
            pos2(r.center().x, y),
            egui::Align2::CENTER_CENTER,
            format!("{} / {}", i + 1, n),
            egui::FontId::proportional(11.0),
            text_faint(),
        );
        for (dir, x) in [(-1i32, r.min.x + 10.0), (1, r.max.x - 10.0)] {
            let b = Rect::from_center_size(pos2(x, y), vec2(18.0, 20.0));
            let enabled = if dir < 0 { i > 0 } else { i + 1 < n };
            let resp = ui
                .interact(b, ui.scope_id().with(("guitar_alt", dir)), Sense::click())
                .on_hover_text(if dir < 0 {
                    "Previous shape (easier)"
                } else {
                    "Next shape"
                });
            let color = match (enabled, resp.hovered()) {
                (false, _) => with_alpha(text_faint(), 80),
                (true, true) => text(),
                (true, false) => text_muted(),
            };
            let c = b.center();
            let d = dir as f32 * 3.0;
            let st = Stroke::new(1.8, color);
            p.line_segment([c + vec2(-d, -5.0), c + vec2(d, 0.0)], st);
            p.line_segment([c + vec2(d, 0.0), c + vec2(-d, 5.0)], st);
            if enabled && resp.clicked() {
                self.guitar.alt = (i as i32 + dir).max(0) as usize;
            }
        }
    }

    fn keys_toolbar(&mut self, ui: &mut Ui, colors: &[Color32; 3]) {
        let show = &mut self.prefs.keys_show;
        let view = &mut self.prefs.keys_view;
        ui.spacing_mut().item_spacing = vec2(3.0, 2.0);
        ui.spacing_mut().interact_size.y = TOOL_H;
        egui::Grid::new("keys_toolbar")
            .spacing(vec2(3.0, 2.0))
            .min_row_height(TOOL_H)
            .show(ui, |ui| {
                if tool(ui, *view == KeysView::Piano, "Piano", |p, r, c| {
                    icons::paint(p, r, Icon::Keys, c)
                })
                .clicked()
                {
                    *view = KeysView::Piano;
                }
                if tool(ui, *view == KeysView::Guitar, "Guitar fretboard (standard tuning): one part at a time, in playable positions", |p, r, c| {
                    icons::paint(p, r, Icon::Guitar, c)
                })
                .clicked()
                {
                    *view = KeysView::Guitar;
                }
                ui.label("");
                ui.end_row();

                toggle(ui, &mut show.playhead, "Playhead: the notes sounding as it plays, filled in their lane's colour", |p, r, c| {
                    icons::paint(p, r, Icon::Play, c)
                });
                toggle(ui, &mut show.cursor, "Cursor: while stopped, the chord and melody under the cursor, filled in their lane's colour", |p, r, c| {
                    let x = r.center().x;
                    p.line_segment([pos2(x, r.min.y + 5.0), pos2(x, r.max.y - 5.0)], Stroke::new(2.0, c));
                    p.line_segment([pos2(x - 3.0, r.min.y + 5.0), pos2(x + 3.0, r.min.y + 5.0)], Stroke::new(1.5, c));
                    p.line_segment([pos2(x - 3.0, r.max.y - 5.0), pos2(x + 3.0, r.max.y - 5.0)], Stroke::new(1.5, c));
                });
                toggle(ui, &mut show.selection, "Selection: the selected chords or melody note, ringed in their lane's colour", |p, r, c| {
                    p.rect_stroke(Rect::from_center_size(r.center(), vec2(11.0, 11.0)), 2.0, Stroke::new(2.0, c), StrokeKind::Middle);
                });
                ui.end_row();

                toggle(ui, &mut show.midi_in, "MIDI in: keys held on your MIDI keyboard, marked with a white dot", |p, r, c| {
                    p.circle_filled(r.center(), 4.0, c);
                });
                toggle(ui, &mut show.hover_palette, "Hovering the palette: what a chord would play, ringed in pink", |p, r, c| {
                    let c = if c == text_faint() { c } else { super::theme::hover_palette() };
                    p.circle_stroke(r.center(), 5.5, Stroke::new(2.0, c));
                });
                toggle(ui, &mut show.hover_main, "Hovering the staff or melody grid: what a chord block or melody row would play, ringed in green", |p, r, c| {
                    let c = if c == text_faint() { c } else { super::theme::hover_main() };
                    p.circle_stroke(r.center(), 5.5, Stroke::new(2.0, c));
                });
                ui.end_row();

                let guitar = *view == KeysView::Guitar;
                for (i, lane) in Lane::ALL.into_iter().enumerate() {
                    let color = colors[i];
                    let letter = &lane.name()[..1];
                    let draw = |p: &Painter, r: Rect, c: Color32| {
                        let fill = if c == text_faint() { with_alpha(color, 60) } else { color };
                        p.rect_filled(Rect::from_center_size(r.center(), vec2(14.0, 14.0)), 3.0, fill);
                        p.text(r.center(), egui::Align2::CENTER_CENTER, letter, egui::FontId::proportional(10.0), Color32::WHITE);
                    };
                    if guitar {
                        let tip = format!("Guitar: show the {} part", lane.name().to_lowercase());
                        if tool(ui, show.guitar_role == i, &tip, draw).clicked() {
                            show.guitar_role = i;
                        }
                    } else {
                        toggle(ui, &mut show.lanes[i], &format!("Show the {} lane", lane.name().to_lowercase()), draw);
                    }
                }
                ui.end_row();
            });
    }
}

const TOOL_H: f32 = 23.0;

/// A small toolbar button; `draw` paints its glyph in the given colour.
fn tool(
    ui: &mut Ui,
    on: bool,
    tip: &str,
    draw: impl FnOnce(&Painter, Rect, Color32),
) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(vec2(26.0, TOOL_H), Sense::click());
    let bg = match (on, r.hovered()) {
        (true, _) => surface_3(),
        (false, true) => surface_2(),
        _ => Color32::TRANSPARENT,
    };
    ui.painter().rect_filled(rect, 5.0, bg);
    if on {
        ui.painter()
            .rect_stroke(rect, 5.0, Stroke::new(1.0, border()), StrokeKind::Inside);
    }
    draw(
        ui.painter(),
        rect.shrink(3.0),
        if on { text() } else { text_faint() },
    );
    r.on_hover_text(tip)
}

fn toggle(ui: &mut Ui, on: &mut bool, tip: &str, draw: impl FnOnce(&Painter, Rect, Color32)) {
    if tool(ui, *on, tip, draw).clicked() {
        *on = !*on;
    }
}

fn is_black(k: u8) -> bool {
    matches!(k % 12, 1 | 3 | 6 | 8 | 10)
}

/// The lane colours filled in on a key, in lane order.
fn fills(m: u16, colors: &[Color32; 3]) -> Vec<Color32> {
    (0..3)
        .filter(|i| m & (FILL << i) != 0)
        .map(|i| colors[i])
        .collect()
}

/// The dots on a piano key: a lane colour for each filled lane, then white for MIDI in.
fn dots(m: u16, colors: &[Color32; 3]) -> Vec<Color32> {
    let mut out = fills(m, colors);
    if m & MIDI != 0 {
        out.push(Color32::WHITE);
    }
    out
}

/// Where `n` dots of radius `r` go, in rows of up to `columns` stacked up from `bottom`. Each row
/// is centred on `x`; the first row is the top one.
fn dot_centres(n: usize, columns: usize, x: f32, bottom: f32, r: f32) -> Vec<Pos2> {
    let step = 2.0 * r + DOT_GAP;
    let rows = n.div_ceil(columns);
    (0..n)
        .map(|i| {
            let (row, col) = (i / columns, i % columns);
            let in_row = columns.min(n - row * columns);
            pos2(
                x + (col as f32 - (in_row - 1) as f32 / 2.0) * step,
                bottom - r - (rows - 1 - row) as f32 * step,
            )
        })
        .collect()
}

fn paint_dots(p: &Painter, centres: &[Pos2], dots: &[Color32], r: f32) {
    for (c, col) in centres.iter().zip(dots) {
        p.circle_filled(*c, r, *col);
        // White would be lost on a light key without an edge.
        if *col == Color32::WHITE {
            p.circle_stroke(*c, r, Stroke::new(1.0, bg()));
        }
    }
}

/// The rings on a key: selection rings in lane colours, then hover rings, innermost last.
fn rings(m: u16, colors: &[Color32; 3]) -> Vec<Color32> {
    let mut out: Vec<Color32> = (0..3)
        .filter(|i| m & (RING << i) != 0)
        .map(|i| colors[i])
        .collect();
    if m & HOVER_P != 0 {
        out.push(super::theme::hover_palette());
    }
    if m & HOVER_M != 0 {
        out.push(super::theme::hover_main());
    }
    out
}

const PIANO_LABEL_H: f32 = 13.0;
/// How much of a white key shows below the black keys: room for two rows of dots and the octave
/// name.
const PIANO_FRONT_H: f32 = 28.0;
const DOT_GAP: f32 = 1.0;

/// The rectangle of key `k` in a piano drawn into `area`.
fn piano_rect(area: Rect, k: u8) -> Rect {
    let n_whites = (LOWEST..=HIGHEST).filter(|k| !is_black(*k)).count();
    let ww = area.width() / n_whites as f32;
    let bw = ww * 0.62;
    let bh = area.height() - PIANO_FRONT_H;
    let white_x = |k: u8| -> f32 {
        let i = (LOWEST..k).filter(|w| !is_black(*w)).count();
        area.min.x + ww * i as f32
    };
    if is_black(k) {
        let x = white_x(k + 1);
        Rect::from_min_size(pos2(x - bw / 2.0, area.min.y), vec2(bw, bh))
    } else {
        Rect::from_min_size(pos2(white_x(k), area.min.y), vec2(ww, area.height()))
    }
}

/// The key under `pos`; black keys sit on top.
fn piano_key_at(area: Rect, pos: Pos2) -> Option<u8> {
    if !area.contains(pos) {
        return None;
    }
    (LOWEST..=HIGHEST)
        .filter(|k| is_black(*k))
        .chain((LOWEST..=HIGHEST).filter(|k| !is_black(*k)))
        .find(|k| piano_rect(area, *k).contains(pos))
}

fn piano(
    p: &Painter,
    area: Rect,
    marks: &Marks,
    colors: &[Color32; 3],
    middle_c: i8,
    pressed: Option<u8>,
) {
    let whites: Vec<u8> = (LOWEST..=HIGHEST).filter(|k| !is_black(*k)).collect();
    let ww = area.width() / whites.len() as f32;
    let label_h = PIANO_LABEL_H;
    let bw = ww * 0.62;
    let rect_of = |k: u8| piano_rect(area, k);
    // Small enough for two side by side on a white key, and two rows below the black keys.
    let dot_r = ((ww - 3.0 - DOT_GAP) / 4.0).clamp(1.5, 3.0);
    let white_fill = Color32::from_rgb(0xE9, 0xE7, 0xEF);
    let black_fill = Color32::from_rgb(0x1A, 0x17, 0x22);
    // The octave from middle C up, a shade lighter, to find your place.
    let shade = |k: u8| (60..72).contains(&k);
    let dark = dark_piano();
    let rgb = |v: u32| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
    let black_base = |k: u8| match (dark, shade(k)) {
        (true, true) => rgb(0x24222D),
        (true, false) => rgb(0x15141B),
        (false, true) => rgb(0x2A2634),
        (false, false) => black_fill,
    };
    for &k in &whites {
        let r = rect_of(k).shrink2(vec2(0.5, 0.0));
        let base = match (dark, shade(k)) {
            (true, true) => rgb(0x4A4957),
            (true, false) => rgb(0x3D3C48),
            (false, true) => Color32::WHITE,
            (false, false) => white_fill,
        };
        p.rect_filled(
            r,
            egui::CornerRadius {
                nw: 0,
                ne: 0,
                sw: 3,
                se: 3,
            },
            base,
        );
        if dark {
            // A soft sheen from the back of the key, and a darker gap beside the next key.
            let lift = |d: u8| {
                Color32::from_rgb(
                    base.r().saturating_add(d),
                    base.g().saturating_add(d),
                    base.b().saturating_add(d + 2),
                )
            };
            let body = Rect::from_min_max(r.min, pos2(r.max.x, r.max.y - 3.0));
            vgradient(p, body, lift(10), base);
            p.line_segment(
                [pos2(r.max.x, r.min.y), pos2(r.max.x, r.max.y - 2.0)],
                Stroke::new(1.0, rgb(0x1C1B23)),
            );
        }
        let m = marks[k as usize];
        if pressed == Some(k) {
            // Pushed down: a grey a little darker than the key, deepest at the front edge.
            let (top, bottom) = if shade(k) { (0.9, 0.74) } else { (0.88, 0.7) };
            let grey = |f: f32| {
                let v = (base.r() as f32 * f).round() as u8;
                Color32::from_rgb(v, v, (v as f32 * 1.03).min(255.0) as u8)
            };
            vgradient(p, r.shrink2(vec2(0.0, 0.0)), grey(top), grey(bottom));
        }
        draw_rings(p, r.shrink(1.0), &rings(m, colors), 2.0);
        // Below the black keys, so the dots read on every white key.
        let d = dots(m, colors);
        let at = dot_centres(d.len(), 2, r.center().x, r.max.y - label_h, dot_r);
        paint_dots(p, &at, &d, dot_r);
        if k % 12 == 0 {
            let octave = (k as i32 / 12) - 5 + middle_c as i32;
            p.text(
                pos2(r.center().x, r.max.y - label_h / 2.0 - 0.5),
                egui::Align2::CENTER_CENTER,
                format!("C{octave}"),
                egui::FontId::proportional(9.5),
                match (dark, k == 60) {
                    (true, true) => rgb(0xE8E5F2),
                    (true, false) => rgb(0x8C899C),
                    (false, true) => Color32::from_rgb(0x3E, 0x3A, 0x4C),
                    (false, false) => Color32::from_rgb(0xA6, 0xA2, 0xB4),
                },
            );
        }
    }
    for k in (LOWEST..=HIGHEST).filter(|k| is_black(*k)) {
        let r = rect_of(k);
        p.rect_filled(
            r,
            egui::CornerRadius {
                nw: 0,
                ne: 0,
                sw: 2,
                se: 2,
            },
            black_base(k),
        );
        if dark {
            // A bevel: a light top edge fading down, and a lit lip at the front.
            let b = black_base(k);
            let up = |c: Color32, d: u8| {
                Color32::from_rgb(
                    c.r().saturating_add(d),
                    c.g().saturating_add(d),
                    c.b().saturating_add(d + 2),
                )
            };
            let inner = r.shrink2(vec2(1.0, 0.0));
            vgradient(
                p,
                Rect::from_min_max(inner.min, pos2(inner.max.x, r.max.y - 4.0)),
                up(b, 16),
                b,
            );
            p.rect_filled(
                Rect::from_min_max(
                    pos2(inner.min.x, r.max.y - 4.0),
                    pos2(inner.max.x, r.max.y - 1.0),
                ),
                1.0,
                up(b, 30),
            );
        }
        let m = marks[k as usize];
        if pressed == Some(k) {
            // Pushed down: a touch lighter than the key, brightest at the front edge.
            let lift = |c: Color32, d: u8| {
                Color32::from_rgb(
                    c.r().saturating_add(d),
                    c.g().saturating_add(d),
                    c.b().saturating_add(d),
                )
            };
            let base = black_base(k);
            let d = if dark { 10 } else { 0 };
            vgradient(p, r, lift(base, 14 + d), lift(base, 40 + d));
        }
        draw_rings(p, r, &rings(m, colors), 1.5);
        let d = dots(m, colors);
        let black_r = dot_r.min(bw / 2.0 - 1.0);
        let at = dot_centres(d.len(), 1, r.center().x, r.max.y - 4.0, black_r);
        paint_dots(p, &at, &d, black_r);
    }
}

/// Fill `r` with a vertical gradient from `top` to `bottom`.
fn vgradient(p: &Painter, r: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    let v = |pos: Pos2, color: Color32| egui::epaint::Vertex {
        pos,
        uv: egui::epaint::WHITE_UV,
        color,
    };
    mesh.vertices = vec![
        v(r.left_top(), top),
        v(r.right_top(), top),
        v(r.right_bottom(), bottom),
        v(r.left_bottom(), bottom),
    ];
    mesh.indices = vec![0, 1, 2, 0, 2, 3];
    p.add(egui::Shape::mesh(mesh));
}

fn draw_rings(p: &Painter, r: Rect, rings: &[Color32], w: f32) {
    for (i, c) in rings.iter().enumerate() {
        let inset = i as f32 * (w + 0.5);
        let rr = r.shrink(inset);
        if rr.width() > 2.0 {
            p.rect_stroke(rr, 2.0, Stroke::new(w, *c), StrokeKind::Inside);
        }
    }
}

fn fretboard(
    p: &Painter,
    area: Rect,
    marks: &FretMarks,
    colors: &[Color32; 3],
    main: Option<&Shape>,
    main_color: Color32,
) {
    let label_h = 11.0;
    let board = Rect::from_min_max(area.min, pos2(area.max.x, area.max.y - label_h));
    let open_w = 26.0;
    let fret_w = (board.width() - open_w) / FRETS as f32;
    let string_gap = board.height() / STRINGS.len() as f32;
    // High E at the top, as in tab.
    let y_of =
        |s: usize| board.min.y + string_gap * (STRINGS.len() - 1 - s) as f32 + string_gap / 2.0;
    let x_of = |fret: u8| -> f32 {
        if fret == 0 {
            board.min.x + open_w / 2.0
        } else {
            board.min.x + open_w + fret_w * (fret as f32 - 0.5)
        }
    };
    let neck = Rect::from_min_max(pos2(board.min.x + open_w, board.min.y), board.max);
    p.rect_filled(neck, 3.0, Color32::from_rgb(0x24, 0x1E, 0x1C));
    // Inlays.
    for f in [3u8, 5, 7, 9, 15] {
        p.circle_filled(
            pos2(x_of(f), board.center().y),
            3.5,
            with_alpha(Color32::WHITE, 30),
        );
    }
    for dy in [-1.0, 1.0] {
        p.circle_filled(
            pos2(x_of(12), board.center().y + dy * string_gap),
            3.5,
            with_alpha(Color32::WHITE, 30),
        );
    }
    // Nut and frets.
    p.line_segment(
        [pos2(neck.min.x, neck.min.y), pos2(neck.min.x, neck.max.y)],
        Stroke::new(3.0, Color32::from_rgb(0xD8, 0xD5, 0xE0)),
    );
    for f in 1..=FRETS {
        let x = board.min.x + open_w + fret_w * f as f32;
        p.line_segment(
            [pos2(x, neck.min.y), pos2(x, neck.max.y)],
            Stroke::new(1.5, Color32::from_rgb(0x8A, 0x84, 0x96)),
        );
    }
    for f in [0u8, 3, 5, 7, 9, 12, 15] {
        p.text(
            pos2(x_of(f), area.max.y - label_h / 2.0 + 1.0),
            egui::Align2::CENTER_CENTER,
            f.to_string(),
            egui::FontId::proportional(9.5),
            text_faint(),
        );
    }
    for (s, _) in STRINGS.iter().enumerate() {
        let y = y_of(s);
        let w = 1.0 + (STRINGS.len() - 1 - s) as f32 * 0.25;
        p.line_segment(
            [pos2(board.min.x + 4.0, y), pos2(board.max.x, y)],
            Stroke::new(w, Color32::from_rgb(0xB8, 0xB0, 0xA0)),
        );
    }
    // A note with one ring is no taller than the space between strings.
    let radius = (string_gap * 0.5 - 1.6).min(fret_w * 0.38).max(4.0);
    if let Some(b) = main.and_then(|m| m.barre) {
        let x = x_of(b.fret);
        let r = Rect::from_min_max(
            pos2(x - radius * 0.7, y_of(b.to as usize) - radius * 0.9),
            pos2(x + radius * 0.7, y_of(b.from as usize) + radius * 0.9),
        );
        p.rect_filled(r, radius * 0.7, with_alpha(main_color, 150));
    }
    for (s, row) in marks.iter().enumerate() {
        for (f, &m) in row.iter().enumerate() {
            if m != 0 {
                spot(p, pos2(x_of(f as u8), y_of(s)), radius, m, colors);
            }
        }
    }
    if let Some(shape) = main {
        for s in 0..6 {
            let c = pos2(x_of(shape.frets[s].unwrap_or(0)), y_of(s));
            match shape.frets[s] {
                None => {
                    let d = radius * 0.45;
                    let st = Stroke::new(1.6, text_muted());
                    p.line_segment([c + vec2(-d, -d), c + vec2(d, d)], st);
                    p.line_segment([c + vec2(-d, d), c + vec2(d, -d)], st);
                }
                Some(f) if f > 0 && shape.fingers[s] > 0 => {
                    p.text(
                        c,
                        egui::Align2::CENTER_CENTER,
                        shape.fingers[s].to_string(),
                        egui::FontId::proportional((radius * 1.1).max(9.0)),
                        Color32::WHITE,
                    );
                }
                _ => {}
            }
        }
    }
}

/// One note on the fretboard: lane fills as nested discs, rings around, a white dot for MIDI in.
fn spot(p: &Painter, c: Pos2, radius: f32, m: u16, colors: &[Color32; 3]) {
    let f = fills(m, colors);
    for (i, col) in f.iter().enumerate() {
        p.circle_filled(c, radius * (1.0 - 0.3 * i as f32), *col);
    }
    for (i, col) in rings(m, colors).iter().enumerate() {
        p.circle_stroke(c, radius + 0.8 + i as f32 * 2.0, Stroke::new(1.6, *col));
    }
    if m & MIDI != 0 {
        p.circle_filled(c, radius * 0.35, Color32::WHITE);
        p.circle_stroke(c, radius * 0.35, Stroke::new(1.0, bg()));
    }
}
