//! The welcome dialog the app opens with: this version's release notes on the left, and on the
//! right the ways to start and the recent songs. Like Settings, it sits over the blurred
//! editor.

use super::NumeralsEditor;
use super::theme::*;
use super::widgets;
use crate::notes;
use crate::update::CURRENT;
use egui::{Align2, FontId, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The dialog's size with and without the release notes, where the window has room for it.
const WIDE: egui::Vec2 = egui::vec2(860.0, 440.0);
const NARROW: egui::Vec2 = egui::vec2(480.0, 440.0);

/// Room around each half's contents.
const PAD: i8 = 20;

pub struct Welcome {
    recent: Vec<PathBuf>,
    /// Shown as the app started, not asked for from the menu.
    startup: bool,
    /// There is a saved session to go back to.
    has_session: bool,
    /// The song's version when the screen opened.
    version: u64,
}

enum Choice {
    Continue,
    New,
    Open,
    Recent(PathBuf),
}

impl NumeralsEditor {
    pub(super) fn open_welcome(&mut self, startup: bool) {
        if !self.standalone {
            return;
        }
        let has_session = self.file_path.is_some() || self.unsaved_from_blank();
        self.notes.retry();
        self.welcome = Some(Welcome {
            recent: crate::app::recent_files(),
            startup,
            has_session,
            version: self.shared.store.version(),
        });
    }

    fn unsaved_from_blank(&self) -> bool {
        let song = self.shared.store.song();
        song != numerals_model::Song {
            linked: false,
            ..Default::default()
        }
    }

    /// Something else changed the song (an import from the menu, say): show it.
    pub(super) fn close_stale_welcome(&mut self) {
        let version = self.shared.store.version();
        if self.welcome.as_ref().is_some_and(|w| w.version != version) {
            self.welcome = None;
        }
    }

    pub(super) fn welcome_ui(&mut self, ctx: &egui::Context) {
        if self.welcome.is_none() {
            return;
        }
        let notes = self.prefs.welcome_notes && crate::update::is_release();
        let want = if notes { WIDE } else { NARROW };
        let screen = ctx.content_rect().size();
        let size = want.min(screen - vec2(40.0, 40.0));
        // Escape closes it, unless a dialog or popup above wants the key.
        let mut open = self.dialog_over_welcome()
            || egui::Popup::is_any_open(ctx)
            || !ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let mut choice = None;
        egui::Window::new("Welcome")
            .order(egui::Order::Foreground)
            .title_bar(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            // Solid, not glass, like Settings.
            .frame(
                egui::Frame::window(&ctx.global_style())
                    .fill(surface_2())
                    .inner_margin(0),
            )
            .show(ctx, |ui| {
                ui.set_width(size.x);
                ui.spacing_mut().item_spacing.y = 0.0;
                super::settings::header(ui, "Welcome to Numerals", &mut open);
                let (body, _) = ui.allocate_exact_size(vec2(size.x, size.y - 43.0), Sense::hover());
                ui.spacing_mut().item_spacing = ctx.global_style().spacing.item_spacing;
                choice = self.welcome_body(ui, body);
            });
        if !open {
            choice = Some(Choice::Continue);
        }
        match choice {
            Some(Choice::Continue) => self.welcome = None,
            Some(Choice::New) => self.new_song(),
            // The dialog stays until a file is picked, so Cancel comes back to it.
            Some(Choice::Open) => self.open_song(),
            Some(Choice::Recent(path)) => self.open_song_at(path),
            None => return,
        }
        ctx.request_repaint();
    }

    /// What is under the title bar.
    fn welcome_body(&mut self, ui: &mut Ui, full: egui::Rect) -> Option<Choice> {
        let w = self.welcome.as_ref()?;
        let mut choice = None;

        let right = if self.prefs.welcome_notes && crate::update::is_release() {
            let (left, right) = full.split_left_right_at_fraction(0.5);
            self.notes.load();
            let state = self.notes.state();
            if matches!(state, notes::State::Loading) {
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            }
            ui.painter().rect_filled(
                left,
                egui::CornerRadius {
                    sw: RADIUS,
                    ..Default::default()
                },
                surface(),
            );
            ui.painter()
                .vline(left.right(), left.y_range(), Stroke::new(1.0, border()));
            let mut pane = half(ui, left);
            if release_notes(&mut pane, &state) {
                self.notes.retry();
            }
            right
        } else {
            full
        };

        let message = self
            .message
            .as_ref()
            .filter(|(_, at)| at.elapsed() < Duration::from_secs(6))
            .map(|(m, _)| m.clone());
        let mut pane = half(ui, right);
        let ui = &mut pane;
        ui.label(
            RichText::new(format!("Version {CURRENT}"))
                .small()
                .color(text_faint()),
        );
        ui.add_space(12.0);
        ui.spacing_mut().item_spacing.y = 8.0;
        // The way back on its own row: three abreast do not fit half the dialog.
        let back = if w.startup {
            "Restore last session"
        } else {
            "Back to session"
        };
        let enabled = w.has_session || !w.startup;
        let wide = vec2(ui.available_width(), 36.0);
        let restore = ui
            .add_enabled_ui(enabled, |ui| ui.add_sized(wide, button(back, true)))
            .inner;
        if restore
            .on_disabled_hover_text("There is no earlier session yet.")
            .clicked()
        {
            choice = Some(Choice::Continue);
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let half = vec2((ui.available_width() - 8.0) / 2.0, 36.0);
            if ui
                .add(button("New session", false).min_size(half))
                .clicked()
            {
                choice = Some(Choice::New);
            }
            if ui
                .add(button("Open session\u{2026}", false).min_size(half))
                .clicked()
            {
                choice = Some(Choice::Open);
            }
        });
        if let Some(m) = message {
            ui.add_space(6.0);
            ui.label(RichText::new(m).small().color(text_muted()));
        }
        ui.add_space(16.0);
        widgets::caption(ui, "Recent projects");
        ui.add_space(4.0);
        // The checkbox keeps the bottom edge; the list scrolls in what is left.
        let list_h = (ui.available_height() - 34.0).max(0.0);
        egui::ScrollArea::vertical()
            .id_salt("welcome_recent")
            .max_height(list_h)
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if w.recent.is_empty() {
                    ui.label(
                        RichText::new("Songs you open or save show up here.").color(text_faint()),
                    );
                }
                for path in &w.recent {
                    if recent_row(ui, path).clicked() {
                        choice = Some(Choice::Recent(path.clone()));
                    }
                }
            });
        ui.add_space(8.0);
        ui.checkbox(&mut self.prefs.welcome, "Show this screen at start-up");

        choice
    }
}

