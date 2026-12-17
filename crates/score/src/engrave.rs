//! Lay a [`Piece`] out on pages: systems of measures with clefs, key and time signatures,
//! chord symbols above and numerals below, notes with stems, flags, dots, accidentals, ledger
//! lines and ties, and guitar tab.
//!
//! Spacing is proportional to time within a measure; measures get room for their busiest staff
//! and each system is stretched to the page width.

use crate::Options;
use crate::pdf::{Glyphs, Page, text_width};
use crate::piece::{Clef, Event, Piece, Pitch, key_alters, key_signature};
use numerals_model::TICKS_PER_QUARTER;

const Q: u32 = TICKS_PER_QUARTER;

// SMuFL code points.
const G_CLEF: char = '\u{E050}';
const G_CLEF_8VB: char = '\u{E052}';
const F_CLEF: char = '\u{E062}';
const TAB_CLEF: char = '\u{E06D}';
const HEAD_WHOLE: char = '\u{E0A2}';
const HEAD_HALF: char = '\u{E0A3}';
const HEAD_BLACK: char = '\u{E0A4}';
const FLAG_8_UP: char = '\u{E240}';
const FLAG_8_DOWN: char = '\u{E241}';
const FLAG_16_UP: char = '\u{E242}';
const FLAG_16_DOWN: char = '\u{E243}';
const DOT: char = '\u{E1E7}';
const REST_WHOLE: char = '\u{E4E3}';
const REST_HALF: char = '\u{E4E4}';
const REST_QUARTER: char = '\u{E4E5}';
const REST_8: char = '\u{E4E6}';
const REST_16: char = '\u{E4E7}';
const BRACE: char = '\u{E000}';

fn accidental(a: i8) -> char {
    match a {
        -2 => '\u{E264}',
        -1 => '\u{E260}',
        1 => '\u{E262}',
        2 => '\u{E263}',
        _ => '\u{E261}',
    }
}

fn time_digit(d: u32) -> char {
    char::from_u32(0xE080 + d).unwrap_or('\u{E080}')
}

/// Page sizes in points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paper {
    Letter,
    A4,
}

impl Paper {
    pub(crate) fn size(self) -> (f32, f32) {
        match self {
            Paper::Letter => (612.0, 792.0),
            Paper::A4 => (595.0, 842.0),
        }
    }
}

/// Staff space, in points.
const SP: f32 = 5.6;
/// Line gap on a tab staff.
const TSP: f32 = SP * 1.45;
const MARGIN: f32 = 40.0;
const FONT: f32 = SP * 4.0;
const HEAD_W: f32 = SP * 1.18;
const LINE: f32 = 0.55;
/// The smallest the score is shrunk to; past this a very full line is squeezed instead.
const MIN_ZOOM: f32 = 0.55;

/// The bottom line's diatonic position for a clef (E4 for treble, G2 for bass).
fn bottom(clef: Clef) -> i16 {
    match clef {
        Clef::Treble | Clef::Treble8vb | Clef::Tab => 4 * 7 + 2,
        Clef::Bass => 2 * 7 + 4,
    }
}

fn staff_height(clef: Clef) -> f32 {
    if clef == Clef::Tab {
        TSP * 5.0
    } else {
        SP * 4.0
    }
}

/// Positions of the key signature's accidentals, in steps above the treble staff's bottom line.
const SHARP_STEPS: [i16; 7] = [8, 5, 9, 6, 3, 7, 4];
const FLAT_STEPS: [i16; 7] = [4, 7, 3, 6, 2, 5, 1];

struct Ctx<'a> {
    g: Glyphs,
    pages: Vec<Page>,
    page: Page,
    y: f32,
    opts: &'a Options,
}

impl Ctx<'_> {
    fn new_page(&mut self) {
        let (w, h) = self.opts.paper.size();
        let done = std::mem::replace(&mut self.page, Page::new(w, h));
        self.pages.push(done);
        self.y = MARGIN;
    }
}

