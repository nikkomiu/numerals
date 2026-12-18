//! This version's release notes, for the welcome screen. They are fetched from GitHub the
//! first time they are wanted and kept in one file in the app's folder, which the next
//! version's notes overwrite.

use crate::update::release_version;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReleaseNotes {
    pub version: String,
    /// The release's title, possibly empty.
    pub title: String,
    /// The release page.
    pub page: String,
    /// Markdown, possibly empty.
    pub notes: String,
}

#[derive(Debug, Clone, Default)]
pub enum State {
    #[default]
    Idle,
    Loading,
    Ready(ReleaseNotes),
    Failed(String),
}

#[derive(Default)]
pub struct Notes {
    state: Arc<Mutex<State>>,
}

impl Notes {
    pub fn state(&self) -> State {
        self.state.lock().clone()
    }

    /// Read the saved notes, or fetch them. Does nothing while loading or once loaded, so it
    /// is safe to call each frame; a failure is retried only after [`Self::retry`].
    pub fn load(&self) {
        {
            let mut s = self.state.lock();
            if !matches!(*s, State::Idle) {
                return;
            }
            if let Some(saved) = store::read().and_then(|t| current(&t)) {
                *s = State::Ready(saved);
                return;
            }
            *s = State::Loading;
        }
        fetch(self.state.clone());
    }

    pub fn retry(&self) {
        let mut s = self.state.lock();
        if matches!(*s, State::Failed(_)) {
            *s = State::Idle;
        }
    }
}

/// The saved notes, if they are this version's.
fn current(text: &str) -> Option<ReleaseNotes> {
    serde_json::from_str::<ReleaseNotes>(text)
        .ok()
        .filter(|n| n.version == release_version())
}

fn url() -> String {
    format!(
        "https://api.github.com/repos/nikkomiu/numerals/releases/tags/v{}",
        release_version()
    )
}

/// Turn GitHub's answer into notes and keep them.
fn finish(status: u16, body: &str) -> State {
    #[derive(Deserialize)]
    struct Api {
        html_url: String,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        body: Option<String>,
    }
    match status {
        200 => {}
        404 => {
            return State::Failed(format!(
                "Version {} has no release on GitHub yet.",
                release_version()
            ));
        }
        403 | 429 => {
            return State::Failed("GitHub is limiting requests right now. Try again later.".into());
        }
        s => return State::Failed(format!("GitHub answered {s}.")),
    }
    let Ok(api) = serde_json::from_str::<Api>(body) else {
        return State::Failed("GitHub's answer was not understood.".into());
    };
    let notes = ReleaseNotes {
        version: release_version().into(),
        title: api.name.unwrap_or_default(),
        page: api.html_url,
        notes: api.body.unwrap_or_default(),
    };
    if let Ok(text) = serde_json::to_string(&notes) {
        store::write(&text);
    }
    State::Ready(notes)
}

#[cfg(not(target_arch = "wasm32"))]
mod store {
    fn path() -> std::path::PathBuf {
        crate::app::config_dir().join("release_notes.json")
    }

    pub fn read() -> Option<String> {
        std::fs::read_to_string(path()).ok()
    }

    pub fn write(text: &str) {
        let _ = std::fs::create_dir_all(crate::app::config_dir())
            .and_then(|_| crate::app::write_atomic(&path(), text.as_bytes()));
    }
}

/// The browser has local storage in place of files.
#[cfg(target_arch = "wasm32")]
mod store {
    const KEY: &str = "numerals.release_notes";

    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }

    pub fn read() -> Option<String> {
        storage()?.get_item(KEY).ok()?
    }

    pub fn write(text: &str) {
        if let Some(s) = storage() {
            let _ = s.set_item(KEY, text);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn fetch(slot: Arc<Mutex<State>>) {
    fn get() -> Result<(u16, String), String> {
        let agent = numerals_hooktheory::http::agent(Some(std::time::Duration::from_secs(15)));
        let mut res = agent
            .get(url())
            .header("Accept", "application/vnd.github+json")
            .call()
            .map_err(|e| format!("Couldn't reach GitHub: {e}"))?;
        let body = res
            .body_mut()
            .with_config()
            .limit(2 * 1024 * 1024)
            .read_to_string()
            .map_err(|e| format!("Couldn't read GitHub's answer: {e}"))?;
        Ok((res.status().as_u16(), body))
    }
    let out = slot.clone();
    let spawned = std::thread::Builder::new()
        .name("numerals-release-notes".into())
        .spawn(move || {
            let state = match get() {
                Ok((status, body)) => finish(status, &body),
                Err(e) => State::Failed(e),
            };
            *out.lock() = state;
        });
    if spawned.is_err() {
        *slot.lock() = State::Failed("Couldn't load the release notes.".into());
    }
}

#[cfg(target_arch = "wasm32")]
fn fetch(slot: Arc<Mutex<State>>) {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;

    async fn get() -> Result<(u16, String), JsValue> {
        let window = web_sys::window().ok_or("no window")?;
        let res: web_sys::Response = JsFuture::from(window.fetch_with_str(&url()))
            .await?
            .dyn_into()?;
        let body = JsFuture::from(res.text()?).await?;
        Ok((res.status(), body.as_string().unwrap_or_default()))
    }
    wasm_bindgen_futures::spawn_local(async move {
        let state = match get().await {
            Ok((status, body)) => finish(status, &body),
            Err(_) => State::Failed("Couldn't reach GitHub.".into()),
        };
        *slot.lock() = state;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_versions_saved_notes_are_used() {
        let saved = |v: &str| format!(r#"{{"version":"{v}","title":"t","page":"p","notes":"n"}}"#);
        assert!(current(&saved(release_version())).is_some());
        assert!(current(&saved("0.0.0")).is_none());
        assert!(current("{ junk").is_none());
    }
}
