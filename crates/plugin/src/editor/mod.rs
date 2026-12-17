//! The editor window. Keyboard-first: a chord is entered by pressing a number, and everything
//! else is a modifier on that chord. The editor owns edits; playback never depends on it.

mod chrome;
mod defer;
mod files;
mod hooktheory;
mod icons;
mod keypicker;
mod keys;
mod launchkey;
mod melody;
mod menus;
mod pads;
mod panels;
mod record;
mod settings;
mod staff;
mod sysmenu;
pub mod theme;
mod widgets;

use crate::NumeralsParams;
use crate::prefs::UiPrefs;
use crate::shared::{AuditionMsg, Shared};
use nice_plug::context::gui::GuiContext;
use nice_plug::editor::dpi::LogicalSize;
use nice_plug::prelude::ResizeHint;
use nice_plug_egui::{
    EguiEditor, EguiEditorState, EguiNiceSettings, Frame, KeyCapture, NiceEguiApp, RepaintNotifier,
    create_egui_editor,
};
use numerals_model::{ChordEvent, Content, History, MelodyNote, Song, edit};
use numerals_theory::{Chord, Key, voice};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Instant;

const DEFAULT_SIZE: LogicalSize<f32> = LogicalSize::new(1180.0, 800.0);
const MIN_SIZE: LogicalSize<f32> = LogicalSize::new(780.0, 500.0);

pub fn default_state() -> Arc<EguiEditorState> {
    EguiEditorState::from_size(DEFAULT_SIZE, 1.0)
}

pub fn create(
    state: Arc<EguiEditorState>,
    repaint: RepaintNotifier,
    mut app: NumeralsEditor,
) -> Option<EguiEditor<NumeralsEditor>> {
    app.repaint = Some(repaint.clone());
    let settings = EguiNiceSettings {
        title: "Numerals".into(),
        resize_hint: ResizeHint::resizable().with_min_logical_size(MIN_SIZE),
        ..Default::default()
    };
    create_egui_editor(state, repaint, settings, app)
}

pub use crate::prefs::PaletteTab;
pub use theme::{degree_color, degree_text};

/// A resize in progress on the chord staff.
#[derive(Debug, Clone, Copy)]
struct Drag {
    event_start: u32,
    consume: bool,
}

pub struct NumeralsEditor {
    shared: Arc<Shared>,
    params: Arc<NumeralsParams>,
    gui: Option<GuiContext>,
    /// Asks for a redraw from outside `draw()`. A request made with `ctx.request_repaint()`
    /// during a frame is lost on macOS (baseview pauses the display link once the frame ends).
    repaint: Option<RepaintNotifier>,

    history: History,
    seen_generation: u64,

    /// Insert position in ticks.
    cursor: u32,
    /// Selected tick range, if any.
    selection: Option<(u32, u32)>,
    /// Where a Shift selection started.
    anchor: u32,
    /// Length of the next inserted chord in ticks.
    duration: u32,
    clipboard: Option<(Vec<ChordEvent>, u32)>,

    /// Which panels show, the palette tab, and zoom. Saved with the host project (plugin) or in
    /// the settings file (app).
    prefs: UiPrefs,
    prefs_seen: u64,
    standalone: bool,
    /// The song file last opened or saved here.
    file_path: Option<PathBuf>,
    text_dialog: files::TextDialog,
    settings: Option<settings::SettingsDialog>,
    /// Song version and prefs last autosaved by the standalone app.
    autosaved: (u64, Option<UiPrefs>),
    /// Until then, egui's own repaint requests (menus opening, fades) go to the host window.
    settle_until: Instant,
    /// A Launchkey's pads, the chords on them, and the pad held down.
    launchkey: launchkey::Launchkey,
    pad_chords: [Option<Chord>; launchkey::PADS],
    pad_held: Option<usize>,
    /// The standalone app's window frame, and what the app bar asked of it this frame.
    chrome: chrome::Chrome,
    win_cmds: Vec<chrome::WinCmd>,
    /// The open file dialog's answer, filled in from outside the frame.
    dialogs: Arc<std::sync::Mutex<files::DialogSlot>>,
    bar_height: f32,
    /// The menus in the system menu bar, once tried (standalone app only).
    system_menu: Option<sysmenu::SystemMenu>,
    /// The scroll inversion bits the input hook reads ([`SCROLL_X`], [`SCROLL_Y`]).
    scroll_invert: Arc<AtomicU8>,
    system_menu_tried: bool,
    /// Width of the app bar's centred group, measured on the last frame.
    center_width: f32,
    find_text: String,
    find_focus: bool,
    renaming: Option<(numerals_model::SectionId, String)>,
    /// Focus the rename field on its next frame.
    rename_focus: bool,
    message: Option<(String, Instant)>,
    staff_id: Option<egui::Id>,
    staff_focused: bool,
    drag: Option<Drag>,
    mouse_audition: bool,
    hovered_palette: Option<String>,

