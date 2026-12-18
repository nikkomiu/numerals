//! Sound packs in the browser: there is no packs folder, so packs are kept in the browser's
//! Cache Storage, under one entry each. Everything here runs on the page's only thread, and the
//! slow parts (the network, the storage) are async.
//!
//! If the browser won't store a pack (a page not served over HTTPS, private browsing, or too
//! little space), it is kept in memory and lasts until the page is closed.

use super::{Download, KnownPack};
use rustysynth::SoundFont;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};

const CACHE: &str = "numerals-soundfonts";
/// Entries are addressed like files next to the page; nothing is ever fetched from there.
const FOLDER: &str = "soundfonts/";

#[derive(Default)]
struct Store {
    /// The packs that can be used, stored or not.
    ids: BTreeSet<String>,
    /// Packs already read: fresh ones waiting to be loaded, and ones that couldn't be stored.
    fonts: HashMap<String, Arc<SoundFont>>,
    unsaved: BTreeSet<String>,
    /// Counts changes to `ids`, so the editor knows to list them again.
    version: u64,
    opening: bool,
}

thread_local!(static STORE: RefCell<Store> = RefCell::default());

fn store<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    STORE.with(|s| f(&mut s.borrow_mut()))
}

pub fn has(id: &str) -> bool {
    store(|s| s.ids.contains(id))
}

pub fn ids() -> Vec<String> {
    store(|s| s.ids.iter().cloned().collect())
}

pub fn version() -> u64 {
    store(|s| s.version)
}

/// Whether the pack is only in memory.
pub fn unsaved(id: &str) -> bool {
    store(|s| s.unsaved.contains(id))
}

/// Find the packs stored on earlier visits. `wake` is called when they are known.
pub fn open(wake: impl FnOnce() + 'static) {
    if store(|s| std::mem::replace(&mut s.opening, true)) {
        return;
    }
    spawn_local(async move {
        match stored_ids().await {
            Ok(ids) => store(|s| {
                s.ids.extend(ids);
                s.version += 1;
            }),
            Err(e) => log::warn!("sound packs: no storage: {e:?}"),
        }
        wake();
    });
}

async fn cache() -> Result<web_sys::Cache, JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    // Missing on pages that aren't served securely.
    if js_sys::Reflect::get(&window, &"caches".into())?.is_undefined() {
        return Err("this page can't use the browser's storage".into());
    }
    JsFuture::from(window.caches()?.open(CACHE))
        .await?
        .dyn_into()
}

fn entry(id: &str) -> String {
    format!(
        "{FOLDER}{}.sf2",
        String::from(js_sys::encode_uri_component(id))
    )
}

async fn stored_ids() -> Result<Vec<String>, JsValue> {
    let keys: js_sys::Array = JsFuture::from(cache().await?.keys()).await?.dyn_into()?;
    Ok(keys
        .iter()
        .filter_map(|k| {
            let url = k.dyn_into::<web_sys::Request>().ok()?.url();
            let name = url.rsplit('/').next()?.strip_suffix(".sf2")?;
            js_sys::decode_uri_component(name).ok().map(String::from)
        })
        .collect())
}

/// Check that the bytes are a SoundFont, then keep them as `id`.
async fn install(id: &str, mut bytes: Vec<u8>) -> Result<(), String> {
    let font = SoundFont::new(&mut std::io::Cursor::new(&bytes))
        .map_err(|e| format!("The file isn't a SoundFont: {e:?}"))?;
    let saved = async {
        let cache = cache().await?;
        let response = web_sys::Response::new_with_opt_u8_array(Some(&mut bytes))?;
        JsFuture::from(cache.put_with_str(&entry(id), &response)).await
    }
    .await;
    store(|s| {
        s.fonts.insert(id.to_string(), Arc::new(font));
        s.ids.insert(id.to_string());
        match saved {
            Ok(_) => {
                s.unsaved.remove(id);
            }
            Err(e) => {
                log::warn!("sound packs: can't store {id}: {e:?}");
                s.unsaved.insert(id.to_string());
            }
        }
        s.version += 1;
    });
    Ok(())
}

