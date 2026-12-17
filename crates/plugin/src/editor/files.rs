//! File menu actions: song files, MIDI files, and plain-text progressions.

use super::NumeralsEditor;
use numerals_model::{Song, from_json, text, to_json};
use numerals_sequencer::{ClockSource, midi_file, midi_import};
use std::path::{Path, PathBuf};

pub const SONG_EXT: &str = "numerals";

/// What to do with the file a dialog returns.
#[derive(Debug, Clone, Copy)]
pub enum FileAction {
    OpenSong,
    SaveSong,
    ImportMidi { in_key: bool },
    ImportText,
    ExportMidi { all: bool },
    ExportText { all: bool },
}

/// The file dialog that is open, if any, and its answer once given.
#[derive(Default)]
pub struct DialogSlot {
    open: bool,
    answer: Option<(FileAction, Option<PathBuf>)>,
}

/// A file dialog, described in plain data so it can be shown from another thread.
struct DialogSpec {
    save: bool,
    name: String,
    filter: &'static str,
    exts: Vec<&'static str>,
    dir: Option<PathBuf>,
}

impl DialogSpec {
    /// Show the dialog and wait for it. Never call this inside a frame.
    fn show(self) -> Option<PathBuf> {
        let mut d = rfd::FileDialog::new().add_filter(self.filter, &self.exts);
        if let Some(dir) = self.dir {
            d = d.set_directory(dir);
        }
        if self.save {
            d.set_file_name(&self.name).save_file()
        } else {
            d.pick_file()
        }
    }
}

/// The sections an export covers: all of them, or the open one.
fn sections(song: &Song, all: bool) -> Vec<usize> {
    if all {
        (0..song.sections.len()).collect()
    } else {
        vec![song.active_index()]
    }
}

/// The paste-text dialog.
#[derive(Default)]
pub struct TextDialog {
    pub open: bool,
    pub text: String,
}

impl NumeralsEditor {
    fn export_options(&self, song: &Song) -> midi_file::ExportOptions {
        let tempo = if song.linked && self.shared.status.source() == ClockSource::Host {
            self.shared.status.tempo()
        } else {
            song.unlinked_tempo_bpm as f64
        };
        midi_file::ExportOptions {
            tempo_bpm: if tempo > 0.0 { tempo } else { 120.0 },
            chord_octave: self.params.chord_octave.value() as i8,
            bass_octave: self.params.bass_octave.value() as i8,
            melody_octave: self.params.melody_octave.value() as i8,
            velocity: self.params.velocity.value() as u8,
        }
    }

    fn start_dir(&self) -> Option<PathBuf> {
        self.file_path
            .as_ref()
            .and_then(|p| p.parent().map(Path::to_path_buf))
    }

    /// Ask for a file to write. The answer comes back to [`Self::poll_dialogs`].
    fn save_dialog(
        &mut self,
        action: FileAction,
        name: String,
        filter: &'static str,
        ext: &'static str,
    ) {
        self.ask(
            action,
            DialogSpec {
                save: true,
                name,
                filter,
                exts: vec![ext],
                dir: self.start_dir(),
            },
        );
    }

