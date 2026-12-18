//! The standalone app's own window frame. The window is made by the plugin framework, so its
//! native frame is changed after it opens:
//!
//! - macOS: the title bar is made transparent and as tall as the app bar (an empty unified
//!   toolbar does that), so the app bar runs under it and AppKit itself keeps the system's
//!   window buttons centred in it.
//! - Windows: the caption and border are removed (the window keeps its resize edges, snapping
//!   and shadow), and the app bar draws minimize, maximize and close.
//! - Linux (X11): the window manager is asked not to decorate the window, and the app bar draws
//!   the buttons. The right and bottom edges resize it.
//!
//! Moving the window by its app bar is done here on every platform: the window follows the
//! pointer while the bar is dragged, and double-clicking the bar maximizes it.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// What the app bar asks of the window this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WinCmd {
    Minimize,
    ToggleMaximize,
    Close,
    /// Start moving the window with the pointer, pressed at this point in the window.
    MoveStart(egui::Pos2),
    /// Start resizing from the right edge, the bottom edge, or both, pressed at this point.
    ResizeStart {
        at: egui::Pos2,
        right: bool,
        bottom: bool,
    },
    /// Follow the pointer.
    Track,
    /// The drag ended.
    TrackEnd,
}

/// Running on a phone: no window to move or close, and no room for the app mark and name.
pub const MOBILE: bool = cfg!(any(target_os = "android", target_os = "ios"));
/// Whether the app bar draws its own window buttons.
pub const OWN_BUTTONS: bool = !cfg!(any(
    target_os = "macos",
    target_os = "android",
    target_os = "ios",
    target_arch = "wasm32"
));
/// Whether the editor offers its own resize edges.
pub const OWN_RESIZE: bool = cfg!(target_os = "linux");
/// Room left at the start of the app bar for the system's window buttons.
/// The window buttons span x 18-80 with an 18 pt margin on their left, so the logo starts 18 pt
/// after them (88 + the bar's 10 pt margin).
pub const LEFT_INSET: f32 = if cfg!(target_os = "macos") { 88.0 } else { 0.0 };
/// The app bar's height where it must match the system title bar (macOS unified toolbar).
pub const BAR_HEIGHT: Option<f32> = if cfg!(target_os = "macos") {
    Some(52.0)
} else {
    None
};

/// Followed only by the standalone app's frame.
#[cfg_attr(not(feature = "standalone"), allow(dead_code))]
/// The close guard. While it is up, a request to close the window (its close button, Quit, or
/// Alt+F4 on Windows) is held back and reported to the editor instead, which asks about unsaved
/// changes. On Linux the window manager's own close (Alt+F4) is not caught: baseview handles it
/// before the app sees it.
static HOLD_CLOSE: AtomicBool = AtomicBool::new(false);
static CLOSE_ASKED: AtomicBool = AtomicBool::new(false);
type Wake = Box<dyn Fn() + Send>;
static WAKE: Mutex<Option<Wake>> = Mutex::new(None);

/// Hold back closing (true while there are unsaved changes), and how to wake the editor when
/// a close is held back.
#[cfg_attr(not(feature = "standalone"), allow(dead_code))]
pub fn hold_close(on: bool, wake: impl FnOnce() -> Wake) {
    HOLD_CLOSE.store(on, Ordering::Relaxed);
    let mut w = WAKE.lock().unwrap_or_else(|e| e.into_inner());
    if w.is_none() {
        *w = Some(wake());
    }
}

/// Whether a close was held back since the last call.
#[cfg_attr(not(feature = "standalone"), allow(dead_code))]
pub fn take_close_request() -> bool {
    CLOSE_ASKED.swap(false, Ordering::Relaxed)
}

/// Called when something asks the window to close. Returns true if the close is held back.
#[cfg_attr(not(feature = "standalone"), allow(dead_code))]
fn hold_back_close() -> bool {
    if !HOLD_CLOSE.load(Ordering::Relaxed) {
        return false;
    }
    CLOSE_ASKED.store(true, Ordering::Relaxed);
    if let Some(wake) = WAKE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        wake();
    }
    true
}

