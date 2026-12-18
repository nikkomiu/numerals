//! Printing sheet music: a print window with the choices on the left and a live preview of
//! the pages on the right. From it, print (the PDF opens in the system's viewer, which prints),
//! save the PDF, or save MusicXML for notation apps.

use super::NumeralsEditor;
use super::files::FileAction;
use super::theme::*;
use super::widgets;
use egui::{Rect, RichText, Sense, Stroke, vec2};
use numerals_model::Song;
use numerals_score::{GuitarMode, Layout, Options, Paper};

/// The print window's choices, kept between uses, and its preview.
pub struct PrintDialog {
    pub open: bool,
    pub opts: Options,
    /// The title printed at the top; filled from the file name when the window opens.
    title: String,
    page: usize,
    preview: Option<Preview>,
}

/// The laid-out score the preview shows, and the page drawn as a texture.
struct Preview {
    song: Song,
    opts: Options,
    layout: Layout,
    texture: Option<(usize, usize, egui::TextureHandle)>,
}

impl Default for PrintDialog {
    fn default() -> Self {
        PrintDialog {
            open: false,
            opts: Options {
                paper: if uses_letter() {
                    Paper::Letter
                } else {
                    Paper::A4
                },
                ..Options::default()
            },
            title: String::new(),
            page: 0,
            preview: None,
        }
    }
}

/// US Letter in the Americas' usual locales, A4 elsewhere.
fn uses_letter() -> bool {
    let lang = std::env::var("LC_PAPER")
        .or_else(|_| std::env::var("LC_ALL"))
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_default();
    lang.is_empty()
        || ["_US", "_CA", "_MX", "_PH", "_CL", "_CO"]
            .iter()
            .any(|r| lang.contains(r))
}

/// Open a file or folder in the system's default app (the PDF viewer, to print from).
pub(super) fn open_in_viewer(path: &std::path::Path) -> std::io::Result<()> {
    let mut cmd = if cfg!(target_os = "macos") {
        std::process::Command::new("open")
    } else if cfg!(target_os = "windows") {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", ""]);
        c
    } else {
        std::process::Command::new("xdg-open")
    };
    cmd.arg(path).spawn().map(|_| ())
}

impl NumeralsEditor {
    /// Open the print window, or with `xml` go straight to saving MusicXML with the window's
    /// last choices of parts.
    pub(super) fn open_print(&mut self, song: &Song, xml: bool) {
        self.print.title = self.default_title(song);
        if xml {
            let stem = self.print.title.clone();
            self.save_dialog(
                FileAction::ExportMusicXml,
                format!("{stem}.musicxml"),
                "MusicXML",
                "musicxml",
            );
        } else {
            self.print.open = true;
            self.print.page = 0;
        }
    }

    /// The song's title, else its file name, or its one section's name.
    fn default_title(&self, song: &Song) -> String {
        let title = song.info.title.trim();
        if !title.is_empty() {
            return title.to_string();
        }
        self.file_path
            .as_ref()
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .map(str::to_string)
            .unwrap_or_else(|| {
                if song.sections.len() == 1 {
                    song.active().name.clone()
                } else {
                    "Untitled song".into()
                }
            })
    }

    fn score_options(&self, song: &Song) -> Options {
        let mut o = self.print.opts.clone();
        o.title = match self.print.title.trim() {
            "" => self.default_title(song),
            t => t.to_string(),
        };
        o.chord_octave = self.params.chord_octave.value() as i8;
        o.bass_octave = self.params.bass_octave.value() as i8;
        o.melody_octave = self.params.melody_octave.value() as i8;
        o
    }

    /// The preview's layout, laid out again when the song or the choices changed.
    fn print_layout(&mut self, song: &Song) -> &Layout {
        let opts = self.score_options(song);
        let fresh = self
            .print
            .preview
            .as_ref()
            .is_some_and(|p| p.opts == opts && p.song == *song);
        if !fresh {
            self.print.preview = Some(Preview {
                layout: numerals_score::layout(song, &opts),
                song: song.clone(),
                opts,
                texture: None,
            });
        }
        let p = self.print.preview.as_ref().expect("just made");
        &p.layout
    }

    /// Write a file chosen in a save dialog.
    pub(super) fn write_score(&mut self, song: &Song, path: &std::path::Path, xml: bool) {
        if xml {
            let text = numerals_score::musicxml(song, &self.score_options(song));
            self.write_score_file(path, text.as_bytes(), "MusicXML");
        } else {
            let bytes = self.print_layout(song).pdf();
            self.write_score_file(path, &bytes, "PDF");
        }
    }