/// One staff's place in a system.
struct Row {
    clef: Clef,
    top: f32,
    brace_next: bool,
}

fn step_y(row: &Row, p: &Pitch) -> (i16, f32) {
    let s = p.diatonic() - bottom(row.clef);
    (s, row.top + SP * 4.0 - s as f32 * SP / 2.0)
}

/// How many bars a line holds, by the beats in a bar. Every line of a section holds this many
/// (its last may hold fewer); a line too full to fit shrinks the whole score instead.
pub fn bars_per_line(beats: u8) -> usize {
    match beats {
        0..=4 => 4,
        5..=6 => 3,
        _ => 2,
    }
}

/// The least room a measure can be drawn in: its shortest note's share of the bar must hold a
/// note head, and its chord symbols must fit side by side (about 6.5 points a character).
fn measure_need(m: &crate::piece::Measure, bar: u32) -> f32 {
    let shortest = m
        .staves
        .iter()
        .flatten()
        .map(|e| e.dur)
        .min()
        .unwrap_or(bar)
        .clamp(Q / 4, bar.max(Q / 4));
    let notes = SP * 3.0 + 9.0 * bar as f32 / shortest as f32;
    let text: f32 = m
        .marks
        .iter()
        .map(|k| k.symbol.chars().count().max(k.numeral.chars().count()) as f32 * 6.5 + 10.0)
        .sum();
    notes.max(text + SP * 3.0).max(40.0)
}

/// Widths for the bars of one line, filling `share` points: equal, except that a bar needing
/// more than the equal width gets what it needs and the others split the rest. Bars may spill
/// past `share` into `room` to fit, and are squeezed only if they exceed `room`.
fn even_widths(needs: &[f32], share: f32, room: f32) -> Vec<f32> {
    let total: f32 = needs.iter().sum();
    if total > room {
        return needs.iter().map(|w| w * room / total).collect();
    }
    let mut sorted = needs.to_vec();
    sorted.sort_by(|a, b| b.total_cmp(a));
    // Set the widest bars aside while they are wider than an equal split of what remains.
    let (mut left, mut n) = (share, sorted.len());
    for &w in &sorted {
        if w <= left / n as f32 {
            break;
        }
        left -= w;
        n -= 1;
    }
    let level = if n > 0 { left / n as f32 } else { 0.0 };
    needs.iter().map(|&w| w.max(level)).collect()
}

/// How much to shrink the score (1 is full size) so that every line's bars fit the page.
fn fit(piece: &Piece, page_w: f32, name_w: f32) -> f32 {
    let mut widest = 0.0_f32;
    let mut indent = name_w;
    for sec in &piece.sections {
        let bar = Q * sec.beats as u32;
        let ks = key_signature(&sec.key);
        for (i, line) in sec.measures.chunks(bars_per_line(sec.beats)).enumerate() {
            let needs: f32 = line.iter().map(|m| measure_need(m, bar)).sum();
            widest = widest.max(indent + prefix_width(ks, i == 0) + needs);
            indent = 0.0;
        }
    }
    (page_w / (widest + MARGIN * 2.0)).clamp(MIN_ZOOM, 1.0)
}

fn prefix_width(clef_key: i8, time: bool) -> f32 {
    SP * 3.6 + clef_key.unsigned_abs() as f32 * SP * 1.05 + if time { SP * 2.6 } else { 0.0 }
}

