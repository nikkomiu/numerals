//! Numerals for Android: the editor drawn by eframe (OpenGL, through winit's Android backend),
//! the audio engine in a cpal stream, and a small Java layer for the share sheet and the file
//! picker. Build the APK with `packaging/android/build.sh`.
//!
//! Everything here is Android-only; on any other target this crate is an empty library, so the
//! rest of the workspace builds without the Android toolchain.
#![cfg(target_os = "android")]

mod audio;
mod bridge;

use android_activity::AndroidApp;
use numerals::embedded::{Screen, create};

/// The app's entry point: `NativeActivity` calls it on its own thread.
#[unsafe(no_mangle)]
pub fn android_main(app: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("Numerals"),
    );
    std::panic::set_hook(Box::new(|info| log::error!("panic: {info}")));

    bridge::install(&app);
    let (engine, screen) = create();
    // The audio stream lives as long as this binding does.
    let _audio = match audio::start(engine) {
        Ok(stream) => Some(stream),
        Err(e) => {
            log::error!("no audio: {e}");
            None
        }
    };

    let options = eframe::NativeOptions {
        android_app: Some(app.clone()),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    let result = eframe::run_native(
        "Numerals",
        options,
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            screen.set_wake(move || ctx.request_repaint());
            Ok(Box::new(Host { screen, app }))
        }),
    );
    if let Err(e) = result {
        log::error!("the app stopped: {e}");
    }
    // winit cannot run a second event loop in this process, so the next launch must get a new
    // one.
    std::process::exit(0);
}

struct Host {
    screen: Screen,
    app: AndroidApp,
}

impl eframe::App for Host {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Keep clear of the status bar, the navigation bar, the camera cut-out and the
        // on-screen keyboard: `content_rect` is what is left, in pixels.
        let ctx = ui.ctx().clone();
        let area = self.app.content_rect();
        // The editor is laid out for a window at least `MIN_HEIGHT` points tall. A phone held
        // sideways is shorter than that at its native scale, so shrink everything to fit.
        const MIN_HEIGHT: f32 = 540.0;
        let native = ctx.native_pixels_per_point().unwrap_or(1.0).max(0.1);
        let fit = ((area.bottom - area.top) as f32 / native / MIN_HEIGHT).clamp(0.55, 1.0);
        if area.bottom > area.top && (ctx.zoom_factor() - fit).abs() > 0.01 {
            ctx.set_zoom_factor(fit);
        }
        let screen = ctx.content_rect();
        let ppp = ctx.pixels_per_point();
        let free = match self.app.content_rect() {
            r if r.right > r.left && r.bottom > r.top => egui::Rect::from_min_max(
                egui::pos2(r.left as f32 / ppp, r.top as f32 / ppp),
                egui::pos2(r.right as f32 / ppp, r.bottom as f32 / ppp),
            )
            .intersect(screen),
            _ => screen,
        };
        // The bars show the app's own background behind them.
        ui.painter()
            .rect_filled(screen, 0.0, self.screen.background());
        ui.scope_builder(egui::UiBuilder::new().max_rect(free), |ui| {
            self.screen.update(ui)
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.screen.suspend();
    }
}
