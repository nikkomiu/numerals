//! The audio output: a cpal stream (Web Audio underneath) that asks the engine for each block.
//!
//! Browsers keep a page silent until the person has used it, and they are strict about where
//! the audio is allowed to start: Safari and iOS only accept it from inside a real input event
//! handler (not from an animation frame, where egui runs the app), and any browser may suspend
//! the context again later (a tab put to sleep, an iPhone call). So the stream is created, and
//! woken up again, from DOM event listeners on the window rather than from the app's frame.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};
use numerals::embedded::Engine;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use wasm_bindgen::closure::Closure;

/// The events browsers count as the person using the page. Several overlap on purpose: each
/// browser accepts a different subset (Safari takes `touchend`, `click` and `keydown`; Chrome
/// and Firefox take any of them).
const GESTURES: [&str; 7] = [
    "pointerdown",
    "pointerup",
    "mouseup",
    "touchend",
    "click",
    "keydown",
    "keyup",
];

/// Start the audio from the first click, touch or key, and keep it awake after that. The engine
/// waits here until then.
pub fn start_on_gesture(engine: Engine) -> Result<(), JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;
    let gate = Rc::new(RefCell::new(Gate {
        engine: Some(engine),
        stream: None,
    }));
    for name in GESTURES {
        let gate = gate.clone();
        let listener = Closure::<dyn FnMut()>::new(move || gate.borrow_mut().on_gesture());
        // Capture phase, so the editor cannot stop the event before it gets here.
        window.add_event_listener_with_callback_and_bool(
            name,
            listener.as_ref().unchecked_ref(),
            true,
        )?;
        // The listener lives as long as the page.
        listener.forget();
    }
    Ok(())
}

struct Gate {
    /// Waiting for the first gesture.
    engine: Option<Engine>,
    stream: Option<Stream>,
}

impl Gate {
    fn on_gesture(&mut self) {
        if let Some(engine) = self.engine.take() {
            match start(engine) {
                Ok(stream) => self.stream = Some(stream),
                Err(e) => log::error!("no audio: {e}"),
            }
        } else if let Some(stream) = &self.stream {
            // Playing again resumes a context the browser suspended or interrupted; one that is
            // already running ignores it.
            if let Err(e) = stream.play() {
                log::warn!("audio resume: {e}");
            }
        }
    }
}

/// The biggest block the engine is prepared for. A device that asks for more is fed in pieces.
const MAX_BLOCK: usize = 4096;

pub fn start(mut engine: Engine) -> Result<Stream, String> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or("no output device")?;
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    let rate = supported.sample_rate();
    let channels = supported.channels() as usize;
    let format = supported.sample_format();
    let config = supported.config();
    engine.prepare(rate as f32, MAX_BLOCK as u32);
    log::info!("audio: {rate} Hz, {channels} channels, {format:?}");

    let mut stereo = vec![0.0f32; MAX_BLOCK * 2];
    let mut fill = move |out: &mut dyn FnMut(usize, f32, f32), frames: usize| {
        let mut done = 0;
        while done < frames {
            let n = (frames - done).min(MAX_BLOCK);
            engine.render(&mut stereo[..n * 2]);
            for i in 0..n {
                out(done + i, stereo[i * 2], stereo[i * 2 + 1]);
            }
            done += n;
        }
    };
    let err = |e| log::error!("audio stream: {e}");

    let stream = match format {
        SampleFormat::F32 => device.build_output_stream(
            config,
            move |data: &mut [f32], _| {
                let frames = data.len() / channels;
                fill(
                    &mut |i, l, r| write_frame(&mut data[i * channels..(i + 1) * channels], l, r),
                    frames,
                );
            },
            err,
            None,
        ),
        SampleFormat::I16 => device.build_output_stream(
            config,
            move |data: &mut [i16], _| {
                let frames = data.len() / channels;
                fill(
                    &mut |i, l, r| {
                        let mut frame = [0.0f32; 8];
                        let n = channels.min(8);
                        write_frame(&mut frame[..n], l, r);
                        for (d, s) in data[i * channels..].iter_mut().zip(&frame[..n]) {
                            *d = (s.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
                        }
                    },
                    frames,
                );
            },
            err,
            None,
        ),
        other => return Err(format!("unsupported sample format {other:?}")),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

/// Left and right into however many channels the device has: the first two get the sound, and
/// the rest stay silent. A mono device gets the mix.
fn write_frame(frame: &mut [f32], left: f32, right: f32) {
    match frame {
        [] => {}
        [mono] => *mono = (left + right) * 0.5,
        [l, r, rest @ ..] => {
            *l = left;
            *r = right;
            rest.fill(0.0);
        }
    }
}
