//! The Hooktheory tab: the most common next chords after what is in the song (or after a
//! progression built separately), songs that use that progression, and import.
//!
//! Layout: a narrow toolbar on the left (show or hide the songs panel, sign out), the
//! suggestions in the middle, and the songs panel on the right, which is resizable.

use super::icons::Icon;
use super::{NumeralsEditor, degree_color, degree_text, theme, widgets};
use egui::{Color32, RichText};
use numerals_hooktheory::{Node, Reply, Request, Service, SongRef, chord_id, node_chord};
use numerals_model::{Content, Song};
use numerals_theory::{Chord, Key, Mode, label};
use std::hash::{Hash, Hasher};
use std::time::Duration;
use web_time::Instant;

/// Most chords of the song sent as context for the next-chord query.
const CONTEXT_CHORDS: usize = 4;
/// Least time between requests made on the editor's own initiative (the API allows ten per ten
/// seconds, and the worker also throttles).
const MIN_GAP: Duration = Duration::from_millis(350);
/// The songs panel's least width: one card, with room for its scroll bar.
const SONGS_MIN_W: f32 = 250.0;
/// The least width of a song card; the panel shows as many columns as fit, up to three.
const CARD_MIN_W: f32 = 230.0;
const CARD_H: f32 = 68.0;

/// Where next-chord suggestions start from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Source {
    /// The chords before the cursor in the open section.
    #[default]
    Editor,
    /// A progression built chord by chord in this tab, apart from the song.
    Build,
}

/// Suggestions for the song's own chords.
#[derive(Default)]
struct Suggest {
    /// What the last request was made for.
    sig: Option<u64>,
    /// Chord paths to try, longest context first. `[None]` is the start of a progression.
    candidates: Vec<Option<String>>,
    /// The chords the candidates were made from, oldest first.
    context: Vec<Chord>,
    /// The candidate whose reply is awaited.
    pending: Option<usize>,
    /// The path that the nodes below belong to, once a reply arrived.
    used: Option<Option<String>>,
    /// How many of the context's chords the shown nodes follow.
    used_len: usize,
    nodes: Vec<Node>,
    sent_at: Option<Instant>,
}

#[derive(Default)]
pub struct HtState {
    service: Option<Service>,
    username: String,
    password: String,
    /// "Remember me" is ticked.
    remember: bool,
    /// The saved sign-in was tried (once per editor).
    started: bool,
    /// The session renews itself from saved credentials.
    remembered: bool,
    signed_in: Option<String>,
    busy: bool,
    /// The sign-in dialog is open.
    pub sign_in_open: bool,
    /// Put the cursor in the username field when the dialog opens.
    focus_user: bool,
    pub source: Source,
    suggest: Suggest,
    /// The path that songs were last requested for.
    songs_req: Option<String>,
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

    /// A reply to the song-context query: use it, or fall back to a shorter context if the
    /// longer one has no data.
    fn editor_nodes(&mut self, path: Option<String>, nodes: Vec<Node>) {
        let Some(i) = self.suggest.pending else {
            return;
        };
        if self.suggest.candidates.get(i) != Some(&path) {
            return;
        }
        self.suggest.pending = None;
        if nodes.is_empty() && i + 1 < self.suggest.candidates.len() {
            let next = self.suggest.candidates[i + 1].clone();
            self.suggest.pending = Some(i + 1);
            self.suggest.sent_at = Some(Instant::now());
            self.send(Request::Nodes {
                path: next,
                mode: self.mode.unwrap_or(Mode::Major),
            });
            return;
        }
        let n = self.suggest.context.len();
        self.suggest.used_len = if path.is_some() { n - i } else { 0 };
        self.suggest.used = Some(path);
        self.suggest.nodes = nodes;
    }

    /// Whether a request may be made now on the editor's initiative.
    fn may_send(&self) -> bool {
        !self.busy && self.suggest.sent_at.is_none_or(|t| t.elapsed() >= MIN_GAP)
    }

