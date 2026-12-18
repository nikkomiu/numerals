//! Sound packs in the editor: the Sounds pane in Settings (download, choose, remove) and the
//! instrument picker in each lane's output row.

use super::NumeralsEditor;
use super::theme::*;
use super::widgets;
use crate::packs::{self, Download, GM_FAMILIES, GM_NAMES, PackInfo, PackLoader, PackState};
use egui::RichText;
use numerals_model::{Lane, Sound};
use std::sync::Arc;
use std::time::Duration;
use web_time::Instant;

/// The editor's sound-pack state.
#[derive(Default)]
pub struct SoundsUi {
    pub loader: PackLoader,
    list: Vec<PackInfo>,
    listed_at: Option<Instant>,
    downloads: Vec<Downloading>,
    /// Why a pack's last download failed, shown on its card.
    failed: Vec<(&'static str, String)>,
    note: Option<String>,
    /// The browser's stored packs as last listed, and a file being added to them.
    #[cfg(target_arch = "wasm32")]
    seen: u64,
    #[cfg(target_arch = "wasm32")]
    added: Arc<parking_lot::Mutex<Option<packs::web::Added>>>,
}

/// A download in progress, and when it started (for its speed).
struct Downloading {
    pack: &'static packs::KnownPack,
    job: Arc<Download>,
    started: Instant,
}

impl SoundsUi {
    fn refresh(&mut self) {
        self.list = packs::list();
        self.listed_at = Some(Instant::now());
    }

    fn installed(&self, id: &str) -> bool {
        self.list.iter().any(|p| p.id == id && p.installed)
    }
}

impl NumeralsEditor {
    /// Keep the loaded pack in step with the preference, and finish downloads.
    pub(super) fn sync_sounds(&mut self, ctx: &egui::Context) {
        let s = &mut self.sounds;
        #[cfg(target_arch = "wasm32")]
        {
            let wake = ctx.clone();
            packs::web::open(move || wake.request_repaint());
            let added = s.added.lock().take();
            match added {
                Some(Ok(id)) => {
                    s.note = Some(if packs::web::unsaved(&id) {
                        "Added until you close the page: the browser couldn't store it.".into()
                    } else {
                        "Added.".into()
                    });
                    // Load it again even if a pack of the same name was in use.
                    if self.prefs.sound_pack.as_deref() == Some(id.as_str()) {
                        s.loader.sync(&self.shared, None);
                    }
                    self.prefs.sound_pack = Some(id);
                }
                Some(Err(e)) => s.note = Some(e),
                None => {}
            }
            if s.seen != packs::web::version() {
                s.seen = packs::web::version();
                s.refresh();
            }
        }
        if s.listed_at
            .is_none_or(|t| t.elapsed() > Duration::from_secs(5))
        {
            s.refresh();
        }
        let mut finished = Vec::new();
        s.downloads.retain(|d| match d.job.result.lock().take() {
            Some(r) => {
                finished.push((d.pack, r));
                false
            }
            None => true,
        });
        for (k, r) in finished {
            s.failed.retain(|(id, _)| *id != k.id);
            match r {
                Ok(()) => {
                    s.note = Some(format!("{} is installed.", k.name));
                    if self.prefs.sound_pack.is_none() {
                        self.prefs.sound_pack = Some(k.id.to_string());
                    }
                }
                Err(e) if e.contains("ancel") => {
                    s.note = Some(format!("{}: download cancelled.", k.name))
                }
                Err(e) => s.failed.push((k.id, e)),
            }
            s.refresh();
        }
        if !s.downloads.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        let want = self.prefs.sound_pack.clone().filter(|id| s.installed(id));
        s.loader.sync(&self.shared, want.as_deref());
        if matches!(&*s.loader.state.lock(), PackState::Loading(_)) {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }

    /// The instrument picker in a lane's output row. Returns the new sound when one is picked.
    pub(super) fn instrument_cell(
        &mut self,
        ui: &mut egui::Ui,
        lane: Lane,
        current: Sound,
        w: f32,
    ) -> Option<Sound> {
        let presets = self.sounds.loader.presets();
        let name = sound_name(current, presets.as_deref());
        let loaded = presets.is_some();
        let text = if loaded || current == Sound::Builtin {
            name.clone()
        } else {
            format!("{name} (no pack)")
        };
        let r = ui
            .add_sized(
                [w, 22.0],
                egui::Button::new(RichText::new(text).size(12.0).color(if loaded {
                    super::theme::text()
                } else {
                    text_muted()
                }))
                .truncate(),
            )
            .on_hover_text(if loaded {
                format!("{name}: the {} lane's instrument", lane.name().to_lowercase())
            } else {
                "The instrument this lane plays with a sound pack. Install one in Settings \u{2192} Sounds; until then it uses the built-in synth.".to_string()
            });
        let mut picked = None;
        egui::Popup::menu(&r)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_min_width(220.0);
                if ui
                    .selectable_label(current == Sound::Builtin, "Built-in synth")
                    .clicked()
                {
                    picked = Some(Sound::Builtin);
                    ui.close();
                }
                ui.separator();
                for (f, family) in GM_FAMILIES.iter().enumerate() {
                    ui.menu_button(*family, |ui| {
                        for program in (f * 8)..(f * 8 + 8) {
                            let s = Sound::Program {
                                bank: 0,
                                program: program as u8,
                            };
                            let label = sound_name(s, presets.as_deref());
                            if ui.selectable_label(current == s, label).clicked() {
                                picked = Some(s);
                                ui.close();
                            }
                        }
                    });
                }
                let extra: Vec<packs::Preset> = presets
                    .as_deref()
                    .map(|p| {
                        p.iter()
                            .filter(|p| p.bank != 0 && p.bank != 128)
                            .cloned()
                            .collect()
                    })
                    .unwrap_or_default();
                if !extra.is_empty() {
                    ui.menu_button("Other banks", |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(360.0)
                            .show(ui, |ui| {
                                for p in extra {
                                    let s = Sound::Program {
                                        bank: p.bank,
                                        program: p.program,
                                    };
                                    if ui
                                        .selectable_label(
                                            current == s,
                                            format!("{} ({}:{})", p.name, p.bank, p.program),
                                        )
                                        .clicked()
                                    {
                                        picked = Some(s);
                                        ui.close();
                                    }
                                }
                            });
                    });
                }
            });
        picked
    }
}