#[derive(Debug, Clone, Copy)]
#[cfg_attr(not(feature = "standalone"), allow(dead_code))]
enum Track {
    Move {
        cursor: (f64, f64),
        origin: (f64, f64),
    },
    Resize {
        cursor: (f64, f64),
        size: (f64, f64),
        right: bool,
        bottom: bool,
    },
}

/// Per-window state.
#[cfg_attr(not(feature = "standalone"), allow(dead_code))]
#[derive(Default)]
pub struct Chrome {
    applied: bool,
    track: Option<Track>,
}

impl Chrome {
    /// Called every frame with the native window: applies the frame once, keeps the macOS
    /// buttons in place, and carries out the app bar's commands.
    #[cfg(feature = "standalone")]
    pub fn frame(
        &mut self,
        window: &impl raw_window_handle::HasWindowHandle,
        bar_height: f32,
        pointer: Option<egui::Pos2>,
        pixels_per_point: f32,
        cmds: &[WinCmd],
    ) {
        let Ok(handle) = window.window_handle() else {
            return;
        };
        let h = handle.as_raw();
        // The pointer on the screen: the window's origin plus the pointer within it. Native
        // window units are points on macOS and pixels elsewhere.
        let scale = if cfg!(target_os = "macos") {
            1.0
        } else {
            pixels_per_point as f64
        };
        let on_screen = |p: Option<egui::Pos2>| {
            let p = p?;
            let o = sys::origin(h)?;
            Some((o.0 + p.x as f64 * scale, o.1 + p.y as f64 * scale))
        };
        let screen_pointer = || on_screen(pointer);
        if !self.applied {
            self.applied = sys::decorate(h);
        }
        sys::each_frame(h, bar_height);
        for cmd in cmds {
            match *cmd {
                WinCmd::Minimize => sys::minimize(h),
                WinCmd::ToggleMaximize => sys::toggle_maximize(h),
                WinCmd::Close => {
                    if !hold_back_close() {
                        sys::close(h);
                    }
                }
                WinCmd::MoveStart(at) => {
                    self.track = on_screen(Some(at))
                        .zip(sys::origin(h))
                        .map(|(cursor, origin)| Track::Move { cursor, origin });
                }
                WinCmd::ResizeStart { at, right, bottom } => {
                    self.track =
                        on_screen(Some(at))
                            .zip(sys::size(h))
                            .map(|(cursor, size)| Track::Resize {
                                cursor,
                                size,
                                right,
                                bottom,
                            });
                }
                WinCmd::Track => {
                    let (Some(t), Some(c)) = (self.track, screen_pointer()) else {
                        continue;
                    };
                    match t {
                        Track::Move { cursor, origin } => {
                            sys::set_origin(
                                h,
                                (origin.0 + c.0 - cursor.0, origin.1 + c.1 - cursor.1),
                            );
                        }
                        Track::Resize {
                            cursor,
                            size,
                            right,
                            bottom,
                        } => {
                            let w = if right {
                                size.0 + c.0 - cursor.0
                            } else {
                                size.0
                            };
                            let hgt = if bottom {
                                size.1 + c.1 - cursor.1
                            } else {
                                size.1
                            };
                            sys::set_size(h, (w.max(400.0), hgt.max(300.0)));
                        }
                    }
                }
                WinCmd::TrackEnd => self.track = None,
            }
        }
    }

    #[cfg(not(feature = "standalone"))]
    pub fn frame<W>(
        &mut self,
        _window: &W,
        _bar_height: f32,
        _pointer: Option<egui::Pos2>,
        _pixels_per_point: f32,
        _cmds: &[WinCmd],
    ) {
    }

    pub fn tracking(&self) -> bool {
        self.track.is_some()
    }
}