/// A child for one half of the screen.
fn half(ui: &mut Ui, rect: egui::Rect) -> Ui {
    let inner = rect.shrink(PAD as f32);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(rect.min.x as i32)
            .max_rect(inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child
}

fn button(label: &str, primary_fill: bool) -> egui::Button<'_> {
    let (fill, edge, color) = if primary_fill {
        (primary(), primary_hover(), egui::Color32::WHITE)
    } else {
        (surface_3(), border(), text())
    };
    egui::Button::new(RichText::new(label).color(color).strong())
        .fill(fill)
        .stroke(Stroke::new(1.0, edge))
}

/// One recent song: its name over its folder.
fn recent_row(ui: &mut Ui, path: &Path) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    if r.hovered() {
        ui.painter().rect(
            rect,
            RADIUS,
            surface_2(),
            Stroke::new(1.0, border()),
            StrokeKind::Inside,
        );
    }
    let p = ui.painter_at(rect.shrink2(vec2(8.0, 0.0)));
    let name = path.file_stem().map(|n| n.to_string_lossy().into_owned());
    p.text(
        pos2(rect.left() + 10.0, rect.top() + 13.0),
        Align2::LEFT_CENTER,
        name.unwrap_or_default(),
        FontId::proportional(13.5),
        text(),
    );
    // A phone's folders are long and mean nothing to the person.
    if !super::chrome::MOBILE {
        p.text(
            pos2(rect.left() + 10.0, rect.top() + 29.0),
            Align2::LEFT_CENTER,
            path.parent().map(folder_name).unwrap_or_default(),
            FontId::proportional(11.0),
            text_faint(),
        );
    }
    r.on_hover_text(path.to_string_lossy())
}