    /// The row for Hooktheory in Settings' Account pane: who is signed in, or a sign-in button.
    pub fn account_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Hooktheory").strong().color(theme::text()));
                if let Some(user) = &self.signed_in {
                    ui.label(
                        RichText::new(format!("Signed in as {user}")).color(theme::text_muted()),
                    );
                } else if self.busy {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new("Checking sign-in…").color(theme::text_muted()));
                    });
                } else {
                    ui.label(RichText::new("Not signed in").color(theme::text_muted()));
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.signed_in.is_some() {
                    if ui.button("Sign out").clicked() {
                        self.send(Request::SignOut);
                    }
                } else if widgets::primary_button(ui, "Sign in…").clicked() {
                    self.open_sign_in();
                }
            });
        });
        if self.signed_in.is_none()
            && let Some(e) = &self.error
        {
            ui.colored_label(Color32::from_rgb(255, 140, 120), e);
        }
        if self.remembered {
            ui.label(
                RichText::new("Remembered in your system's password store.")
                    .size(12.0)
                    .color(theme::text_faint()),
            );
        }
    }

    pub fn open_sign_in(&mut self) {
        self.sign_in_open = true;
        self.focus_user = true;
        self.error = None;
    }

    fn path_string(&self) -> Option<String> {
        self.path.last().map(|n| n.child_path.clone())
    }

    /// Sign in with the saved credentials, once, if there are any.
    pub fn start(&mut self, saved: bool) {
        if !self.started {
            self.started = true;
            self.remember = saved;
            if saved {
                self.send(Request::SignInSaved);
            }
        }
    }

    /// Drain finished requests. Called every frame. `saved` is the preference saying the
    /// secure store holds credentials.
    pub fn poll(&mut self, message: &mut Option<(String, Instant)>, saved: &mut bool) {
        let Some(svc) = &self.service else { return };
        let mut replies = Vec::new();
        while let Some(r) = svc.try_recv() {
            replies.push(r);
        }
        for r in replies {
            self.busy = false;
            match r {
                Reply::SignedIn {
                    username,
                    remembered,
                } => {
                    self.remembered = remembered;
                    *saved = remembered;
                    *message = Some((
                        format!("Signed in to Hooktheory as {username}"),
                        Instant::now(),
                    ));
                    self.signed_in = Some(username);
                    self.sign_in_open = false;
                    self.password.clear();
                    self.error = None;
                    self.path.clear();
                    self.nodes.clear();
                    self.suggest = Suggest::default();
                    self.songs_req = None;
                    if self.source == Source::Build
                        && let Some(m) = self.mode
                    {
                        self.send(Request::Nodes {
                            path: None,
                            mode: m,
                        });
                    }
                }
                Reply::NothingSaved => *saved = false,
                Reply::StoreFailed(e) => {
                    self.error = Some(format!("Could not use the system's password store: {e}"));
                }
                Reply::SignedOut => {
                    *saved = false;
                    self.remembered = false;
                    self.signed_in = None;
                    self.nodes.clear();
                    self.songs.clear();
                    self.songs_req = None;
                    self.suggest = Suggest::default();
                }
                Reply::Nodes { path, nodes } => {
                    if self.source == Source::Editor {
                        self.editor_nodes(path, nodes);
                    } else if path == self.path_string() {
                        self.nodes = nodes;
                    }
                }
                Reply::Songs { path, page, songs } => {
                    self.songs_path = Some(path);
                    self.songs_page = page;
                    self.songs = songs;
                }
                Reply::Error(e) => {
                    self.suggest.pending = None;
                    if e == numerals_hooktheory::ApiError::BadCredentials && *saved {
                        // The saved password was rejected and has been deleted.
                        *saved = false;
                        self.remembered = false;
                    }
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
            self.ht.songs_req = None;
            self.ht.suggest = Suggest::default();
            if self.ht.signed_in.is_some() && self.ht.source == Source::Build {
                self.ht.send(Request::Nodes {
                    path: None,
                    mode: key.mode,
                });
            }
        }

        let Some(user) = self.ht.signed_in.clone() else {
            self.hooktheory_signed_out(ui);
            return;
        };

        self.ht_drive(ui.ctx(), song, &key);

        // The toolbar on the left.
        egui::Panel::left("ht_bar")
            .resizable(false)
            .exact_size(36.0)
            .show_separator_line(false)
            .frame(egui::Frame::new())
            .show(ui, |ui| {
                ui.add_space(2.0);
                widgets::icon_toggle(
                    ui,
                    &mut self.prefs.ht_songs,
                    Icon::Song,
                    "Songs with this progression",
                );
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    let tip = if self.ht.remembered {
                        format!("Sign out of {user} and forget the saved password")
                    } else {
                        format!("Sign out of {user}")
                    };
                    if widgets::icon_button(ui, Icon::SignOut, &tip).clicked() {
                        self.ht.send(Request::SignOut);
                    }
                });
            });

        // The songs panel on the right: resizable, never narrower than one card.
        if self.prefs.ht_songs {
            let avail = ui.available_width();
            let min_w = SONGS_MIN_W.min(avail * 0.5);
            let max_w = (avail * 0.65).max(min_w);
            let r = egui::Panel::right("ht_songs")
                .resizable(true)
                .default_size(self.prefs.ht_songs_width.clamp(min_w, max_w))
                .size_range(min_w..=max_w)
                .frame(egui::Frame::new().inner_margin(egui::Margin {
                    left: 12,
                    right: 0,
                    top: 0,
                    bottom: 0,
                }))
                .show(ui, |ui| self.songs_panel(ui, &key));
            self.prefs.ht_songs_width = r.response.rect.width();
        }

        egui::ScrollArea::vertical()
            .id_salt("ht_main")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let before = self.ht.source;
                    widgets::segmented(
                        ui,
                        &mut self.ht.source,
                        &[
                            (Source::Editor, "From your song"),
                            (Source::Build, "Build separately"),
                        ],
                    );
                    if self.ht.source != before {
                        self.ht.suggest.sig = None;
                        self.ht.songs_req = None;
                        if self.ht.source == Source::Build && self.ht.path.is_empty() {
                            self.ht.nodes.clear();
                            self.ht.send(Request::Nodes {
                                path: None,
                                mode: key.mode,
                            });
                        }
                    }
                    if self.ht.busy {
                        ui.spinner();
                    }
                    ui.label(
                        RichText::new("Chord data from Hooktheory").color(theme::text_faint()),
                    );
                });
                if let Some(err) = self.ht.error.clone() {
                    ui.colored_label(Color32::from_rgb(255, 140, 120), err);
                }
                ui.add_space(6.0);
                match self.ht.source {
                    Source::Editor => self.editor_suggestions(ui, &key),
                    Source::Build => self.build_progression(ui, song, &key),
                }
            });
    }

    /// Signed out: what Hooktheory adds, and a button for the sign-in dialog.
    fn hooktheory_signed_out(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.label(RichText::new("Hooktheory").size(16.0).strong());
            ui.add_space(4.0);
            ui.label(
                "Hooktheory has analysed thousands of songs. Connect your hooktheory.com account \
                 to see which chord most often comes next after the chords in your song, find \
                 songs that use the same progression, and build progressions to import.",
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if widgets::primary_button(ui, "Sign in to Hooktheory…").clicked() {
                    self.ht.open_sign_in();
                }
                if self.ht.busy {
                    ui.spinner();
                    ui.label(RichText::new("Signing in…").color(theme::text_muted()));
                }
            });
            if let Some(e) = &self.ht.error
                && !self.ht.sign_in_open
            {
                ui.colored_label(Color32::from_rgb(255, 140, 120), e);
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new("You can also sign in from Settings, Account.")
                    .size(12.0)
                    .color(theme::text_faint()),
            );
        });
    }

    /// The chords before the cursor that Hooktheory can name, oldest first, as a contiguous run.
    fn editor_context(song: &Song, cursor: u32, key: &Key) -> Vec<Chord> {
        let mut out = Vec::new();
        let mut end = cursor;
        for e in song
            .active()
            .chords
            .iter()
            .rev()
            .filter(|e| e.end_tick() <= cursor)
        {
            if e.end_tick() != end {
                break;
            }
            let Content::Chord(c) = e.content else { break };
            if chord_id(key, &c).is_none() {
                break;
            }
            out.push(c);
            end = e.start_tick;
            if out.len() == CONTEXT_CHORDS {
                break;
            }
        }
        out.reverse();
        out
    }

    /// Ask for what the tab shows when the song, the cursor or the panel changed. Runs only
    /// while the tab is open and signed in.
    fn ht_drive(&mut self, ctx: &egui::Context, song: &Song, key: &Key) {
        let mut waiting = self.ht.busy;
        if self.ht.source == Source::Editor {
            let context = Self::editor_context(song, self.cursor, key);
            let ids: Vec<String> = context.iter().filter_map(|c| chord_id(key, c)).collect();
            let candidates: Vec<Option<String>> = if ids.is_empty() {
                vec![None]
            } else {
                (0..ids.len()).map(|i| Some(ids[i..].join(","))).collect()
            };
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (&candidates, key.mode).hash(&mut h);
            let sig = h.finish();
            if self.ht.suggest.sig != Some(sig) {
                if self.ht.may_send() {
                    let first = candidates[0].clone();
                    let s = &mut self.ht.suggest;
                    s.sig = Some(sig);
                    s.candidates = candidates;
                    s.context = context;
                    s.pending = Some(0);
                    s.sent_at = Some(Instant::now());
                    self.ht.send(Request::Nodes {
                        path: first,
                        mode: key.mode,
                    });
                } else {
                    waiting = true;
                }
            }
        }
        // Songs for the progression shown, when the panel is open.
        let want = match self.ht.source {
            Source::Editor => self.ht.suggest.used.clone().flatten(),
            Source::Build => self.ht.path_string(),
        };
        if self.prefs.ht_songs && want.is_some() && want != self.ht.songs_req {
            if self.ht.may_send() {
                self.ht.songs_req = want.clone();
                self.ht.songs_page = 1;
                self.ht.suggest.sent_at = Some(Instant::now());
                self.ht.send(Request::Songs {
                    path: want.unwrap_or_default(),
                    page: 1,
                    mode: Some(key.mode),
                });
            } else {
                waiting = true;
            }
        }
        if waiting {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }

    /// Next-chord suggestions for the chords before the cursor.
    fn editor_suggestions(&mut self, ui: &mut egui::Ui, key: &Key) {
        let s = &self.ht.suggest;
        let shown: Vec<Chord> =
            s.context[s.context.len() - s.used_len.min(s.context.len())..].to_vec();
        let (full, used) = (s.context.len(), s.used_len);
        ui.horizontal_wrapped(|ui| {
            if shown.is_empty() {
                ui.label(RichText::new("Most common first chords").strong());
                ui.weak("(nothing before the cursor)");
            } else {
                ui.label(RichText::new("After").strong());
                for c in &shown {
                    chip(ui, key, c);
                }
            }
        });
        if used < full {
            ui.label(
                RichText::new(format!(
                    "Hooktheory has no data after all {full} chords before the cursor, so this \
                     uses the last {used}."
                ))
                .size(12.0)
                .color(theme::text_faint()),
            );
        }
        ui.add_space(6.0);
        ui.label(RichText::new("Next chord").strong());
        let picked = self.next_chord_grid(ui, key);
        if self.ht.suggest.nodes.is_empty() && self.ht.suggest.used.is_some() && !self.ht.busy {
            ui.weak("Hooktheory has no data for these chords.");
        }
        if let Some(i) = picked
            && let Ok(c) = node_chord(key, &self.ht.suggest.nodes[i])
        {
            // Inserting moves the cursor, which asks for the next suggestions.
            self.insert_at_cursor(Content::Chord(c));
        }
    }

    /// The suggestion chips. Returns the one clicked.
    fn next_chord_grid(&self, ui: &mut egui::Ui, key: &Key) -> Option<usize> {
        let nodes = match self.ht.source {
            Source::Editor => &self.ht.suggest.nodes,
            Source::Build => &self.ht.nodes,
        };
        let mut picked = None;
        ui.horizontal_wrapped(|ui| {
            for (i, n) in nodes.iter().enumerate().take(24) {
                let Ok(c) = node_chord(key, n) else { continue };
                let text = label(key, &c).unwrap_or_default();
                let pct = format!("{:.0}%", n.probability * 100.0);
                let r =
                    widgets::chord_chip(ui, &text, &pct, c.degree, egui::vec2(62.0, 44.0), false);
                if r.hovered() {
                    super::keyboard::hover_palette(ui.ctx(), c);
                }
                if r.clicked() {
                    picked = Some(i);
                }
            }
        });
        picked
    }

    /// The separate builder: pick chords one after another, then import them.
    fn build_progression(&mut self, ui: &mut egui::Ui, song: &Song, key: &Key) {
        let chords: Vec<Chord> = self
            .ht
            .path
            .iter()
            .filter_map(|n| node_chord(key, n).ok())
            .collect();
        ui.horizontal_wrapped(|ui| {
            ui.label("Progression:");
            if self.ht.path.is_empty() {
                ui.weak("pick a first chord below");
            }
            for c in &chords {
                chip(ui, key, c);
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
        });
        ui.separator();
        ui.label(RichText::new("Next chord").strong());
        if let Some(i) = self.next_chord_grid(ui, key) {
            let n = self.ht.nodes[i].clone();
            if let Ok(c) = node_chord(key, &n) {
                self.audition_chord(key, &c, Some(1.0));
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
    }

    /// "Songs with this progression" as cards, one to three to a row by the panel's width.
    fn songs_panel(&mut self, ui: &mut egui::Ui, key: &Key) {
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
                ui.label(format!("{page}"));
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
        let want = match self.ht.source {
            Source::Editor => self.ht.suggest.used.clone().flatten(),
            Source::Build => self.ht.path_string(),
        };
        if want.is_none() {
            ui.weak("Songs appear once there is a chord before the cursor.");
            return;
        }
        if self.ht.songs.is_empty() {
            if self.ht.busy {
                ui.weak("Looking…");
            } else {
                ui.weak("No songs found.");
            }
            return;
        }
        let gap = 8.0;
        egui::ScrollArea::vertical()
            .id_salt("ht_songs_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let w = ui.available_width();
                let cols = (((w + gap) / (CARD_MIN_W + gap)).floor() as usize).clamp(1, 3);
                let card_w = (w - gap * (cols - 1) as f32) / cols as f32;
                ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
                for row in self.ht.songs.chunks(cols) {
                    ui.horizontal(|ui| {
                        for s in row {
                            song_card(ui, s, card_w);
                        }
                    });
                }
            });
    }

    /// The sign-in dialog.
    pub(super) fn ht_sign_in_ui(&mut self, ctx: &egui::Context) {
        if !self.ht.sign_in_open {
            return;
        }
        #[allow(deprecated)]
        let id = egui::Id::new("ht_sign_in");
        let mut open = true;
        let mut submit = false;
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !egui::Popup::is_any_open(ctx) {
            open = false;
        }
        egui::Window::new("Sign in to Hooktheory")
            .id(id)
            .order(egui::Order::Foreground)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(380.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_width(360.0);
                ui.label(
                    RichText::new(
                        "Use your hooktheory.com account. Your password goes only to \
                         Hooktheory to sign in. It is not stored unless you tick Remember me, \
                         which keeps it in your system's password store (never in a file or your \
                         project).",
                    )
                    .color(theme::text_muted()),
                );
                ui.add_space(8.0);
                let user = ui.add(
                    egui::TextEdit::singleline(&mut self.ht.username)
                        .hint_text("Username")
                        .desired_width(f32::INFINITY),
                );
                if std::mem::take(&mut self.ht.focus_user) {
                    user.request_focus();
                }
                let pw = ui.add(
                    egui::TextEdit::singleline(&mut self.ht.password)
                        .password(true)
                        .hint_text("Password")
                        .desired_width(f32::INFINITY),
                );
                let enter = pw.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.checkbox(&mut self.ht.remember, "Remember me")
                    .on_hover_text(
                        "Keep your username and password in the system's password store (Keychain, \
                     Credential Manager or Secret Service) to sign in automatically. Signing \
                     out forgets them.",
                    );
                if let Some(e) = &self.ht.error {
                    ui.colored_label(Color32::from_rgb(255, 140, 120), e);
                }
                ui.add_space(6.0);
                let ready = !self.ht.username.trim().is_empty()
                    && !self.ht.password.is_empty()
                    && !self.ht.busy;
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(ready, |ui| {
                        if widgets::primary_button(ui, "Sign in").clicked() {
                            submit = true;
                        }
                    });
                    if ui.button("Cancel").clicked() {
                        self.ht.sign_in_open = false;
                    }
                    if self.ht.busy {
                        ui.spinner();
                    }
                });
                if enter && ready {
                    submit = true;
                }
            });
        // Above Settings, which may be open behind it.
        ctx.move_to_top(egui::LayerId::new(egui::Order::Foreground, id));
        if submit {
            let username = self.ht.username.trim().to_string();
            let password = std::mem::take(&mut self.ht.password);
            let remember = self.ht.remember;
            self.ht.send(Request::SignIn {
                username,
                password,
                remember,
            });
        }
        if !open {
            self.ht.sign_in_open = false;
        }
        if !self.ht.sign_in_open {
            self.ht.password.clear();
        }
    }
}

