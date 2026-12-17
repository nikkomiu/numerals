//! Edit operations on a section. Everything works in ticks; the editor maps keys to these.

use crate::song::{ChordEvent, Content, MAX_BARS, Section, TICKS_PER_QUARTER};

/// Note values as ticks.
pub const SIXTEENTH: u32 = TICKS_PER_QUARTER / 4;
pub const EIGHTH: u32 = TICKS_PER_QUARTER / 2;
pub const QUARTER: u32 = TICKS_PER_QUARTER;
pub const HALF: u32 = TICKS_PER_QUARTER * 2;
pub const WHOLE: u32 = TICKS_PER_QUARTER * 4;

/// Smallest split unit.
pub const MIN_SPLIT: u32 = TICKS_PER_QUARTER / 8;

/// Grow the section so that `end_tick` fits, one bar at a time. Returns the end that fits.
pub fn ensure_len(section: &mut Section, end_tick: u32) -> u32 {
    let tpb = section.ticks_per_bar();
    while section.len_ticks() < end_tick && section.bars < MAX_BARS {
        section.bars += 1;
    }
    end_tick.min(section.bars * tpb)
}

/// Remove or trim every event that overlaps `[start, end)`.
pub fn clear_range(section: &mut Section, start: u32, end: u32) {
    if end <= start {
        return;
    }
    let mut out = Vec::with_capacity(section.chords.len() + 1);
    for e in section.chords.drain(..) {
        let (s, t) = (e.start_tick, e.end_tick());
        if t <= start || s >= end {
            out.push(e);
            continue;
        }
        if s < start {
            out.push(ChordEvent {
                start_tick: s,
                length_ticks: start - s,
                content: e.content,
            });
        }
        if t > end {
            out.push(ChordEvent {
                start_tick: end,
                length_ticks: t - end,
                content: e.content,
            });
        }
    }
    out.sort_by_key(|e| e.start_tick);
    section.chords = out;
}

/// Insert an event at `at`, overwriting whatever is there. Past the end, the section grows.
/// Returns the index of the new event.
pub fn insert(section: &mut Section, at: u32, length: u32, content: Content) -> Option<usize> {
    let length = length.max(1);
    let end = ensure_len(section, at + length);
    if end <= at {
        return None;
    }
    clear_range(section, at, end);
    let e = ChordEvent {
        start_tick: at,
        length_ticks: end - at,
        content,
    };
    let idx = section.chords.partition_point(|x| x.start_tick < at);
    section.chords.insert(idx, e);
    Some(idx)
}

/// Remove every event overlapping `[start, end)`, leaving a gap.
pub fn delete_range(section: &mut Section, start: u32, end: u32) {
    clear_range(section, start, end);
}

/// Change an event's length, moving every later event by the difference (the outer edge pushes
/// its neighbors).
pub fn set_length_push(section: &mut Section, idx: usize, new_len: u32) {
    let Some(e) = section.chords.get(idx).copied() else {
        return;
    };
    let new_len = new_len.max(1);
    let old_end = e.end_tick();
    let delta = new_len as i64 - e.length_ticks as i64;
    if delta == 0 {
        return;
    }
    section.chords[idx].length_ticks = new_len;
    for later in section.chords.iter_mut().skip(idx + 1) {
        if later.start_tick >= old_end {
            later.start_tick = (later.start_tick as i64 + delta).max(0) as u32;
        }
    }
    let last_end = section
        .chords
        .iter()
        .map(|e| e.end_tick())
        .max()
        .unwrap_or(0);
    ensure_len(section, last_end);
    // At the bar cap, anything still past the end is trimmed.
    let len = section.len_ticks();
    section.chords.retain(|e| e.start_tick < len);
    for e in &mut section.chords {
        if e.end_tick() > len {
            e.length_ticks = len - e.start_tick;
        }
    }
}

