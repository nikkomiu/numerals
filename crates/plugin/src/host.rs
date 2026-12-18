//! What the editor needs from the window that shows it.
//!
//! On the desktop the window is nice-plug-egui's (baseview). Android has no baseview: its app
//! crate draws the editor itself and supplies these two types.

#[cfg(not(target_os = "android"))]
pub use nice_plug_egui::{EguiEditorState as EditorState, RepaintNotifier};

#[cfg(target_os = "android")]
pub use android::{EditorState, RepaintNotifier};

#[cfg(target_os = "android")]
mod android {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    type Wake = Arc<dyn Fn() + Send + Sync>;

    /// Asks the Android app to draw another frame, from any thread.
    #[derive(Clone, Default)]
    pub struct RepaintNotifier {
        wake: Arc<Mutex<Option<Wake>>>,
    }

    impl RepaintNotifier {
        pub fn new() -> Self {
            Self::default()
        }

        /// What to call to wake the render loop. Set once the window exists.
        pub fn set_wake(&self, wake: impl Fn() + Send + Sync + 'static) {
            *self.wake.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(wake));
        }

        pub fn request_repaint(&self) {
            let wake = self.wake.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if let Some(wake) = wake {
                wake();
            }
        }
    }

    /// Whether the editor is on screen.
    #[derive(Default)]
    pub struct EditorState {
        open: AtomicBool,
    }

    impl EditorState {
        pub fn is_open(&self) -> bool {
            self.open.load(Ordering::Relaxed)
        }

        pub fn set_open(&self, open: bool) {
            self.open.store(open, Ordering::Relaxed);
        }
    }
}

/// What the Android app lets the editor do with the system: the app's private folders, the
/// share sheet, and the system file picker. The app crate installs one at startup.
#[cfg(target_os = "android")]
pub mod bridge {
    use std::path::{Path, PathBuf};
    use std::sync::OnceLock;

    pub trait Bridge: Send + Sync {
        /// The app's private folder for settings and the session.
        fn files_dir(&self) -> PathBuf;
        /// Open the share sheet for a file the app wrote.
        fn share(&self, path: &Path, mime: &str);
        /// Show the system file picker and wait for a file, which is copied to the app's cache.
        /// `None` if cancelled. Blocks, so never call it from the UI thread.
        fn pick(&self, mimes: &[&str]) -> Option<PathBuf>;
    }

    static BRIDGE: OnceLock<Box<dyn Bridge>> = OnceLock::new();

    pub fn install(bridge: Box<dyn Bridge>) {
        let _ = BRIDGE.set(bridge);
    }

    pub fn get() -> Option<&'static dyn Bridge> {
        BRIDGE.get().map(|b| b.as_ref())
    }

    /// The type shown in the share sheet for a file, from its extension.
    pub fn mime_of(path: &Path) -> &'static str {
        match path.extension().and_then(|e| e.to_str()) {
            Some("mid" | "midi") => "audio/midi",
            Some("txt") => "text/plain",
            Some("pdf") => "application/pdf",
            Some("musicxml" | "xml") => "application/xml",
            _ => "application/octet-stream",
        }
    }
}
