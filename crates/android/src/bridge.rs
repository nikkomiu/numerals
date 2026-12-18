//! What the editor asks of Android: the app's folder, the share sheet and the file picker. The
//! last two are Java (`NumeralsActivity`); this calls them through JNI.

use android_activity::AndroidApp;
use jni::objects::{JClass, JObject, JString, JValue};
use jni::{JNIEnv, JavaVM, NativeMethod};
use numerals::host::bridge::{self, Bridge};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

/// Where `NumeralsActivity.onActivityResult` sends the picked file.
static PICK: Mutex<Option<Sender<Option<PathBuf>>>> = Mutex::new(None);

/// The activity (a JNI global reference owned by the runtime), as an address.
static ACTIVITY: AtomicUsize = AtomicUsize::new(0);

pub fn install(app: &AndroidApp) {
    ACTIVITY.store(app.activity_as_ptr() as usize, Ordering::Release);
    let files = app
        .internal_data_path()
        .unwrap_or_else(|| PathBuf::from("/data/local/tmp"));
    bridge::install(Box::new(Android { files }));
    if with_activity(|env, activity| {
        let class = env.get_object_class(activity)?;
        env.register_native_methods(
            class,
            &[NativeMethod {
                name: "onPicked".into(),
                sig: "(Ljava/lang/String;)V".into(),
                fn_ptr: on_picked as *mut std::ffi::c_void,
            }],
        )
    })
    .is_none()
    {
        log::error!("could not register the file picker callback");
    }
}

struct Android {
    files: PathBuf,
}

impl Bridge for Android {
    fn files_dir(&self) -> PathBuf {
        self.files.clone()
    }

    fn share(&self, path: &Path, mime: &str) {
        let path = path.to_string_lossy().into_owned();
        let mime = mime.to_string();
        with_activity(|env, activity| {
            let path = env.new_string(path)?;
            let mime = env.new_string(mime)?;
            env.call_method(
                activity,
                "share",
                "(Ljava/lang/String;Ljava/lang/String;)V",
                &[JValue::Object(&path), JValue::Object(&mime)],
            )
            .map(|_| ())
        });
    }

    fn pick(&self, mimes: &[&str]) -> Option<PathBuf> {
        let (tx, rx) = channel();
        *PICK.lock().ok()? = Some(tx);
        let mime = mimes.first().copied().unwrap_or("*/*").to_string();
        with_activity(|env, activity| {
            let mime = env.new_string(mime)?;
            env.call_method(
                activity,
                "pick",
                "(Ljava/lang/String;)V",
                &[JValue::Object(&mime)],
            )
            .map(|_| ())
        })?;
        let answer = rx.recv_timeout(Duration::from_secs(600)).ok().flatten();
        *PICK.lock().ok()? = None;
        answer
    }
}

/// Run `f` with the activity on a thread attached to the JVM.
fn with_activity<R>(f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<R>) -> Option<R> {
    let ctx = ndk_context::android_context();
    // SAFETY: the pointers come from the Android runtime and stay valid for the process.
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    // SAFETY: a global reference to the activity, owned by the runtime; not freed here.
    let activity =
        unsafe { JObject::from_raw(ACTIVITY.load(Ordering::Acquire) as jni::sys::jobject) };
    match f(&mut env, &activity) {
        Ok(v) => Some(v),
        Err(e) => {
            log::error!("JNI call failed: {e}");
            let _ = env.exception_clear();
            None
        }
    }
}

/// `NumeralsActivity.onPicked(String)`: the path of the file copied to the cache, or null if
/// the picker was cancelled.
extern "system" fn on_picked(mut env: JNIEnv, _class: JClass, path: JString) {
    let path = if path.is_null() {
        None
    } else {
        env.get_string(&path)
            .ok()
            .map(|s| PathBuf::from(String::from(s)))
    };
    if let Some(tx) = PICK.lock().ok().and_then(|g| g.clone()) {
        let _ = tx.send(path);
    }
}