/// Move an event's end to `new_end`, trimming or removing the events it runs into (the inner
/// edge consumes its neighbors). Shrinking leaves a gap.
pub fn set_end_consume(section: &mut Section, idx: usize, new_end: u32) {
    let Some(e) = section.chords.get(idx).copied() else {
        return;
    };
    let new_end = ensure_len(section, new_end.max(e.start_tick + 1));
    if new_end > e.end_tick() {
        clear_range(section, e.end_tick(), new_end);
    }
    if let Some(i) = section
        .chords
        .iter()
        .position(|x| x.start_tick == e.start_tick)
    {
        section.chords[i].length_ticks = new_end - e.start_tick;
    }
}

/// Split an event into two halves. Returns false when it is too short.
pub fn split(section: &mut Section, idx: usize) -> bool {
    let Some(e) = section.chords.get(idx).copied() else {
        return false;
    };
    let half = (e.length_ticks / 2) / MIN_SPLIT * MIN_SPLIT;
    if half == 0 || half >= e.length_ticks {
        return false;
    }
    section.chords[idx].length_ticks = half;
    section.chords.insert(
        idx + 1,
        ChordEvent {
            start_tick: e.start_tick + half,
            length_ticks: e.length_ticks - half,
            content: e.content,
        },
    );
    true
}

/// Whether two events hold chords on the same root (same degree, borrowing, and secondary).
pub fn same_root(a: &Content, b: &Content) -> bool {
    match (a, b) {
        (Content::Chord(x), Content::Chord(y)) => {
            x.degree == y.degree
                && x.root_alter == y.root_alter
                && x.borrowed_from == y.borrowed_from
                && x.secondary == y.secondary
        }
        (Content::Rest, Content::Rest) => true,
        _ => false,
    }
}

/// Tie touching same-root neighbors in `[start, end)` into single events. If the range covers
/// one event, it ties with its next neighbor. Returns how many events were merged away.
pub fn tie(section: &mut Section, start: u32, end: u32) -> usize {
    let in_range: Vec<usize> = section
        .chords
        .iter()
        .enumerate()
        .filter(|(_, e)| e.start_tick < end && e.end_tick() > start)
        .map(|(i, _)| i)
        .collect();
    let (first, last) = match (in_range.first(), in_range.last()) {
        (Some(&f), Some(&l)) => (
            f,
            if f == l {
                (l + 1).min(section.chords.len() - 1)
            } else {
                l
            },
        ),
        _ => return 0,
    };
    let mut merged = 0;
    let mut i = first;
    let mut last = last;
    while i < last {
        let a = section.chords[i];
        let b = section.chords[i + 1];
        if a.end_tick() == b.start_tick && same_root(&a.content, &b.content) {
            section.chords[i].length_ticks += b.length_ticks;
            section.chords.remove(i + 1);
            last -= 1;
            merged += 1;
        } else {
            i += 1;
        }
    }
    merged
}

/// Copy events overlapping `[start, end)`, clipped to the range, with starts relative to `start`.
pub fn extract(section: &Section, start: u32, end: u32) -> Vec<ChordEvent> {
    section
        .chords
        .iter()
        .filter(|e| e.start_tick < end && e.end_tick() > start)
        .map(|e| {
            let s = e.start_tick.max(start);
            let t = e.end_tick().min(end);
            ChordEvent {
                start_tick: s - start,
                length_ticks: t - s,
                content: e.content,
            }
        })
        .collect()
}

/// Paste clipboard events at `at`, overwriting what is there. Returns the end tick.
pub fn paste(section: &mut Section, at: u32, clip: &[ChordEvent], clip_len: u32) -> u32 {
    let end = ensure_len(section, at + clip_len);
    clear_range(section, at, end);
    for e in clip {
        let s = at + e.start_tick;
        if s >= end {
            continue;
        }
        let len = e.length_ticks.min(end - s);
        let idx = section.chords.partition_point(|x| x.start_tick < s);
        section.chords.insert(
            idx,
            ChordEvent {
                start_tick: s,
                length_ticks: len,
                content: e.content,
            },
        );
    }
    end
}

