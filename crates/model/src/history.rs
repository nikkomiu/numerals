//! Undo and redo by whole-song snapshots. Songs are small, so this stays simple. The undo stack
//! is not saved with the project.

use crate::song::Song;

/// Undo and redo stacks.
#[derive(Debug, Clone)]
pub struct History {
    undo: Vec<Song>,
    redo: Vec<Song>,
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

    /// Record the song as it was before an edit.
    pub fn record(&mut self, before: Song) {
        if self.undo.last() == Some(&before) {
            return;
        }
        self.undo.push(before);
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

    /// Step back. Returns false if there is nothing to undo.
    pub fn undo(&mut self, current: &mut Song) -> bool {
        match self.undo.pop() {
            Some(prev) => {
                self.redo.push(std::mem::replace(current, prev));
                true
            }
            None => false,
        }
    }

    /// Step forward. Returns false if there is nothing to redo.
    pub fn redo(&mut self, current: &mut Song) -> bool {
        match self.redo.pop() {
            Some(next) => {
                self.undo.push(std::mem::replace(current, next));
                true
            }
            None => false,
        }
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
        for t in [100.0, 110.0, 120.0, 130.0] {
            h.record(song.clone());
            song.unlinked_tempo_bpm = t;
        }
        assert!(h.undo(&mut song));
        assert_eq!(song.unlinked_tempo_bpm, 120.0);
        assert!(h.redo(&mut song));
        assert_eq!(song.unlinked_tempo_bpm, 130.0);
        // The limit drops the oldest entry.
        assert!(h.undo(&mut song) && h.undo(&mut song) && h.undo(&mut song));
        assert!(!h.undo(&mut song));
        assert_eq!(song.unlinked_tempo_bpm, 100.0);
    }
}