/// Set a string property on an X11 window.
#[cfg(all(feature = "standalone", target_os = "linux"))]
pub fn set_x11_string(window: u32, name: &str, value: &str) {
    sys::set_string(window, name, value);
}

#[cfg(all(feature = "standalone", target_os = "macos"))]
mod sys {
    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{
        NSApplication, NSEvent, NSEventModifierFlags, NSEventType, NSTitlebarSeparatorStyle,
        NSToolbar, NSView, NSWindow, NSWindowStyleMask, NSWindowTitleVisibility,
        NSWindowToolbarStyle,
    };
    use objc2_foundation::{NSPoint, ns_string};
    use raw_window_handle::RawWindowHandle;

    fn window(h: RawWindowHandle) -> Option<Retained<NSWindow>> {
        MainThreadMarker::new()?;
        let RawWindowHandle::AppKit(h) = h else {
            return None;
        };
        // SAFETY: the handle names the editor's live NSView, and we are on the main thread.
        let view: &NSView = unsafe { h.ns_view.cast().as_ref() };
        view.window()
    }

    pub fn decorate(h: RawWindowHandle) -> bool {
        let (Some(mtm), Some(w)) = (MainThreadMarker::new(), window(h)) else {
            return false;
        };
        w.setStyleMask(w.styleMask() | NSWindowStyleMask::FullSizeContentView);
        w.setTitlebarAppearsTransparent(true);
        w.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        // An empty unified toolbar makes the title bar 52 points tall, with the window buttons
        // centred in it, and AppKit keeps them there through resizes and full screen.
        let toolbar = NSToolbar::initWithIdentifier(NSToolbar::alloc(mtm), ns_string!("numerals"));
        w.setToolbar(Some(&toolbar));
        w.setToolbarStyle(NSWindowToolbarStyle::Unified);
        w.setTitlebarSeparatorStyle(NSTitlebarSeparatorStyle::None);
        // The app bar moves the window itself, and only from its background: AppKit would
        // otherwise move it from any press in the title bar area, controls included.
        w.setMovable(false);
        guard_close(&w);
        true
    }

    /// baseview's `windowShouldClose:` always lets the window close. Wrap it, so the close
    /// guard can hold a close back (the close button, ⌘W and Quit all come through here).
    fn guard_close(w: &NSWindow) {
        use objc2::runtime::{AnyObject, Bool, Imp, Sel};
        use objc2::{msg_send, sel};
        use std::sync::OnceLock;
        static ORIGINAL: OnceLock<Imp> = OnceLock::new();

        unsafe extern "C-unwind" fn should_close(
            this: *mut AnyObject,
            cmd: Sel,
            sender: *mut AnyObject,
        ) -> Bool {
            if super::hold_back_close() {
                return Bool::NO;
            }
            let Some(original) = ORIGINAL.get() else {
                return Bool::YES;
            };
            // SAFETY: `original` is the method's own implementation, which has this signature.
            unsafe {
                let f: unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> Bool =
                    std::mem::transmute(*original);
                f(this, cmd, sender)
            }
        }

        if ORIGINAL.get().is_some() {
            return;
        }
        // SAFETY: reading the delegate of a live window on the main thread.
        let delegate: *mut AnyObject = unsafe { msg_send![w, delegate] };
        // SAFETY: a non-null delegate is a live object.
        let Some(delegate) = (unsafe { delegate.as_ref() }) else {
            return;
        };
        let Some(method) = delegate.class().instance_method(sel!(windowShouldClose:)) else {
            return;
        };
        type ShouldClose = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> Bool;
        let ours: ShouldClose = should_close;
        // SAFETY: the replacement has the method's signature (self, _cmd, sender) -> BOOL, and
        // it calls the original, kept above, for everything it does not hold back.
        let original =
            unsafe { method.set_implementation(std::mem::transmute::<ShouldClose, Imp>(ours)) };
        let _ = ORIGINAL.set(original);
    }