/// Read an installed pack.
pub async fn read(id: &str) -> Result<Arc<SoundFont>, String> {
    let ready = store(|s| {
        if s.unsaved.contains(id) {
            s.fonts.get(id).cloned()
        } else {
            s.fonts.remove(id)
        }
    });
    if let Some(font) = ready {
        return Ok(font);
    }
    let bytes = async {
        let found = JsFuture::from(cache().await?.match_with_str(&entry(id))).await?;
        let response: web_sys::Response = found.dyn_into()?;
        let buffer = JsFuture::from(response.array_buffer()?).await?;
        Ok::<_, JsValue>(js_sys::Uint8Array::new(&buffer).to_vec())
    }
    .await
    .map_err(|e| format!("The stored pack can't be read: {e:?}"))?;
    SoundFont::new(&mut std::io::Cursor::new(&bytes))
        .map(Arc::new)
        .map_err(|e| format!("{e:?}"))
}

pub fn remove(id: &str) {
    store(|s| {
        s.ids.remove(id);
        s.fonts.remove(id);
        s.unsaved.remove(id);
        s.version += 1;
    });
    let entry = entry(id);
    spawn_local(async move {
        if let Ok(cache) = cache().await {
            let _ = JsFuture::from(cache.delete_with_str(&entry)).await;
        }
    });
}

/// Download a known pack, reporting progress into `job`.
pub fn download(pack: &'static KnownPack, job: Arc<Download>) {
    spawn_local(async move {
        let r = match fetch(pack, &job).await {
            Ok(bytes) => install(pack.id, bytes).await,
            Err(e) => Err(e),
        };
        *job.result.lock() = Some(r);
    });
}

async fn fetch(pack: &KnownPack, job: &Download) -> Result<Vec<u8>, String> {
    let failed = |e: JsValue| format!("Download failed: {e:?}");
    let window = web_sys::window().ok_or("no window")?;
    let response: web_sys::Response = JsFuture::from(window.fetch_with_str(pack.url))
        .await
        .map_err(failed)?
        .dyn_into()
        .map_err(failed)?;
    if response.status() != 200 {
        return Err(format!("The server answered {}.", response.status()));
    }
    let reader: web_sys::ReadableStreamDefaultReader = response
        .body()
        .ok_or("The server sent nothing.")?
        .get_reader()
        .dyn_into()
        .map_err(|e| failed(e.into()))?;
    let mut bytes = Vec::with_capacity(pack.size as usize);
    loop {
        if job.cancel.load(Ordering::Relaxed) {
            let _ = reader.cancel();
            return Err("Cancelled.".into());
        }
        let chunk = JsFuture::from(reader.read()).await.map_err(failed)?;
        let get = |key: &str| js_sys::Reflect::get(&chunk, &key.into()).map_err(failed);
        if get("done")?.is_truthy() {
            break;
        }
        let part = js_sys::Uint8Array::new(&get("value")?);
        let at = bytes.len();
        if (at + part.length() as usize) as u64 > pack.size {
            let _ = reader.cancel();
            return Err("The file is bigger than expected. Not installed.".into());
        }
        bytes.resize(at + part.length() as usize, 0);
        part.copy_to(&mut bytes[at..]);
        job.done.store(bytes.len() as u64, Ordering::Relaxed);
    }
    if bytes.len() as u64 != pack.size {
        return Err(format!(
            "The file is {} bytes, not the expected {}. Not installed.",
            bytes.len(),
            pack.size
        ));
    }
    Ok(bytes)
}

/// The outcome of adding a file: the new pack's id, or why it failed.
pub type Added = Result<String, String>;

/// Ask the user for an `.sf2` file and add it. `done` is not called if they pick nothing.
pub fn add_file(done: impl FnOnce(Added) + 'static) {
    crate::fsio::pick(&["sf2"], move |path: Option<PathBuf>| {
        let Some(path) = path else {
            return;
        };
        let bytes = crate::fsio::take(&path);
        let id = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        spawn_local(async move {
            let r = match bytes {
                Some(bytes) => install(&id, bytes).await,
                None => Err("The file couldn't be read.".into()),
            };
            done(r.map(|()| id));
        });
    });
}
