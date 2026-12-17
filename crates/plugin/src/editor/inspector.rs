//! The inspector's tabs, and its Song tab: what the song is, beyond its music.

use super::NumeralsEditor;
use super::icons::Icon;
use super::theme::*;
use super::widgets::{self, caption};
use egui::RichText;
use numerals_model::{Song, SongInfo};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Chord,
    Song,
    Outputs,
    Mixer,
}

/// The tabs to show: Mixer only in the standalone app, where it holds the levels.
pub(super) fn tab_list(standalone: bool) -> Vec<(Tab, &'static str, Icon)> {
    let mut v = vec![
        (Tab::Chord, "Chord", Icon::Chord),
        (Tab::Song, "Song", Icon::Song),
        (Tab::Outputs, "Outputs", Icon::Outputs),
    ];
    if standalone {
        v.push((Tab::Mixer, "Mixer", Icon::Mixer));
    }
    v
}

impl NumeralsEditor {
    /// The Song tab: the details printing and exporting include, and a summary of the song.
    pub(super) fn song_details(&mut self, ui: &mut egui::Ui, song: &Song) {
        let mut info = song.info.clone();
        let mut changed = false;
        let mut left = false;
        let mut field = |ui: &mut egui::Ui, name: &str, value: &mut String, hint: &str| {
            caption(ui, name);
            ui.add_space(2.0);
            let edit = egui::TextEdit::singleline(value);
            let r = ui.add(edit.desired_width(f32::INFINITY).hint_text(hint));
            changed |= r.changed();
            left |= r.lost_focus() || r.gained_focus();
            ui.add_space(8.0);
        };
        let SongInfo {
            title,
            author,
            arranger,
            genre,
            copyright,
            subtitle,
        } = &mut info;
        field(ui, "Title", title, "Untitled song");
        field(ui, "Subtitle", subtitle, "A line under the title");
        field(ui, "Author", author, "Who wrote it");
        field(ui, "Arranger", arranger, "Who arranged it");
        field(ui, "Genre", genre, "Pop, jazz\u{2026}");
        field(ui, "Copyright", copyright, "\u{a9} year and owner");

        // One undo step for each visit to a field, not one for each letter.
        if left {
            self.info_editing = false;
        }
        if changed {
            if !std::mem::replace(&mut self.info_editing, true) {
                self.history.record(song.clone(), self.cursor);
            }
            self.shared.store.edit(|s| s.info = info);
        }

        widgets::card(ui, |ui| {
            ui.set_width(ui.available_width());
            let bars: u32 = song.sections.iter().map(|s| s.bars).sum();
            let quarters: u32 = song
                .sections
                .iter()
                .map(|s| s.bars * s.beats_per_bar as u32)
                .sum();
            let tempo = self.export_options(song).tempo_bpm;
            let seconds = (quarters as f64 * 60.0 / tempo.max(1.0)).round() as u64;
            for (name, value) in [
                ("Tempo", format!("{tempo:.0} BPM")),
                ("Sections", song.sections.len().to_string()),
                ("Bars", bars.to_string()),
                ("Length", format!("{}:{:02}", seconds / 60, seconds % 60)),
            ] {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(name).small().color(text_muted()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(value).small().color(text()));
                    });
                });
            }
        });
    }
}
