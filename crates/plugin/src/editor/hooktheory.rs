//! The Hooktheory import tab: build a progression from the most common next chords, see songs
//! that use it, and import it into the section.

use super::{NumeralsEditor, degree_color, degree_text};
use egui::{Color32, RichText};
use numerals_hooktheory::{Node, Reply, Request, Service, SongRef, node_chord};
use numerals_model::Song;
use numerals_theory::{Chord, Key, Mode, label};
use std::time::Instant;

#[derive(Default)]
pub struct HtState {
    service: Option<Service>,
    username: String,
    password: String,
    signed_in: Option<String>,
    busy: bool,
    /// Mode the path was built in; a different key mode starts over.
    mode: Option<Mode>,
    path: Vec<Node>,
    nodes: Vec<Node>,
    songs: Vec<SongRef>,
    songs_page: u32,
    songs_path: Option<String>,
    error: Option<String>,
}

impl HtState {
    fn service(&mut self) -> &Service {
        self.service.get_or_insert_with(Service::spawn)
    }

    fn send(&mut self, req: Request) {
        self.busy = true;
        self.error = None;
        if !self.service().send(req) {
            self.busy = false;
            self.error = Some("The Hooktheory worker stopped; reopen the plugin window".into());
        }
    }

    fn path_string(&self) -> Option<String> {
        self.path.last().map(|n| n.child_path.clone())
    }

    /// Drain finished requests. Called every frame.
    pub fn poll(&mut self, message: &mut Option<(String, Instant)>) {
        let Some(svc) = &self.service else { return };
        let mut replies = Vec::new();
        while let Some(r) = svc.try_recv() {
            replies.push(r);
        }
        for r in replies {
            self.busy = false;
            match r {
                Reply::SignedIn { username } => {
                    *message = Some((
                        format!("Signed in to Hooktheory as {username}"),
                        Instant::now(),
                    ));
                    self.signed_in = Some(username);
                    self.path.clear();
                    self.nodes.clear();
                    if let Some(m) = self.mode {
                        self.send(Request::Nodes {
                            path: None,
                            mode: m,
                        });
                    }
                }
                Reply::SignedOut => {
                    self.signed_in = None;
                    self.nodes.clear();
                    self.songs.clear();
                }
                Reply::Nodes { path, nodes } => {
                    if path == self.path_string() {
                        self.nodes = nodes;
                    }
                }
                Reply::Songs { path, page, songs } => {
                    self.songs_path = Some(path);
                    self.songs_page = page;
                    self.songs = songs;
                }
                Reply::Error(e) => {
                    if e == numerals_hooktheory::ApiError::Expired
                        || e == numerals_hooktheory::ApiError::NotSignedIn
                    {
                        self.signed_in = None;
                    }
                    self.error = Some(e.to_string());
                }
            }
        }
    }
}