    pub fn each_frame(_h: RawWindowHandle, _bar_height: f32) {}

    /// The window, carried to the main queue. It is only touched (and dropped) there.
    struct MainOnly(Retained<NSWindow>);
    // SAFETY: created on the main thread and used and dropped only in a job that
    // `defer::after_frame` runs on the main thread.
    unsafe impl Send for MainOnly {}

    /// Run `f` on the window after this frame: zooming, minimising, closing and moving (onto a
    /// screen with another scale) make AppKit send the window events at once, which must not
    /// happen while egui is drawing.
    fn later(h: RawWindowHandle, f: impl FnOnce(&NSWindow) + Send + 'static) {
        if let Some(w) = window(h) {
            let w = MainOnly(w);
            super::super::defer::after_frame(move || {
                let w = w;
                f(&w.0);
            });
        }
    }

    pub fn minimize(h: RawWindowHandle) {
        later(h, |w| w.miniaturize(None));
    }

    pub fn toggle_maximize(h: RawWindowHandle) {
        later(h, |w| w.zoom(None));
    }

    pub fn close(h: RawWindowHandle) {
        later(h, |w| {
            w.performClose(None);
            // Closing the window stops the app's run loop, but AppKit only notices after the
            // next event, and this runs outside one: post an empty event to wake it.
            if let Some(mtm) = MainThreadMarker::new()
                && let Some(ev) = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
                    NSEventType::ApplicationDefined,
                    NSPoint::new(0.0, 0.0),
                    NSEventModifierFlags::empty(),
                    0.0,
                    0,
                    None,
                    0,
                    0,
                    0,
                )
            {
                NSApplication::sharedApplication(mtm).postEvent_atStart(&ev, false);
            }
        });
    }

    pub fn origin(h: RawWindowHandle) -> Option<(f64, f64)> {
        window(h).map(|w| {
            let f = w.frame();
            (f.origin.x, -f.origin.y)
        })
    }

    pub fn set_origin(h: RawWindowHandle, (x, y): (f64, f64)) {
        later(h, move |w| w.setFrameOrigin(NSPoint::new(x, -y)));
    }

    pub fn size(_h: RawWindowHandle) -> Option<(f64, f64)> {
        None
    }

    pub fn set_size(_h: RawWindowHandle, _size: (f64, f64)) {}
}

#[cfg(all(feature = "standalone", target_os = "windows"))]
mod sys {
    use raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea;
    use windows_sys::Win32::UI::Controls::MARGINS;
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    fn hwnd(h: RawWindowHandle) -> Option<HWND> {
        match h {
            RawWindowHandle::Win32(h) => Some(h.hwnd.get() as HWND),
            _ => None,
        }
    }

    const EDGE: i32 = 6;

