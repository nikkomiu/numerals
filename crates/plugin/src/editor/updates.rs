//! The Updates pane in Settings: look for a newer release on GitHub and open its download in
//! the browser. The standalone app also checks once when it starts.

use super::NumeralsEditor;
use super::theme::*;
use super::widgets;
use crate::prefs::UiPrefs;
use crate::update::{self, Checker, State};
use egui::RichText;
use std::time::Duration;
use web_time::Instant;

#[derive(Default)]
pub struct UpdatesUi {
    checker: Checker,
    /// The start-up check has been made (or switched off).
    auto_done: bool,
    /// The version the "update available" message was shown for.
    announced: Option<String>,
}

impl NumeralsEditor {
    /// Check once at start-up (standalone app, if allowed) and announce a newer release.
    pub(super) fn sync_updates(&mut self, ctx: &egui::Context) {
        let u = &mut self.updates;
        if !u.auto_done && !crate::update::FROM_STORE && self.standalone && self.prefs.check_updates
        {
            u.auto_done = true;
            u.checker.start();
        }
        if u.checker.is_checking() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        if let State::Available(rel) = u.checker.state()
            && u.announced.as_deref() != Some(&rel.version)
        {
            self.message = Some((
                format!(
                    "Numerals {} is available. Get it in Settings \u{2192} Updates.",
                    rel.version
                ),
                Instant::now(),
            ));
            u.announced = Some(rel.version);
        }
    }
}

pub fn updates_pane(ui: &mut egui::Ui, prefs: &mut UiPrefs, u: &mut UpdatesUi, standalone: bool) {
    let state = u.checker.state();
    ui.label(RichText::new(format!("You have Numerals {}.", update::CURRENT)).color(text_muted()));
    ui.add_space(10.0);
    egui::Frame::new()
        .fill(surface_3())
        .corner_radius(egui::CornerRadius::same(RADIUS))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            match &state {
                State::Idle => {
                    ui.label(RichText::new("Not checked yet.").color(text_muted()));
                }
                State::Checking => {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().size(14.0));
                        ui.label(RichText::new("Checking GitHub\u{2026}").color(text_muted()));
                    });
                }
                State::UpToDate(rel) => {
                    ui.label(
                        RichText::new("Numerals is up to date.")
                            .strong()
                            .color(text()),
                    );
                    ui.label(
                        RichText::new(format!("The latest release is {}.", rel.version))
                            .small()
                            .color(text_faint()),
                    );
                }
                State::Available(rel) => {
                    ui.label(
                        RichText::new(format!("Numerals {} is available.", rel.version))
                            .size(15.0)
                            .strong()
                            .color(text()),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if widgets::primary_button(ui, "Download")
                            .on_hover_text("Opens the installer's download link in your browser.")
                            .clicked()
                        {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(rel.link()));
                        }
                        if widgets::neutral_button(ui, "Release notes").clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(&rel.page));
                        }
                    });
                    if rel.download.is_none() {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(
                                "This release has no installer for your system; Download \
                                 opens its page instead.",
                            )
                            .small()
                            .color(text_faint()),
                        );
                    }
                    let notes = rel.notes.trim();
                    if !notes.is_empty() {
                        ui.add_space(8.0);
                        egui::ScrollArea::vertical()
                            .id_salt("update_notes")
                            .max_height(130.0)
                            .show(ui, |ui| {
                                ui.label(RichText::new(notes).small().color(text_muted()));
                            });
                    }
                }
                State::Failed(e) => {
                    ui.label(RichText::new(e).color(danger()));
                }
            }
        });
    ui.add_space(10.0);
    let busy = matches!(state, State::Checking);
    ui.add_enabled_ui(!busy, |ui| {
        if widgets::neutral_button(ui, "Check for updates").clicked() {
            u.checker.start();
        }
    });
    if standalone {
        ui.add_space(14.0);
        widgets::switch(
            ui,
            &mut prefs.check_updates,
            "Check for updates at start-up",
        )
        .on_hover_text("Asks GitHub for the latest release when the app opens.");
    }
    ui.add_space(6.0);
    ui.label(
        RichText::new(
            "Checking sends a request to github.com and nothing about you or your songs. \
             Numerals never installs anything by itself.",
        )
        .small()
        .color(text_faint()),
    );
}