pub fn engrave(piece: &Piece, opts: &Options) -> Vec<Page> {
    let name_w = if piece.staves.iter().any(|s| !s.name.is_empty()) {
        52.0
    } else {
        0.0
    };
    // Lay out on a larger sheet and print it scaled down, when the lines need the room.
    let zoom = fit(piece, opts.paper.size().0, name_w);
    let (w, h) = opts.paper.size();
    let (w, h) = (w / zoom, h / zoom);
    let mut cx = Ctx {
        g: Glyphs::default(),
        pages: Vec::new(),
        page: Page::new(w, h),
        y: MARGIN,
        opts,
    };
    // Title.
    if !piece.title.is_empty() {
        let tw = text_width(&mut cx.g, &piece.title, 18.0, true);
        cx.page.text(
            &mut cx.g,
            &piece.title,
            (w - tw) / 2.0,
            MARGIN + 14.0,
            18.0,
            true,
        );
        cx.y += 34.0;
    }
    header(&mut cx, &piece.info, w);
    let mut first_system = true;
    for sec in &piece.sections {
        let ks = key_signature(&sec.key);
        let mut i = 0;
        let mut first_of_section = true;
        while i < sec.measures.len() {
            let indent = if first_system { name_w } else { 0.0 };
            let x0 = MARGIN + indent;
            let x1 = w - MARGIN;
            let pre = prefix_width(ks, first_of_section);
            let j = (i + bars_per_line(sec.beats)).min(sec.measures.len());
            // System height.
            let mut rows: Vec<Row> = Vec::new();
            let mut yy = SP * 4.5; // room for chord symbols
            if first_of_section && !sec.name.is_empty() {
                yy += SP * 2.4;
            }
            for (k, st) in piece.staves.iter().enumerate() {
                rows.push(Row {
                    clef: st.clef,
                    top: yy,
                    brace_next: st.brace_next,
                });
                yy += staff_height(st.clef);
                if k + 1 < piece.staves.len() {
                    yy += if st.brace_next { SP * 5.5 } else { SP * 7.0 };
                }
            }
            let height = yy + if opts.numerals { SP * 4.5 } else { SP * 2.0 };
            if cx.y + height > h - MARGIN && cx.y > MARGIN + 40.0 {
                cx.new_page();
            }
            let base = cx.y;
            for r in &mut rows {
                r.top += base;
            }
            draw_system(
                &mut cx,
                piece,
                sec,
                i..j,
                &rows,
                (x0, x1),
                pre,
                ks,
                first_of_section,
                if first_system { Some(name_w) } else { None },
            );
            cx.y = base + height + SP * 2.5;
            first_system = false;
            first_of_section = false;
            i = j;
        }
    }
    // Page numbers.
    let mut pages = cx.pages;
    pages.push(cx.page);
    // The copyright notice, at the foot of the first page.
    let copyright = piece.info.copyright.trim();
    if !copyright.is_empty() {
        let tw = text_width(&mut cx.g, copyright, 8.0, false);
        pages[0].text(
            &mut cx.g,
            copyright,
            (w - tw) / 2.0,
            h - MARGIN + 8.0,
            8.0,
            false,
        );
    }
    for p in &mut pages {
        p.zoom = zoom;
    }
    let n = pages.len();
    if n > 1 {
        let mut g = cx.g;
        for (i, p) in pages.iter_mut().enumerate() {
            let s = format!("{} / {n}", i + 1);
            let tw = text_width(&mut g, &s, 9.0, false);
            p.text(&mut g, &s, (w - tw) / 2.0, h - MARGIN / 2.0, 9.0, false);
        }
    }
    pages
}

/// Under the title: the subtitle centered, then the genre on the left and the author and
/// arranger on the right.
fn header(cx: &mut Ctx, info: &numerals_model::SongInfo, w: f32) {
    let subtitle = wrap(&mut cx.g, &info.subtitle, 10.0, (w - MARGIN * 2.0) * 0.8);
    for line in &subtitle {
        let tw = text_width(&mut cx.g, line, 10.0, false);
        cx.page
            .text(&mut cx.g, line, (w - tw) / 2.0, cx.y + 6.0, 10.0, false);
        cx.y += 13.0;
    }
    let mut right: Vec<String> = Vec::new();
    if !info.author.trim().is_empty() {
        right.push(info.author.trim().to_string());
    }
    if !info.arranger.trim().is_empty() {
        right.push(format!("arr. {}", info.arranger.trim()));
    }
    let genre = info.genre.trim();
    if !genre.is_empty() {
        cx.page
            .text(&mut cx.g, genre, MARGIN, cx.y + 10.0, 10.0, false);
    }
    for (i, line) in right.iter().enumerate() {
        let tw = text_width(&mut cx.g, line, 10.0, false);
        let y = cx.y + 10.0 + i as f32 * 13.0;
        cx.page
            .text(&mut cx.g, line, w - MARGIN - tw, y, 10.0, false);
    }
    let rows = right.len().max(usize::from(!genre.is_empty()));
    cx.y += rows as f32 * 13.0 + if rows > 0 { 8.0 } else { 0.0 };
}

