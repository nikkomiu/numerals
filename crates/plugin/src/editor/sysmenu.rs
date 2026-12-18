//! The File and Edit menus in the system's own menu bar (standalone app only).
//!
//! - macOS: the screen's menu bar, with the app menu (About, Settings…, Hide, Quit), File,
//!   Edit and Window. AppKit handles the ⌘ shortcuts.
//! - Linux: a desktop's global menu (KDE Plasma's Global Menu, Unity, and others) through the
//!   `com.canonical.dbusmenu` protocol, registered with `com.canonical.AppMenu.Registrar` and
//!   the KDE window properties. With no registrar running, there is no system menu and the app
//!   bar keeps its own menus.
//!
//! Chosen commands queue up here and the editor takes them on its next frame.

use super::menus::{Menu, MenuCmd};
use crate::host::RepaintNotifier;
use std::sync::Mutex;

static PENDING: Mutex<Vec<MenuCmd>> = Mutex::new(Vec::new());
static REPAINT: Mutex<Option<RepaintNotifier>> = Mutex::new(None);

#[cfg_attr(
    not(all(feature = "standalone", any(target_os = "macos", target_os = "linux"))),
    allow(dead_code)
)]
fn push(cmd: MenuCmd) {
    PENDING.lock().unwrap_or_else(|e| e.into_inner()).push(cmd);
    if let Some(r) = REPAINT.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        r.request_repaint();
    }
}

/// A menu bar of the system's, once installed.
pub struct SystemMenu {
    #[cfg_attr(
        not(all(feature = "standalone", any(target_os = "macos", target_os = "linux"))),
        allow(dead_code)
    )]
    shown: Vec<Menu>,
    #[cfg(all(feature = "standalone", any(target_os = "macos", target_os = "linux")))]
    inner: imp::Inner,
}

impl SystemMenu {
    /// Put `menus` in the system menu bar for this window, if the platform has one.
    #[allow(unused_variables)]
    pub fn install(
        window: &impl raw_window_handle_compat::HasWindowHandle,
        menus: &[Menu],
        repaint: Option<RepaintNotifier>,
    ) -> Option<SystemMenu> {
        *REPAINT.lock().unwrap_or_else(|e| e.into_inner()) = repaint;
        #[cfg(all(feature = "standalone", any(target_os = "macos", target_os = "linux")))]
        {
            let handle = window.window_handle().ok()?.as_raw();
            let inner = imp::Inner::install(handle, menus)?;
            Some(SystemMenu {
                shown: menus.to_vec(),
                inner,
            })
        }
        #[cfg(not(all(feature = "standalone", any(target_os = "macos", target_os = "linux"))))]
        None
    }

    /// Show `menus` if they changed (labels, enabled items).
    #[allow(unused_variables)]
    pub fn update(&mut self, menus: &[Menu]) {
        #[cfg(all(feature = "standalone", any(target_os = "macos", target_os = "linux")))]
        if self.shown != menus {
            self.inner.update(menus);
            self.shown = menus.to_vec();
        }
    }

