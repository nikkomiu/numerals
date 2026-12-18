//! Native work that must not run inside an egui frame.
//!
//! egui-baseview keeps its window state borrowed while it draws a frame. A native call made from
//! the editor's `ui()` that runs the event loop (a modal file dialog) or makes the window send
//! an event straight back (zoom, minimise, close, the About panel taking focus) re-enters that
//! state and panics with "RefCell already borrowed". Such calls go through here instead, and run
//! once the frame has returned.

/// Work queued by [`after_frame`] or [`dialog`]. Only the macOS main-queue code needs the name.
#[cfg(target_os = "macos")]
pub type Job = Box<dyn FnOnce() + Send + 'static>;

/// Run `job` on the main thread once the current frame has returned. Use it for work that must
/// stay on the main thread, such as AppKit calls.
#[cfg(target_os = "macos")]
pub fn after_frame(job: impl FnOnce() + Send + 'static) {
    mac::on_main(Box::new(job));
}

/// Run a blocking file dialog without holding up or re-entering the frame. On macOS, where
/// panels must be shown from the main thread, it runs there after the frame; elsewhere it runs on
/// a thread of its own. Returns false if it could not be started, in which case `job` was
/// dropped without running.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub fn dialog(job: impl FnOnce() + Send + 'static) -> bool {
    #[cfg(target_os = "macos")]
    {
        after_frame(job);
        true
    }
    #[cfg(not(target_os = "macos"))]
    {
        std::thread::Builder::new()
            .name("numerals-dialog".into())
            .spawn(job)
            .is_ok()
    }
}

#[cfg(target_os = "macos")]
mod mac {
    //! The main dispatch queue. It is drained by the main run loop between its other sources,
    //! so a job never runs inside a frame that is drawing (nothing in a frame spins the run loop
    //! now that dialogs come through here).

    use super::Job;
    use std::ffi::c_void;

    #[repr(C)]
    struct DispatchQueue {
        _private: [u8; 0],
    }

    // libdispatch is part of libSystem, which every macOS binary links.
    unsafe extern "C" {
        /// What the `dispatch_get_main_queue()` macro expands to.
        static _dispatch_main_q: DispatchQueue;
        fn dispatch_async_f(
            queue: *const DispatchQueue,
            context: *mut c_void,
            work: extern "C" fn(*mut c_void),
        );
    }

    extern "C" fn run(context: *mut c_void) {
        // SAFETY: `context` is the `Box<Job>` leaked in `on_main`, and each is run once.
        let job = unsafe { Box::from_raw(context.cast::<Job>()) };
        // A panic must not unwind into libdispatch.
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
    }

    pub fn on_main(job: Job) {
        let context = Box::into_raw(Box::new(job)).cast::<c_void>();
        // SAFETY: the main queue lives for the whole process; `run` takes back the box.
        unsafe { dispatch_async_f(&raw const _dispatch_main_q, context, run) };
    }
}

#[cfg(test)]
mod tests {
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn dialogs_run_off_the_frame() {
        let (tx, rx) = std::sync::mpsc::channel();
        assert!(super::dialog(move || tx.send(7).unwrap()));
        assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(5)), Ok(7));
    }
}