/// A sound's name: the pack's preset name if it has one, else the General MIDI name.
pub fn sound_name(s: Sound, presets: Option<&Vec<packs::Preset>>) -> String {
    match s {
        Sound::Builtin => "Built-in synth".into(),
        Sound::Program { bank, program } => presets
            .and_then(|ps| ps.iter().find(|p| p.bank == bank && p.program == program))
            .map(|p| p.name.clone())
            .or_else(|| (bank == 0).then(|| GM_NAMES[program as usize & 127].to_string()))
            .unwrap_or_else(|| format!("Program {bank}:{program}")),
    }
}

/// The Sounds pane in Settings.
pub(super) fn sounds_pane(ui: &mut egui::Ui, prefs: &mut crate::prefs::UiPrefs, s: &mut SoundsUi) {
    egui::ScrollArea::vertical()
        .id_salt("sounds_pane")
        .max_height(ui.available_height())
        .auto_shrink([false, true])
        .show(ui, |ui| {
            widgets::caption(ui, "Sound pack");
            ui.add_space(2.0);
            let installed: Vec<PackInfo> = s.list.iter().filter(|p| p.installed).cloned().collect();
            let current = prefs
                .sound_pack
                .as_ref()
                .and_then(|id| installed.iter().find(|p| &p.id == id))
                .map_or("None: built-in synth".to_string(), |p| p.name.clone());
            egui::ComboBox::from_id_salt("sound_pack")
                .width(240.0)
                .selected_text(current)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut prefs.sound_pack, None, "None: built-in synth");
                    for p in &installed {
                        ui.selectable_value(&mut prefs.sound_pack, Some(p.id.clone()), &p.name);
                    }
                });
            let status = match &*s.loader.state.lock() {
                PackState::Off => "Every lane uses the built-in synth.".to_string(),
                PackState::Loading(_) => "Loading\u{2026}".to_string(),
                PackState::Ready { presets, .. } => format!(
                    "Loaded: {} instruments. Pick each lane's instrument in the Outputs panel.",
                    presets.len()
                ),
                PackState::Failed(_, e) => format!("Couldn't load it: {e}"),
            };
            ui.label(RichText::new(status).small().color(text_muted()));
            ui.add_space(14.0);

            widgets::caption(ui, "Free packs");
            ui.add_space(2.0);
            let mut remove: Option<String> = None;
            for p in s.list.clone() {
                let Some(k) = p.known else { continue };
                if let Some(a) = pack_card(ui, s, k, p.installed) {
                    match a {
                        CardAction::Download => {
                            s.failed.retain(|(id, _)| *id != k.id);
                            s.downloads.push(Downloading {
                                pack: k,
                                job: packs::download(k),
                                started: Instant::now(),
                            });
                        }
                        CardAction::Remove => remove = Some(p.id.clone()),
                    }
                }
                ui.add_space(8.0);
            }
            let others: Vec<&PackInfo> = s.list.iter().filter(|p| p.known.is_none()).collect();
            if !others.is_empty() {
                ui.add_space(8.0);
                widgets::caption(ui, "Your packs");
                for p in others {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&p.name).color(text()));
                        // Elsewhere they are the user's own files, in a folder they manage.
                        if cfg!(target_arch = "wasm32") && ui.small_button("Remove").clicked() {
                            remove = Some(p.id.clone());
                        }
                    });
                }
            }
            #[cfg(target_arch = "wasm32")]
            {
                ui.add_space(8.0);
                if ui.button("Open .sf2 file\u{2026}").clicked() {
                    let added = s.added.clone();
                    let wake = ui.ctx().clone();
                    packs::web::add_file(move |r| {
                        *added.lock() = Some(r);
                        wake.request_repaint();
                    });
                }
            }
            if let Some(id) = remove {
                if prefs.sound_pack.as_deref() == Some(id.as_str()) {
                    prefs.sound_pack = None;
                }
                s.note = Some(match packs::remove(&id) {
                    Ok(()) => "Removed.".into(),
                    Err(e) => format!("Couldn't remove it: {e}"),
                });
                s.refresh();
            }
            if let Some(n) = &s.note {
                ui.add_space(6.0);
                ui.label(RichText::new(n).small().color(text_muted()));
            }
            ui.add_space(10.0);
            let where_kept = if cfg!(target_arch = "wasm32") {
                "Packs are kept in this browser. A file you open stays on your device: it is not \
                 uploaded."
                    .to_string()
            } else {
                format!(
                    "Packs live in {}. Put any General MIDI .sf2 file there to use it.",
                    packs::packs_dir().display()
                )
            };
            ui.label(RichText::new(where_kept).small().color(text_faint()));
        });
}