    /// Commands chosen since the last call.
    pub fn take(&mut self) -> Vec<MenuCmd> {
        std::mem::take(&mut *PENDING.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Whether the system shows the app's own menu (About, Settings…, Quit).
    pub fn has_app_menu(&self) -> bool {
        cfg!(target_os = "macos")
    }

    /// Whether the system menu handles the ⌘ shortcuts itself.
    pub fn handles_shortcuts(&self) -> bool {
        cfg!(target_os = "macos")
    }

    /// Show the system's About panel, if it has one.
    pub fn about(&self) {
        #[cfg(all(feature = "standalone", target_os = "macos"))]
        imp::about();
    }
}

/// `raw-window-handle` is only a dependency of the standalone app; the plugin build sees a
/// stand-in trait so the signatures above stay the same.
pub mod raw_window_handle_compat {
    #[cfg(feature = "standalone")]
    pub use raw_window_handle::HasWindowHandle;
    #[cfg(not(feature = "standalone"))]
    pub trait HasWindowHandle {}
    #[cfg(not(feature = "standalone"))]
    impl<T> HasWindowHandle for T {}
}

#[cfg(all(feature = "standalone", target_os = "macos"))]
mod imp {
    use super::super::menus::{Item, Menu, MenuCmd};
    use super::push;
    use objc2::rc::Retained;
    use objc2::runtime::{NSObject, NSObjectProtocol, Sel};
    use objc2::{ClassType, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{NSApplication, NSEventModifierFlags, NSMenu, NSMenuItem};
    use objc2_foundation::{NSProcessInfo, NSString};
    use raw_window_handle::RawWindowHandle;

    define_class!(
        // SAFETY: NSObject has no subclassing requirements, and this class has no Drop.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "NumeralsMenuTarget"]
        struct MenuTarget;

        impl MenuTarget {
            #[unsafe(method(numeralsMenu:))]
            fn numerals_menu(&self, sender: &NSMenuItem) {
                if let Some(cmd) = MenuCmd::from_id(sender.tag() as i64) {
                    push(cmd);
                }
            }
        }

        unsafe impl NSObjectProtocol for MenuTarget {}
    );

    impl MenuTarget {
        fn new(mtm: MainThreadMarker) -> Retained<Self> {
            // SAFETY: plain NSObject initialisation.
            unsafe { msg_send![Self::alloc(mtm), init] }
        }
    }

    thread_local! {
        /// The menu items' target. AppKit holds targets weakly, so it lives here (on the main
        /// thread, where AppKit objects must stay) for as long as the app runs.
        static TARGET: std::cell::OnceCell<Retained<MenuTarget>> = const { std::cell::OnceCell::new() };
    }

    fn target(mtm: MainThreadMarker) -> Retained<MenuTarget> {
        TARGET.with(|t| t.get_or_init(|| MenuTarget::new(mtm)).clone())
    }

    pub struct Inner;

    fn item(
        mtm: MainThreadMarker,
        title: &str,
        action: Option<Sel>,
        key: &str,
    ) -> Retained<NSMenuItem> {
        // SAFETY: a new menu item with a valid selector (or none).
        unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &NSString::from_str(title),
                action,
                &NSString::from_str(key),
            )
        }
    }

    /// A section heading: the system's own on macOS 14 and later, else a greyed-out item.
    fn header(mtm: MainThreadMarker, title: &str) -> Retained<NSMenuItem> {
        let sel = sel!(sectionHeaderWithTitle:);
        // SAFETY: asking a class whether it has a class method.
        let has: bool = unsafe { msg_send![NSMenuItem::class(), respondsToSelector: sel] };
        let title = NSString::from_str(title);
        if has {
            NSMenuItem::sectionHeaderWithTitle(&title, mtm)
        } else {
            let it = item(mtm, "", None, "");
            it.setTitle(&title);
            it.setEnabled(false);
            it
        }
    }

    fn submenu(mtm: MainThreadMarker, bar: &NSMenu, title: &str) -> Retained<NSMenu> {
        let m = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title));
        m.setAutoenablesItems(false);
        let holder = item(mtm, title, None, "");
        holder.setSubmenu(Some(&m));
        bar.addItem(&holder);
        m
    }

    impl Inner {
        pub fn install(_h: RawWindowHandle, menus: &[Menu]) -> Option<Inner> {
            let mtm = MainThreadMarker::new()?;
            // The menu bar shows the process name in bold. Outside an app bundle (as when run
            // from a build folder) that is the lower-case binary name, so give it the app's.
            NSProcessInfo::processInfo().setProcessName(&NSString::from_str("Numerals"));
            let inner = Inner;
            inner.build(mtm, menus);
            Some(inner)
        }

        pub fn update(&mut self, menus: &[Menu]) {
            if let Some(mtm) = MainThreadMarker::new() {
                self.build(mtm, menus);
            }
        }

        fn action(
            &self,
            mtm: MainThreadMarker,
            cmd: MenuCmd,
            title: &str,
            key: &str,
        ) -> Retained<NSMenuItem> {
            let it = item(mtm, title, Some(sel!(numeralsMenu:)), key);
            it.setTag(cmd as isize);
            // SAFETY: the target lives for the rest of the program (see TARGET).
            unsafe { it.setTarget(Some(&target(mtm))) };
            it
        }

        fn build(&self, mtm: MainThreadMarker, menus: &[Menu]) {
            let app = NSApplication::sharedApplication(mtm);
            let bar = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(""));

            // The app menu. macOS titles it with the app's name whatever it is called here.
            let m = submenu(mtm, &bar, "Numerals");
            m.addItem(&self.action(mtm, MenuCmd::About, "About Numerals", ""));
            m.addItem(&NSMenuItem::separatorItem(mtm));
            m.addItem(&self.action(mtm, MenuCmd::Settings, "Settings…", ","));
            m.addItem(&NSMenuItem::separatorItem(mtm));
            m.addItem(&item(mtm, "Hide Numerals", Some(sel!(hide:)), "h"));
            let others = item(mtm, "Hide Others", Some(sel!(hideOtherApplications:)), "h");
            others.setKeyEquivalentModifierMask(
                NSEventModifierFlags::Command | NSEventModifierFlags::Option,
            );
            m.addItem(&others);
            m.addItem(&item(
                mtm,
                "Show All",
                Some(sel!(unhideAllApplications:)),
                "",
            ));
            m.addItem(&NSMenuItem::separatorItem(mtm));
            m.addItem(&self.action(mtm, MenuCmd::Quit, "Quit Numerals", "q"));

            for menu in menus.iter().filter(|m| m.title != "Window") {
                // AppKit adds Writing Tools, AutoFill, Dictation and Emoji to a menu titled
                // exactly "Edit"; none of them reach a custom-drawn UI. A zero-width space
                // keeps the title looking the same while AppKit leaves it alone.
                let title = if menu.title == "Edit" {
                    "Edit\u{200B}".to_string()
                } else {
                    menu.title.to_string()
                };
                let m = submenu(mtm, &bar, &title);
                let mut last_sep = true;
                for it in &menu.items {
                    match it {
                        Item::Header(t) => {
                            m.addItem(&header(mtm, t));
                            last_sep = false;
                        }
                        Item::Separator => {
                            if !last_sep {
                                m.addItem(&NSMenuItem::separatorItem(mtm));
                                last_sep = true;
                            }
                        }
                        Item::Action {
                            cmd,
                            label,
                            shortcut,
                            enabled,
                            checked,
                        } => {
                            // An upper-case key equivalent means Shift as well.
                            let key = shortcut
                                .filter(|s| s.native())
                                .map(|s| {
                                    if s.shift {
                                        s.key.to_ascii_uppercase().to_string()
                                    } else {
                                        s.key.to_string()
                                    }
                                })
                                .unwrap_or_default();
                            let x = self.action(mtm, *cmd, label, &key);
                            x.setEnabled(*enabled);
                            if let Some(on) = checked {
                                // NSControlStateValueOn is 1, Off is 0.
                                let state: isize = (*on).into();
                                // SAFETY: setState: takes an NSControlStateValue (NSInteger).
                                let () = unsafe { msg_send![&*x, setState: state] };
                            }
                            m.addItem(&x);
                            last_sep = false;
                        }
                    }
                }
            }

            let w = submenu(mtm, &bar, "Window");
            w.addItem(&item(mtm, "Minimize", Some(sel!(performMiniaturize:)), "m"));
            w.addItem(&item(mtm, "Zoom", Some(sel!(performZoom:)), ""));
            // The app's own Window items go under the system's.
            for menu in menus.iter().filter(|m| m.title == "Window") {
                w.addItem(&NSMenuItem::separatorItem(mtm));
                for it in &menu.items {
                    if let Item::Action { cmd, label, .. } = it {
                        w.addItem(&self.action(mtm, *cmd, label, ""));
                    }
                }
            }

            app.setMainMenu(Some(&bar));
        }
    }

    /// Shown after the frame: the panel takes focus from the editor window at once, and that
    /// event must not arrive while egui is drawing.
    pub fn about() {
        super::super::defer::after_frame(|| {
            if let Some(mtm) = MainThreadMarker::new() {
                NSApplication::sharedApplication(mtm).orderFrontStandardAboutPanel(None);
            }
        });
    }
}

