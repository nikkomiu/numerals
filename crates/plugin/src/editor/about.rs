//! The About dialog: the icon, what Numerals is, which build this is, its license and links.

use super::NumeralsEditor;
use super::theme::*;
use super::widgets;
use crate::update::CURRENT;
use egui::{Align2, RichText, vec2};

const WIDTH: f32 = 440.0;
/// Room at each side of the text.
const PAD: i8 = 32;
const ICON_SIZE: f32 = 96.0;

const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
const DOCS: &str = "https://numerals.miu.guru/";
const CREDITS: &str = "https://numerals.miu.guru/reference/credits";

/// The app icon. In a checkout without Git LFS this is a pointer file, and no icon is shown.
const ICON: &[u8] = include_bytes!("../../../../packaging/icons/png/numerals-256.png");

#[derive(Default)]
pub struct About {
    pub open: bool,
    /// The decoded icon, once the dialog has been shown; `None` inside if it could not be read.
    icon: Option<Option<egui::TextureHandle>>,
}

fn decode(bytes: &[u8]) -> Option<egui::ColorImage> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let size = [info.width as usize, info.height as usize];
    let data = &buf[..info.buffer_size()];
    match info.color_type {
        png::ColorType::Rgba => Some(egui::ColorImage::from_rgba_unmultiplied(size, data)),
        png::ColorType::Rgb => Some(egui::ColorImage::from_rgb(size, data)),
        _ => None,
    }
}

impl NumeralsEditor {
    pub(super) fn about_ui(&mut self, ctx: &egui::Context) {
        if !self.about.open {
            return;
        }
        let icon = self
            .about
            .icon
            .get_or_insert_with(|| {
                decode(ICON)
                    .map(|image| ctx.load_texture("app_icon", image, egui::TextureOptions::LINEAR))
            })
            .clone();
        let mut open =
            egui::Popup::is_any_open(ctx) || !ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let width = WIDTH.min(ctx.content_rect().width() - 40.0);
        egui::Window::new("About")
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
                ui.set_width(width);
                super::settings::header(ui, "About Numerals", &mut open);
                // As tall as its contents, and scrolling only when the window is shorter. The
                // minimum keeps the dialog's default height from cutting it off.
                let height = ctx.content_rect().height() - 90.0;
                egui::ScrollArea::vertical()
                    .max_height(height)
                    .min_scrolled_height(height)
                    .show(ui, |ui| {
                        egui::Frame::new()
                            .inner_margin(egui::Margin::symmetric(PAD, 0))
                            .show(ui, |ui| body(ui, icon.as_ref()));
                    });
            });
        self.about.open = open;
    }
}

fn body(ui: &mut egui::Ui, icon: Option<&egui::TextureHandle>) {
    ui.vertical_centered(|ui| {
        ui.add_space(14.0);
        if let Some(icon) = icon {
            ui.add(egui::Image::new((icon.id(), vec2(ICON_SIZE, ICON_SIZE))));
            ui.add_space(8.0);
        }
        ui.label(RichText::new("Numerals").size(22.0).strong().color(text()));
        ui.label(
            RichText::new("Build chord progressions by scale degree and play them as MIDI.")
                .color(text_muted()),
        );
        ui.add_space(8.0);
        ui.label(RichText::new(format!("Version {CURRENT}")).color(text_muted()));
        if widgets::ghost_button(ui, RichText::new("Copy version").small()).clicked() {
            ui.ctx().copy_text(CURRENT.to_owned());
        }
        ui.add_space(8.0);
        ui.label(
            RichText::new("Copyright \u{a9} the Numerals contributors")
                .small()
                .color(text_faint()),
        );
        ui.label(
            RichText::new(concat!(
                "Free software under ",
                env!("CARGO_PKG_LICENSE"),
                ", with no warranty."
            ))
            .small()
            .color(text_faint()),
        );
        ui.add_space(10.0);
        ui.hyperlink_to("Documentation", DOCS);
        ui.hyperlink_to("Source code", REPOSITORY);
        ui.hyperlink_to("License", format!("{REPOSITORY}/blob/main/LICENSE"));
        ui.hyperlink_to("Credits", CREDITS);
        ui.add_space(14.0);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_decodes() {
        // Skipped where Git LFS has not fetched the image (some CI jobs).
        if ICON.starts_with(b"\x89PNG") {
            assert_eq!(decode(ICON).map(|i| i.size), Some([256, 256]));
        }
    }
}