/// A song card: generated artwork, the song, the artist and the section. Click opens the
/// Hooktheory page.
fn song_card(ui: &mut egui::Ui, s: &SongRef, width: f32) {
    let linked = s.url.starts_with("https://");
    let (rect, r) = ui.allocate_exact_size(
        egui::vec2(width, CARD_H),
        if linked {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    if !ui.is_rect_visible(rect) {
        return;
    }
    let p = ui.painter();
    let fill = if r.hovered() && linked {
        theme::surface_3()
    } else {
        theme::surface_2()
    };
    p.rect(
        rect,
        egui::CornerRadius::same(8),
        fill,
        egui::Stroke::new(1.0, theme::border()),
        egui::StrokeKind::Inside,
    );
    let art = egui::Rect::from_min_size(
        rect.min + egui::vec2(8.0, 8.0),
        egui::Vec2::splat(CARD_H - 16.0),
    );
    paint_art(p, art, s);
    let x = art.right() + 10.0;
    let text_w = (rect.right() - 8.0 - x).max(10.0);
    let mut y = rect.top() + 9.0;
    for (text, size, color) in [
        (s.song.as_str(), 14.0, theme::text()),
        (s.artist.as_str(), 12.5, theme::text_muted()),
        (s.section.as_str(), 11.5, theme::text_faint()),
    ] {
        if text.is_empty() {
            continue;
        }
        let font = egui::FontId::proportional(size);
        let mut job = egui::text::LayoutJob::simple(text.to_string(), font, color, text_w);
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let galley = p.layout_job(job);
        let h = galley.size().y;
        p.galley(egui::pos2(x, y), galley, color);
        y += h + 2.0;
    }
    if linked {
        if r.clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(&s.url));
        }
        r.on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(format!("{} — {}\nOpen on Hooktheory", s.artist, s.song));
    }
}

/// Stand-in artwork: Hooktheory's API does not send pictures, so each song gets a colour of its
/// own (from its name) and its first letter.
fn paint_art(p: &egui::Painter, rect: egui::Rect, s: &SongRef) {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (&s.artist, &s.song).hash(&mut h);
    let hash = h.finish();
    let hue = (hash % 360) as f32 / 360.0;
    let top: Color32 = egui::ecolor::Hsva::new(hue, 0.55, 0.62, 1.0).into();
    let bottom: Color32 = egui::ecolor::Hsva::new((hue + 0.08) % 1.0, 0.6, 0.38, 1.0).into();
    p.rect_filled(rect, egui::CornerRadius::same(6), bottom);
    p.rect_filled(
        egui::Rect::from_min_max(rect.min, egui::pos2(rect.max.x, rect.center().y)),
        egui::CornerRadius {
            nw: 6,
            ne: 6,
            sw: 0,
            se: 0,
        },
        top,
    );
    let initial = s
        .song
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "♪".into());
    p.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        initial,
        egui::FontId::proportional(rect.height() * 0.5),
        Color32::from_white_alpha(230),
    );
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