/// Break text into lines no wider than `max`, keeping its own line breaks.
fn wrap(g: &mut Glyphs, text: &str, size: f32, max: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.trim().lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let longer = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && text_width(g, &longer, size, false) > max {
                lines.push(std::mem::replace(&mut line, word.to_string()));
            } else {
                line = longer;
            }
        }
        lines.push(line);
    }
    lines
}

#[allow(clippy::too_many_arguments)]
fn draw_system(
    cx: &mut Ctx,
    piece: &Piece,
    sec: &crate::piece::SectionScore,
    range: std::ops::Range<usize>,
    rows: &[Row],
    (x0, x1): (f32, f32),
    pre: f32,
    ks: i8,
    time: bool,
    names: Option<f32>,
) {
    let opts = cx.opts;
    #[cfg(test)]
    {
        cx.page.systems += 1;
    }
    let p = &mut cx.page;
    let g = &mut cx.g;
    let top = rows.first().map_or(0.0, |r| r.top);
    let bottom_y = rows.last().map_or(0.0, |r| r.top + staff_height(r.clef));
    // The bars of a line are the same width, unless one needs more than that. A section's last
    // line with fewer bars keeps a full line's bar width, so it ends early.
    let bar = Q * sec.beats as u32;
    let widths: Vec<f32> = {
        let needs: Vec<f32> = sec.measures[range.clone()]
            .iter()
            .map(|m| measure_need(m, bar))
            .collect();
        let room = x1 - x0 - pre;
        even_widths(
            &needs,
            room * needs.len() as f32 / bars_per_line(sec.beats) as f32,
            room,
        )
    };
    let x1 = x0 + pre + widths.iter().sum::<f32>();
    // Staff lines.
    for r in rows {
        let (n, gap) = if r.clef == Clef::Tab {
            (6, TSP)
        } else {
            (5, SP)
        };
        for l in 0..n {
            let y = r.top + gap * l as f32;
            p.line(x0, y, x1, y, LINE);
        }
    }
    // The system's left line, and braces.
    p.line(x0, top, x0, bottom_y, 0.9);
    for (k, r) in rows.iter().enumerate() {
        if r.brace_next
            && let Some(next) = rows.get(k + 1)
        {
            let span = next.top + staff_height(next.clef) - r.top;
            p.glyph(g, BRACE, x0 - SP * 1.6, r.top + span, span);
        }
    }
    // Names on the first system.
    if let Some(nw) = names {
        for (k, st) in piece.staves.iter().enumerate() {
            if st.name.is_empty() {
                continue;
            }
            let r = &rows[k];
            let mid = if st.brace_next {
                let n = &rows[k + 1];
                (r.top + n.top + staff_height(n.clef)) / 2.0
            } else {
                r.top + staff_height(r.clef) / 2.0
            };
            let tw = text_width(g, st.name, 10.0, false);
            p.text(
                g,
                st.name,
                x0 - nw + (nw - SP * 2.5 - tw).max(0.0),
                mid + 3.5,
                10.0,
                false,
            );
        }
    }
    // Section name, boxed, above the first system of a section.
    if time && !sec.name.is_empty() {
        let tw = text_width(g, &sec.name, 10.5, true);
        let y = top - SP * 5.6;
        p.text(g, &sec.name, x0 + 3.0, y, 10.5, true);
        p.line(x0, y + 3.0, x0 + tw + 6.0, y + 3.0, 0.6);
        p.line(x0, y - 11.0, x0 + tw + 6.0, y - 11.0, 0.6);
        p.line(x0, y - 11.0, x0, y + 3.0, 0.6);
        p.line(x0 + tw + 6.0, y - 11.0, x0 + tw + 6.0, y + 3.0, 0.6);
    }
    // Clefs, key and time signatures.
    for r in rows {
        let mut x = x0 + SP * 0.8;
        let line = |steps: f32| r.top + SP * 4.0 - steps * SP / 2.0;
        match r.clef {
            Clef::Treble => p.glyph(g, G_CLEF, x, line(2.0), FONT),
            Clef::Treble8vb => p.glyph(g, G_CLEF_8VB, x, line(2.0), FONT),
            Clef::Bass => p.glyph(g, F_CLEF, x, line(6.0), FONT),
            Clef::Tab => p.glyph(g, TAB_CLEF, x, r.top + TSP * 2.5, FONT * 1.25),
        }
        x += SP * 3.4;
        if r.clef == Clef::Tab {
            continue;
        }
        let shift = if r.clef == Clef::Bass { -2.0 } else { 0.0 };
        let (steps, glyph) = if ks >= 0 {
            (&SHARP_STEPS, accidental(1))
        } else {
            (&FLAT_STEPS, accidental(-1))
        };
        for s in steps.iter().take(ks.unsigned_abs() as usize) {
            p.glyph(g, glyph, x, line(*s as f32 + shift), FONT);
            x += SP * 1.05;
        }
        if time {
            x += SP * 0.4;
            let num = sec.beats as u32;
            let draw_num = |p: &mut Page, g: &mut Glyphs, n: u32, y: f32| {
                let digits: Vec<char> = n
                    .to_string()
                    .chars()
                    .filter_map(|c| c.to_digit(10))
                    .map(time_digit)
                    .collect();
                let mut xx = x;
                for d in digits {
                    p.glyph(g, d, xx, y, FONT);
                    xx += g.width(d, FONT);
                }
            };
            draw_num(p, g, num, line(6.0));
            draw_num(p, g, 4, line(2.0));
        }
    }
    // Measures.
    let measures = &sec.measures[range.clone()];
    let alters = key_alters(&sec.key);
    let mut mx = x0 + pre;
    let mut heads: Vec<Vec<(f32, f32, bool, i16)>> = vec![Vec::new(); rows.len()];
    for (mi, m) in measures.iter().enumerate() {
        let mw = widths[mi];
        let inner0 = mx + SP * 2.0;
        let inner_w = mw - SP * 3.0;
        let xat = |t: u32| inner0 + inner_w * t as f32 / bar as f32;
        // Chord symbols and numerals, each pushed right of the last if they would touch.
        let (mut sym_end, mut num_end) = (f32::MIN, f32::MIN);
        for mk in &m.marks {
            let x = xat(mk.start);
            if opts.symbols {
                let x = x.max(sym_end + 5.0);
                sym_end = x + p.text(g, &mk.symbol, x, top - SP * 2.2, 11.0, true);
            }
            if opts.numerals {
                let x = x.max(num_end + 5.0);
                num_end = x + p.text(g, &mk.numeral, x, bottom_y + SP * 3.6, 10.0, false);
            }
        }
        for (k, r) in rows.iter().enumerate() {
            let Some(events) = m.staves.get(k) else {
                continue;
            };
            let mut state: Vec<((i16, u8), i8)> = Vec::new();
            let mut prev_tied = false;
            for e in events {
                let x = xat(e.start);
                if r.clef == Clef::Tab {
                    draw_tab(p, g, r, e, x, prev_tied);
                } else if e.is_rest() {
                    let whole_bar = e.start == 0 && e.dur == bar;
                    let rx = if whole_bar { mx + mw / 2.0 - SP } else { x };
                    draw_rest(p, g, r, e.dur, rx, whole_bar);
                } else {
                    let (hx, hy, up, s) = draw_notes(p, g, r, e, x, &alters, &mut state);
                    heads[k].push((hx, hy, up, s));
                    if prev_tied && let Some(&(px, py, pup, _)) = heads[k].iter().rev().nth(1) {
                        // Tie from the previous head to this one.
                        let y = py + if pup { SP * 0.7 } else { -SP * 0.7 };
                        p.tie(px + HEAD_W, hx, y, if pup { SP * 0.9 } else { -SP * 0.9 });
                    }
                }
                prev_tied = e.tie;
            }
        }
        mx += mw;
        // Bar line.
        let last_of_section = range.start + mi + 1 == sec.measures.len();
        let mut k = 0;
        while k < rows.len() {
            let r = &rows[k];
            let mut end = k;
            while rows[end].brace_next && end + 1 < rows.len() {
                end += 1;
            }
            let b = &rows[end];
            let (y0, y1) = (r.top, b.top + staff_height(b.clef));
            if last_of_section {
                p.line(mx - SP * 0.8, y0, mx - SP * 0.8, y1, LINE * 1.4);
                p.rect(mx - SP * 0.45, y0, SP * 0.45, y1 - y0);
            } else {
                p.line(mx, y0, mx, y1, LINE * 1.4);
            }
            k = end + 1;
        }
    }
}

