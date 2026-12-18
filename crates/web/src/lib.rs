//! Numerals in the browser: the editor drawn by eframe on a canvas (WebGL), and the audio
//! engine in a Web Audio stream through cpal.
//!
//! Everything here is wasm-only; on any other target this crate is an empty library, so the rest
//! of the workspace builds without the wasm toolchain.
#![cfg(target_arch = "wasm32")]

mod audio;

use numerals::embedded::{Screen, create};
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
    // The sound starts from the first click, touch or key (see the audio module).
    audio::start_on_gesture(engine)?;
    eframe::WebRunner::new()
        .start(
            canvas,
            eframe::WebOptions::default(),
            Box::new(move |cc| {
                let ctx = cc.egui_ctx.clone();
                screen.set_wake(move || ctx.request_repaint());
                Ok(Box::new(Host { screen }))
            }),
        )
        .await
}

struct Host {
    screen: Screen,
}

impl eframe::App for Host {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let screen = ui.ctx().content_rect();
        ui.painter()
            .rect_filled(screen, 0.0, self.screen.background());
        self.screen.update(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.screen.suspend();
    }
}
