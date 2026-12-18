//! Access to the person's own files across launches, in the Mac App Store's sandbox.
//!
//! The sandbox lets the app into a file picked in a dialog only until it quits. A security-scoped
//! bookmark, made while there is access, gets it back: [`remember`] one for each song opened or
//! saved, and [`restore`] them at start-up.

use objc2_foundation::{
    NSData, NSURL, NSURLBookmarkCreationOptions, NSURLBookmarkResolutionOptions,
};
use std::path::{Path, PathBuf};

/// As many as the recent list holds, and the file in use.
const MAX: usize = 11;

type Saved = Vec<(PathBuf, Vec<u8>)>;

fn store() -> PathBuf {
    crate::app::config_dir().join("bookmarks.json")
}

fn load() -> Saved {
    std::fs::read(store())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn url(path: &Path) -> Option<objc2::rc::Retained<NSURL>> {
    NSURL::from_file_path(path)
}

/// Keep a way back into `file`, which the app has access to now.
pub fn remember(file: &Path) {
    let Some(data) = url(file).and_then(|u| {
        u.bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(
            NSURLBookmarkCreationOptions::WithSecurityScope,
            None,
            None,
        )
        .ok()
    }) else {
        return;
    };
    let mut saved = load();
    saved.retain(|(p, _)| p != file);
    saved.insert(0, (file.to_path_buf(), data.to_vec()));
    saved.truncate(MAX);
    if let Ok(json) = serde_json::to_vec(&saved) {
        let _ = std::fs::create_dir_all(crate::app::config_dir());
        let _ = crate::app::write_atomic(&store(), &json);
    }
}

/// Open up every remembered file again, until the app quits.
pub fn restore() {
    for (_, bytes) in load() {
        let data = NSData::with_bytes(&bytes);
        // SAFETY: no out-parameter for staleness is passed.
        let resolved = unsafe {
            NSURL::URLByResolvingBookmarkData_options_relativeToURL_bookmarkDataIsStale_error(
                &data,
                NSURLBookmarkResolutionOptions::WithSecurityScope,
                None,
                std::ptr::null_mut(),
            )
        };
        if let Ok(u) = resolved {
            // SAFETY: access is held for the life of the process, so there is no matching stop.
            unsafe { u.startAccessingSecurityScopedResource() };
            std::mem::forget(u);
        }
    }
}