    // Melody grid.
    melody_id: Option<egui::Id>,
    melody_focused: bool,
    melody_cursor: u32,
    melody_sel: Option<MelodyNote>,
    melody_duration: u32,
    /// Step shown in the top row (fractional while scrolling).
    melody_top: f32,
    /// Step of the last note entered, so typed degrees land in the nearest octave.
    last_step: i16,
    melody_drag: Option<melody::MelodyDrag>,
    /// The current mouse press on the melody grid was already handled.
    melody_press: bool,

    // MIDI input.
    record: record::Record,
    held_bits: u128,
    held_readout: Option<record::Readout>,

    ht: hooktheory::HtState,
}

impl NumeralsEditor {
    pub fn new(shared: Arc<Shared>, params: Arc<NumeralsParams>) -> Self {
        let seen_generation = shared.store.generation();
        NumeralsEditor {
            shared,
            params,
            gui: None,
            repaint: None,
            history: History::default(),
            seen_generation,
            cursor: 0,
            selection: None,
            anchor: 0,
            duration: edit::WHOLE,
            clipboard: None,
            prefs: UiPrefs::default(),
            prefs_seen: u64::MAX,
            standalone: false,
            file_path: None,
            text_dialog: Default::default(),
            settings: None,
            autosaved: (u64::MAX, None),
            settle_until: Instant::now(),
            launchkey: Default::default(),
            pad_chords: [None; launchkey::PADS],
            pad_held: None,
            chrome: Default::default(),
            win_cmds: Vec::new(),
            dialogs: Default::default(),
            bar_height: 46.0,
            center_width: 420.0,
            system_menu: None,
            scroll_invert: Arc::new(AtomicU8::new(0)),
            system_menu_tried: false,
            find_text: String::new(),
            find_focus: false,
            renaming: None,
            rename_focus: false,
            message: None,
            staff_id: None,
            staff_focused: false,
            drag: None,
            mouse_audition: false,
            hovered_palette: None,
            melody_id: None,
            melody_focused: false,
            melody_cursor: 0,
            melody_sel: None,
            melody_duration: edit::QUARTER,
            melody_top: 10.0,
            last_step: 4,
            melody_drag: None,
            melody_press: false,
            record: record::Record::new(),
            held_bits: 0,
            held_readout: None,
            ht: hooktheory::HtState::default(),
        }
    }

    /// Apply an edit with undo.
    fn edit<R>(&mut self, f: impl FnOnce(&mut Song) -> R) -> R {
        let before = self.shared.store.song();
        let r = self.shared.store.edit(f);
        if self.shared.store.song() != before {
            self.history.record(before);
        }
        r
    }

    fn undo(&mut self) {
        let mut song = self.shared.store.song();
        if self.history.undo(&mut song) {
            self.shared.store.replace(song);
            self.clamp_cursor();
        }
    }

    fn redo(&mut self) {
        let mut song = self.shared.store.song();
        if self.history.redo(&mut song) {
            self.shared.store.replace(song);
            self.clamp_cursor();
        }
    }

    fn clamp_cursor(&mut self) {
        let len = self.shared.store.song().active().len_ticks();
        self.cursor = self.cursor.min(len);
        if let Some((a, b)) = self.selection {
            let (a, b) = (a.min(len), b.min(len));
            self.selection = (a < b).then_some((a, b));
        }
    }

    fn say(&mut self, msg: impl Into<String>) {
        self.message = Some((msg.into(), Instant::now()));
    }

    /// The range edits act on: the selection, or the event under the cursor.
    fn target_range(&self, song: &Song) -> Option<(u32, u32)> {
        if let Some(sel) = self.selection {
            return Some(sel);
        }
        let s = song.active();
        s.event_at(self.cursor)
            .map(|i| (s.chords[i].start_tick, s.chords[i].end_tick()))
    }

    fn audition_chord(&self, key: &Key, chord: &Chord, beats: Option<f64>) {
        if let Ok(v) = voice(key, chord, 0, 0) {
            self.shared.audition(AuditionMsg::Start {
                what: numerals_sequencer::Audition::Chord(v),
                beats,
            });
        }
    }

    fn stop_audition(&self) {
        self.shared.audition(AuditionMsg::Stop);
    }