/// A folder as shown, with the home folder written as `~`.
fn folder_name(dir: &Path) -> String {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    match home.and_then(|h| dir.strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~/{}", rest.display()),
        None => dir.display().to_string(),
    }
}

/// The left half. Returns whether "Try again" was clicked.
fn release_notes(ui: &mut Ui, state: &notes::State) -> bool {
    // The release's own title heads its description.
    let title = match state {
        notes::State::Ready(n) if !n.title.trim().is_empty() => n.title.clone(),
        _ => format!("What's new in {CURRENT}"),
    };
    ui.label(RichText::new(title).size(17.0).strong().color(text()));
    ui.add_space(8.0);
    let mut retry = false;
    match state {
        notes::State::Idle | notes::State::Loading => {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(14.0));
                ui.label(RichText::new("Loading from GitHub\u{2026}").color(text_muted()));
            });
        }
        notes::State::Failed(e) => {
            ui.label(RichText::new(e).color(text_muted()));
            ui.add_space(8.0);
            retry = widgets::neutral_button(ui, "Try again").clicked();
        }
        notes::State::Ready(n) => {
            egui::ScrollArea::vertical()
                .id_salt("welcome_notes")
                .auto_shrink(false)
                .show(ui, |ui| {
                    // GitHub's own link to the commits: "View on GitHub" stands for it.
                    let lines = || {
                        n.notes
                            .lines()
                            .filter(|l| !l.starts_with("**Full Changelog**"))
                    };
                    if lines().all(|l| l.trim().is_empty()) {
                        ui.label(RichText::new("This release has no notes.").color(text_muted()));
                    }
                    for line in lines() {
                        note_line(ui, line);
                    }
                    ui.add_space(10.0);
                    ui.hyperlink_to("View on GitHub", &n.page);
                });
        }
    }
    retry
}

/// One line of markdown, as much of it as release notes use: headings, lists and text.
fn note_line(ui: &mut Ui, line: &str) {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        ui.add_space(6.0);
    } else if trimmed.starts_with("<!--") {
    } else if let Some(heading) = trimmed.strip_prefix('#') {
        let title = heading.trim_start_matches('#').trim();
        ui.add_space(4.0);
        ui.label(
            RichText::new(plain(title))
                .size(14.5)
                .strong()
                .color(text()),
        );
    } else if let Some(item) = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
    {
        let indent = (line.len() - line.trim_start().len()) as f32 * 4.0;
        ui.horizontal_top(|ui| {
            ui.add_space(4.0 + indent);
            ui.label(RichText::new("\u{2022}").color(text_faint()));
            ui.add(egui::Label::new(RichText::new(plain(item)).color(text_muted())).wrap());
        });
    } else {
        ui.label(RichText::new(plain(trimmed)).color(text_muted()));
    }
}

/// Markdown's inline marks taken out: emphasis, code, and links down to their text.
fn plain(s: &str) -> String {
    let s = s.replace("**", "").replace("__", "").replace('`', "");
    let mut out = String::new();
    let mut rest = s.as_str();
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        let link = after.find("](").and_then(|mid| {
            let end = after[mid..].find(')')?;
            Some((mid, mid + end))
        });
        let Some((mid, end)) = link else {
            break;
        };
        out.push_str(&rest[..open]);
        out.push_str(&after[..mid]);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_marks_are_removed() {
        assert_eq!(
            plain("**New**: `x` in [the docs](https://a.b/c) now"),
            "New: x in the docs now"
        );
        assert_eq!(plain("a [b] c"), "a [b] c");
    }
}