enum CardAction {
    Download,
    Remove,
}

fn mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_000_000.0)
}

/// One free pack: name and action, what it is, then its size and licence or, while it
/// downloads, a progress bar with the amount, speed and time left.
fn pack_card(
    ui: &mut egui::Ui,
    s: &SoundsUi,
    k: &'static packs::KnownPack,
    installed: bool,
) -> Option<CardAction> {
    let mut action = None;
    let busy = s.downloads.iter().find(|d| d.pack.id == k.id);
    let failed = s.failed.iter().find(|(id, _)| *id == k.id).map(|(_, e)| e);
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new(k.name).color(text()).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(d) = busy {
                    if ui.button("Cancel").clicked() {
                        d.job
                            .cancel
                            .store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                } else if installed {
                    if ui
                        .button("Remove")
                        .on_hover_text("Delete the pack's file")
                        .clicked()
                    {
                        action = Some(CardAction::Remove);
                    }
                    ui.label(RichText::new("\u{2713} Installed").small().color(success()));
                } else {
                    let label = if failed.is_some() {
                        "Try again"
                    } else {
                        "Download"
                    };
                    if widgets::primary_button(ui, label)
                        .on_hover_text(format!("Download {} from {}", mb(k.size), k.url))
                        .clicked()
                    {
                        action = Some(CardAction::Download);
                    }
                }
            });
        });
        ui.label(RichText::new(k.about).small().color(text_muted()));
        ui.add_space(2.0);
        if let Some(d) = busy {
            let done = d.job.done.load(std::sync::atomic::Ordering::Relaxed);
            let total = d
                .job
                .total
                .load(std::sync::atomic::Ordering::Relaxed)
                .max(1);
            progress(ui, d.job.fraction());
            let secs = d.started.elapsed().as_secs_f64();
            let text = if done >= total {
                "Checking the file\u{2026}".to_string()
            } else if done == 0 {
                format!("Connecting\u{2026} {}", mb(total))
            } else if secs < 1.0 {
                format!("{} of {}", mb(done), mb(total))
            } else {
                let rate = done as f64 / secs;
                let left = ((total - done) as f64 / rate).ceil() as u64;
                let left = if left >= 60 {
                    format!("about {} min left", left.div_ceil(60))
                } else {
                    format!("about {left} s left")
                };
                format!(
                    "{} of {} \u{b7} {}/s \u{b7} {left}",
                    mb(done),
                    mb(total),
                    mb(rate as u64)
                )
            };
            ui.label(RichText::new(text).small().color(text_faint()));
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(
                    RichText::new(format!("{} \u{b7} {} \u{b7}", mb(k.size), k.licence))
                        .small()
                        .color(text_faint()),
                );
                ui.hyperlink_to(RichText::new("About").small(), k.homepage);
            });
        }
        if let Some(e) = failed {
            ui.label(
                RichText::new(format!("The download failed: {e}"))
                    .small()
                    .color(danger_bright()),
            );
        }
    });
    action
}

/// A slim progress bar across the card.
fn progress(ui: &mut egui::Ui, fraction: f32) {
    let (r, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 6.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 3.0, surface_3());
    let f = fraction.clamp(0.0, 1.0);
    if f > 0.0 {
        let fill = egui::Rect::from_min_max(
            r.min,
            egui::pos2(r.min.x + (r.width() * f).max(6.0), r.max.y),
        );
        p.rect_filled(fill, 3.0, primary());
    }
}