    /// Insert one item at the cursor with the current duration, audition it, and advance.
    fn insert_at_cursor(&mut self, content: Content) {
        let (at, len) = (self.cursor, self.duration);
        let key = self.shared.store.song().active().key;
        let end = self.edit(|song| {
            let s = song.active_mut();
            edit::insert(s, at, len, content).map(|i| s.chords[i].end_tick())
        });
        if let Some(end) = end {
            if let Content::Chord(c) = content {
                self.audition_chord(&key, &c, Some(1.0));
            }
            self.cursor = end;
            self.selection = None;
            self.anchor = end;
        }
    }

    /// Insert a list of chords, each `len` ticks, at the cursor.
    fn insert_many(&mut self, chords: &[Chord], len: u32) {
        let at = self.cursor;
        let end = self.edit(|song| {
            let s = song.active_mut();
            let mut t = at;
            for c in chords {
                if let Some(i) = edit::insert(s, t, len, Content::Chord(*c)) {
                    t = s.chords[i].end_tick();
                }
            }
            t
        });
        self.cursor = end;
        self.selection = Some((at, end)).filter(|(a, b)| a < b);
        self.anchor = at;
    }

    /// Apply a change to every chord in the target range.
    fn modify_chords(&mut self, f: impl Fn(&mut Chord)) {
        let song = self.shared.store.song();
        let Some((a, b)) = self.target_range(&song) else {
            return;
        };
        let key = song.active().key;
        let mut first: Option<Chord> = None;
        self.edit(|song| {
            for e in song.active_mut().chords.iter_mut() {
                if e.start_tick < b
                    && e.end_tick() > a
                    && let Content::Chord(c) = &mut e.content
                {
                    let mut n = *c;
                    f(&mut n);
                    if numerals_theory::build(&key, &n).is_ok() {
                        *c = n;
                        first.get_or_insert(n);
                    }
                }
            }
        });
        if let Some(c) = first {
            self.audition_chord(&key, &c, Some(1.0));
        }
    }

    fn is_standalone(&self) -> bool {
        self.standalone
    }

    fn set_file_path(&mut self, path: Option<PathBuf>) {
        self.file_path = path;
        if self.standalone {
            let _ = crate::app::save_prefs(&self.prefs, self.file_path.as_deref());
        }
    }

    /// Pick up preferences the host loaded, and publish the editor's own changes.
    /// Resize handles on the right and bottom edges where the window has no frame of its own.
    fn window_edges(&mut self, ui: &mut egui::Ui) {
        use chrome::WinCmd;
        if !chrome::OWN_RESIZE {
            return;
        }
        let screen = ui.ctx().content_rect();
        const W: f32 = 6.0;
        let edges = [
            (
                true,
                true,
                egui::Rect::from_min_max(screen.max - egui::vec2(12.0, 12.0), screen.max),
            ),
            (
                true,
                false,
                egui::Rect::from_min_max(egui::pos2(screen.max.x - W, screen.min.y), screen.max),
            ),
            (
                false,
                true,
                egui::Rect::from_min_max(egui::pos2(screen.min.x, screen.max.y - W), screen.max),
            ),
        ];
        for (right, bottom, rect) in edges {
            let r = ui.interact(
                rect,
                egui::Id::unique(("window_edge", right, bottom)),
                egui::Sense::drag(),
            );
            if r.hovered() || r.dragged() {
                ui.ctx().set_cursor_icon(match (right, bottom) {
                    (true, true) => egui::CursorIcon::ResizeNwSe,
                    (true, false) => egui::CursorIcon::ResizeHorizontal,
                    _ => egui::CursorIcon::ResizeVertical,
                });
            }
            self.track_drag(&r, |at| WinCmd::ResizeStart { at, right, bottom });
        }
    }

    /// Window commands for a drag on `r`: start from where it was pressed, follow it, end it.
    /// A quick drag can start and stop within one frame, so every step checks on its own.
    fn track_drag(&mut self, r: &egui::Response, start: impl Fn(egui::Pos2) -> chrome::WinCmd) {
        use chrome::WinCmd;
        if r.drag_started()
            && let Some(at) = r.ctx.input(|i| i.pointer.press_origin())
        {
            self.win_cmds.push(start(at));
        }
        if r.dragged() || r.drag_started() || r.drag_stopped() {
            self.win_cmds.push(WinCmd::Track);
        }
        if r.drag_stopped() {
            self.win_cmds.push(WinCmd::TrackEnd);
        }
    }