    /// Ask for a file to read. The answer comes back to [`Self::poll_dialogs`].
    fn open_dialog(&mut self, action: FileAction, filter: &'static str, exts: &[&'static str]) {
        self.ask(
            action,
            DialogSpec {
                save: false,
                name: String::new(),
                filter,
                exts: exts.to_vec(),
                dir: self.start_dir(),
            },
        );
    }

    /// Show a file dialog outside the frame (see [`super::defer`]). One at a time.
    fn ask(&mut self, action: FileAction, spec: DialogSpec) {
        let slot = self.dialogs.clone();
        {
            let mut s = slot.lock().unwrap_or_else(|e| e.into_inner());
            if s.open {
                return;
            }
            s.open = true;
        }
        let repaint = self.repaint.clone();
        let job_slot = slot.clone();
        let started = super::defer::dialog(move || {
            let path = spec.show();
            let mut s = job_slot.lock().unwrap_or_else(|e| e.into_inner());
            s.answer = Some((action, path));
            drop(s);
            if let Some(r) = &repaint {
                r.request_repaint();
            }
        });
        if !started {
            slot.lock().unwrap_or_else(|e| e.into_inner()).open = false;
            self.say("Could not open the file dialog");
        }
    }

    /// Carry out a file action once its dialog has been answered.
    pub(super) fn poll_dialogs(&mut self) {
        let answer = {
            let mut s = self.dialogs.lock().unwrap_or_else(|e| e.into_inner());
            let a = s.answer.take();
            if a.is_some() {
                s.open = false;
            }
            a
        };
        let Some((action, Some(path))) = answer else {
            return;
        };
        let song = self.shared.store.song();
        match action {
            FileAction::OpenSong => self.open_song_at(path),
            FileAction::SaveSong => {
                if self.write_file(&path, to_json(&song).as_bytes(), "Song") {
                    self.set_file_path(Some(path));
                }
            }
            FileAction::ExportMidi { all } => {
                let bytes =
                    midi_file::export(&song, &sections(&song, all), &self.export_options(&song));
                self.write_file(&path, &bytes, "MIDI file");
            }
            FileAction::ExportText { all } => {
                let t = text::to_text(&song, &sections(&song, all));
                self.write_file(&path, t.as_bytes(), "Progression");
            }
            FileAction::ImportMidi { in_key } => self.import_mid_at(&song, &path, in_key),
            FileAction::ImportText => match std::fs::read_to_string(&path) {
                Ok(t) => {
                    self.text_dialog.text = t;
                    self.text_dialog.open = true;
                }
                Err(e) => self.say(format!("Could not read {}: {e}", path.display())),
            },
        }
    }

    fn write_file(&mut self, path: &Path, bytes: &[u8], what: &str) -> bool {
        match std::fs::write(path, bytes) {
            Ok(()) => {
                self.say(format!("{what} saved to {}", path.display()));
                true
            }
            Err(e) => {
                self.say(format!("Could not save {}: {e}", path.display()));
                false
            }
        }
    }

    /// Replace the whole song (one undo step) and reset the cursor.
    fn replace_song(&mut self, new: Song) {
        self.edit(|song| *song = new);
        self.cursor = 0;
        self.selection = None;
        self.melody_cursor = 0;
        self.melody_sel = None;
    }

    pub(super) fn new_song(&mut self) {
        let mut s = Song::default();
        if self.is_standalone() {
            s.linked = false;
        }
        self.replace_song(s);
        self.set_file_path(None);
        self.say("New song (Z to undo)");
    }

    pub(super) fn open_song(&mut self) {
        self.open_dialog(FileAction::OpenSong, "Numerals song", &[SONG_EXT, "json"]);
    }

    fn open_song_at(&mut self, path: PathBuf) {
        match std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|t| from_json(&t).map_err(|e| e.to_string()))
        {
            Ok(song) => {
                self.replace_song(song);
                self.set_file_path(Some(path.clone()));
                self.say(format!("Opened {}", path.display()));
            }
            Err(e) => self.say(format!("Could not open {}: {e}", path.display())),
        }
    }

    pub(super) fn save_song(&mut self, song: &Song, save_as: bool) {
        match (&self.file_path, save_as) {
            (Some(p), false) => {
                let path = p.clone();
                if self.write_file(&path, to_json(song).as_bytes(), "Song") {
                    self.set_file_path(Some(path));
                }
            }
            _ => self.save_dialog(
                FileAction::SaveSong,
                format!("Untitled.{SONG_EXT}"),
                "Numerals song",
                SONG_EXT,
            ),
        }
    }

    pub(super) fn export_mid(&mut self, song: &Song, all: bool) {
        let name = if all {
            "Numerals song.mid".to_string()
        } else {
            format!("Numerals {}.mid", song.active().name)
        };
        self.save_dialog(FileAction::ExportMidi { all }, name, "MIDI file", "mid");
    }

    /// Import a MIDI file as a new section. With `in_key`, chords are read in the current
    /// section's key; otherwise the key is found from the notes.
    pub(super) fn import_mid(&mut self, in_key: bool) {
        self.open_dialog(
            FileAction::ImportMidi { in_key },
            "MIDI file",
            &["mid", "midi", "smf"],
        );
    }

    fn import_mid_at(&mut self, song: &Song, path: &Path, in_key: bool) {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => return self.say(format!("Could not read {}: {e}", path.display())),
        };
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Imported".into());
        let opts = midi_import::ImportOptions {
            key: in_key.then_some(song.active().key),
            melody_octave: self.params.melody_octave.value() as i8,
        };
        match midi_import::import(&bytes, &name, &opts) {
            Ok(imp) => {
                let key = imp.section.key;
                let n = imp.section.chords.len();
                let detected = imp.key_detected;
                let truncated = imp.truncated;
                let section = imp.section;
                self.edit(move |song| {
                    text::insert_section(song, section);
                });
                self.cursor = 0;
                self.selection = None;
                let mut msg = format!("Imported {n} chords in {}", key.name());
                if detected {
                    msg.push_str(" (key found from the notes; change it with Key above)");
                }
                if truncated {
                    msg.push_str(". The file was longer than a section and was cut");
                }
                self.say(msg);
            }
            Err(e) => self.say(format!("Could not import {}: {e}", path.display())),
        }
    }

    pub(super) fn export_text(&mut self, all: bool) {
        self.save_dialog(
            FileAction::ExportText { all },
            "Progression.txt".into(),
            "Text",
            "txt",
        );
    }

    pub(super) fn copy_text(&mut self, ctx: &egui::Context, song: &Song) {
        ctx.copy_text(text::to_text(song, &[song.active_index()]));
        self.say("Section copied as text");
    }

    pub(super) fn import_text_file(&mut self) {
        self.open_dialog(FileAction::ImportText, "Text", &["txt", "text", "md"]);
    }

    /// The paste-progression dialog, with a live preview of what will be added.
    pub(super) fn text_dialog_ui(&mut self, ctx: &egui::Context, song: &Song) {
        use super::theme::*;
        if !self.text_dialog.open {
            return;
        }
        let mut open = true;
        let mut add = None;
        egui::Window::new("Import progression text")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(520.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(
                        "One chord per bar unless written with :beats. [Name] starts a section; \
                         key: and a meter may follow it.",
                    )
                    .color(TEXT_MUTED),
                );
                ui.add_space(4.0);
                ui.add(
                    egui::TextEdit::multiline(&mut self.text_dialog.text)
                        .code_editor()
                        .desired_rows(8)
                        .desired_width(f32::INFINITY)
                        .hint_text("[Verse] key: C major, 4/4\nI V vi IV\n| ii:2 V:2 | I |"),
                );
                let key = song.active().key;
                let parsed =
                    text::parse_text(&self.text_dialog.text, key, song.active().beats_per_bar);
                ui.add_space(6.0);
                match &parsed {
                    Ok(sections) => {
                        for s in sections {
                            ui.horizontal_wrapped(|ui| {
                                let name = if s.name.is_empty() {
                                    "New section"
                                } else {
                                    &s.name
                                };
                                ui.label(egui::RichText::new(name).strong());
                                ui.label(egui::RichText::new(s.key.name()).color(TEXT_MUTED));
                                for (c, _) in s.items.iter().take(24) {
                                    match c {
                                        numerals_model::Content::Chord(c) => {
                                            let t = numerals_theory::label(&s.key, c)
                                                .unwrap_or_default();
                                            ui.label(
                                                egui::RichText::new(t)
                                                    .color(degree_color(c.degree))
                                                    .strong(),
                                            );
                                        }
                                        numerals_model::Content::Rest => {
                                            ui.label(egui::RichText::new("rest").color(TEXT_FAINT));
                                        }
                                    }
                                }
                                if s.items.len() > 24 {
                                    ui.label("…");
                                }
                            });
                        }
                    }
                    Err(_) if self.text_dialog.text.trim().is_empty() => {}
                    Err(e) => {
                        ui.colored_label(ui.visuals().error_fg_color, e.to_string());
                    }
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let ok = matches!(&parsed, Ok(s) if !s.is_empty());
                    ui.add_enabled_ui(ok, |ui| {
                        if super::widgets::primary_button(ui, "Add as new sections").clicked()
                            && let Ok(s) = parsed
                        {
                            add = Some(s);
                        }
                    });
                    if ui.button("Cancel").clicked() {
                        self.text_dialog.open = false;
                    }
                });
            });
        if !open {
            self.text_dialog.open = false;
        }
        if let Some(sections) = add {
            let n = sections.len();
            self.edit(|song| {
                text::add_sections(song, &sections);
            });
            self.cursor = 0;
            self.selection = None;
            self.text_dialog = TextDialog::default();
            self.say(format!(
                "Added {n} section{} (Z to undo)",
                if n == 1 { "" } else { "s" }
            ));
        }
    }
}
