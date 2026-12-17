//! App bar, section bar, inspector, palette, outputs, and status line.

use super::icons::{self, Icon};
use super::theme::*;
use super::widgets::{
    self, caption, card, chord_chip, icon_button, icon_button_ex, icon_toggle, pill, segmented,
    switch, vsep, window_button,
};
use super::{NumeralsEditor, PaletteTab};
use egui::{RichText, vec2};
use nice_plug_egui::widgets::ParamSlider;
use numerals_model::{Lane, MAX_TEMPO, METERS, MIN_TEMPO, PlayMode, Song};
use numerals_sequencer::ClockSource;
use numerals_theory::{
    ChordSize, Key, Mode, SecondaryKind, Sus, build, label, palette, parse_progression, symbol,
};
use std::sync::atomic::Ordering;
use std::time::Duration;

impl NumeralsEditor {
    /// The top bar: app mark, file menu, undo, transport, and the panel toggles.
    pub(super) fn app_bar(&mut self, ui: &mut egui::Ui, song: &Song) {
        use super::chrome::{self, WinCmd};
        // In the app, the bar is the title bar: drag it to move the window, double-click to
        // maximize. Widgets added after this take the clicks over it.
        if self.standalone {
            let area = ui.max_rect().expand2(vec2(12.0, 8.0));
            let r = ui.interact(
                area,
                ui.scope_id().with("title_bar"),
                egui::Sense::click_and_drag(),
            );
            if r.double_clicked() {
                self.win_cmds.push(WinCmd::ToggleMaximize);
            }
            self.track_drag(&r, WinCmd::MoveStart);
        }
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if self.standalone {
                ui.add_space(chrome::LEFT_INSET);
            }
            let (rect, _) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::hover());
            icons::logo(ui.painter(), rect);
            ui.add_space(4.0);
            ui.label(RichText::new("Numerals").strong().size(15.0).color(TEXT));
            if let Some(p) = self.file_path.as_ref().and_then(|p| p.file_stem()) {
                ui.label(
                    RichText::new(format!("· {}", p.to_string_lossy()))
                        .color(TEXT_MUTED)
                        .size(13.0),
                );
            }
            ui.add_space(8.0);
            if self.system_menu.is_none() {
                self.app_menus(ui, song);
            }
            let left_end = ui.cursor().min.x;

