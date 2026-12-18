//! Numerals in the browser: the editor drawn by eframe on a canvas (WebGL), and the audio
//! engine in a Web Audio stream through cpal.
//!
//! Everything here is wasm-only; on any other target this crate is an empty library, so the rest
//! of the workspace builds without the wasm toolchain.
#![cfg(target_arch = "wasm32")]

mod audio;

use numerals::embedded::{Engine, Screen, create};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

/// Called by the page once the module is loaded: start the app on the canvas with this id.
#[wasm_bindgen]
pub async fn start(canvas_id: String) -> Result<(), JsValue> {
    console_error_panic_hook::set_once();

    let canvas = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(&canvas_id))
        .ok_or_else(|| JsValue::from_str("canvas not found"))?
        .dyn_into::<web_sys::HtmlCanvasElement>()?;

    let (engine, screen) = create();
    eframe::WebRunner::new()
        .start(
            canvas,
            eframe::WebOptions::default(),
            Box::new(move |cc| {
                let ctx = cc.egui_ctx.clone();
                screen.set_wake(move || ctx.request_repaint());
                Ok(Box::new(Host {
                    screen,
                    engine: Some(engine),
                    audio: None,
                }))
            }),
        )
        .await
}

struct Host {
    screen: Screen,
    /// Waiting for the first click or key: browsers keep audio silent until the page has been
    /// used, so the stream starts then.
    engine: Option<Engine>,
    audio: Option<cpal::Stream>,
}

impl eframe::App for Host {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.engine.is_some() && ui.input(|i| i.pointer.any_pressed() || key_pressed(i)) {
            if let Some(engine) = self.engine.take() {
                match audio::start(engine) {
                    Ok(stream) => self.audio = Some(stream),
                    Err(e) => log::error!("no audio: {e}"),
                }
            }
        }
        let screen = ui.ctx().content_rect();
        ui.painter()
            .rect_filled(screen, 0.0, self.screen.background());
        self.screen.update(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.screen.suspend();
    }
}

fn key_pressed(i: &egui::InputState) -> bool {
    i.events
        .iter()
        .any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))
}