    fn write_score_file(&mut self, path: &std::path::Path, bytes: &[u8], what: &str) {
        match crate::fsio::write(path, bytes) {
            Ok(()) => self.say(format!("{what} saved to {}", path.display())),
            Err(e) => self.say(format!("Could not save {}: {e}", path.display())),
        }
    }

    /// Write the PDF to a temporary file and open it in the PDF viewer, which prints it.
    fn print_now(&mut self, song: &Song) {
        let title = self.score_options(song).title;
        let bytes = self.print_layout(song).pdf();
        let safe: String = title
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == ' ' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        // The browser has no PDF viewer to open: the PDF downloads and is printed from there.
        #[cfg(target_arch = "wasm32")]
        {
            let path = std::path::PathBuf::from(format!("{safe}.pdf"));
            match crate::fsio::write(&path, &bytes) {
                Ok(()) => self.say("PDF downloaded: open it to print."),
                Err(e) => self.say(format!("Could not save the PDF: {e}")),
            }
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        let path = std::env::temp_dir().join(format!("{safe}.pdf"));
        #[cfg(not(target_arch = "wasm32"))]
        match std::fs::write(&path, bytes).and_then(|_| open_in_viewer(&path)) {
            Ok(()) => self.say("Opened in your PDF viewer: print from there."),
            Err(e) => self.say(format!("Could not open the PDF: {e}")),
        }
    }

    pub(super) fn print_ui(&mut self, ctx: &egui::Context, song: &Song) {
        if !self.print.open {
            return;
        }
        let pages = self.print_layout(song).pages();
        self.print.page = self.print.page.min(pages.saturating_sub(1));
        let screen = ctx.content_rect();
        let size = vec2(
            (screen.width() - 80.0).clamp(560.0, 980.0),
            (screen.height() - 80.0).clamp(420.0, 660.0),
        );
        let mut action = None;
        let modal = egui::Modal::new(egui::Id::unique("print_dialog"))
            .backdrop_color(egui::Color32::TRANSPARENT)
            .frame(
                egui::Frame::new()
                    .fill(surface())
                    .stroke(Stroke::new(1.0, border()))
                    .corner_radius(12)
                    .shadow(ctx.global_style().visuals.window_shadow),
            )
            .show(ctx, |ui| {
                ui.set_width(size.x);
                ui.set_height(size.y);
                action = self.print_window(ui, song, size, pages);
            });
        if modal.should_close() && action.is_none() {
            action = Some(PrintAction::Cancel);
        }
        let Some(a) = action else { return };
        let stem = self.score_options(song).title;
        match a {
            PrintAction::Print => {
                self.print.open = false;
                self.print_now(song);
            }
            PrintAction::SavePdf => {
                self.print.open = false;
                self.save_dialog(FileAction::SavePdf, format!("{stem}.pdf"), "PDF", "pdf");
            }
            PrintAction::MusicXml => {
                self.print.open = false;
                self.save_dialog(
                    FileAction::ExportMusicXml,
                    format!("{stem}.musicxml"),
                    "MusicXML",
                    "musicxml",
                );
            }
            PrintAction::Cancel => self.print.open = false,
        }
        if !self.print.open {
            // Free the page texture and the copy of the song.
            self.print.preview = None;
        }
    }

    /// The window's contents: header, the choices and the preview side by side, and the
    /// buttons.
    fn print_window(
        &mut self,
        ui: &mut egui::Ui,
        song: &Song,
        size: egui::Vec2,
        pages: usize,
    ) -> Option<PrintAction> {
        const SIDE_W: f32 = 300.0;
        const HEAD_H: f32 = 58.0;
        const FOOT_H: f32 = 60.0;
        let full = Rect::from_min_size(ui.max_rect().min, size);
        let head = Rect::from_min_max(full.min, egui::pos2(full.max.x, full.min.y + HEAD_H));
        let foot = Rect::from_min_max(egui::pos2(full.min.x, full.max.y - FOOT_H), full.max);
        let side = Rect::from_min_max(
            egui::pos2(full.min.x, head.max.y),
            egui::pos2(full.min.x + SIDE_W, foot.min.y),
        );
        let view = Rect::from_min_max(egui::pos2(side.max.x, head.max.y), foot.right_top());
        let p = ui.painter().clone();
        p.hline(full.x_range(), head.max.y, Stroke::new(1.0, border()));
        p.hline(full.x_range(), foot.min.y, Stroke::new(1.0, border()));
        p.vline(side.max.x, side.y_range(), Stroke::new(1.0, border()));
        p.rect_filled(view, 0.0, bg());

        // Header.
        let paper = match self.print.opts.paper {
            Paper::Letter => "Letter",
            Paper::A4 => "A4",
        };
        let mut hui = ui.new_child(egui::UiBuilder::new().max_rect(head.shrink2(vec2(20.0, 10.0))));
        hui.horizontal_centered(|ui| {
            super::icons::paint(
                ui.painter(),
                Rect::from_min_size(ui.cursor().min + vec2(0.0, 4.0), vec2(26.0, 26.0)),
                super::icons::Icon::Print,
                purple(2),
            );
            ui.add_space(34.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Print sheet music")
                        .size(17.0)
                        .strong()
                        .color(text()),
                );
                ui.label(
                    RichText::new(format!(
                        "{pages} {} · {paper}",
                        if pages == 1 { "page" } else { "pages" }
                    ))
                    .small()
                    .color(text_muted()),
                );
            });
        });