            // Tempo, key, meter and play mode, centred in the window (but never over the menus).
            let bar = ui.max_rect();
            let w = self.center_width;
            let cx = bar.center().x.max(left_end + 12.0 + w / 2.0);
            let rect =
                egui::Rect::from_center_size(egui::pos2(cx, bar.center().y), vec2(w, bar.height()));
            let inner = ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(rect)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    self.transport(ui, song);
                    vsep(ui);
                    self.section_settings(ui, song);
                    ui.min_rect().width()
                },
            );
            if (inner.inner - self.center_width).abs() > 0.5 {
                self.center_width = inner.inner;
                ui.ctx().request_repaint();
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if self.standalone && chrome::OWN_BUTTONS {
                    if window_button(ui, Icon::WinClose, "Close").clicked() {
                        self.win_cmds.push(WinCmd::Close);
                    }
                    if window_button(ui, Icon::WinMaximize, "Maximize").clicked() {
                        self.win_cmds.push(WinCmd::ToggleMaximize);
                    }
                    if window_button(ui, Icon::WinMinimize, "Minimize").clicked() {
                        self.win_cmds.push(WinCmd::Minimize);
                    }
                    vsep(ui);
                }
                let p = &mut self.prefs;
                icon_toggle(
                    ui,
                    &mut p.inspector,
                    Icon::SidebarRight,
                    "Chord inspector (P)",
                );
                icon_toggle(ui, &mut p.palette, Icon::PanelBottom, "Chord palette");
                icon_toggle(
                    ui,
                    &mut p.outputs,
                    Icon::Outputs,
                    "Outputs: MIDI channels, octaves and preview sound",
                );
                icon_toggle(ui, &mut p.melody, Icon::Grid, "Melody lane");
                icon_toggle(
                    ui,
                    &mut p.midi_in,
                    Icon::Keys,
                    "MIDI input readout and recording",
                );
            });
        });
    }

    fn transport(&mut self, ui: &mut egui::Ui, song: &Song) {
        let linked = song.linked && !self.standalone;
        if !self.standalone {
            let mut l = song.linked;
            if icon_toggle(
                ui,
                &mut l,
                Icon::Link,
                "Linked: follow the host's tempo and transport. Unlinked: use the song tempo and the Play button.",
            )
            .changed()
            {
                self.shared.preview_playing.store(false, Ordering::Relaxed);
                self.edit(|song| song.linked = l);
            }
        }
        if linked {
            let host = self.shared.status.tempo();
            let text = if self.shared.status.source() == ClockSource::Host && host > 0.0 {
                format!("{host:.1} BPM")
            } else {
                "Host tempo".into()
            };
            ui.label(RichText::new(text).monospace().color(TEXT_MUTED))
                .on_hover_text("Following the host. Unlink to use the song tempo.");
        } else {
            let playing = self.shared.preview_playing.load(Ordering::Relaxed);
            let r = icon_button_ex(
                ui,
                if playing { Icon::Stop } else { Icon::Play },
                if playing {
                    "Stop (Space)"
                } else {
                    "Play (Space)"
                },
                playing,
                true,
            );
            if r.clicked() {
                self.shared
                    .preview_playing
                    .store(!playing, Ordering::Relaxed);
            }
            let mut t = song.unlinked_tempo_bpm;
            ui.add(
                egui::DragValue::new(&mut t)
                    .range(MIN_TEMPO..=MAX_TEMPO)
                    .speed(0.5)
                    .suffix(" BPM"),
            )
            .on_hover_text("Song tempo. Drag or type.");
            if t != song.unlinked_tempo_bpm {
                self.edit(|song| song.unlinked_tempo_bpm = t);
            }
        }
    }

    /// Sections as tabs, then the active section's key, meter, length, start and play mode.
    pub(super) fn section_bar(&mut self, ui: &mut egui::Ui, song: &Song) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let active = song.active_section;
            for s in &song.sections {
                if let Some((id, name)) = &mut self.renaming
                    && *id == s.id
                {
                    let edit_id = ui.scope_id().with(("section_name", *id));
                    let r = ui.add(
                        egui::TextEdit::singleline(name)
                            .id(edit_id)
                            .desired_width(90.0),
                    );
                    // Focus the field once, when renaming starts; after that, Enter, Tab or a
                    // click anywhere else saves the name and Escape puts the old one back.
                    if std::mem::take(&mut self.rename_focus) {
                        r.request_focus();
                        // Select the whole name, so typing replaces it.
                        if let Some(mut st) =
                            egui::text_edit::TextEditState::load(ui.ctx(), edit_id)
                        {
                            st.cursor.set_char_range(Some(
                                egui::text::CCursorRange::select_all_str(name),
                            ));
                            st.store(ui.ctx(), edit_id);
                        }
                    }
                    let cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
                    let clicked_off = !r.has_focus()
                        && !r.gained_focus()
                        && ui.input(|i| i.pointer.any_pressed())
                        && !r.hovered();
                    if r.lost_focus() || clicked_off || cancel {
                        let (id, name) = self.renaming.take().unwrap();
                        let name = name.trim().to_string();
                        if !cancel && !name.is_empty() {
                            self.edit(|song| {
                                if let Some(sec) = song.sections.iter_mut().find(|x| x.id == id) {
                                    sec.name = name;
                                }
                            });
                        }
                    }
                    continue;
                }
                let r = pill(ui, s.id == active, &s.name);
                if r.clicked() && s.id != active {
                    let id = s.id;
                    self.shared.store.edit(|song| song.active_section = id);
                    self.cursor = 0;
                    self.selection = None;
                }
                if r.double_clicked() {
                    self.renaming = Some((s.id, s.name.clone()));
                    self.rename_focus = true;
                }
                r.on_hover_text(
                    "Click to open, double-click to rename. Shift+Page Up/Down to switch.",
                );
            }
            if icon_button(ui, Icon::Plus, "Add a section").clicked() {
                self.edit(|song| song.add_section());
                self.cursor = 0;
                self.selection = None;
            }
            if song.sections.len() > 1
                && icon_button(ui, Icon::Minus, "Remove this section").clicked()
            {
                self.edit(|song| song.remove_active_section());
                self.cursor = 0;
                self.selection = None;
            }

            vsep(ui);
            let sec = song.active();
            caption(ui, "Length");
            let mut bars = sec.bars;
            ui.add(
                egui::DragValue::new(&mut bars)
                    .range(1..=numerals_model::song::MAX_BARS)
                    .suffix(" bars"),
            );
            if bars != sec.bars {
                self.edit(|song| {
                    let s = song.active_mut();
                    s.bars = bars;
                    s.sanitize();
                });
            }

            vsep(ui);
            let mut start = sec.host_start;
            if !self.standalone {
                caption(ui, "Starts at");
                ui.add(
                    egui::DragValue::new(&mut start.bar)
                        .range(1..=9999)
                        .prefix("bar "),
                )
                .on_hover_text("Where this section starts on the host timeline");
                ui.add(
                    egui::DragValue::new(&mut start.beat)
                        .range(1..=12)
                        .prefix("beat "),
                );
            }
            if start != sec.host_start {
                self.edit(|song| song.active_mut().host_start = start);
            }
            if self.prefs.midi_in {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.input_controls(ui, song);
                });
            }
        });
    }

    /// The active section's key, meter and play mode, shown in the app bar beside the tempo.
    fn section_settings(&mut self, ui: &mut egui::Ui, song: &Song) {
        let sec = song.active();
        if let Some(key) = super::keypicker::key_picker(ui, sec.key)
            && key != sec.key
        {
            self.edit(|song| song.active_mut().key = key);
        }
        let mut meter = sec.beats_per_bar;
        egui::ComboBox::from_id_salt("meter")
            .width(48.0)
            .selected_text(format!("{meter}/4"))
            .show_ui(ui, |ui| {
                for m in METERS {
                    ui.selectable_value(&mut meter, m, format!("{m}/4"));
                }
            })
            .response
            .on_hover_text("Meter of this section");
        if let Some((n, d)) = self.shared.status.time_sig()
            && !self.standalone
            && d == 4
            && n as u8 != sec.beats_per_bar
            && METERS.contains(&(n as u8))
            && ui.small_button("Match host").clicked()
        {
            meter = n as u8;
        }
        if meter != sec.beats_per_bar {
            self.edit(|song| {
                let s = song.active_mut();
                s.beats_per_bar = meter;
                s.sanitize();
            });
        }
        let mut mode = sec.play_mode;
        widgets::icon_segmented(
            ui,
            &mut mode,
            &[
                (PlayMode::Loop, Icon::Loop, "Loop: the section repeats"),
                (
                    PlayMode::Once,
                    Icon::Once,
                    "Once: the section plays through and stops",
                ),
            ],
        );
        if mode != sec.play_mode {
            self.edit(|song| song.active_mut().play_mode = mode);
        }
    }

    pub(super) fn status_line(&mut self, ui: &mut egui::Ui, song: &Song) {
        ui.horizontal_centered(|ui| {
            let st = &self.shared.status;
            let playing = st.playing.load(Ordering::Relaxed);
            let source = st.source();
            let alive = st.alive.load(Ordering::Relaxed);
            let (dot, state) = match (alive, source, playing) {
                (false, _, _) => (TEXT_FAINT, "Audio not running".to_string()),
                (_, ClockSource::NoTransport, _) if self.standalone => {
                    (TEXT_FAINT, "Stopped · Space to play".to_string())
                }
                (_, ClockSource::NoTransport, _) => {
                    (WARNING, "Host gives no transport".to_string())
                }
                (_, ClockSource::Host, true) => (SUCCESS, "Host playing".to_string()),
                (_, ClockSource::Host, false) => (
                    TEXT_FAINT,
                    "Host stopped · Press play in the host".to_string(),
                ),
                (_, ClockSource::Internal, true) => (SUCCESS, "Playing".to_string()),
                (_, ClockSource::Internal, false) => {
                    (TEXT_FAINT, "Stopped · Space to play".to_string())
                }
            };
            let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), egui::Sense::hover());
            ui.painter().circle_filled(r.center(), 4.0, dot);
            ui.label(RichText::new(state).small().color(TEXT_MUTED));
            if let Some(b) = st.host_beat() {
                let (n, d) = st.time_sig().unwrap_or((4, 4));
                let bar_q = n as f64 * 4.0 / d as f64;
                let beat_q = 4.0 / d as f64;
                let bar = (b / bar_q).floor() as i64 + 1;
                let beat = ((b.rem_euclid(bar_q)) / beat_q).floor() as i64 + 1;
                ui.label(
                    RichText::new(format!("{bar}:{beat}"))
                        .monospace()
                        .color(TEXT_MUTED),
                );
            }
            if !self.standalone {
                ui.label(
                    RichText::new(if song.linked {
                        "· Linked"
                    } else {
                        "· Unlinked"
                    })
                    .small()
                    .color(TEXT_FAINT),
                );
            }
            let (what, ticks, tip) = if self.melody_focused {
                (
                    "notes",
                    self.melody_duration,
                    "Length of the next melody note (H J K L ;)",
                )
            } else {
                (
                    "chords",
                    self.duration,
                    "Length of the next chord you type (H J K L ;)",
                )
            };
            let beats = ticks as f32 / numerals_model::TICKS_PER_QUARTER as f32;
            ui.label(
                RichText::new(format!("· New {what}: {beats} beats"))
                    .small()
                    .color(TEXT_FAINT),
            )
            .on_hover_text(tip);
            if let Some(err) = self.shared.store.load_error() {
                ui.label(
                    RichText::new(format!("· Could not load saved song: {err}"))
                        .small()
                        .color(ui.visuals().error_fg_color),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().slider_width = 110.0;
                // A quiet handle: egui outlines it with the text colour, which glares here.
                let w = &mut ui.visuals_mut().widgets;
                for s in [&mut w.inactive, &mut w.hovered, &mut w.active] {
                    s.fg_stroke = egui::Stroke::new(1.0, with_alpha(PURPLE[2], 90));
                }
                ui.add(
                    egui::Slider::new(&mut self.prefs.zoom, 0.5..=2.5)
                        .show_value(false)
                        .trailing_fill(true),
                )
                .on_hover_text("Zoom the chord staff and melody grid");
                caption(ui, "Zoom");
                ui.add_space(8.0);
                if let Some((msg, at)) = &self.message {
                    if at.elapsed() < Duration::from_secs(6) {
                        ui.label(RichText::new(msg).small().color(PURPLE[1]));
                        ui.ctx().request_repaint_after(Duration::from_millis(500));
                    } else {
                        self.message = None;
                    }
                }
            });
        });
    }

    /// Per-lane output settings: MIDI channel, octave, and preview sound.
    pub(super) fn outputs_panel(&mut self, ui: &mut egui::Ui, song: &Song) {
        let Some(gui) = self.gui.clone() else { return };
        let setter = gui.param_setter();
        ui.horizontal(|ui| {
            for lane in Lane::ALL {
                let cfg = *song.lane(lane);
                let mut out = cfg.midi_out;
                let mut audio = cfg.audio_preview;
                let mut ch = cfg.channel;
                card(ui, |ui| {
                    ui.set_width(250.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(lane.name()).strong().color(TEXT));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add(egui::DragValue::new(&mut ch).range(1..=16).prefix("Ch "))
                                .on_hover_text("MIDI channel for this lane");
                        });
                    });
                    ui.horizontal(|ui| {
                        switch(ui, &mut out, "MIDI out");
                        switch(ui, &mut audio, "Preview sound");
                    });
                    let octave = match lane {
                        Lane::Chords => &self.params.chord_octave,
                        Lane::Bass => &self.params.bass_octave,
                        Lane::Melody => &self.params.melody_octave,
                    };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Octave").small().color(TEXT_MUTED));
                        ui.add(ParamSlider::for_param(octave, &setter).with_width(130.0));
                    });
                    match lane {
                        Lane::Chords => {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Velocity").small().color(TEXT_MUTED));
                                ui.add(
                                    ParamSlider::for_param(&self.params.velocity, &setter)
                                        .with_width(130.0),
                                );
                            });
                        }
                        Lane::Bass => {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Preview vol").small().color(TEXT_MUTED));
                                ui.add(
                                    ParamSlider::for_param(&self.params.preview_volume, &setter)
                                        .with_width(130.0),
                                );
                            });
                        }
                        Lane::Melody => {
                            let mut echo = song.echo_input;
                            if switch(ui, &mut echo, "Echo MIDI input")
                                .on_hover_text(
                                    "Play notes from the MIDI input through this lane, so you hear \
                                     what you play on the melody's channel",
                                )
                                .changed()
                            {
                                self.edit(|song| song.echo_input = echo);
                            }
                        }
                    }
                });
                if out != cfg.midi_out || audio != cfg.audio_preview || ch != cfg.channel {
                    self.edit(|song| {
                        let l = song.lane_mut(lane);
                        l.midi_out = out;
                        l.audio_preview = audio;
                        l.channel = ch;
                    });
                }
            }
        });
    }

    /// The chord inspector: everything about the chord under the cursor.
    pub(super) fn properties(&mut self, ui: &mut egui::Ui, song: &Song) {
        caption(ui, "Chord");
        let sec = song.active();
        let key = sec.key;
        let found = self.target_range(song).and_then(|(a, b)| {
            sec.chords
                .iter()
                .find(|e| e.start_tick < b && e.end_tick() > a)
                .copied()
        });
        let Some(e) = found else {
            empty_state(
                ui,
                "No chord selected",
                "Click a chord, or type 1–7 to add one.",
            );
            return;
        };
        let numerals_model::Content::Chord(c) = e.content else {
            empty_state(ui, "Rest", "Type a number to replace it with a chord.");
            return;
        };

        // The chord as a big tile.
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let text = label(&key, &c).unwrap_or_default();
            chord_chip(ui, &text, "", c.degree, vec2(84.0, 56.0), false);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(symbol(&key, &c).unwrap_or_default())
                        .size(20.0)
                        .strong()
                        .color(TEXT),
                );
                if let Ok(bc) = build(&key, &c) {
                    ui.label(
                        RichText::new(bc.spelled().join("  "))
                            .monospace()
                            .color(TEXT_MUTED),
                    );
                }
                ui.label(
                    RichText::new(format!(
                        "{} · beat {}",
                        key.name(),
                        e.start_tick as f32 / numerals_model::TICKS_PER_QUARTER as f32 + 1.0
                    ))
                    .small()
                    .color(TEXT_FAINT),
                );
            });
        });
        ui.add_space(10.0);

        let mut n = c;
        caption(ui, "Degree");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for d in 1..=7u8 {
                let t = roman_for(&key, d);
                if chord_chip(
                    ui,
                    &t,
                    "",
                    d,
                    vec2(30.0, 28.0),
                    n.degree == d && n.secondary.is_none(),
                )
                .on_hover_text(format!("Degree {d}"))
                .clicked()
                {
                    n.degree = d;
                    n.secondary = None;
                }
            }
        });
        ui.add_space(8.0);

        caption(ui, "Size (E)");
        let sizes: Vec<(ChordSize, &str)> = ChordSize::ALL
            .iter()
            .map(|s| {
                (
                    *s,
                    match s {
                        ChordSize::Triad => "Triad",
                        ChordSize::Seventh => "7",
                        ChordSize::Ninth => "9",
                        ChordSize::Eleventh => "11",
                        ChordSize::Thirteenth => "13",
                    },
                )
            })
            .collect();
        segmented(ui, &mut n.size, &sizes);
        ui.add_space(8.0);

        caption(ui, "Inversion (I)");
        let names = ["Root", "1st", "2nd", "3rd"];
        let inv: Vec<(u8, &str)> = (0..=n.max_inversion())
            .map(|i| (i, names[i as usize]))
            .collect();
        segmented(ui, &mut n.inversion, &inv);
        ui.add_space(8.0);

        caption(ui, "Suspension");
        segmented(
            ui,
            &mut n.sus,
            &[
                (Sus::None, "None"),
                (Sus::Sus2, "sus2"),
                (Sus::Sus4, "sus4"),
            ],
        );
        ui.add_space(8.0);

        caption(ui, "Add and omit");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            toggle_pill(ui, &mut n.adds.nine, "add9");
            toggle_pill(ui, &mut n.adds.eleven, "add11");
            toggle_pill(ui, &mut n.adds.thirteen, "add13");
            toggle_pill(ui, &mut n.omit3, "no3");
            toggle_pill(ui, &mut n.omit5, "no5");
        });
        ui.add_space(8.0);

        caption(ui, "Alterations");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            toggle_pill(ui, &mut n.alterations.flat5, "♭5");
            toggle_pill(ui, &mut n.alterations.sharp5, "♯5");
            toggle_pill(ui, &mut n.alterations.flat9, "♭9");
            toggle_pill(ui, &mut n.alterations.sharp9, "♯9");
            toggle_pill(ui, &mut n.alterations.sharp11, "♯11");
            toggle_pill(ui, &mut n.alterations.flat13, "♭13");
        });
        ui.add_space(8.0);

        caption(ui, "Borrow from");
        let current = n.borrowed_from.map_or("The key", |m| m.name());
        egui::ComboBox::from_id_salt("borrow")
            .width(200.0)
            .selected_text(current)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut n.borrowed_from, None, "The key");
                for m in Mode::ALL {
                    if m != key.mode {
                        ui.selectable_value(&mut n.borrowed_from, Some(m), m.name());
                    }
                }
            });
        ui.add_space(8.0);

        caption(ui, "Secondary");
        ui.horizontal(|ui| {
            let mut kind = n.secondary.map(|s| s.kind);
            let mut target = n.secondary.map_or(5, |s| s.target);
            egui::ComboBox::from_id_salt("sec_kind")
                .width(70.0)
                .selected_text(kind.map_or("None", |k| k.name()))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut kind, None, "None");
                    for k in SecondaryKind::ALL {
                        ui.selectable_value(&mut kind, Some(k), k.name());
                    }
                });
            if kind.is_some() {
                ui.label(RichText::new("of").color(TEXT_MUTED));
                egui::ComboBox::from_id_salt("sec_target")
                    .width(60.0)
                    .selected_text(roman_for(&key, target))
                    .show_ui(ui, |ui| {
                        for d in 2..=7u8 {
                            ui.selectable_value(&mut target, d, roman_for(&key, d));
                        }
                    });
            }
            n.secondary = kind.map(|kind| numerals_theory::Secondary { kind, target });
            if let Some(s) = n.secondary {
                n.degree = (s.target - 1 + s.kind.degree() - 1) % 7 + 1;
            }
        });

        n.inversion = n.inversion.min(n.max_inversion());
        if n != c {
            if build(&key, &n).is_ok() {
                self.modify_chords(move |x| *x = n);
            } else {
                self.say("That combination does not make a chord");
            }
        }
    }

    pub(super) fn palette(&mut self, ui: &mut egui::Ui, song: &Song) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let tabs = [
                (PaletteTab::Chords, "Chords"),
                (PaletteTab::Popular, "Popular"),
                (PaletteTab::Find, "Find (8)"),
                (PaletteTab::Progressions, "Progressions"),
                (PaletteTab::Hooktheory, "Hooktheory"),
            ];
            for (tab, name) in tabs {
                if pill(ui, self.prefs.palette_tab == tab, name).clicked() {
                    self.prefs.palette_tab = tab;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.pad_controls(ui);
                vsep(ui);
                ui.label(
                    RichText::new("Click to insert at the cursor · hover to hear")
                        .small()
                        .color(TEXT_FAINT),
                );
            });
        });
        ui.add_space(8.0);
        let key = song.active().key;
        egui::ScrollArea::vertical()
            .id_salt("palette_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| match self.prefs.palette_tab {
                PaletteTab::Chords => self.chord_row_grid(ui, &key, palette::chord_rows(key.mode)),
                PaletteTab::Popular => self.chord_row_grid(ui, &key, palette::popular_rows(key.mode)),
                PaletteTab::Find => {
                    ui.label(
                        RichText::new(
                            "Type chords relative to the key, such as  I vi IV9 I64 iiadd9 bVI #ivo i7dor V7/ii. Enter inserts.",
                        )
                        .color(TEXT_MUTED),
                    );
                    ui.add_space(4.0);
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.find_text)
                            .hint_text("I V vi IV")
                            .font(egui::TextStyle::Monospace)
                            .margin(egui::Margin::symmetric(10, 6))
                            .desired_width(f32::INFINITY),
                    );
                    if self.find_focus {
                        r.request_focus();
                        self.find_focus = false;
                    }
                    let parsed = parse_progression(&key, &self.find_text);
                    ui.add_space(6.0);
                    match &parsed {
                        Ok(chords) if !chords.is_empty() => {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                for c in chords {
                                    let t = label(&key, c).unwrap_or_default();
                                    let sym = symbol(&key, c).unwrap_or_default();
                                    chord_chip(ui, &t, &sym, c.degree, vec2(60.0, 42.0), false);
                                }
                            });
                        }
                        Ok(_) => {}
                        Err(e) => {
                            ui.colored_label(ui.visuals().error_fg_color, e.to_string());
                        }
                    }
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.add_space(6.0);
                    if (enter || widgets::primary_button(ui, "Insert").clicked())
                        && let Ok(chords) = parsed
                        && !chords.is_empty()
                    {
                        let len = self.duration;
                        self.insert_many(&chords, len);
                        self.find_text.clear();
                        if let Some(id) = self.staff_id {
                            ui.memory_mut(|m| m.request_focus(id));
                        }
                    }
                }
                PaletteTab::Progressions => {
                    let bar = song.active().ticks_per_bar();
                    // Cards in rows that fit the panel width.
                    const CARD_W: f32 = 210.0;
                    let per_row = ((ui.available_width() + 10.0) / (CARD_W + 30.0)).floor().max(1.0) as usize;
                    let all: Vec<_> = palette::progressions(key.mode)
                        .into_iter()
                        .filter_map(|p| parse_progression(&key, p.chords).ok().map(|c| (p.name, c)))
                        .collect();
                    let mut picked = None;
                    for row in all.chunks(per_row) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            for (name, chords) in row {
                                card(ui, |ui| {
                                    ui.set_width(CARD_W);
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(*name).strong().color(TEXT));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if icon_button(ui, Icon::Plus, "Insert, one chord per bar").clicked() {
                                                picked = Some(chords.clone());
                                            }
                                        });
                                    });
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 3.0;
                                        for c in chords {
                                            let t = label(&key, c).unwrap_or_default();
                                            if chord_chip(ui, &t, "", c.degree, vec2(38.0, 26.0), false).clicked() {
                                                picked = Some(chords.clone());
                                            }
                                        }
                                    });
                                });
                            }
                        });
                        ui.add_space(10.0);
                    }
                    if let Some(chords) = picked {
                        self.insert_many(&chords, bar);
                    }
                }
                PaletteTab::Hooktheory => self.hooktheory_tab(ui, song),
            });
    }

    /// Rows of chord chips with a caption per row. Click inserts, hover auditions.
    fn chord_row_grid(&mut self, ui: &mut egui::Ui, key: &Key, rows: Vec<palette::ChordRow>) {
        let mut hovered = None;
        egui::Grid::new("chord_rows")
            .num_columns(2)
            .min_col_width(150.0)
            .spacing([12.0, 10.0])
            .show(ui, |ui| {
                for row in rows {
                    ui.vertical(|ui| {
                        ui.add_space(14.0);
                        caption(ui, row.name);
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                        for c in &row.chords {
                            let text = label(key, c).unwrap_or_default();
                            let sym = symbol(key, c).unwrap_or_default();
                            let r = chord_chip(ui, &text, &sym, c.degree, vec2(66.0, 46.0), false);
                            if let Some(held) = self.on_pad(c) {
                                pad_mark(ui, r.rect, held);
                            }
                            if r.hovered() {
                                hovered = Some((text.clone(), *c));
                            }
                            if r.clicked() {
                                self.insert_at_cursor(numerals_model::Content::Chord(*c));
                            }
                        }
                    });
                    ui.end_row();
                }
            });
        self.preview_on_hover(hovered, key);
    }

    /// Launchkey pads: on or off, whether they follow the palette tab, and the connection.
    fn pad_controls(&mut self, ui: &mut egui::Ui) {
        if self.prefs.pads {
            switch(ui, &mut self.prefs.pads_follow, "Follow tab").on_hover_text(
                "Pads show the palette tab you are on (Chords or Popular). Off: always Chords.",
            );
        }
        let (dot, tip) = match self.launchkey.connected() {
            Some(name) if self.launchkey.active() => (SUCCESS, format!("Pads on {name}")),
            Some(name) => (
                WARNING,
                format!("{name}: switch the pads to the DAW layout to see chords"),
            ),
            None if self.prefs.pads => (TEXT_FAINT, "Looking for a Launchkey MK4…".to_string()),
            None => (
                TEXT_FAINT,
                "Show these chords on a Launchkey MK4's pads".to_string(),
            ),
        };
        let r = toggle_pill(ui, &mut self.prefs.pads, "Pads");
        if self.prefs.pads {
            let c = egui::pos2(r.rect.left() - 6.0, r.rect.center().y);
            ui.painter().circle_filled(c, 3.5, dot);
            ui.add_space(10.0);
        }
        r.on_hover_text(tip);
    }

    fn preview_on_hover(&mut self, hovered: Option<(String, numerals_theory::Chord)>, key: &Key) {
        let name = hovered.as_ref().map(|(s, _)| s.clone());
        if name != self.hovered_palette {
            if let Some((_, c)) = hovered {
                self.audition_chord(key, &c, Some(1.0));
            }
            self.hovered_palette = name;
        }
    }
}