#[cfg(any(all(feature = "standalone", target_os = "linux"), test))]
pub(super) mod dbusmenu {
    //! The `com.canonical.dbusmenu` layout: menus as a tree of `(ia{sv}av)` items.

    use super::super::menus::{Item, Menu, MenuCmd};
    use serde::Serialize;
    use std::collections::HashMap;
    use zbus::zvariant::{OwnedValue, Structure, Type, Value};

    /// One item of a `GetLayout` reply: `(ia{sv}av)`, each child itself a variant holding one.
    #[derive(Debug, Serialize, Type)]
    pub struct LayoutItem {
        pub id: i32,
        pub props: HashMap<String, OwnedValue>,
        pub children: Vec<OwnedValue>,
    }

    /// Ids: 0 is the root, 1000 + n the top-level menus, command numbers the actions,
    /// 2000 + n the separators and 3000 + n the headings.
    pub const ROOT: i32 = 0;

    #[derive(Debug, Clone, PartialEq)]
    pub struct Node {
        pub id: i32,
        pub props: Vec<(&'static str, PropValue)>,
        pub children: Vec<Node>,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub enum PropValue {
        Str(String),
        Bool(bool),
        Int(i32),
        Shortcut(Vec<Vec<String>>),
    }

    impl PropValue {
        fn to_value(&self) -> OwnedValue {
            let v = match self {
                PropValue::Str(s) => Value::from(s.clone()),
                PropValue::Bool(b) => Value::from(*b),
                PropValue::Int(i) => Value::from(*i),
                PropValue::Shortcut(k) => Value::from(k.clone()),
            };
            v.try_into().expect("plain values convert")
        }
    }

    /// Escape a label for dbusmenu, where `_` marks a mnemonic.
    fn label(s: &str) -> PropValue {
        PropValue::Str(s.replace('_', "__"))
    }

    pub fn tree(menus: &[Menu]) -> Node {
        let mut sep = 2000;
        let mut heading = 3000;
        let children = menus
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let mut items = Vec::new();
                let mut last_sep = true;
                for it in &m.items {
                    match it {
                        // dbusmenu has no headings: a disabled label stands in.
                        Item::Header(t) => {
                            heading += 1;
                            items.push(Node {
                                id: heading,
                                props: vec![
                                    ("label", label(t)),
                                    ("enabled", PropValue::Bool(false)),
                                ],
                                children: vec![],
                            });
                            last_sep = false;
                        }
                        Item::Separator => {
                            if !last_sep {
                                sep += 1;
                                items.push(Node {
                                    id: sep,
                                    props: vec![("type", PropValue::Str("separator".into()))],
                                    children: vec![],
                                });
                                last_sep = true;
                            }
                        }
                        Item::Action {
                            cmd,
                            label: l,
                            shortcut,
                            enabled,
                            checked,
                        } => {
                            let mut props =
                                vec![("label", label(l)), ("enabled", PropValue::Bool(*enabled))];
                            if let Some(on) = checked {
                                props.push(("toggle-type", PropValue::Str("checkmark".into())));
                                props.push(("toggle-state", PropValue::Int((*on).into())));
                            }
                            if let Some(s) = shortcut {
                                let mut keys = Vec::new();
                                if s.cmd {
                                    keys.push("Control".to_string());
                                }
                                if s.shift {
                                    keys.push("Shift".into());
                                }
                                if s.alt {
                                    keys.push("Alt".into());
                                }
                                keys.push(match (s.key, s.function_key()) {
                                    (_, Some(n)) => format!("F{n}"),
                                    (',', _) => "comma".into(),
                                    ('+', _) => "plus".into(),
                                    ('-', _) => "minus".into(),
                                    (c, _) => c.to_string(),
                                });
                                props.push(("shortcut", PropValue::Shortcut(vec![keys])));
                            }
                            items.push(Node {
                                id: *cmd as i32,
                                props,
                                children: vec![],
                            });
                            last_sep = false;
                        }
                    }
                }
                Node {
                    id: 1000 + i as i32,
                    props: vec![
                        ("label", label(m.title)),
                        ("children-display", PropValue::Str("submenu".into())),
                    ],
                    children: items,
                }
            })
            .collect();
        Node {
            id: ROOT,
            props: vec![("children-display", PropValue::Str("submenu".into()))],
            children,
        }
    }