    fn sync_prefs(&mut self, after_frame: bool) {
        let store = &self.shared.prefs;
        if !after_frame {
            if store.version() != self.prefs_seen {
                self.prefs = store.get();
                self.prefs.zoom = self.prefs.zoom.clamp(0.5, 2.5);
                self.prefs_seen = store.version();
            }
        } else if store.get() != self.prefs {
            store.set(self.prefs.clone());
            self.prefs_seen = store.version();
        }
        let bits = if self.prefs.invert_scroll_x {
            SCROLL_X
        } else {
            0
        } | if self.prefs.invert_scroll_y {
            SCROLL_Y
        } else {
            0
        };
        self.scroll_invert.store(bits, Ordering::Relaxed);
    }

    /// The standalone app saves the song and layout when they change.
    fn autosave(&mut self, song: &Song) {
        if !self.standalone {
            return;
        }
        let v = self.shared.store.version();
        if self.autosaved.0 != v {
            crate::app::queue_session(song);
            self.autosaved.0 = v;
        }
        if self.autosaved.1.as_ref() != Some(&self.prefs) {
            crate::app::queue_prefs(&self.prefs, self.file_path.as_deref());
            self.autosaved.1 = Some(self.prefs.clone());
        }
    }

    fn sync_generation(&mut self) {
        let g = self.shared.store.generation();
        if g != self.seen_generation {
            // The host loaded a different song: the old undo stack no longer applies.
            self.seen_generation = g;
            self.history.clear();
            self.cursor = 0;
            self.selection = None;
            self.melody_cursor = 0;
            self.melody_sel = None;
            self.record.take.clear();
        }
    }
}

impl NiceEguiApp for NumeralsEditor {
    fn build(
        &mut self,
        egui_ctx: egui::Context,
        nice_gui_ctx: GuiContext,
        _frame: &mut Frame,
    ) -> Result<(), nice_plug_egui::baseview::HandlerError> {
        egui_ctx.set_fonts(crate::fonts::definitions());
        theme::apply(&egui_ctx);
        egui_ctx.add_plugin(ScrollInput {
            invert: self.scroll_invert.clone(),
        });
        self.standalone = nice_gui_ctx.plugin_api() == nice_plug::prelude::PluginApi::Standalone;
        // Only changes made from here on are saved, so a song still loading is never overwritten.
        self.autosaved = (self.shared.store.version(), Some(self.shared.prefs.get()));
        if self.standalone && self.file_path.is_none() {
            self.file_path = crate::app::launch().and_then(|l| l.settings.last_file.clone());
        }
        self.gui = Some(nice_gui_ctx);
        self.staff_focused = false;
        self.melody_focused = false;
        // Drop input that queued while the window was closed, then start listening.
        while self.shared.input_rx.lock().pop().is_ok() {}
        self.shared
            .input_listen
            .store(true, std::sync::atomic::Ordering::Relaxed);
        Ok(())
    }