        // The choices.
        let mut sui = ui.new_child(egui::UiBuilder::new().max_rect(side.shrink2(vec2(14.0, 12.0))));
        egui::ScrollArea::vertical()
            .id_salt("print_options")
            .auto_shrink([false, false])
            .show(&mut sui, |ui| self.print_options(ui));

        // The preview.
        self.print_preview(ui, view, pages);

        // Buttons.
        let mut action = None;
        let nothing = {
            let o = &self.print.opts;
            !o.melody && !o.piano && o.guitar == GuitarMode::Off
        };
        let mut fui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(foot.shrink2(vec2(20.0, 14.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        fui.spacing_mut().button_padding = vec2(12.0, 6.0);
        fui.add_enabled_ui(!nothing, |ui| {
            if ui
                .button("Save PDF…")
                .on_hover_text("Save these pages as a PDF file")
                .clicked()
            {
                action = Some(PrintAction::SavePdf);
            }
            if ui
                .button("Export MusicXML…")
                .on_hover_text(
                    "The same parts for MuseScore, Dorico, Sibelius and other notation apps",
                )
                .clicked()
            {
                action = Some(PrintAction::MusicXml);
            }
        });
        fui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_enabled_ui(!nothing, |ui| {
                if widgets::primary_button(ui, "Print…")
                    .on_hover_text("Open the pages in your PDF viewer and print from there")
                    .clicked()
                {
                    action = Some(PrintAction::Print);
                }
            });
            if ui.button("Cancel").clicked() {
                action = Some(PrintAction::Cancel);
            }
            if nothing {
                ui.label(
                    RichText::new("Pick at least one part.")
                        .small()
                        .color(warning()),
                );
            }
        });
        let _ = song;
        action
    }