    pub fn find(node: &Node, id: i32) -> Option<&Node> {
        if node.id == id {
            return Some(node);
        }
        node.children.iter().find_map(|c| find(c, id))
    }

    pub fn props(node: &Node, names: &[String]) -> HashMap<String, OwnedValue> {
        node.props
            .iter()
            .filter(|(k, _)| names.is_empty() || names.iter().any(|n| n == k))
            .map(|(k, v)| (k.to_string(), v.to_value()))
            .collect()
    }

    /// The `(ia{sv}av)` value of a node, children to `depth` levels (-1: all).
    pub fn layout(node: &Node, depth: i32, names: &[String]) -> LayoutItem {
        let children = if depth == 0 {
            vec![]
        } else {
            node.children
                .iter()
                .map(|c| {
                    Value::from(structure(c, depth - 1, names))
                        .try_into()
                        .expect("plain values convert")
                })
                .collect()
        };
        LayoutItem {
            id: node.id,
            props: props(node, names),
            children,
        }
    }

    /// A child, as the dynamic structure that goes inside its variant.
    fn structure(node: &Node, depth: i32, names: &[String]) -> Structure<'static> {
        let l = layout(node, depth, names);
        let children: Vec<Value<'static>> = l.children.into_iter().map(Value::from).collect();
        Structure::from((l.id, l.props, children))
    }

    #[cfg_attr(test, allow(dead_code))]
    pub fn command(id: i32) -> Option<MenuCmd> {
        MenuCmd::from_id(id as i64)
    }
}