    fn editor_closed(&mut self) {
        self.gui = None;
        self.launchkey.close();
        if self.standalone {
            let _ = crate::app::save_session(&self.shared.store.song());
            let _ = crate::app::save_prefs(&self.prefs, self.file_path.as_deref());
        }
        self.shared
            .input_listen
            .store(false, std::sync::atomic::Ordering::Relaxed);
        self.record.armed = false;
        self.commit_take();
        if self.mouse_audition {
            self.stop_audition();
            self.mouse_audition = false;
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut Frame) {
        self.sync_generation();
        self.poll_dialogs();
        let version = self.shared.store.version();
        // Keys first, so the panels below draw the song with this frame's edits applied.
        let song = self.shared.store.song();
        if self.standalone {
            let ctx = ui.ctx().clone();
            // The system menu bar: install once, keep its labels and enabled items current,
            // and run what was chosen from it.
            if !self.system_menu_tried {
                self.system_menu_tried = true;
                let menus = menus::model(&self.menu_state(&song));
                self.system_menu = sysmenu::SystemMenu::install(
                    frame.baseview_window(),
                    &menus,
                    self.repaint.clone(),
                );
            }
            let menus = menus::model(&self.menu_state(&song));
            let chosen = match &mut self.system_menu {
                Some(m) => {
                    m.update(&menus);
                    m.take()
                }
                None => Vec::new(),
            };
            for cmd in chosen {
                self.run_menu(cmd, &ctx, &song);
            }
            self.menu_shortcuts(&ctx, &song);
        }
        self.handle_keys(ui, &song);
        self.pads(&song);
        self.poll_input(&song);
        let song = self.shared.store.song();

        // While linked, Space goes to the host so its own play/stop works.
        frame.set_key_capture(if song.linked {
            KeyCapture::IgnoreKeys(vec![nice_plug_egui::Key::Character(" ".into())])
        } else {
            KeyCapture::CaptureAll
        });

        self.ht.poll(&mut self.message);
        self.sync_prefs(false);
        let ctx = ui.ctx().clone();

        let mut bar = egui::Panel::top("app_bar").frame(bar_frame(theme::BG, 8));
        if self.standalone
            && let Some(h) = chrome::BAR_HEIGHT
        {
            bar = bar.exact_size(h);
        }
        let bar = bar.show(ui, |ui| self.app_bar(ui, &song));
        self.bar_height = bar.response.rect.height();
        egui::Panel::top("section_bar")
            .frame(bar_frame(theme::SURFACE, 6))
            .show(ui, |ui| self.section_bar(ui, &song));
        egui::Panel::bottom("status")
            .exact_size(26.0)
            .frame(bar_frame(theme::BG, 0))
            .show(ui, |ui| self.status_line(ui, &song));
        if self.prefs.outputs {
            egui::Panel::bottom("outputs")
                .frame(panel_frame())
                .show(ui, |ui| self.outputs_panel(ui, &song));
        }
        if self.prefs.palette {
            egui::Panel::bottom("palette")
                .resizable(true)
                .default_size(210.0)
                .min_size(120.0)
                .frame(panel_frame())
                .show(ui, |ui| self.palette(ui, &song));
        }
        if self.prefs.inspector {
            egui::Panel::right("inspector")
                .resizable(true)
                .default_size(290.0)
                .min_size(240.0)
                .frame(panel_frame())
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("inspector_scroll")
                        .show(ui, |ui| self.properties(ui, &song));
                });
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::BG)
                    .inner_margin(egui::Margin::symmetric(12, 10)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("main_scroll")
                    .show(ui, |ui| self.staff(ui, &song));
            });

        self.text_dialog_ui(&ctx, &song);
        self.settings_ui(&ctx);
        if self.standalone {
            self.window_edges(ui);
            let cmds = std::mem::take(&mut self.win_cmds);
            let pointer = ctx.input(|i| i.pointer.latest_pos());
            let ppp = ctx.pixels_per_point();
            self.chrome.frame(
                frame.baseview_window(),
                self.bar_height,
                pointer,
                ppp,
                &cmds,
            );
            if self.chrome.tracking() {
                ctx.request_repaint();
            }
        }
        self.sync_prefs(true);
        self.autosave(&self.shared.store.song());

        // Panels drew from `song`, taken before they ran. If one of them edited it (a click, an
        // import), draw again so the edit shows now rather than on the next mouse move.
        // A menu or window opened by input needs more frames to appear and fade in. Those requests
        // are lost on macOS too, so pass them on for a moment after each input event.
        if ui.input(|i| !i.events.is_empty()) {
            self.settle_until = Instant::now() + std::time::Duration::from_millis(500);
        }
        let settling = Instant::now() < self.settle_until && ui.ctx().has_requested_repaint();
        if (self.shared.store.version() != version || settling)
            && let Some(repaint) = &self.repaint
        {
            repaint.request_repaint();
        }

        if self
            .shared
            .status
            .playing
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(30));
        }
    }
}

/// A bar with a bottom or top border line.
/// Panel frames have no stroke of their own: a stroked rectangle would also draw along the window
/// edge. egui's separator lines divide the panels.
fn bar_frame(fill: egui::Color32, y: i8) -> egui::Frame {
    egui::Frame::new()
        .fill(fill)
        .inner_margin(egui::Margin::symmetric(10, y))
}

fn panel_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(theme::SURFACE)
        .inner_margin(egui::Margin::same(12))
}

/// Scroll direction fixes, applied before egui reads the input.
///
/// - egui-baseview flips horizontal scrolling on macOS to work around a winit bug that baseview
///   does not have, which turns sideways trackpad scrolling backwards; this flips it back.
/// - The Interface settings can invert either direction ([`SCROLL_X`], [`SCROLL_Y`] bits).
struct ScrollInput {
    invert: Arc<AtomicU8>,
}

const SCROLL_X: u8 = 1;
const SCROLL_Y: u8 = 2;

impl egui::Plugin for ScrollInput {
    fn debug_name(&self) -> &'static str {
        "numerals_scroll_input"
    }

    fn input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        let invert = self.invert.load(Ordering::Relaxed);
        let fx = if cfg!(target_os = "macos") { -1.0 } else { 1.0 }
            * if invert & SCROLL_X != 0 { -1.0 } else { 1.0 };
        let fy = if invert & SCROLL_Y != 0 { -1.0 } else { 1.0 };
        for e in &mut input.events {
            if let egui::Event::MouseWheel { delta, .. } = e {
                delta.x *= fx;
                delta.y *= fy;
            }
        }
    }
}
