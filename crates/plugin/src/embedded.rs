//! The Android app's way in. It has no plugin host and no baseview window, so the app crate
//! draws the editor itself and runs the audio engine from its own audio callback.

use crate::Numerals;
use crate::editor::NumeralsEditor;
use crate::host::{EditorState, RepaintNotifier};
use nice_plug::context::gui::{GuiContext, GuiContextInner};
use nice_plug::prelude::{ParamPtr, Params, PluginApi, PluginState};
use numerals_sequencer::HostTransport;
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// The audio half: the sequencer and the preview sounds. Lives on the audio thread.
pub struct Engine {
    numerals: Numerals,
    scratch: Vec<f32>,
    midi: Option<Box<dyn Midi>>,
}

/// The app's MIDI ports, for one that has them. Both calls come from the audio thread, so
/// neither may block or allocate.
pub trait Midi: Send {
    /// The next note played on a keyboard since the last block: on, key, velocity (0 to 1).
    fn input(&mut self) -> Option<(bool, u8, f32)>;
    /// A note message for other instruments and apps.
    fn output(&mut self, message: [u8; 3]);
}

/// The screen half: the editor, drawn by the app's egui integration.
pub struct Screen {
    editor: NumeralsEditor,
    state: Arc<EditorState>,
    repaint: RepaintNotifier,
    shared: Arc<crate::shared::Shared>,
    ready: bool,
}

/// Build both halves. The bridge (see [`crate::host::bridge`]) must be installed first, as the
/// settings and the saved session are read from the app's folder here.
pub fn create() -> (Engine, Screen) {
    let mut numerals = Numerals::default();
    numerals.shared.standalone.store(true, Ordering::Release);
    crate::app::restore_session(&numerals.shared);
    let editor = numerals
        .editor
        .take()
        .expect("a new Numerals has its editor");
    let screen = Screen {
        editor,
        state: numerals.editor_state.clone(),
        repaint: numerals.repaint.clone(),
        shared: numerals.shared.clone(),
        ready: false,
    };
    let engine = Engine {
        numerals,
        scratch: Vec::new(),
        midi: None,
    };
    (engine, screen)
}

impl Engine {
    /// Call before the first block, and again if the rate changes.
    pub fn prepare(&mut self, sample_rate: f32, max_block: u32) {
        self.numerals.prepare(sample_rate, max_block);
        // A plugin host sets every smoothed parameter to its value before the first block. Here
        // there is no host, and a smoother that was never set reads 0.0, which would silence the
        // preview volume and the lane levels (they multiply every voice).
        for (_, param, _) in self.numerals.params.param_map() {
            // SAFETY: the pointer comes from the parameters this engine owns.
            unsafe { param._internal_update_smoother(sample_rate, true) };
        }
        self.scratch.resize(max_block as usize * 2, 0.0);
    }

    /// Play notes from, and to, these ports.
    pub fn set_midi(&mut self, midi: Box<dyn Midi>) {
        self.midi = Some(midi);
    }

    /// Fill `out` (interleaved stereo) with the next block of the preview sounds.
    pub fn render(&mut self, out: &mut [f32]) {
        let frames = out.len() / 2;
        if self.scratch.len() < frames * 2 {
            self.scratch.resize(frames * 2, 0.0);
        }
        let (left, right) = self.scratch[..frames * 2].split_at_mut(frames);
        let midi = &mut self.midi;
        if let Some(m) = midi {
            while let Some((on, key, velocity)) = m.input() {
                self.numerals.note_input(0, on, key, velocity);
            }
        }
        self.numerals.run_block(
            &mut [left, right],
            frames as u32,
            HostTransport::default(),
            &mut |e| {
                if let Some(m) = midi {
                    let status = if e.on { 0x90 } else { 0x80 };
                    let velocity = (e.velocity * 127.0).round().clamp(0.0, 127.0) as u8;
                    // A note-on with velocity 0 would read as a note-off.
                    let velocity = if e.on { velocity.max(1) } else { velocity };
                    m.output([status | (e.channel & 0x0F), e.key & 0x7F, velocity]);
                }
            },
        );
        for i in 0..frames {
            out[i * 2] = self.scratch[i];
            out[i * 2 + 1] = self.scratch[frames + i];
        }
    }
}

impl Screen {
    /// Wake the render loop from other threads (audio, background fetches).
    pub fn set_wake(&self, wake: impl Fn() + Send + Sync + 'static) {
        self.repaint.set_wake(wake);
    }

    /// The colour to fill the screen with behind the system bars.
    pub fn background(&self) -> egui::Color32 {
        crate::editor::background()
    }

    /// Draw one frame into `ui`.
    pub fn update(&mut self, ui: &mut egui::Ui) {
        if !self.ready {
            self.ready = true;
            self.state.set_open(true);
            let gui = GuiContext::new(Arc::new(AndroidGui {
                shared: self.shared.clone(),
            }));
            self.editor.attach(self.repaint.clone());
            self.editor.setup(ui.ctx().clone(), gui);
        }
        self.editor.frame_ui(ui, &mut ());
    }

    /// The app went to the background or is closing: save the session.
    pub fn suspend(&mut self) {
        if self.ready {
            self.editor.teardown();
            self.state.set_open(false);
            self.ready = false;
        }
    }
}

/// The parameters change in place: there is no host to tell.
struct AndroidGui {
    shared: Arc<crate::shared::Shared>,
}

impl GuiContextInner for AndroidGui {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Standalone
    }

    unsafe fn raw_begin_set_parameter(&self, _param: ParamPtr) {}

    unsafe fn raw_set_parameter_normalized(&self, param: ParamPtr, normalized: f32) {
        // SAFETY: the pointer comes from a parameter the editor owns.
        unsafe {
            param._internal_set_normalized_value(normalized);
            let rate = self.shared.sample_rate.load(Ordering::Relaxed) as f32;
            param._internal_update_smoother(if rate > 0.0 { rate } else { 48_000.0 }, false);
        }
    }

    unsafe fn raw_end_set_parameter(&self, _param: ParamPtr) {}

    fn get_state(&self) -> PluginState {
        PluginState {
            version: String::new(),
            params: Default::default(),
            fields: Default::default(),
        }
    }

    fn set_state(&self, _state: PluginState) {}

    fn request_restart(&self) {}
}