#[cfg(all(feature = "standalone", target_os = "linux"))]
mod imp {
    use super::super::menus::Menu;
    use super::dbusmenu::{self, Node};
    use super::push;
    use raw_window_handle::RawWindowHandle;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use zbus::blocking::Connection;
    use zbus::object_server::SignalEmitter;
    use zbus::zvariant::{ObjectPath, OwnedValue};

    const PATH: &str = "/MenuBar";

    struct State {
        tree: Node,
        revision: u32,
    }

    struct DbusMenu(Arc<Mutex<State>>);

    #[zbus::interface(name = "com.canonical.dbusmenu")]
    impl DbusMenu {
        fn get_layout(
            &self,
            parent_id: i32,
            recursion_depth: i32,
            property_names: Vec<String>,
        ) -> (u32, dbusmenu::LayoutItem) {
            let st = self.0.lock().unwrap_or_else(|e| e.into_inner());
            let node = dbusmenu::find(&st.tree, parent_id).unwrap_or(&st.tree);
            (
                st.revision,
                dbusmenu::layout(node, recursion_depth, &property_names),
            )
        }

        fn get_group_properties(
            &self,
            ids: Vec<i32>,
            property_names: Vec<String>,
        ) -> Vec<(i32, HashMap<String, OwnedValue>)> {
            let st = self.0.lock().unwrap_or_else(|e| e.into_inner());
            ids.into_iter()
                .filter_map(|id| {
                    dbusmenu::find(&st.tree, id).map(|n| (id, dbusmenu::props(n, &property_names)))
                })
                .collect()
        }

        fn get_property(&self, id: i32, name: String) -> zbus::fdo::Result<OwnedValue> {
            let st = self.0.lock().unwrap_or_else(|e| e.into_inner());
            dbusmenu::find(&st.tree, id)
                .and_then(|n| dbusmenu::props(n, &[name]).into_values().next())
                .ok_or_else(|| zbus::fdo::Error::InvalidArgs("no such item or property".into()))
        }

        fn event(&self, id: i32, event_id: String, _data: OwnedValue, _timestamp: u32) {
            if event_id == "clicked"
                && let Some(cmd) = dbusmenu::command(id)
            {
                push(cmd);
            }
        }

        fn event_group(&self, events: Vec<(i32, String, OwnedValue, u32)>) -> Vec<i32> {
            for (id, event_id, data, ts) in events {
                self.event(id, event_id, data, ts);
            }
            Vec::new()
        }

        fn about_to_show(&self, _id: i32) -> bool {
            false
        }

        fn about_to_show_group(&self, _ids: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
            (Vec::new(), Vec::new())
        }

        #[zbus(property)]
        fn version(&self) -> u32 {
            3
        }

        #[zbus(property)]
        fn text_direction(&self) -> String {
            "ltr".into()
        }

        #[zbus(property)]
        fn status(&self) -> String {
            "normal".into()
        }

        #[zbus(property)]
        fn icon_theme_path(&self) -> Vec<String> {
            Vec::new()
        }

        #[zbus(signal)]
        async fn layout_updated(
            emitter: &SignalEmitter<'_>,
            revision: u32,
            parent: i32,
        ) -> zbus::Result<()>;
    }

    pub struct Inner {
        conn: Connection,
        state: Arc<Mutex<State>>,
    }

