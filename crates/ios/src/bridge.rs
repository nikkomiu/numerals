//! What the editor asks of iOS: the app's folder, the share sheet and the file picker.

use dispatch2::DispatchQueue;
use numerals::host::bridge::{self, Bridge};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSString, NSURL};
use objc2_ui_kit::{
    UIActivityViewController, UIApplication, UIDocumentPickerDelegate,
    UIDocumentPickerViewController, UIViewController,
};
use objc2_uniform_type_identifiers::UTType;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

pub fn install() {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let files = home.join("Library/Application Support/Numerals");
    if let Err(e) = std::fs::create_dir_all(&files) {
        eprintln!("could not make {}: {e}", files.display());
    }
    bridge::install(Box::new(Ios { files }));
}

struct Ios {
    files: PathBuf,
}

impl Bridge for Ios {
    fn files_dir(&self) -> PathBuf {
        self.files.clone()
    }

    fn share(&self, path: &Path, _mime: &str) {
        let path = path.to_string_lossy().into_owned();
        DispatchQueue::main().exec_async(move || share_sheet(&path));
    }

    fn pick(&self, mimes: &[&str]) -> Option<PathBuf> {
        // The picker answers on the main thread, so waiting there would never end.
        if MainThreadMarker::new().is_some() {
            return None;
        }
        let (tx, rx) = channel();
        let mime = mimes.first().copied().unwrap_or("*/*").to_string();
        DispatchQueue::main().exec_async(move || show_picker(&mime, tx));
        rx.recv_timeout(Duration::from_secs(600)).ok().flatten()
    }
}

/// The view controller on top, which is the one that can present another.
fn top_controller(mtm: MainThreadMarker) -> Option<Retained<UIViewController>> {
    // winit makes one window and no scenes, so the key window is the app's.
    #[allow(deprecated)]
    let window = UIApplication::sharedApplication(mtm).keyWindow()?;
    let mut top = window.rootViewController()?;
    while let Some(next) = top.presentedViewController() {
        top = next;
    }
    Some(top)
}

fn share_sheet(path: &str) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some(top) = top_controller(mtm) else {
        return;
    };
    let url = NSURL::fileURLWithPath(&NSString::from_str(path));
    let items = NSArray::from_retained_slice(&[Retained::into_super(Retained::into_super(url))]);
    // SAFETY: a file URL is an item the share sheet accepts.
    let sheet = unsafe {
        UIActivityViewController::initWithActivityItems_applicationActivities(
            UIActivityViewController::alloc(mtm),
            &items,
            None,
        )
    };
    // An iPad shows the sheet as a popover and needs something to point it at.
    if let (Some(popover), Some(view)) = (sheet.popoverPresentationController(), top.view()) {
        popover.setSourceView(Some(&view));
        popover.setSourceRect(view.bounds());
    }
    top.presentViewController_animated_completion(&sheet, true, None);
}

struct Answer(RefCell<Option<Sender<Option<PathBuf>>>>);

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and `PickerDelegate` has no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Answer]
    struct PickerDelegate;

    unsafe impl NSObjectProtocol for PickerDelegate {}

    unsafe impl UIDocumentPickerDelegate for PickerDelegate {
        #[unsafe(method(documentPicker:didPickDocumentsAtURLs:))]
        fn picked(&self, _picker: &UIDocumentPickerViewController, urls: &NSArray<NSURL>) {
            let path = urls
                .firstObject()
                .and_then(|url| url.path())
                .map(|p| PathBuf::from(p.to_string()));
            self.answer(path);
        }

        #[unsafe(method(documentPickerWasCancelled:))]
        fn cancelled(&self, _picker: &UIDocumentPickerViewController) {
            self.answer(None);
        }
    }
);

impl PickerDelegate {
    fn new(mtm: MainThreadMarker, tx: Sender<Option<PathBuf>>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Answer(RefCell::new(Some(tx))));
        // SAFETY: NSObject's designated initialiser.
        unsafe { msg_send![super(this), init] }
    }

    fn answer(&self, path: Option<PathBuf>) {
        if let Some(tx) = self.ivars().0.borrow_mut().take() {
            let _ = tx.send(path);
        }
    }
}

thread_local! {
    /// The picker holds its delegate weakly, so it is kept here until the next one.
    static DELEGATE: RefCell<Option<Retained<PickerDelegate>>> = const { RefCell::new(None) };
}

fn show_picker(mime: &str, tx: Sender<Option<PathBuf>>) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some(top) = top_controller(mtm) else {
        return;
    };
    let kind = UTType::typeWithMIMEType(&NSString::from_str(mime))
        .or_else(|| UTType::typeWithIdentifier(&NSString::from_str("public.data")));
    let Some(kind) = kind else {
        return;
    };
    // A copy lands in the app's own temporary folder, readable without security scoping.
    let picker = UIDocumentPickerViewController::initForOpeningContentTypes_asCopy(
        UIDocumentPickerViewController::alloc(mtm),
        &NSArray::from_retained_slice(&[kind]),
        true,
    );
    let delegate = PickerDelegate::new(mtm, tx);
    picker.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    DELEGATE.with(|d| *d.borrow_mut() = Some(delegate));
    top.presentViewController_animated_completion(&picker, true, None);
}
