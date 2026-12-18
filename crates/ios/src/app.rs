//! Start-up: the bridge, the audio session and stream, then the screen.

use crate::{audio, bridge, midi};
use block2::RcBlock;
use cpal::traits::StreamTrait;
use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup};
use numerals::embedded::{Screen, create};
use objc2::MainThreadMarker;
use objc2_avf_audio::{AVAudioSession, AVAudioSessionCategoryPlayback};
use objc2_foundation::{NSNotification, NSNotificationCenter};
use objc2_ui_kit::{
    UIApplication, UIApplicationDidBecomeActiveNotification, UIInterfaceOrientation,
};
use std::ptr::NonNull;
use std::sync::Arc;

/// Warnings and errors (eframe's and wgpu's among them) go to stderr, which Xcode and
/// `simctl launch --console` show.
struct Stderr;

impl log::Log for Stderr {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Warn
    }

    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            eprintln!("{}: {}", r.level(), r.args());
        }
    }

    fn flush(&self) {}
}

pub fn run() {
    if log::set_logger(&Stderr).is_ok() {
        log::set_max_level(log::LevelFilter::Warn);
    }
    std::panic::set_hook(Box::new(|info| eprintln!("panic: {info}")));

    bridge::install();
    let (mut engine, screen) = create();
    // Kept for the life of the app: CoreMIDI reports new devices to the run loop of the thread
    // that made the first client, which must be this one.
    let _client = midi::client();
    engine.set_midi(Box::new(midi::start()));

    activate_audio_session();
    match audio::start(engine) {
        Ok(stream) => resume_on_activation(stream),
        Err(e) => eprintln!("no audio: {e}"),
    }

    let result = eframe::run_native(
        "Numerals",
        eframe::NativeOptions {
            renderer: eframe::Renderer::Wgpu,
            wgpu_options: graphics(),
            ..Default::default()
        },
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            screen.set_wake(move || ctx.request_repaint());
            Ok(Box::new(Host {
                screen,
                fitted: false,
            }))
        }),
    );
    match result {
        Ok(()) => eprintln!("the event loop returned"),
        Err(e) => eprintln!("the app stopped: {e}"),
    }
}

/// eframe asks for wgpu's default limits, which are above what the Simulator (and older
/// devices) offer, so ask for what the device has where that is less.
fn graphics() -> WgpuConfiguration {
    let mut config = WgpuConfiguration::default();
    if let WgpuSetup::CreateNew(setup) = &mut config.wgpu_setup {
        let describe = setup.device_descriptor.clone();
        setup.device_descriptor = Arc::new(move |adapter| {
            let mut d = describe(adapter);
            d.required_limits = d.required_limits.or_worse_values_from(&adapter.limits());
            d
        });
    }
    config
}

/// Play through the speaker even with the ring switch on silent, as music apps do.
fn activate_audio_session() {
    // SAFETY: the shared session and the category constant exist for the life of the process.
    unsafe {
        let session = AVAudioSession::sharedInstance();
        if let Some(category) = AVAudioSessionCategoryPlayback
            && let Err(e) = session.setCategory_error(category)
        {
            eprintln!("audio session category: {e}");
        }
        if let Err(e) = session.setActive_error(true) {
            eprintln!("audio session: {e}");
        }
    }
}

/// A call, an alarm or another app can stop the audio unit: start it again each time the app
/// comes to the front. The observer keeps the stream alive as long as the process.
fn resume_on_activation(stream: cpal::Stream) {
    let block = RcBlock::new(move |_: NonNull<NSNotification>| {
        activate_audio_session();
        if let Err(e) = stream
            .pause()
            .map_err(|e| e.to_string())
            .and_then(|()| stream.play().map_err(|e| e.to_string()))
        {
            eprintln!("audio resume: {e}");
        }
    });
    // SAFETY: the notification is posted on the main thread, where the block then runs.
    let observer = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(UIApplicationDidBecomeActiveNotification),
            None,
            None,
            &block,
        )
    };
    std::mem::forget(observer);
}

/// Room kept on the side away from the Dynamic Island, for the screen's rounded corners.
const CORNER_MARGIN: f64 = 24.0;
/// How much of the system's inset on the island's side is spare. It leaves about 11 points
/// past the island; the app's background needs far less.
const ISLAND_SPARE: f64 = 9.0;

/// The part of `screen` to draw in: clear of the Dynamic Island (or notch) on the side it is on
/// now, the home indicator, and the corners. iOS reports the same inset for both sides in
/// landscape, so the rotation says which one is real.
fn free_area(screen: egui::Rect, zoom: f32) -> Option<egui::Rect> {
    let mtm = MainThreadMarker::new()?;
    // winit makes one window and no scenes of its own, so the key window is the app's.
    #[allow(deprecated)]
    let window = UIApplication::sharedApplication(mtm).keyWindow()?;
    let insets = window.safeAreaInsets();
    // "Landscape right" has the bottom of the phone to the right, so the island is on the left.
    // `effectiveGeometry`, the replacement, needs iOS 16.
    #[allow(deprecated)]
    let island_left =
        window.windowScene()?.interfaceOrientation() == UIInterfaceOrientation::LandscapeRight;
    let far = |inset: f64| inset.min(CORNER_MARGIN);
    let near = |inset: f64| (inset - ISLAND_SPARE).max(0.0);
    let (left, right) = if island_left {
        (near(insets.left), far(insets.right))
    } else {
        (far(insets.left), near(insets.right))
    };
    // UIKit's points are egui's at a zoom of 1.
    let points = |native: f64| native as f32 / zoom;
    Some(egui::Rect::from_min_max(
        screen.min + egui::vec2(points(left), points(insets.top)),
        screen.max - egui::vec2(points(right), points(insets.bottom)),
    ))
}

struct Host {
    screen: Screen,
    /// The zoom has been chosen for this screen.
    fitted: bool,
}

impl eframe::App for Host {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // The editor is laid out for a window at least `MIN_HEIGHT` points tall. An iPhone held
        // sideways is shorter than that, so shrink everything to fit. Only once, from the
        // first frame: the full-screen size never changes, and the sizes reported just after a
        // zoom change are still in the old scale, so following them never settles.
        const MIN_HEIGHT: f32 = 540.0;
        let height = ctx.content_rect().height();
        if !self.fitted && height > 0.0 {
            self.fitted = true;
            ctx.set_zoom_factor((height / MIN_HEIGHT).clamp(0.55, 1.0));
        }
        // The notch and home indicator show the app's own background behind them.
        ui.painter()
            .rect_filled(ctx.viewport_rect(), 0.0, self.screen.background());
        // Not `content_rect`: it insets both sides alike, and takes the system's insets as egui
        // points, which leaves them too small once zoomed out.
        let free = free_area(ctx.viewport_rect(), ctx.zoom_factor()).unwrap_or(ctx.content_rect());
        ui.scope_builder(egui::UiBuilder::new().max_rect(free), |ui| {
            self.screen.update(ui)
        });
    }

    fn on_exit(&mut self) {
        self.screen.suspend();
    }
}