    impl Inner {
        pub fn install(h: RawWindowHandle, menus: &[Menu]) -> Option<Inner> {
            let window: u32 = match h {
                RawWindowHandle::Xlib(h) => h.window as u32,
                RawWindowHandle::Xcb(h) => h.window.get(),
                _ => return None,
            };
            let state = Arc::new(Mutex::new(State {
                tree: dbusmenu::tree(menus),
                revision: 1,
            }));
            let conn = zbus::blocking::connection::Builder::session()
                .ok()?
                .serve_at(PATH, DbusMenu(state.clone()))
                .ok()?
                .build()
                .ok()?;
            // KDE reads the menu's address from the window; Unity-style desktops ask the
            // registrar. The registrar answering is our sign that a global menu is shown.
            if let Some(name) = conn.unique_name() {
                super::super::chrome::set_x11_string(
                    window,
                    "_KDE_NET_WM_APPMENU_SERVICE_NAME",
                    name.as_str(),
                );
                super::super::chrome::set_x11_string(
                    window,
                    "_KDE_NET_WM_APPMENU_OBJECT_PATH",
                    PATH,
                );
            }
            let path = ObjectPath::try_from(PATH).ok()?;
            conn.call_method(
                Some("com.canonical.AppMenu.Registrar"),
                "/com/canonical/AppMenu/Registrar",
                Some("com.canonical.AppMenu.Registrar"),
                "RegisterWindow",
                &(window, path),
            )
            .ok()?;
            Some(Inner { conn, state })
        }

        pub fn update(&mut self, menus: &[Menu]) {
            let revision = {
                let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                st.tree = dbusmenu::tree(menus);
                st.revision += 1;
                st.revision
            };
            if let Ok(iface) = self.conn.object_server().interface::<_, DbusMenu>(PATH) {
                let _ = zbus::block_on(DbusMenu::layout_updated(
                    iface.signal_emitter(),
                    revision,
                    0,
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::menus::{MenuCmd, MenuState, model};
    use super::dbusmenu::*;
    use zbus::zvariant::{Type, Value};

    fn menus() -> Vec<super::Menu> {
        model(&MenuState {
            can_undo: false,
            can_redo: true,
            key_name: "A minor".into(),
            standalone: true,
            app_menu: false,
            panels: [true, false, true, true],
            keys: Vec::new(),
        })
    }

    #[test]
    fn panel_items_are_checkmarks() {
        let t = tree(&menus());
        let melody = find(&t, MenuCmd::ShowMelody as i32).expect("View has the melody lane");
        assert!(
            melody
                .props
                .contains(&("toggle-type", PropValue::Str("checkmark".into())))
        );
        assert!(melody.props.contains(&("toggle-state", PropValue::Int(1))));
        let palette = find(&t, MenuCmd::ShowPalette as i32).unwrap();
        assert!(palette.props.contains(&("toggle-state", PropValue::Int(0))));
    }

    #[test]
    fn tree_has_menus_actions_and_no_double_separators() {
        let t = tree(&menus());
        assert_eq!(t.id, ROOT);
        // File, Edit, View and Window.
        assert_eq!(t.children.len(), 4);
        let file = &t.children[0];
        assert!(matches!(file.props[0], ("label", PropValue::Str(ref s)) if s == "File"));
        assert!(find(&t, MenuCmd::SaveSongAs as i32).is_some());
        let undo = find(&t, MenuCmd::Undo as i32).unwrap();
        assert!(undo.props.contains(&("enabled", PropValue::Bool(false))));
        let kinds: Vec<bool> = file
            .children
            .iter()
            .map(|n| n.props.iter().any(|(k, _)| *k == "type"))
            .collect();
        assert!(!kinds.windows(2).any(|w| w[0] && w[1]));
        assert!(!kinds[0]);
    }

    #[test]
    fn layout_has_the_dbusmenu_signature() {
        assert_eq!(LayoutItem::SIGNATURE, "(ia{sv}av)");
        let t = tree(&menus());
        let full = layout(&t, -1, &[]);
        assert_eq!(full.children.len(), 4);
        for c in &full.children {
            assert_eq!(c.value_signature(), "(ia{sv}av)");
        }
        // Depth 1 keeps the menus but not their items.
        let shallow = layout(&t, 1, &[]);
        for c in &shallow.children {
            let Value::Structure(s) = &**c else { panic!() };
            let Value::Array(grand) = &s.fields()[2] else {
                panic!()
            };
            assert!(grand.is_empty());
        }
        // Only the asked-for properties.
        let only = layout(&t, 0, &["children-display".into()]);
        assert_eq!(only.props.len(), 1);
    }

    #[test]
    fn labels_escape_underscores() {
        let mut m = menus();
        m[0].title = "A_B";
        let t = tree(&m);
        assert!(matches!(&t.children[0].props[0], ("label", PropValue::Str(s)) if s == "A__B"));
    }
}