    fn print_options(&mut self, ui: &mut egui::Ui) {
        let title = &mut self.print.title;
        let o = &mut self.print.opts;
        ui.spacing_mut().item_spacing.y = 6.0;
        widgets::caption(ui, "Title");
        ui.add(
            egui::TextEdit::singleline(title)
                .desired_width(f32::INFINITY)
                .hint_text("Untitled song"),
        );
        ui.add_space(10.0);
        widgets::caption(ui, "Parts");
        widgets::card(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::switch(ui, &mut o.melody, "Melody");
            widgets::switch(ui, &mut o.piano, "Piano (treble and bass)");
            ui.add_space(4.0);
            ui.label(RichText::new("Guitar").color(text_muted()));
            widgets::segmented(
                ui,
                &mut o.guitar,
                &[
                    (GuitarMode::Off, "None"),
                    (GuitarMode::Staff, "Staff"),
                    (GuitarMode::Tab, "Tab"),
                    (GuitarMode::StaffAndTab, "Both"),
                ],
            );
        });
        ui.add_space(10.0);
        widgets::caption(ui, "Labels");
        widgets::card(ui, |ui| {
            ui.set_width(ui.available_width());
            widgets::switch(ui, &mut o.symbols, "Chord symbols above");
            widgets::switch(ui, &mut o.numerals, "Roman numerals below");
            widgets::switch(ui, &mut o.details, "Song details").on_hover_text(
                "Author, arranger, subtitle, genre and copyright, from the inspector's Song tab",
            );
        });
        ui.add_space(10.0);
        widgets::caption(ui, "Range");
        widgets::segmented(
            ui,
            &mut o.all_sections,
            &[(true, "Whole song"), (false, "Open section")],
        );
        ui.add_space(10.0);
        widgets::caption(ui, "Paper");
        widgets::segmented(
            ui,
            &mut o.paper,
            &[(Paper::Letter, "US Letter"), (Paper::A4, "A4")],
        );
    }

    /// The page, fitted into `view` on a shadow, with arrows to turn pages.
    fn print_preview(&mut self, ui: &mut egui::Ui, view: Rect, pages: usize) {
        let Some(prev) = self.print.preview.as_mut() else {
            return;
        };
        let page = self.print.page;
        let nav_h = 36.0;
        let area =
            Rect::from_min_max(view.min, egui::pos2(view.max.x, view.max.y - nav_h)).shrink(22.0);
        let Some((pw, ph)) = prev.layout.page_size(page) else {
            ui.painter().text(
                view.center(),
                egui::Align2::CENTER_CENTER,
                "Nothing to print",
                egui::FontId::proportional(14.0),
                text_faint(),
            );
            return;
        };
        let k = (area.width() / pw).min(area.height() / ph);
        let rect = Rect::from_center_size(area.center(), vec2(pw * k, ph * k));
        // Draw at the screen's pixel density, redrawn when the page or its size changes.
        let ppp = ui.ctx().pixels_per_point();
        let px = (rect.width() * ppp).round() as usize;
        let stale = !matches!(&prev.texture, Some((p, w, _)) if *p == page && *w == px);
        if stale && let Some(r) = prev.layout.render(page, px as f32 / pw) {
            let img = egui::ColorImage::from_rgba_premultiplied([r.width, r.height], &r.rgba);
            let tex = ui
                .ctx()
                .load_texture("print_preview", img, egui::TextureOptions::LINEAR);
            prev.texture = Some((page, px, tex));
        }
        let p = ui.painter_at(view);
        p.add(egui::Shape::from(egui::epaint::RectShape::filled(
            rect,
            2,
            egui::Color32::WHITE,
        )));
        p.add(
            egui::Shadow {
                offset: [0, 4],
                blur: 16,
                spread: 0,
                color: egui::Color32::from_black_alpha(140),
            }
            .as_shape(rect, 2),
        );
        if let Some((_, _, tex)) = &prev.texture {
            p.image(
                tex.id(),
                rect,
                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }

        // Page turning.
        let nav = Rect::from_min_max(egui::pos2(view.min.x, view.max.y - nav_h), view.max);
        let mut nui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(nav)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let w = 190.0;
        nui.add_space((nav.width() - w) / 2.0);
        nui.allocate_ui_with_layout(
            vec2(w, nav_h),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                if ui
                    .add_enabled(
                        page > 0,
                        egui::Button::new(RichText::new("‹").size(20.0).color(text()))
                            .min_size(vec2(30.0, 26.0)),
                    )
                    .on_hover_text("Previous page")
                    .clicked()
                {
                    self.print.page -= 1;
                }
                ui.add_sized(
                    [110.0, 20.0],
                    egui::Label::new(
                        RichText::new(format!("Page {} of {}", page + 1, pages.max(1)))
                            .color(text_muted()),
                    ),
                );
                if ui
                    .add_enabled(
                        page + 1 < pages,
                        egui::Button::new(RichText::new("›").size(20.0).color(text()))
                            .min_size(vec2(30.0, 26.0)),
                    )
                    .on_hover_text("Next page")
                    .clicked()
                {
                    self.print.page += 1;
                }
            },
        );
        // Scrolling over the page turns it too.
        let r = ui.interact(rect, ui.scope_id().with("print_page"), Sense::hover());
        if r.hovered() {
            let dy = ui.input(|i| i.smooth_scroll_delta.y);
            if dy < -20.0 && page + 1 < pages {
                self.print.page += 1;
            } else if dy > 20.0 && page > 0 {
                self.print.page -= 1;
            }
        }
    }
}

#[derive(Clone, Copy)]
enum PrintAction {
    Print,
    SavePdf,
    MusicXml,
    Cancel,
}