    unsafe extern "system" fn subclass(
        hwnd: HWND,
        msg: u32,
        wp: WPARAM,
        lp: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        // SAFETY: called by Windows with a live window and the documented message arguments.
        unsafe {
            match msg {
                WM_NCCALCSIZE if wp != 0 => {
                    // The client area takes the whole window. A maximized window hangs over the
                    // screen by its border, so pull it back in.
                    if IsZoomed(hwnd) != 0 {
                        let p = &mut *(lp as *mut NCCALCSIZE_PARAMS);
                        let b =
                            GetSystemMetrics(SM_CXSIZEFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER);
                        p.rgrc[0].left += b;
                        p.rgrc[0].top += b;
                        p.rgrc[0].right -= b;
                        p.rgrc[0].bottom -= b;
                    }
                    0
                }
                WM_NCHITTEST => {
                    let x = (lp & 0xffff) as i16 as i32;
                    let y = ((lp >> 16) & 0xffff) as i16 as i32;
                    let mut r: RECT = std::mem::zeroed();
                    GetWindowRect(hwnd, &mut r);
                    if IsZoomed(hwnd) != 0 {
                        return HTCLIENT as LRESULT;
                    }
                    let left = x < r.left + EDGE;
                    let right = x >= r.right - EDGE;
                    let top = y < r.top + EDGE;
                    let bottom = y >= r.bottom - EDGE;
                    let hit = match (left, right, top, bottom) {
                        (true, _, true, _) => HTTOPLEFT,
                        (_, true, true, _) => HTTOPRIGHT,
                        (true, _, _, true) => HTBOTTOMLEFT,
                        (_, true, _, true) => HTBOTTOMRIGHT,
                        (true, ..) => HTLEFT,
                        (_, true, ..) => HTRIGHT,
                        (_, _, true, _) => HTTOP,
                        (.., true) => HTBOTTOM,
                        _ => HTCLIENT,
                    };
                    hit as LRESULT
                }
                WM_CLOSE if super::hold_back_close() => 0,
                WM_APPLY_FRAME => {
                    apply_frame(hwnd);
                    0
                }
                WM_MOVE_TO => {
                    let x = (lp & 0xffff) as u16 as i16 as i32;
                    let y = ((lp >> 16) & 0xffff) as u16 as i16 as i32;
                    SetWindowPos(
                        hwnd,
                        std::ptr::null_mut(),
                        x,
                        y,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                    0
                }
                _ => DefSubclassProc(hwnd, msg, wp, lp),
            }
        }
    }

    /// Posted by `decorate`, so the frame change (which sends WM_SIZE at once) happens after
    /// the egui frame that asked for it.
    const WM_APPLY_FRAME: u32 = WM_APP + 1;
    /// Posted by `set_origin` with the new top-left corner packed into `lParam`.
    const WM_MOVE_TO: u32 = WM_APP + 2;

    /// # Safety
    /// `hwnd` must be a live window on this thread.
    unsafe fn apply_frame(hwnd: HWND) {
        // SAFETY: as the caller promises.
        unsafe {
            // A one-pixel frame keeps the system shadow.
            let m = MARGINS {
                cxLeftWidth: 0,
                cxRightWidth: 0,
                cyTopHeight: 1,
                cyBottomHeight: 0,
            };
            DwmExtendFrameIntoClientArea(hwnd, &m);
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    /// Post a system command, so the window changes after this egui frame rather than inside it.
    fn post_command(h: RawWindowHandle, cmd: u32) {
        if let Some(hwnd) = hwnd(h) {
            // SAFETY: posting to a live window; handled after this frame.
            unsafe { PostMessageW(hwnd, WM_SYSCOMMAND, cmd as WPARAM, 0) };
        }
    }

    pub fn decorate(h: RawWindowHandle) -> bool {
        let Some(hwnd) = hwnd(h) else {
            return false;
        };
        // SAFETY: the handle names the editor's live window, and this is its thread.
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
            SetWindowLongPtrW(
                hwnd,
                GWL_STYLE,
                (style | WS_THICKFRAME | WS_CAPTION | WS_MINIMIZEBOX | WS_MAXIMIZEBOX) as isize,
            );
            SetWindowSubclass(hwnd, Some(subclass), 1, 0);
            PostMessageW(hwnd, WM_APPLY_FRAME, 0, 0);
        }
        true
    }

    pub fn each_frame(_h: RawWindowHandle, _bar_height: f32) {}

    pub fn minimize(h: RawWindowHandle) {
        post_command(h, SC_MINIMIZE);
    }

    pub fn toggle_maximize(h: RawWindowHandle) {
        let Some(hwnd) = hwnd(h) else { return };
        // SAFETY: reads the state of a live window.
        let zoomed = unsafe { IsZoomed(hwnd) } != 0;
        post_command(h, if zoomed { SC_RESTORE } else { SC_MAXIMIZE });
    }

    pub fn close(h: RawWindowHandle) {
        if let Some(hwnd) = hwnd(h) {
            // SAFETY: posting to a live window; handled after this frame.
            unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
        }
    }

    pub fn origin(h: RawWindowHandle) -> Option<(f64, f64)> {
        let hwnd = hwnd(h)?;
        // SAFETY: writes one RECT for a live window.
        unsafe {
            let mut r: RECT = std::mem::zeroed();
            (GetWindowRect(hwnd, &mut r) != 0).then_some((r.left as f64, r.top as f64))
        }
    }

    /// Moves after this frame: a move onto a screen with another scale sends WM_DPICHANGED
    /// and WM_SIZE at once.
    pub fn set_origin(h: RawWindowHandle, (x, y): (f64, f64)) {
        if let Some(hwnd) = hwnd(h) {
            let x = (x.round() as i32).clamp(i16::MIN as i32, i16::MAX as i32) as i16 as u16;
            let y = (y.round() as i32).clamp(i16::MIN as i32, i16::MAX as i32) as i16 as u16;
            let lp = (x as u32 | ((y as u32) << 16)) as LPARAM;
            // SAFETY: posting to a live window; handled after this frame.
            unsafe { PostMessageW(hwnd, WM_MOVE_TO, 0, lp) };
        }
    }

    pub fn size(_h: RawWindowHandle) -> Option<(f64, f64)> {
        None
    }

    pub fn set_size(_h: RawWindowHandle, _size: (f64, f64)) {}
}

#[cfg(all(feature = "standalone", target_os = "linux"))]
mod sys {
    use raw_window_handle::RawWindowHandle;
    use std::cell::RefCell;
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{
        Atom, ClientMessageEvent, ConfigureWindowAux, ConnectionExt as _, EventMask, PropMode,
        Window,
    };
    use x11rb::rust_connection::RustConnection;
    use x11rb::wrapper::ConnectionExt as _;

    struct X {
        conn: RustConnection,
        root: Window,
    }

    thread_local! {
        static X11: RefCell<Option<Option<X>>> = const { RefCell::new(None) };
    }

    /// Runs `f` with a connection of our own to the X server (opened once).
    fn with<R>(f: impl FnOnce(&X) -> Option<R>) -> Option<R> {
        X11.with(|x| {
            let mut x = x.borrow_mut();
            let x = x.get_or_insert_with(|| {
                let (conn, screen) = RustConnection::connect(None).ok()?;
                let root = conn.setup().roots.get(screen)?.root;
                Some(X { conn, root })
            });
            x.as_ref().and_then(f)
        })
    }

    fn win(h: RawWindowHandle) -> Option<Window> {
        match h {
            RawWindowHandle::Xlib(h) => Some(h.window as Window),
            RawWindowHandle::Xcb(h) => Some(h.window.get()),
            _ => None,
        }
    }

    fn atom(x: &X, name: &str) -> Option<Atom> {
        Some(
            x.conn
                .intern_atom(false, name.as_bytes())
                .ok()?
                .reply()
                .ok()?
                .atom,
        )
    }

    fn send_root(x: &X, w: Window, kind: &str, data: [u32; 5]) -> Option<()> {
        let ev = ClientMessageEvent::new(32, w, atom(x, kind)?, data);
        x.conn
            .send_event(
                false,
                x.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                ev,
            )
            .ok()?;
        x.conn.flush().ok()
    }

    pub fn decorate(h: RawWindowHandle) -> bool {
        let Some(w) = win(h) else {
            return false;
        };
        with(|x| {
            let hints = atom(x, "_MOTIF_WM_HINTS")?;
            // flags: decorations; decorations: none.
            x.conn
                .change_property32(PropMode::REPLACE, w, hints, hints, &[2, 0, 0, 0, 0])
                .ok()?;
            x.conn.flush().ok()
        })
        .is_some()
    }

    pub fn each_frame(_h: RawWindowHandle, _bar_height: f32) {}

    /// Set a UTF-8 string property on a window (for the global menu's address).
    pub fn set_string(w: Window, name: &str, value: &str) {
        with(|x| {
            let prop = atom(x, name)?;
            let utf8 = atom(x, "UTF8_STRING")?;
            x.conn
                .change_property8(PropMode::REPLACE, w, prop, utf8, value.as_bytes())
                .ok()?;
            x.conn.flush().ok()
        });
    }

    pub fn minimize(h: RawWindowHandle) {
        if let Some(w) = win(h) {
            // IconicState.
            with(|x| send_root(x, w, "WM_CHANGE_STATE", [3, 0, 0, 0, 0]));
        }
    }

    pub fn toggle_maximize(h: RawWindowHandle) {
        if let Some(w) = win(h) {
            with(|x| {
                let v = atom(x, "_NET_WM_STATE_MAXIMIZED_VERT")?;
                let hz = atom(x, "_NET_WM_STATE_MAXIMIZED_HORZ")?;
                // 2 = toggle; 1 = sent by an application.
                send_root(x, w, "_NET_WM_STATE", [2, v, hz, 1, 0])
            });
        }
    }

    pub fn close(h: RawWindowHandle) {
        if let Some(w) = win(h) {
            with(|x| {
                let delete = atom(x, "WM_DELETE_WINDOW")?;
                let ev =
                    ClientMessageEvent::new(32, w, atom(x, "WM_PROTOCOLS")?, [delete, 0, 0, 0, 0]);
                x.conn.send_event(false, w, EventMask::NO_EVENT, ev).ok()?;
                x.conn.flush().ok()
            });
        }
    }

    pub fn origin(h: RawWindowHandle) -> Option<(f64, f64)> {
        let w = win(h)?;
        with(|x| {
            let t = x
                .conn
                .translate_coordinates(w, x.root, 0, 0)
                .ok()?
                .reply()
                .ok()?;
            Some((t.dst_x as f64, t.dst_y as f64))
        })
    }

    pub fn set_origin(h: RawWindowHandle, (px, py): (f64, f64)) {
        if let Some(w) = win(h) {
            with(|x| {
                let aux = ConfigureWindowAux::new()
                    .x(px.round() as i32)
                    .y(py.round() as i32);
                x.conn.configure_window(w, &aux).ok()?;
                x.conn.flush().ok()
            });
        }
    }

    pub fn size(h: RawWindowHandle) -> Option<(f64, f64)> {
        let w = win(h)?;
        with(|x| {
            let g = x.conn.get_geometry(w).ok()?.reply().ok()?;
            Some((g.width as f64, g.height as f64))
        })
    }

    pub fn set_size(h: RawWindowHandle, (sw, sh): (f64, f64)) {
        if let Some(w) = win(h) {
            with(|x| {
                let aux = ConfigureWindowAux::new()
                    .width(sw.round() as u32)
                    .height(sh.round() as u32);
                x.conn.configure_window(w, &aux).ok()?;
                x.conn.flush().ok()
            });
        }
    }
}

#[cfg(all(
    feature = "standalone",
    not(any(target_os = "macos", target_os = "windows", target_os = "linux"))
))]
mod sys {
    use raw_window_handle::RawWindowHandle;
    pub fn decorate(_h: RawWindowHandle) -> bool {
        true
    }
    pub fn each_frame(_h: RawWindowHandle, _bar_height: f32) {}
    pub fn minimize(_h: RawWindowHandle) {}
    pub fn toggle_maximize(_h: RawWindowHandle) {}
    pub fn close(_h: RawWindowHandle) {}
    pub fn origin(_h: RawWindowHandle) -> Option<(f64, f64)> {
        None
    }
    pub fn set_origin(_h: RawWindowHandle, _p: (f64, f64)) {}
    pub fn size(_h: RawWindowHandle) -> Option<(f64, f64)> {
        None
    }
    pub fn set_size(_h: RawWindowHandle, _s: (f64, f64)) {}
}
