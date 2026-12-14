//! Web pages through Chromium (CEF). Each tab with a page gets its own Chromium
//! child window inside Aero's window; only the active tab's is shown.
//! CEF runs its own UI thread (`multi_threaded_message_loop`), so nothing here pumps messages.
//! Windows only for now; elsewhere `Web` does nothing, so the app still builds and runs.

use aero_core::tabs::TabId;

/// What a page reported, delivered to the app on its next frame.
pub enum WebEvent {
    Title(TabId, String),
    Address(TabId, String),
    CanGoBack(TabId, bool),
    /// One of Aero's shortcuts, pressed while the page had the keyboard.
    Key(eframe::egui::Modifiers, eframe::egui::Key),
}

/// Area for the page, in physical pixels inside Aero's window.
#[derive(Clone, Copy, PartialEq)]
pub struct PxRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[cfg(windows)]
pub use imp::*;

#[cfg(windows)]
mod imp {
    use super::{PxRect, WebEvent};
    use aero_core::tabs::TabId;
    use cef::*;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, ShowWindow, SWP_NOACTIVATE, SWP_NOZORDER, SW_HIDE, SW_SHOWNA,
    };

    /// Runs Chromium's helper processes (renderer, GPU...), which start this same exe.
    /// Returns `Some(exit code)` in a helper process; the caller must exit with it.
    /// In the main process it starts Chromium and returns `None`.
    pub fn init() -> Option<i32> {
        let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);
        let args = cef::args::Args::new();
        let code = execute_process(Some(args.as_main_args()), None, std::ptr::null_mut());
        if code >= 0 {
            return Some(code);
        }
        // Profile data (cookies, logins) lives here, so you stay signed in between runs.
        let data = std::env::var("LOCALAPPDATA").map(|d| format!("{d}\\Aero\\User Data")).unwrap_or_default();
        let settings = Settings {
            no_sandbox: 1,
            multi_threaded_message_loop: 1,
            root_cache_path: CefString::from(data.as_str()),
            cache_path: CefString::from(data.as_str()),
            persist_session_cookies: 1,
            background_color: 0xFF141518, // Aero's strip colour while a page loads
            ..Default::default()
        };
        assert_eq!(initialize(Some(args.as_main_args()), Some(&settings), None, std::ptr::null_mut()), 1, "Chromium failed to start");
        None
    }

    pub fn shutdown() {
        cef::shutdown();
    }

    /// CEF objects are reference-counted and thread-safe; the calls Aero makes on them
    /// (load_url, close_browser, window_handle) are allowed from any browser-process thread.
    struct SendBrowser(Browser);
    unsafe impl Send for SendBrowser {}

    #[derive(Default)]
    struct Shared {
        events: Mutex<Vec<WebEvent>>,
        created: Mutex<Vec<(TabId, SendBrowser)>>,
    }

    pub struct Web {
        shared: Arc<Shared>,
        ctx: eframe::egui::Context,
        browsers: HashMap<TabId, Browser>,
        /// Tabs whose browser is still being created, with the URL to load once it exists.
        creating: HashMap<TabId, String>,
        last: Option<(Option<TabId>, PxRect, bool)>,
    }

    impl Web {
        pub fn new(ctx: &eframe::egui::Context) -> Self {
            Self { shared: Arc::default(), ctx: ctx.clone(), browsers: HashMap::new(), creating: HashMap::new(), last: None }
        }

        /// Opens `url` in `tab`, creating the tab's Chromium window inside `parent` if needed.
        pub fn navigate(&mut self, parent: isize, tab: TabId, url: &str, rect: PxRect) {
            if let Some(b) = self.browsers.get(&tab) {
                if let Some(frame) = b.main_frame() {
                    frame.load_url(Some(&CefString::from(url)));
                }
                return;
            }
            if let Some(pending) = self.creating.get_mut(&tab) {
                *pending = url.to_owned();
                return;
            }
            self.creating.insert(tab, url.to_owned());
            let bounds = Rect { x: rect.x, y: rect.y, width: rect.w, height: rect.h };
            let mut info = WindowInfo::default().set_as_child(sys::HWND(parent as *mut _), &bounds);
            // Plain page, no Chrome UI: Chrome style opens its own windows on Ctrl+T and restores them on the next start.
            info.runtime_style = sys::cef_runtime_style_t::CEF_RUNTIME_STYLE_ALLOY.into();
            let mut client = AeroClient::new(tab, self.shared.clone(), self.ctx.clone());
            browser_host_create_browser(
                Some(&info),
                Some(&mut client),
                Some(&CefString::from(url)),
                Some(&BrowserSettings::default()),
                None,
                None,
            );
        }

        pub fn close(&mut self, tab: TabId) {
            self.creating.remove(&tab);
            if let Some(b) = self.browsers.remove(&tab) {
                if let Some(host) = b.host() {
                    host.close_browser(1);
                }
            }
        }

        /// Call every frame: shows the active tab's page at `rect` (when `visible`) and hides the rest.
        pub fn layout(&mut self, active: Option<TabId>, rect: PxRect, visible: bool) {
            let mut changed = false;
            for (tab, SendBrowser(b)) in self.shared.created.lock().unwrap().drain(..) {
                match self.creating.remove(&tab) {
                    Some(url) => {
                        // The user may have typed a new address while this was being created.
                        if b.main_frame().is_some_and(|f| CefString::from(&f.url()).to_string() != url) {
                            b.main_frame().unwrap().load_url(Some(&CefString::from(url.as_str())));
                        }
                        self.browsers.insert(tab, b);
                        changed = true;
                    }
                    None => {
                        // Tab was closed before its page finished starting.
                        if let Some(host) = b.host() {
                            host.close_browser(1);
                        }
                    }
                }
            }
            if !changed && self.last == Some((active, rect, visible)) {
                return;
            }
            self.last = Some((active, rect, visible));
            for (tab, b) in &self.browsers {
                let Some(hwnd) = b.host().map(|h| h.window_handle()) else { continue };
                let hwnd = hwnd.0 as windows_sys::Win32::Foundation::HWND;
                unsafe {
                    if visible && Some(*tab) == active {
                        SetWindowPos(hwnd, std::ptr::null_mut(), rect.x, rect.y, rect.w, rect.h, SWP_NOZORDER | SWP_NOACTIVATE);
                        ShowWindow(hwnd, SW_SHOWNA);
                    } else {
                        ShowWindow(hwnd, SW_HIDE);
                    }
                }
            }
        }

        pub fn events(&mut self) -> Vec<WebEvent> {
            std::mem::take(&mut *self.shared.events.lock().unwrap())
        }

        pub fn back(&mut self, tab: TabId) {
            if let Some(b) = self.browsers.get(&tab) {
                b.go_back();
            }
        }
    }

    impl Drop for Web {
        fn drop(&mut self) {
            for b in self.browsers.values() {
                if let Some(host) = b.host() {
                    host.close_browser(1);
                }
            }
        }
    }

    wrap_client! {
        struct AeroClient {
            tab: TabId,
            shared: Arc<Shared>,
            ctx: eframe::egui::Context,
        }

        impl Client {
            fn display_handler(&self) -> Option<DisplayHandler> {
                Some(AeroDisplay::new(self.tab, self.shared.clone(), self.ctx.clone()))
            }

            fn life_span_handler(&self) -> Option<LifeSpanHandler> {
                Some(AeroLifeSpan::new(self.tab, self.shared.clone(), self.ctx.clone()))
            }

            fn load_handler(&self) -> Option<LoadHandler> {
                Some(AeroLoad::new(self.tab, self.shared.clone(), self.ctx.clone()))
            }

            fn keyboard_handler(&self) -> Option<KeyboardHandler> {
                Some(AeroKeys::new(self.shared.clone(), self.ctx.clone()))
            }
        }
    }

    /// Aero's shortcut for this key press, if it is one (Windows virtual-key codes).
    fn aero_shortcut(e: &KeyEvent) -> Option<(eframe::egui::Modifiers, eframe::egui::Key)> {
        use eframe::egui::{Key, Modifiers};
        let (shift, ctrl, alt) = (e.modifiers & 2 != 0, e.modifiers & 4 != 0, e.modifiers & 8 != 0);
        let key = match (ctrl, alt, e.windows_key_code) {
            (false, true, 0x25) => Key::ArrowLeft,
            (true, false, 0x09) => Key::Tab,
            (true, false, 0x4C) => Key::L,
            (true, false, 0x54) => Key::T,
            (true, false, 0x57) => Key::W,
            (true, false, 0x31..=0x39) => Key::from_name(&((e.windows_key_code - 0x30).to_string()))?,
            _ => return None,
        };
        Some((Modifiers { alt, ctrl, shift, mac_cmd: false, command: ctrl }, key))
    }

    wrap_keyboard_handler! {
        struct AeroKeys {
            shared: Arc<Shared>,
            ctx: eframe::egui::Context,
        }

        impl KeyboardHandler {
            fn on_pre_key_event(&self, _browser: Option<&mut Browser>, event: Option<&KeyEvent>, _os_event: Option<&mut sys::MSG>, _is_shortcut: Option<&mut ::std::os::raw::c_int>) -> ::std::os::raw::c_int {
                let Some(e) = event.filter(|e| e.type_ == sys::cef_key_event_type_t::KEYEVENT_RAWKEYDOWN.into()) else { return 0 };
                let Some((mods, key)) = aero_shortcut(e) else { return 0 };
                self.shared.events.lock().unwrap().push(WebEvent::Key(mods, key));
                self.ctx.request_repaint();
                1 // handled: Chromium doesn't see it
            }
        }
    }

    wrap_display_handler! {
        struct AeroDisplay {
            tab: TabId,
            shared: Arc<Shared>,
            ctx: eframe::egui::Context,
        }

        impl DisplayHandler {
            fn on_title_change(&self, _browser: Option<&mut Browser>, title: Option<&CefString>) {
                let title = title.map(CefString::to_string).unwrap_or_default();
                self.shared.events.lock().unwrap().push(WebEvent::Title(self.tab, title));
                self.ctx.request_repaint();
            }

            fn on_address_change(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, url: Option<&CefString>) {
                if frame.is_some_and(|f| f.is_main() != 0) {
                    let url = url.map(CefString::to_string).unwrap_or_default();
                    self.shared.events.lock().unwrap().push(WebEvent::Address(self.tab, url));
                    self.ctx.request_repaint();
                }
            }
        }
    }

    wrap_life_span_handler! {
        struct AeroLifeSpan {
            tab: TabId,
            shared: Arc<Shared>,
            ctx: eframe::egui::Context,
        }

        impl LifeSpanHandler {
            fn on_after_created(&self, browser: Option<&mut Browser>) {
                if let Some(b) = browser {
                    self.shared.created.lock().unwrap().push((self.tab, SendBrowser(b.clone())));
                    self.ctx.request_repaint();
                }
            }
        }
    }

    wrap_load_handler! {
        struct AeroLoad {
            tab: TabId,
            shared: Arc<Shared>,
            ctx: eframe::egui::Context,
        }

        impl LoadHandler {
            fn on_loading_state_change(&self, _browser: Option<&mut Browser>, _is_loading: i32, can_go_back: i32, _can_go_forward: i32) {
                self.shared.events.lock().unwrap().push(WebEvent::CanGoBack(self.tab, can_go_back != 0));
                self.ctx.request_repaint();
            }
        }
    }
}

/// Not Windows: pages aren't supported yet, so nothing opens.
#[cfg(not(windows))]
mod imp_stub {
    use super::{PxRect, WebEvent};
    use aero_core::tabs::TabId;

    pub fn init() -> Option<i32> {
        None
    }
    pub fn shutdown() {}

    pub struct Web;
    impl Web {
        pub fn new(_ctx: &eframe::egui::Context) -> Self {
            Web
        }
        pub fn navigate(&mut self, _parent: isize, _tab: TabId, _url: &str, _rect: PxRect) {}
        pub fn close(&mut self, _tab: TabId) {}
        pub fn layout(&mut self, _active: Option<TabId>, _rect: PxRect, _visible: bool) {}
        pub fn events(&mut self) -> Vec<WebEvent> {
            Vec::new()
        }
        pub fn back(&mut self, _tab: TabId) {}
    }
}
#[cfg(not(windows))]
pub use imp_stub::*;