fn draw_rest(p: &mut Page, g: &mut Glyphs, r: &Row, dur: u32, x: f32, whole_bar: bool) {
    let line = |steps: f32| r.top + SP * 4.0 - steps * SP / 2.0;
    let (glyph, y, dotted) = if whole_bar {
        (REST_WHOLE, line(6.0), false)
    } else {
        match dur {
            d if d >= 4 * Q => (REST_WHOLE, line(6.0), false),
            d if d >= 3 * Q => (REST_HALF, line(4.0), true),
            d if d >= 2 * Q => (REST_HALF, line(4.0), false),
            d if d >= 3 * Q / 2 => (REST_QUARTER, line(4.0), true),
            d if d >= Q => (REST_QUARTER, line(4.0), false),
            d if d >= 3 * Q / 4 => (REST_8, line(4.0), true),
            d if d >= Q / 2 => (REST_8, line(4.0), false),
            _ => (REST_16, line(4.0), false),
        }
    };
    p.glyph(g, glyph, x, y, FONT);
    if dotted {
        let w = g.width(glyph, FONT);
        p.glyph(g, DOT, x + w + SP * 0.4, line(5.0), FONT);
    }
}

/// Draw a note or chord. Returns the main head's x and y, stem direction, and step.
fn draw_notes(
    p: &mut Page,
    g: &mut Glyphs,
    r: &Row,
    e: &Event,
    x: f32,
    alters: &[i8; 7],
    state: &mut Vec<((i16, u8), i8)>,
) -> (f32, f32, bool, i16) {
    let mut notes: Vec<(i16, f32, &Pitch)> = e
        .notes
        .iter()
        .map(|n| {
            let (s, y) = step_y(r, n);
            (s, y, n)
        })
        .collect();
    notes.sort_by_key(|n| n.0);
    let lo = notes.first().map_or(4, |n| n.0);
    let hi = notes.last().map_or(4, |n| n.0);
    let up = (lo + hi) < 8;
    let head = match e.dur {
        d if d >= 4 * Q => HEAD_WHOLE,
        d if d >= 2 * Q => HEAD_HALF,
        _ => HEAD_BLACK,
    };
    let hw = g.width(head, FONT);
    let dotted = VALUES_DOTTED.contains(&e.dur);
    // Accidentals, stacked leftwards when close.
    let mut acc_cols: Vec<(f32, i16)> = Vec::new();
    for &(s, y, n) in notes.iter().rev() {
        let key = (n.octave, n.letter);
        let current = state
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, a)| *a)
            .unwrap_or(alters[n.letter as usize]);
        if current != n.alter {
            let ch = accidental(n.alter);
            let mut col = 0;
            while acc_cols
                .iter()
                .any(|&(c, st)| c == col as f32 && (st - s).abs() < 6)
            {
                col += 1;
            }
            acc_cols.push((col as f32, s));
            let aw = g.width(ch, FONT);
            p.glyph(
                g,
                ch,
                x - aw - SP * 0.25 - col as f32 * (aw + SP * 0.15),
                y,
                FONT,
            );
            state.retain(|(k, _)| *k != key);
            state.push((key, n.alter));
        }
    }
    // Heads; a second apart goes on the other side of the stem.
    let mut prev: Option<(i16, bool)> = None;
    for &(s, y, _) in &notes {
        let flipped = match prev {
            Some((ps, pf)) if s - ps == 1 => !pf,
            _ => false,
        };
        prev = Some((s, flipped));
        let hx = if flipped {
            if up { x + hw - LINE } else { x - hw + LINE }
        } else {
            x
        };
        p.glyph(g, head, hx, y, FONT);
        // Ledger lines.
        let lx0 = hx - SP * 0.35;
        let lx1 = hx + hw + SP * 0.35;
        let mut l = -2;
        while l >= s {
            let ly = r.top + SP * 4.0 - l as f32 * SP / 2.0;
            p.line(lx0, ly, lx1, ly, LINE * 1.3);
            l -= 2;
        }
        let mut l = 10;
        while l <= s {
            let ly = r.top + SP * 4.0 - l as f32 * SP / 2.0;
            p.line(lx0, ly, lx1, ly, LINE * 1.3);
            l += 2;
        }
        if dotted {
            let dy = if s % 2 == 0 { y - SP / 2.0 } else { y };
            p.glyph(g, DOT, x + hw + SP * 0.45, dy, FONT);
        }
    }
    let y_of = |s: i16| r.top + SP * 4.0 - s as f32 * SP / 2.0;
    if head != HEAD_WHOLE {
        let (sx, y_start, y_end) = if up {
            let end = (y_of(hi) - SP * 3.5).min(y_of(4));
            (x + hw - LINE / 2.0, y_of(lo), end)
        } else {
            let end = (y_of(lo) + SP * 3.5).max(y_of(4));
            (x + LINE / 2.0, y_of(hi), end)
        };
        p.line(sx, y_start, sx, y_end, LINE * 1.5);
        let flag = match e.dur {
            d if d == Q / 2 || d == 3 * Q / 4 => Some(if up { FLAG_8_UP } else { FLAG_8_DOWN }),
            d if d < Q / 2 => Some(if up { FLAG_16_UP } else { FLAG_16_DOWN }),
            _ => None,
        };
        if let Some(f) = flag {
            p.glyph(g, f, sx - LINE * 0.7, y_end, FONT);
        }
    }
    let main = if up { notes.first() } else { notes.last() };
    main.map_or((x, y_of(4), up, 4), |&(s, y, _)| (x, y, up, s))
}

