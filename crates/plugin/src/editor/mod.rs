//! The editor window. Keyboard-first: a chord is entered by pressing a number, and everything
//! else is a modifier on that chord. The editor owns edits; playback never depends on it.

mod about;
mod blur;
mod chrome;
mod controllers;
mod defer;
mod device;
mod files;
mod hooktheory;
mod icons;
mod inspector;
mod keyboard;
mod keypicker;
mod keys;
mod melody;
mod menus;
mod pads;
mod panels;
mod print;
mod record;
mod sections;
mod settings;
mod shortcuts_ui;
mod sounds;
mod staff;
mod sysmenu;
pub mod theme;
mod themes;
mod updates;
mod welcome;
mod widgets;

use crate::NumeralsParams;
use crate::host::{EditorState, RepaintNotifier};
use crate::prefs::UiPrefs;
use crate::shared::{AuditionMsg, Shared};
use nice_plug::context::gui::GuiContext;
use nice_plug::editor::dpi::LogicalSize;
#[cfg(not(embedded))]
use nice_plug::prelude::ResizeHint;
#[cfg(not(embedded))]
use nice_plug_egui::{
    EguiEditor, EguiNiceSettings, Frame, KeyCapture, NiceEguiApp, create_egui_editor,
};
use numerals_model::{ChordEvent, Content, History, MelodyNote, Song, edit};
use numerals_theory::{Chord, Key, voice};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use web_time::Instant;

#[cfg_attr(embedded, allow(dead_code))]
const DEFAULT_SIZE: LogicalSize<f32> = LogicalSize::new(1180.0, 800.0);
#[cfg_attr(embedded, allow(dead_code))]
const MIN_SIZE: LogicalSize<f32> = LogicalSize::new(780.0, 500.0);

#[cfg(not(embedded))]
pub fn default_state() -> Arc<EditorState> {
    EditorState::from_size(DEFAULT_SIZE, 1.0)
}

#[cfg(embedded)]
pub fn default_state() -> Arc<EditorState> {
    Arc::default()
}