/// Duplicate `[start, end)` right after itself. Returns the new range.
pub fn duplicate(section: &mut Section, start: u32, end: u32) -> (u32, u32) {
    let clip = extract(section, start, end);
    let new_end = paste(section, end, &clip, end - start);
    (end, new_end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::SectionId;
    use numerals_theory::Chord;

    fn sec() -> Section {
        Section::new(SectionId(1), "A")
    }

    fn chord(d: u8) -> Content {
        Content::Chord(Chord::diatonic(d))
    }

    fn degrees(s: &Section) -> Vec<(u32, u32, u8)> {
        s.chords
            .iter()
            .map(|e| {
                (
                    e.start_tick,
                    e.length_ticks,
                    e.content.chord().map_or(0, |c| c.degree),
                )
            })
            .collect()
    }

    #[test]
    fn insert_overwrites_and_extends() {
        let mut s = sec();
        insert(&mut s, 0, WHOLE, chord(1));
        insert(&mut s, HALF, WHOLE, chord(5));
        assert_eq!(degrees(&s), [(0, HALF, 1), (HALF, WHOLE, 5)]);
        insert(&mut s, 4 * WHOLE, WHOLE, chord(4));
        assert_eq!(s.bars, 5);
    }

    #[test]
    fn push_and_consume() {
        let mut s = sec();
        for (i, d) in [1, 5, 6, 4].iter().enumerate() {
            insert(&mut s, i as u32 * WHOLE, WHOLE, chord(*d));
        }
        set_length_push(&mut s, 0, WHOLE + HALF);
        assert_eq!(degrees(&s)[1], (WHOLE + HALF, WHOLE, 5));
        assert_eq!(s.bars, 5);
        let mut s2 = sec();
        for (i, d) in [1, 5, 6, 4].iter().enumerate() {
            insert(&mut s2, i as u32 * WHOLE, WHOLE, chord(*d));
        }
        set_end_consume(&mut s2, 0, WHOLE + HALF);
        assert_eq!(
            degrees(&s2)[..2],
            [(0, WHOLE + HALF, 1), (WHOLE + HALF, HALF, 5)]
        );
    }

    #[test]
    fn split_and_tie() {
        let mut s = sec();
        insert(&mut s, 0, WHOLE, chord(1));
        assert!(split(&mut s, 0));
        assert_eq!(degrees(&s), [(0, HALF, 1), (HALF, HALF, 1)]);
        assert_eq!(tie(&mut s, 0, WHOLE), 1);
        assert_eq!(degrees(&s), [(0, WHOLE, 1)]);
        insert(&mut s, WHOLE, WHOLE, chord(5));
        assert_eq!(tie(&mut s, 0, WHOLE), 0);
    }

    #[test]
    fn copy_paste_duplicate() {
        let mut s = sec();
        insert(&mut s, 0, HALF, chord(1));
        insert(&mut s, HALF, HALF, chord(4));
        let (a, b) = duplicate(&mut s, 0, WHOLE);
        assert_eq!((a, b), (WHOLE, 2 * WHOLE));
        assert_eq!(
            degrees(&s),
            [
                (0, HALF, 1),
                (HALF, HALF, 4),
                (WHOLE, HALF, 1),
                (WHOLE + HALF, HALF, 4)
            ]
        );
        delete_range(&mut s, HALF, WHOLE + HALF);
        assert_eq!(degrees(&s), [(0, HALF, 1), (WHOLE + HALF, HALF, 4)]);
    }

    #[test]
    fn never_overlaps() {
        let mut s = sec();
        for i in 0..50u32 {
            let at = (i * 37 * 120) % (8 * WHOLE);
            let len = 120 * (1 + i % 9);
            insert(&mut s, at, len, chord((i % 7 + 1) as u8));
            if i % 5 == 0 && !s.chords.is_empty() {
                let idx = (i as usize) % s.chords.len();
                set_length_push(&mut s, idx, len * 2);
            }
            for w in s.chords.windows(2) {
                assert!(w[0].end_tick() <= w[1].start_tick, "overlap after step {i}");
            }
            assert!(s.chords.iter().all(|e| e.end_tick() <= s.len_ticks()));
        }
    }
}
