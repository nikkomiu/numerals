//! Undo and redo by whole-song snapshots. Songs are small, so this stays simple. The undo stack
//! is not saved with the project.

use crate::song::Song;

/// One step: the song, and where the playhead was (in ticks) when it was in that state.
#[derive(Debug, Clone)]
struct Step {
    song: Song,
    at: u32,
}

/// Undo and redo stacks. Each step also remembers the playhead, so stepping back puts it where
/// it was.
#[derive(Debug, Clone)]
pub struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    limit: usize,
}

impl Default for History {
    fn default() -> Self {
        History::new(200)
    }
}

impl History {
    pub fn new(limit: usize) -> Self {
        History {
            undo: Vec::new(),
            redo: Vec::new(),
            limit: limit.max(1),
        }
    }

    /// Record the song as it was before an edit, with the playhead at `at`.
    pub fn record(&mut self, before: Song, at: u32) {
        if self.undo.last().is_some_and(|s| s.song == before) {
            return;
        }
        self.undo.push(Step { song: before, at });
        if self.undo.len() > self.limit {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Step back, from a song with the playhead at `at`. Returns where the playhead was before
    /// the edit, or `None` if there is nothing to undo.
    pub fn undo(&mut self, current: &mut Song, at: u32) -> Option<u32> {
        let prev = self.undo.pop()?;
        let back = prev.at;
        self.redo.push(Step {
            song: std::mem::replace(current, prev.song),
            at,
        });
        Some(back)
    }

    /// Step forward, from a song with the playhead at `at`. Returns where the playhead was when
    /// the undone edit was last in place, or `None` if there is nothing to redo.
    pub fn redo(&mut self, current: &mut Song, at: u32) -> Option<u32> {
        let next = self.redo.pop()?;
        let forward = next.at;
        self.undo.push(Step {
            song: std::mem::replace(current, next.song),
            at,
        });
        Some(forward)
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_redo() {
        let mut h = History::new(3);
        let mut song = Song::default();
        for (i, t) in [100.0, 110.0, 120.0, 130.0].into_iter().enumerate() {
            // The playhead is at 10, 20, 30, 40 as each edit is made.
            h.record(song.clone(), 10 * (i as u32 + 1));
            song.unlinked_tempo_bpm = t;
        }
        // Stepping back puts the playhead where it was before the edit.
        assert_eq!(h.undo(&mut song, 50), Some(40));
        assert_eq!(song.unlinked_tempo_bpm, 120.0);
        assert_eq!(h.redo(&mut song, 40), Some(50));
        assert_eq!(song.unlinked_tempo_bpm, 130.0);
        // The limit drops the oldest entry.
        assert!(h.undo(&mut song, 0).is_some());
        assert!(h.undo(&mut song, 0).is_some());
        assert!(h.undo(&mut song, 0).is_some());
        assert!(h.undo(&mut song, 0).is_none());
        assert_eq!(song.unlinked_tempo_bpm, 100.0);
    }
}