impl NumeralsEditor {
    pub(super) fn hooktheory_tab(&mut self, ui: &mut egui::Ui, song: &Song) {
        let key = song.active().key;
        if self.ht.mode != Some(key.mode) {
            self.ht.mode = Some(key.mode);
            self.ht.path.clear();
            self.ht.nodes.clear();
            self.ht.songs.clear();
            if self.ht.signed_in.is_some() {
                self.ht.send(Request::Nodes {
                    path: None,
                    mode: key.mode,
                });
            }
        }

        if let Some(err) = self.ht.error.clone() {
            ui.colored_label(Color32::from_rgb(255, 140, 120), err);
        }

        let Some(user) = self.ht.signed_in.clone() else {
            ui.label(
                "Sign in with your hooktheory.com account to see which chords most often come next, \
                 find songs that use your progression, and import it. Your password goes only to \
                 Hooktheory to sign in and is not stored. The session lasts about an hour and is \
                 not saved with your project.",
            );
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.ht.username)
                        .hint_text("Username")
                        .desired_width(160.0),
                );
                let pw = ui.add(
                    egui::TextEdit::singleline(&mut self.ht.password)
                        .password(true)
                        .hint_text("Password")
                        .desired_width(160.0),
                );
                let enter = pw.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let ready = !self.ht.username.trim().is_empty()
                    && !self.ht.password.is_empty()
                    && !self.ht.busy;
                if (ui
                    .add_enabled(ready, egui::Button::new("Sign in"))
                    .clicked()
                    || (enter && ready))
                    && ready
                {
                    let username = self.ht.username.trim().to_string();
                    let password = std::mem::take(&mut self.ht.password);
                    self.ht.send(Request::SignIn { username, password });
                }
                if self.ht.busy {
                    ui.spinner();
                }
            });
            return;
        };

        ui.horizontal(|ui| {
            ui.label(format!("Signed in as {user}"));
            if ui.small_button("Sign out").clicked() {
                self.ht.send(Request::SignOut);
            }
            if self.ht.busy {
                ui.spinner();
            }
            ui.weak("Chord data from Hooktheory");
        });

        // The progression so far.
        let chords: Vec<Chord> = self
            .ht
            .path
            .iter()
            .filter_map(|n| node_chord(&key, n).ok())
            .collect();
        ui.horizontal_wrapped(|ui| {
            ui.label("Progression:");
            if self.ht.path.is_empty() {
                ui.weak("pick a first chord below");
            }
            for c in &chords {
                chip(ui, &key, c);
            }
        });
        ui.horizontal(|ui| {
            let has = !self.ht.path.is_empty();
            if ui.add_enabled(has, egui::Button::new("Back")).clicked() {
                self.ht.path.pop();
                self.ht.nodes.clear();
                let path = self.ht.path_string();
                self.ht.send(Request::Nodes {
                    path,
                    mode: key.mode,
                });
            }
            if ui.add_enabled(has, egui::Button::new("Clear")).clicked() {
                self.ht.path.clear();
                self.ht.songs.clear();
                self.ht.send(Request::Nodes {
                    path: None,
                    mode: key.mode,
                });
            }
            if ui
                .add_enabled(
                    has && chords.len() == self.ht.path.len(),
                    egui::Button::new("Import (one bar each)"),
                )
                .clicked()
            {
                let bar = song.active().ticks_per_bar();
                self.insert_many(&chords, bar);
                self.say(format!("Imported {} chords", chords.len()));
            }
            if ui
                .add_enabled(has, egui::Button::new("Find songs"))
                .clicked()
                && let Some(p) = self.ht.path_string()
            {
                self.ht.send(Request::Songs {
                    path: p,
                    page: 1,
                    mode: Some(key.mode),
                });
            }
        });
        ui.separator();

        ui.label(RichText::new("Next chord").strong());
        let mut picked = None;
        ui.horizontal_wrapped(|ui| {
            for (i, n) in self.ht.nodes.iter().enumerate().take(24) {
                let Ok(c) = node_chord(&key, n) else { continue };
                let text = label(&key, &c).unwrap_or_default();
                let pct = format!("{:.0}%", n.probability * 100.0);
                let r = super::widgets::chord_chip(
                    ui,
                    &text,
                    &pct,
                    c.degree,
                    egui::vec2(62.0, 44.0),
                    false,
                );
                if r.clicked() {
                    picked = Some(i);
                }
            }
        });
        if let Some(i) = picked {
            let n = self.ht.nodes[i].clone();
            if let Ok(c) = node_chord(&key, &n) {
                self.audition_chord(&key, &c, Some(1.0));
            }
            self.ht.path.push(n);
            self.ht.nodes.clear();
            self.ht.songs.clear();
            let path = self.ht.path_string();
            self.ht.send(Request::Nodes {
                path,
                mode: key.mode,
            });
        }

        if !self.ht.songs.is_empty() || self.ht.songs_path.is_some() {
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(RichText::new("Songs with this progression").strong());
                let page = self.ht.songs_page;
                if let Some(p) = self.ht.songs_path.clone() {
                    if ui.add_enabled(page > 1, egui::Button::new("◀")).clicked() {
                        self.ht.send(Request::Songs {
                            path: p.clone(),
                            page: page - 1,
                            mode: Some(key.mode),
                        });
                    }
                    ui.label(format!("page {page}"));
                    if ui
                        .add_enabled(self.ht.songs.len() >= 20, egui::Button::new("▶"))
                        .clicked()
                    {
                        self.ht.send(Request::Songs {
                            path: p,
                            page: page + 1,
                            mode: Some(key.mode),
                        });
                    }
                }
            });
            if self.ht.songs.is_empty() {
                ui.weak("No songs found.");
            }
            for s in &self.ht.songs {
                ui.horizontal(|ui| {
                    ui.label(format!("{} — {}", s.artist, s.song));
                    ui.weak(&s.section);
                    if s.url.starts_with("https://") {
                        ui.hyperlink_to("open", &s.url);
                    }
                });
            }
        }
    }
}

fn chip(ui: &mut egui::Ui, key: &Key, c: &Chord) {
    let text = label(key, c).unwrap_or_default();
    egui::Frame::new()
        .fill(degree_color(c.degree))
        .corner_radius(6.0)
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(degree_text(c.degree)))
        });
}