#[cfg(not(embedded))]
pub fn create(
    state: Arc<EditorState>,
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

/// The app's background colour, for whatever a host draws around the editor.
#[cfg(embedded)]
pub(crate) fn background() -> egui::Color32 {
    theme::bg()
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
    /// The song as last saved to, or opened from, `file_path` (standalone app). The song has
    /// unsaved changes when it differs.
    saved_song: Option<Song>,
    /// Closing with unsaved changes: the Save / Don't save / Cancel prompt is up.
    close_prompt: bool,
    /// Close once the Save dialog that the prompt opened has saved the song.
    close_after_save: bool,
    text_dialog: files::TextDialog,
    settings: Option<settings::SettingsDialog>,
    /// Song version and prefs last autosaved by the standalone app.
    autosaved: (u64, Option<UiPrefs>),
    /// Until then, egui's own repaint requests (menus opening, fades) go to the host window.
    settle_until: Instant,
    /// The linked MIDI controller, the profiles it can use, the chords on its pads, and the
    /// pad held down.
    device: device::Device,
    profiles: Vec<crate::midi_profile::Profile>,
    midi_ui: controllers::MidiUi,
    pad_chords: [Option<Chord>; pads::PADS],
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
    /// The user's own progressions (see [`crate::library`]).
    library: Vec<numerals_model::CustomProgression>,
    /// The new-progression form, while open.
    prog_form: Option<panels::ProgressionForm>,
    message: Option<(String, Instant)>,
    staff_id: Option<egui::Id>,
    staff_focused: bool,
    drag: Option<Drag>,
    mouse_audition: bool,
    hovered_palette: Option<String>,
    /// What the pointer was over last frame, for the keys panel.
    keys_hover: keyboard::Hovered,
    guitar: keyboard::GuitarState,
    sounds: sounds::SoundsUi,
    updates: updates::UpdatesUi,
    print: print::PrintDialog,
    themes_ui: themes::ThemesUi,
    /// The theme the egui style was last built from.
    applied_theme: Option<theme::Theme>,
    /// The inspector's open tab, and whether a Song field has been typed in since it was entered.
    inspector_tab: inspector::Tab,
    info_editing: bool,
    /// The blurred backdrop behind dialogs (a second set of GL objects, sized to the window).
    dialog_blur: blur::Blur,
    /// For popups that are frosted glass, such as the key picker.
    popup_blur: blur::Blur,
    /// How much of the main area's right side the inspector covers, in points.
    // Melody grid.
    melody_id: Option<egui::Id>,
    melody_focused: bool,
    melody_cursor: u32,
    /// Whether the Outputs toggle was on as of last frame, to tell when it is clicked.
    /// The chord and melody cursors as last seen, to keep the two in step.
    cursor_seen: (u32, u32),
    /// The panels shown last frame, to keep drawing while one slides.
    panels_seen: [bool; 4],
    /// The cursor, selection and melody cursor the view last scrolled to.
    follow_seen: (u32, Option<(u32, u32)>, u32),
    melody_sel: Option<MelodyNote>,
    melody_duration: u32,
    /// Step shown in the top row (fractional while scrolling).
    melody_top: f32,
    /// Rows the melody grid shows, set from the height of the main area.
    pub(super) melody_rows: i16,
    /// Height of the main area, as of this frame.
    pub(super) main_h: f32,
    /// Step of the last note entered, so typed degrees land in the nearest octave.
    last_step: i16,
    melody_drag: Option<melody::MelodyDrag>,
    /// The current mouse press on the melody grid was already handled.
    melody_press: bool,
    /// What each key does now, and the preset and edits it was built from.
    keymap: crate::shortcuts::Keymap,
    keymap_src: crate::shortcuts::ShortcutPrefs,
    shortcut_ui: shortcuts_ui::ShortcutUi,
    /// Where the pointer was last while a right-button drag erases melody notes.
    melody_erase: Option<egui::Pos2>,
    /// The "remove this section?" question is showing.
    confirm_remove: bool,
    /// Whether this erase stroke is already one step in the undo history.
    erase_recorded: bool,

    // MIDI input.
    record: record::Record,
    held_bits: u128,
    held_readout: Option<record::Readout>,

    ht: hooktheory::HtState,

    /// The welcome screen, while it is up.
    welcome: Option<welcome::Welcome>,
    /// The start-up welcome screen has been shown (or is switched off).
    welcome_done: bool,
    notes: crate::notes::Notes,
    about: about::About,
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
            saved_song: None,
            close_prompt: false,
            close_after_save: false,
            text_dialog: Default::default(),
            settings: None,
            autosaved: (u64::MAX, None),
            settle_until: Instant::now(),
            device: Default::default(),
            profiles: crate::midi_profile::load_all(&crate::midi_profile::user_dir()),
            midi_ui: Default::default(),
            pad_chords: [None; pads::PADS],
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
            library: Vec::new(),
            prog_form: None,
            message: None,
            staff_id: None,
            staff_focused: false,
            drag: None,
            mouse_audition: false,
            hovered_palette: None,
            keys_hover: keyboard::Hovered::default(),
            guitar: keyboard::GuitarState::default(),
            sounds: sounds::SoundsUi::default(),
            updates: updates::UpdatesUi::default(),
            print: print::PrintDialog::default(),
            themes_ui: themes::ThemesUi::default(),
            applied_theme: None,
            dialog_blur: blur::Blur::default(),
            popup_blur: blur::Blur::default(),
            inspector_tab: Default::default(),
            info_editing: false,
            melody_id: None,
            melody_focused: false,
            melody_cursor: 0,
            cursor_seen: (0, 0),
            panels_seen: [false; 4],
            follow_seen: (0, None, 0),
            melody_sel: None,
            melody_duration: edit::QUARTER,
            melody_top: 10.0,
            melody_rows: melody::MIN_ROWS,
            main_h: 0.0,
            last_step: 4,
            melody_drag: None,
            melody_press: false,
            keymap: Default::default(),
            keymap_src: Default::default(),
            shortcut_ui: Default::default(),
            melody_erase: None,
            confirm_remove: false,
            erase_recorded: false,
            record: record::Record::new(),
            held_bits: 0,
            held_readout: None,
            ht: hooktheory::HtState::default(),
            welcome: None,
            welcome_done: false,
            about: Default::default(),
            notes: Default::default(),
        }
    }

    /// Apply an edit with undo.
    fn edit<R>(&mut self, f: impl FnOnce(&mut Song) -> R) -> R {
        let before = self.shared.store.song();
        let r = self.shared.store.edit(f);
        if self.shared.store.song() != before {
            self.history.record(before, self.cursor);
        }
        r
    }

    fn undo(&mut self) {
        let mut song = self.shared.store.song();
        if let Some(at) = self.history.undo(&mut song, self.cursor) {
            self.shared.store.replace(song);
            self.move_playhead(at);
        }
    }

    fn redo(&mut self) {
        let mut song = self.shared.store.song();
        if let Some(at) = self.history.redo(&mut song, self.cursor) {
            self.shared.store.replace(song);
            self.move_playhead(at);
        }
    }

    /// Put the playhead where an undo or redo says it was, and drop any selection.
    fn move_playhead(&mut self, at: u32) {
        self.cursor = at;
        self.anchor = at;
        self.selection = None;
        self.clamp_cursor();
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

    /// Call after saving, opening or starting a song: it is the one on disk (or a new one).
    fn set_file_path(&mut self, path: Option<PathBuf>) {
        self.file_path = path;
        self.saved_song = Some(self.shared.store.song());
        // A song was opened, saved or started: there is nothing left to welcome to.
        self.welcome = None;
        if self.standalone {
            if let Some(p) = &self.file_path {
                crate::app::add_recent(p);
            }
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

    fn panel_flags(&self) -> [bool; 4] {
        let p = &self.prefs;
        [p.keys, p.melody, p.palette, p.inspector]
    }

    /// The chord staff and the melody grid share one cursor: whichever moved last moves the other.
    fn sync_cursors(&mut self) {
        if self.cursor != self.cursor_seen.0 {
            self.melody_cursor = self.cursor;
        } else if self.melody_cursor != self.cursor_seen.1 {
            self.cursor = self.melody_cursor;
        }
        self.cursor_seen = (self.cursor, self.melody_cursor);
    }

    /// Space plays and stops from anywhere but a text field. It is taken before the widgets
    /// see it, so a focused button is not pressed by it too.
    fn play_key(&mut self, ui: &mut egui::Ui, song: &Song) {
        if song.linked || self.renaming.is_some() || ui.ctx().text_edit_focused() {
            return;
        }
        let pressed = ui.input_mut(|i| {
            let hit = i.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::Key {
                        key: egui::Key::Space,
                        pressed: true,
                        repeat: false,
                        ..
                    }
                )
            });
            i.events.retain(|e| {
                !matches!(
                    e,
                    egui::Event::Key {
                        key: egui::Key::Space,
                        ..
                    }
                ) && !matches!(e, egui::Event::Text(t) if t == " ")
            });
            hit
        });
        if pressed {
            let now = self.shared.preview_playing.load(Ordering::Relaxed);
            self.shared.preview_playing.store(!now, Ordering::Relaxed);
        }
    }

    fn sync_prefs(&mut self, after_frame: bool) {
        if self.prefs.shortcuts != self.keymap_src {
            self.keymap_src = self.prefs.shortcuts.clone();
            self.keymap = crate::shortcuts::Keymap::build(&self.keymap_src);
        }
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
            // The plugin keeps its preferences in the project, and in the settings file for
            // the next new instance.
            if self.autosaved.1.as_ref() != Some(&self.prefs) {
                crate::app::queue_plugin_prefs(&self.prefs);
                self.autosaved.1 = Some(self.prefs.clone());
            }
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

/// What the desktop window passes to each frame; Android has none.
#[cfg(not(embedded))]
type Native = Frame;
#[cfg(embedded)]
type Native = ();

/// The window the system menu and the window frame attach to. Android has no such window, and
/// is built without the `standalone` feature, which makes any value do.
#[cfg(not(embedded))]
macro_rules! native_window {
    ($frame:expr) => {
        $frame.baseview_window()
    };
}
#[cfg(embedded)]
macro_rules! native_window {
    ($frame:expr) => {{
        let _ = &$frame;
        &()
    }};
}

/// Hand the Space key to the host while the song is linked to its transport.
#[cfg(not(embedded))]
fn set_key_capture(frame: &mut Frame, linked: bool) {
    frame.set_key_capture(if linked {
        KeyCapture::IgnoreKeys(vec![nice_plug_egui::Key::Character(" ".into())])
    } else {
        KeyCapture::CaptureAll
    });
}

#[cfg(embedded)]
fn set_key_capture(_frame: &mut (), _linked: bool) {}

#[cfg(not(embedded))]
impl NiceEguiApp for NumeralsEditor {
    fn build(
        &mut self,
        egui_ctx: egui::Context,
        nice_gui_ctx: GuiContext,
        _frame: &mut Frame,
    ) -> Result<(), nice_plug_egui::baseview::HandlerError> {
        self.setup(egui_ctx, nice_gui_ctx);
        Ok(())
    }

    fn editor_closed(&mut self) {
        self.teardown();
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut Frame) {
        self.frame_ui(ui, frame);
    }
}

impl NumeralsEditor {
    /// Tell the editor how to ask for another frame. The desktop window does this in `create`.
    #[cfg(embedded)]
    pub(crate) fn attach(&mut self, repaint: RepaintNotifier) {
        self.repaint = Some(repaint);
    }

    /// A window opened: fonts, theme and the first song.
    pub(crate) fn setup(&mut self, egui_ctx: egui::Context, nice_gui_ctx: GuiContext) {
        egui_ctx.set_fonts(crate::fonts::definitions());
        // A new window has a new GL context.
        self.dialog_blur = blur::Blur::default();
        self.popup_blur = blur::Blur::default();
        theme::set_theme(&self.prefs.theme);
        theme::apply(&egui_ctx);
        self.applied_theme = Some(self.prefs.theme.clone());
        egui_ctx.add_plugin(ScrollInput {
            invert: self.scroll_invert.clone(),
        });
        self.standalone = nice_gui_ctx.plugin_api() == nice_plug::prelude::PluginApi::Standalone;
        // Only changes made from here on are saved, so a song still loading is never overwritten.
        self.autosaved = (self.shared.store.version(), Some(self.shared.prefs.get()));
        if self.standalone && self.file_path.is_none() {
            self.file_path = crate::app::launch().and_then(|l| l.settings.last_file.clone());
        }
        if self.standalone {
            // The restored session has unsaved changes if it differs from the file it came from.
            self.saved_song = self
                .file_path
                .as_ref()
                .and_then(|p| crate::fsio::read_to_string(p).ok())
                .and_then(|t| numerals_model::from_json(&t).ok());
        }
        self.gui = Some(nice_gui_ctx);
        if self.standalone && !self.welcome_done {
            self.welcome_done = true;
            // The file the restored session came from, for settings saved before the list was.
            if let Some(p) = self.file_path.as_ref().filter(|p| p.is_file())
                && crate::app::recent_files().is_empty()
            {
                crate::app::add_recent(p);
            }
            if self.shared.prefs.get().welcome {
                self.open_welcome(true);
            }
        }
        self.library = crate::library::load();
        self.staff_focused = false;
        self.melody_focused = false;
        // Drop input that queued while the window was closed, then start listening.
        while self.shared.input_rx.lock().pop().is_ok() {}
        self.shared
            .input_listen
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }

    /// The window closed: save, and stop listening for MIDI.
    pub(crate) fn teardown(&mut self) {
        self.gui = None;
        self.device.close();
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

    /// One frame of the editor.
    pub(crate) fn frame_ui(&mut self, ui: &mut egui::Ui, frame: &mut Native) {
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
                    native_window!(frame),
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
        // The song is out of sight behind the welcome screen: keys do not edit or play it.
        if self.welcome.is_none() {
            self.play_key(ui, &song);
            self.handle_keys(ui, &song);
        }
        self.pads(&song);
        self.poll_input(&song);
        self.sync_cursors();
        let song = self.shared.store.song();

        // While linked, Space goes to the host so its own play/stop works.
        set_key_capture(frame, song.linked);

        // Hover is reported while drawing and shown on the next frame: draw that frame now.
        let hovered = keyboard::take_hovered(ui.ctx());
        if hovered != self.keys_hover {
            ui.ctx().request_repaint();
        }
        self.keys_hover = hovered;
        self.ht.start(self.prefs.hooktheory_saved);
        self.ht
            .poll(&mut self.message, &mut self.prefs.hooktheory_saved);
        self.sync_prefs(false);
        self.sync_sounds(ui.ctx());
        self.sync_updates(ui.ctx());
        // The palette is per thread, and a host may move the editor to another one.
        theme::set_theme(&self.prefs.theme);
        if self.applied_theme.as_ref() != Some(&self.prefs.theme) {
            theme::apply(ui.ctx());
            self.applied_theme = Some(self.prefs.theme.clone());
        }
        let ctx = ui.ctx().clone();

        let mut bar = egui::Panel::top("app_bar").frame(bar_frame(theme::bg(), 8));
        if self.standalone
            && let Some(h) = chrome::BAR_HEIGHT
        {
            bar = bar.exact_size(h);
        }
        let bar = bar.show(ui, |ui| self.app_bar(ui, &song));
        self.bar_height = bar.response.rect.height();
        egui::Panel::bottom("status")
            .exact_size(32.0)
            .frame(bar_frame(theme::bg(), 0))
            .show(ui, |ui| self.status_line(ui, &song));
        // The hideable panels slide in and out, and their resize lines are a quiet purple.
        let base_style = ui.style().clone();
        let mut split = (*base_style).clone();
        theme::splitter_style(&mut split);
        ui.set_style(split);
        let anim = ctx.global_style().animation_time;
        ctx.global_style_mut(|s| s.animation_time = theme::anim(PANEL_SLIDE));
        let st = || base_style.clone();
        // The slide time is for the panels themselves; what they show (tooltips, menus) fades
        // at the usual speed. Set it back for each panel's contents, and again for the next panel.
        let inside = |ui: &mut egui::Ui| {
            ui.set_style(st());
            ui.ctx().global_style_mut(|s| s.animation_time = anim);
        };
        let slide = |ctx: &egui::Context| {
            ctx.global_style_mut(|s| s.animation_time = theme::anim(PANEL_SLIDE))
        };
        let mut keys = self.prefs.keys;
        egui::Panel::bottom("keys")
            .exact_size(keyboard::PANEL_H)
            .frame(panel_frame().inner_margin(0))
            .show_collapsible(ui, &mut keys, |ui| {
                inside(ui);
                self.keys_panel(ui, &song)
            });
        slide(&ctx);
        let mut palette = self.prefs.palette;
        egui::Panel::bottom("palette")
            .resizable(true)
            .drag_to_open(false)
            .default_size(210.0)
            .min_size(120.0)
            .frame(egui::Frame::new().fill(theme::surface()))
            .show_collapsible(ui, &mut palette, |ui| {
                inside(ui);
                self.palette(ui, &song)
            });
        slide(&ctx);
        ctx.global_style_mut(|s| s.animation_time = anim);
        ui.set_style(base_style);
        // Dragging a resize edge past its minimum closes the panel.
        if !palette {
            self.prefs.palette = false;
        }
        // The inspector floats over the main area's right side, on a blurred backdrop of it.
        let main = ui.available_rect_before_wrap();
        let shown = ctx.animate_bool_with_time(
            egui::Id::unique("inspector_slide"),
            self.prefs.inspector,
            theme::anim(PANEL_SLIDE),
        );
        let max_w = (main.width() * 0.7).max(240.0);
        self.prefs.inspector_width = self.prefs.inspector_width.clamp(240.0, max_w);
        if shown > 0.0 {
            self.inspector_panel(ui, shown, &song);
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::bg())
                    .inner_margin(egui::Margin::symmetric(12, 10)),
            )
            .show(ui, |ui| {
                self.main_h = ui.available_height();
                egui::ScrollArea::vertical()
                    .id_salt("main_scroll")
                    .show(ui, |ui| self.staff(ui, &song));
            });

        self.sync_cursors();
        self.close_stale_welcome();
        self.dialog_backdrop(&ctx);
        if self.standalone {
            self.guard_close(&ctx, &song);
        }
        self.welcome_ui(&ctx);
        self.text_dialog_ui(&ctx, &song);
        self.settings_ui(&ctx);
        self.about_ui(&ctx);
        self.ht_sign_in_ui(&ctx);
        self.print_ui(&ctx, &song);
        self.keep_keys_while_dialog(&ctx);
        if self.standalone {
            self.window_edges(ui);
            let cmds = std::mem::take(&mut self.win_cmds);
            let pointer = ctx.input(|i| i.pointer.latest_pos());
            let ppp = ctx.pixels_per_point();
            self.chrome
                .frame(native_window!(frame), self.bar_height, pointer, ppp, &cmds);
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
        let panels = self.panel_flags();
        if ui.input(|i| !i.events.is_empty()) || panels != self.panels_seen {
            self.panels_seen = panels;
            self.settle_until = Instant::now() + std::time::Duration::from_millis(2000);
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

impl NumeralsEditor {
    /// A key pressed while a dialog is open with nothing focused would be passed back to the
    /// system, which answers with its error sound (Escape closing a dialog, say). Hold focus on
    /// an invisible widget so the window takes those keys itself.
    fn keep_keys_while_dialog(&self, ctx: &egui::Context) {
        if !self.dialog_open() || ctx.memory(|m| m.focused()).is_some() {
            return;
        }
        egui::Area::new(egui::Id::unique("key_sink"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(-4.0, -4.0))
            .interactable(false)
            .show(ctx, |ui| {
                let id = egui::Id::unique("key_sink_widget");
                let r = ui.interact(
                    egui::Rect::from_min_size(ui.cursor().min, egui::Vec2::splat(1.0)),
                    id,
                    egui::Sense::focusable_noninteractive(),
                );
                r.request_focus();
            });
    }

    /// Whether a dialog is open: the welcome screen, Settings, the close prompt, printing or
    /// the text import.
    fn dialog_open(&self) -> bool {
        self.welcome.is_some() || self.dialog_over_welcome()
    }

    /// Whether a dialog other than the welcome screen is open.
    fn dialog_over_welcome(&self) -> bool {
        self.settings.is_some()
            || self.about.open
            || self.close_prompt
            || self.print.open
            || self.text_dialog.open
            || self.ht.sign_in_open
    }

    /// While a dialog is open, the whole window behind it is blurred and dimmed, and takes no
    /// clicks. It is the top layer of the middle order; the dialogs are in the foreground.
    fn dialog_backdrop(&mut self, ctx: &egui::Context) {
        let open = self.dialog_open();
        let t = ctx.animate_bool_with_time(
            egui::Id::unique("dialog_backdrop_fade"),
            open,
            theme::anim(0.15),
        );
        if t <= 0.0 {
            return;
        }
        let screen = ctx.content_rect();
        let id = egui::Id::unique("dialog_backdrop");
        egui::Area::new(id)
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .constrain(false)
            .movable(false)
            .show(ctx, |ui| {
                ui.set_clip_rect(screen);
                let p = ui.painter().clone();
                // The blur cannot fade, so it shows while open and the tint fades over it.
                let works = open && self.dialog_blur.works();
                if works {
                    p.add(self.dialog_blur.shape(screen, 1.0));
                }
                let dim = if works { 120.0 } else { 170.0 };
                p.rect_filled(screen, 0.0, theme::with_alpha(theme::bg(), (dim * t) as u8));
                ui.allocate_rect(screen, egui::Sense::click_and_drag());
            });
        ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, id));
    }

    /// The inspector: a solid panel on the right of the main area, `shown` of the way in.
    fn inspector_panel(&mut self, ui: &mut egui::Ui, shown: f32, song: &Song) {
        let w = self.prefs.inspector_width;
        egui::Panel::right("inspector")
            .resizable(false)
            .exact_size(w * shown)
            .frame(egui::Frame::new().fill(theme::surface()))
            .show(ui, |ui| {
                let ctx = ui.ctx().clone();
                let panel = ui.max_rect();
                ui.set_clip_rect(panel);
                // The contents keep their width as the panel slides, and are cut off by it.
                let rect =
                    egui::Rect::from_min_max(egui::pos2(panel.right() - w, panel.top()), panel.max);
                let p = ui.painter().clone();
                // The edge: drag it to resize.
                let edge =
                    egui::Rect::from_x_y_ranges(panel.left()..=panel.left() + 6.0, panel.y_range());
                let r = ui.interact(edge, ui.scope_id().with("edge"), egui::Sense::drag());
                if r.dragged() {
                    self.prefs.inspector_width -= r.drag_delta().x;
                }
                let hot = r.hovered() || r.dragged();
                if hot {
                    ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
                p.vline(
                    panel.left() + 0.5,
                    panel.y_range(),
                    egui::Stroke::new(
                        if hot { 2.0 } else { 1.0 },
                        if hot {
                            theme::purple(4)
                        } else {
                            theme::border()
                        },
                    ),
                );
                // The tabs run edge to edge along the top, in the palette's style; the content
                // sits below them.
                let list = inspector::tab_list(self.standalone);
                if !list.iter().any(|(t, ..)| *t == self.inspector_tab) {
                    self.inspector_tab = inspector::Tab::Chord;
                }
                let names: Vec<_> = list.iter().map(|(t, n, _)| (*t, *n)).collect();
                let icons: Vec<_> = list.iter().map(|(.., i)| *i).collect();
                let head = ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                    panels::tab_header(ui, &mut self.inspector_tab, &names, "", &icons);
                });
                let inner = egui::Rect::from_min_max(
                    egui::pos2(rect.left() + 12.0, head.response.rect.bottom() + 10.0),
                    rect.max - egui::vec2(12.0, 12.0),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("inspector_scroll")
                        .show(ui, |ui| {
                            ui.set_width(inner.width());
                            match self.inspector_tab {
                                inspector::Tab::Chord => self.properties(ui, song),
                                inspector::Tab::Song => self.song_details(ui, song),
                                inspector::Tab::Outputs => self.outputs_tab(ui, song),
                                inspector::Tab::Mixer => self.mixer_tab(ui, song),
                            }
                        });
                });
            });
    }
}

/// How long a panel takes to slide in or out, in seconds.
pub(super) const PANEL_SLIDE: f32 = 0.4;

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
        .fill(theme::surface())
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