const VALUES_DOTTED: [u32; 3] = [3 * Q, 3 * Q / 2, 3 * Q / 4];

fn draw_tab(p: &mut Page, g: &mut Glyphs, r: &Row, e: &Event, x: f32, continued: bool) {
    if e.tab.is_empty() || continued {
        return;
    }
    for &(string, fret) in &e.tab {
        let y = r.top + TSP * (5 - string as usize) as f32;
        let s = fret.to_string();
        let tw = text_width(g, &s, 8.5, false);
        p.white_rect(x - 1.0, y - 4.2, tw + 2.0, 8.4);
        p.text(g, &s, x, y + 3.0, 8.5, false);
    }
}

#[cfg(test)]
mod tests {
    use super::even_widths;

    #[test]
    fn evens_out_bar_widths() {
        assert_eq!(
            even_widths(&[50.0, 90.0, 40.0, 60.0], 400.0, 400.0),
            [100.0; 4]
        );
        // One bar too full for an equal share: it keeps its need, the rest split what is left.
        assert_eq!(
            even_widths(&[190.0, 50.0, 60.0, 40.0], 400.0, 400.0),
            [190.0, 70.0, 70.0, 70.0]
        );
        // More than the line holds: squeezed in proportion.
        assert_eq!(even_widths(&[300.0, 100.0], 200.0, 200.0), [150.0, 50.0]);
    }
}
