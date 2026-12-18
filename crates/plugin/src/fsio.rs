//! Reading and writing the files the user picks.
//!
//! On the desktop these are plain `std::fs` calls. The browser has no file system: a file picked
//! with the page's file chooser is kept in memory under its name, and a file written is kept
//! there too and also handed to the browser as a download.

#[cfg(not(target_arch = "wasm32"))]
pub use native::*;
#[cfg(target_arch = "wasm32")]
pub use web::*;

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::io;
    use std::path::Path;

    pub fn read(path: &Path) -> io::Result<Vec<u8>> {
        std::fs::read(path)
    }

    pub fn read_to_string(path: &Path) -> io::Result<String> {
        std::fs::read_to_string(path)
    }

    pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
        std::fs::write(path, bytes)
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use std::collections::HashMap;
    use std::io;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::*;

    /// Files picked or written this session, by name.
    static FILES: Mutex<Option<HashMap<PathBuf, Vec<u8>>>> = Mutex::new(None);

    fn files<R>(f: impl FnOnce(&mut HashMap<PathBuf, Vec<u8>>) -> R) -> R {
        let mut guard = FILES.lock().unwrap_or_else(|e| e.into_inner());
        f(guard.get_or_insert_with(HashMap::new))
    }

    pub fn read(path: &Path) -> io::Result<Vec<u8>> {
        files(|m| m.get(path).cloned()).ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }

    /// Like [`read`], but the file is forgotten: for big files that are kept elsewhere.
    pub fn take(path: &Path) -> Option<Vec<u8>> {
        files(|m| m.remove(path))
    }

    pub fn read_to_string(path: &Path) -> io::Result<String> {
        String::from_utf8(read(path)?).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }

    /// Keep the file and offer it to the user as a download.
    pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
        files(|m| m.insert(path.to_path_buf(), bytes.to_vec()));
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "numerals".into());
        download(&name, bytes).map_err(|e| io::Error::other(format!("{e:?}")))
    }

    fn download(name: &str, bytes: &[u8]) -> Result<(), JsValue> {
        let array = js_sys::Uint8Array::from(bytes);
        let parts = js_sys::Array::of1(&array);
        let opts = web_sys::BlobPropertyBag::new();
        opts.set_type("application/octet-stream");
        let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &opts)?;
        let url = web_sys::Url::create_object_url_with_blob(&blob)?;
        let document = web_sys::window()
            .and_then(|w| w.document())
            .ok_or("no document")?;
        let a = document
            .create_element("a")?
            .dyn_into::<web_sys::HtmlAnchorElement>()?;
        a.set_href(&url);
        a.set_download(name);
        a.style().set_property("display", "none")?;
        let body = document.body().ok_or("no body")?;
        body.append_child(&a)?;
        a.click();
        body.remove_child(&a)?;
        web_sys::Url::revoke_object_url(&url)
    }

    /// Show the browser's file chooser. `done` gets the picked file's name (its contents are
    /// readable with [`read`]), or `None` if the chooser was dismissed. The browser only allows
    /// this shortly after a click or key press.
    pub fn pick(exts: &[&str], done: impl FnOnce(Option<PathBuf>) + 'static) {
        let done = std::rc::Rc::new(std::cell::RefCell::new(Some(done)));
        let finish = move |p: Option<PathBuf>| {
            if let Some(f) = done.borrow_mut().take() {
                f(p);
            }
        };
        if let Err(e) = start_pick(exts, finish.clone()) {
            log::error!("file chooser: {e:?}");
            finish(None);
        }
    }

    fn start_pick(
        exts: &[&str],
        finish: impl Fn(Option<PathBuf>) + Clone + 'static,
    ) -> Result<(), JsValue> {
        let document = web_sys::window()
            .and_then(|w| w.document())
            .ok_or("no document")?;
        let input = document
            .create_element("input")?
            .dyn_into::<web_sys::HtmlInputElement>()?;
        input.set_type("file");
        let accept: Vec<String> = exts.iter().map(|e| format!(".{e}")).collect();
        input.set_accept(&accept.join(","));

        let on_change = {
            let input = input.clone();
            let finish = finish.clone();
            Closure::<dyn FnMut()>::new(move || {
                let Some(file) = input.files().and_then(|l| l.get(0)) else {
                    return finish(None);
                };
                let finish = finish.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    let buffer = wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await;
                    match buffer {
                        Ok(b) => {
                            let bytes = js_sys::Uint8Array::new(&b).to_vec();
                            let path = PathBuf::from(file.name());
                            files(|m| m.insert(path.clone(), bytes));
                            finish(Some(path));
                        }
                        Err(_) => finish(None),
                    }
                });
            })
        };
        input.add_event_listener_with_callback("change", on_change.as_ref().unchecked_ref())?;
        on_change.forget();
        // Dismissing the chooser fires `cancel` in current browsers.
        let on_cancel = Closure::<dyn FnMut()>::new(move || finish(None));
        input.add_event_listener_with_callback("cancel", on_cancel.as_ref().unchecked_ref())?;
        on_cancel.forget();
        input.click();
        Ok(())
    }
}