fn roman_for(key: &Key, degree: u8) -> String {
    label(key, &numerals_theory::Chord::diatonic(degree)).unwrap_or_default()
}

fn toggle_pill(ui: &mut egui::Ui, on: &mut bool, text: &str) -> egui::Response {
    let r = pill(ui, *on, text);
    if r.clicked() {
        *on = !*on;
    }
    r
}

fn empty_state(ui: &mut egui::Ui, title: &str, hint: &str) {
    ui.add_space(24.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(title).size(15.0).color(TEXT_MUTED));
        ui.label(RichText::new(hint).small().color(TEXT_FAINT));
    });
}

/// Marks a palette chip that is on a pad: a small pad square in its corner, and a white ring
/// while the pad is held.
fn pad_mark(ui: &egui::Ui, rect: egui::Rect, held: bool) {
    let p = ui.painter();
    let corner = egui::Rect::from_min_size(rect.right_top() + vec2(-11.0, 4.0), vec2(7.0, 7.0));
    p.rect_filled(
        corner,
        1.5,
        egui::Color32::from_white_alpha(if held { 255 } else { 150 }),
    );
    if held {
        p.rect_stroke(
            rect.expand(2.0),
            egui::CornerRadius::same(9),
            egui::Stroke::new(2.0, egui::Color32::WHITE),
            egui::StrokeKind::Outside,
        );
    }
}
