//! Web pages through WebView2, the engine already built into Windows (Edge's), so Aero itself
//! stays a few MB and shares memory with the rest of the system. Each tab with a page gets its
//! own WebView2 inside Aero's window; only the active one is shown. WebView2 calls back on the
//! UI thread while Windows messages are handled: callbacks only note what happened (or answer
//! at once when they must, like the ad blocker), and `Web` acts on the notes each frame.
//! Windows only for now; elsewhere `Web` does nothing, so the app still builds and runs.

use aero_core::tabs::TabId;
use eframe::egui;

/// What the pages reported, for the app to act on.
pub enum WebEvent {
    Title(TabId, String),
    Address(TabId, String),
    History { tab: TabId, back: bool },
    Loading(TabId, bool),
    Video(TabId, bool),
    /// The page (or side panel) was right-clicked; answer with [`Web::page_menu`].
    PageMenu(TabId, (i32, i32), Vec<PageItem>),
    /// The colour along the page's top edge, for the top row.
    Color(TabId, [u8; 3]),
    /// Requests blocked on the tab's current page.
    Blocked(TabId, u32),
    /// A page opened a new window (a link with target=_blank, a sign-in popup): open it as a tab
    /// with [`Web::adopt`].
    Popup(TabId, PopupId, String),
    /// The page's site icon as PNG bytes (empty: it has none).
    Icon(TabId, Vec<u8>),
    /// Find in page: which match is selected (from 1; 0 = none), and how many there are.
    Found(TabId, i32, i32),
    /// A page opened properly, at this address.
    Visited(TabId, String),
    Download(Download),
    /// A login box was clicked, or got ↓. Once a name is picked, answer with [`Web::fill_login`].
    LoginAsk(TabId, LoginBox),
    /// The user went on without picking a name.
    LoginClose(TabId),
    /// You logged in with this on the tab's page.
    LoginUsed(TabId, aero_core::logins::Login),
    /// The engine died, and the running downloads with it.
    DownloadsLost,
    /// The button on an extension's store page was pressed.
    AddExtension(TabId),
    /// The engine can't run the extension with this id.
    ExtensionFailed(String),
    /// Signed in to Google, with this picture (`None`: signed out).
    Account(Option<String>),
    /// The tab has nothing to show: "Go back" on an Aero page with nothing to go back to, or a tab
    /// that was only opened to download a file, or that closed itself.
    Leave(TabId),
    /// One of Aero's shortcuts, pressed while the page had the keyboard.
    Key(egui::Modifiers, egui::Key),
    /// WebView2 is missing or won't start; pages can't open.
    EngineMissing(String),
    /// The page was zoomed to this percent (Ctrl + / Ctrl − / Ctrl+wheel, or by Aero).
    Zoom(TabId, u32),
    /// "Back to tab" was pressed on its floating video.
    BackToTab(TabId),
    /// The page holds an article reading mode can show.
    Article(TabId),
    /// Reading mode turned on or off on the page.
    Reading(TabId, bool),
}

impl WebEvent {
    /// The tab it's about, if it's about one.
    pub fn tab(&self) -> Option<TabId> {
        use WebEvent::*;
        match self {
            BackToTab(t) | Article(t) | Reading(t, _) | Video(t, _) | Title(t, _) | Address(t, _) | Loading(t, _) | Color(t, _) | Blocked(t, _) | Icon(t, _) | Found(t, ..) | Visited(t, _) | Zoom(t, _) => Some(*t),
            History { tab, .. } | LoginAsk(tab, _) | LoginClose(tab) | Leave(tab) | AddExtension(tab) | LoginUsed(tab, _) => Some(*tab),
            Popup(t, ..) => Some(*t),
            Download(_) | DownloadsLost | ExtensionFailed(_) | Account(_) | Key(..) | EngineMissing(_) | PageMenu(..) => None,
        }
    }
}

/// A line of the menu for a right-clicked page; no name: a divider.
#[derive(Clone)]
pub struct PageItem {
    pub label: String,
    pub key: String,
    pub checked: bool,
    pub does: PageDoes,
}

#[derive(Clone)]
pub enum PageDoes {
    /// One of the engine's own commands.
    Command(i32),
    /// Search the web for the marked text.
    Search(String),
}

/// A Windows menu name without its underline marks: "&Copy" → "Copy", "R&&D" → "R&D".
#[cfg_attr(not(windows), allow(dead_code))]
fn plain_label(label: &str) -> String {
    label.replace("&&", "\u{0}").replace('&', "").replace('\u{0}', "&")
}

/// No divider first, last or twice in a row.
#[cfg_attr(not(windows), allow(dead_code))]
fn tidy_items(items: Vec<PageItem>) -> Vec<PageItem> {
    let mut out: Vec<PageItem> = Vec::new();
    for item in items {
        if !item.label.is_empty() || out.last().is_some_and(|l| !l.label.is_empty()) {
            out.push(item);
        }
    }
    if out.last().is_some_and(|l| l.label.is_empty()) {
        out.pop();
    }
    out
}

/// A login box on a page.
pub struct LoginBox {
    /// The site: "https://example.com".
    pub origin: String,
    /// There's a password box with it.
    pub password: bool,
    /// Asked for with ↓, so the keyboard should go to the names.
    pub keyboard: bool,
    /// Left, bottom and width, in physical pixels inside the page's area.
    pub place: [f32; 3],
}

/// How a download is doing.
#[derive(Clone, Debug)]
pub struct Download {
    pub id: u64,
    pub file: std::path::PathBuf,
    pub url: String,
    pub got: i64,
    /// 0 or less: the site didn't say.
    pub total: i64,
    /// Finished: well (true) or not.
    pub done: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PopupId(u64);

/// Area for the page, in physical pixels inside Aero's window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PxRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Aero's shortcut for a key pressed inside a page (Windows virtual-key codes), if it is one.
pub fn shortcut(vk: u32, ctrl: bool, shift: bool, alt: bool) -> Option<(egui::Modifiers, egui::Key)> {
    use egui::Key;
    let key = match (ctrl, alt, vk) {
        (false, true, 0x25) => Key::ArrowLeft,
        (false, true, 0x27) => Key::ArrowRight,
        (false, false, 0x7A) => Key::F11,
        (false, false, 0x74) => Key::F5,
        (true, false, 0x09) => Key::Tab,
        (true, false, 0x44) => Key::D,
        (true, false, 0x48) => Key::H,
        (true, false, 0x4A) => Key::J,
        (true, false, 0x50) => Key::P,
        (true, false, 0x45) => Key::E,
        (true, false, 0x46) => Key::F,
        (true, false, 0x4E) => Key::N,
        (true, false, 0xDC) => Key::Backslash,
        (true, false, 0x4C) => Key::L,
        (true, false, 0x52) => Key::R,
        (true, false, 0x54) => Key::T,
        (true, false, 0x57) => Key::W,
        (true, false, 0x31..=0x39) => Key::from_name(&(vk - 0x30).to_string())?,
        // Zoom: the engine would zoom by itself and not tell Aero.
        (true, false, 0xBB | 0x6B) => Key::Plus,
        (true, false, 0xBD | 0x6D) => Key::Minus,
        (true, false, 0x30 | 0x60) => Key::Num0,
        _ => return None,
    };
    Some((egui::Modifiers { alt, ctrl, shift, mac_cmd: false, command: ctrl }, key))
}

/// Where Aero keeps its data: `%LOCALAPPDATA%\Aero`.

pub fn data_dir() -> std::path::PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("Aero")
}

#[cfg(windows)]
pub use imp::*;

#[cfg(windows)]
mod imp {
    use super::{data_dir, plain_label, tidy_items, Download, LoginBox, PageDoes, PageItem, PopupId, PxRect, WebEvent};
    use crate::blocker::{self, Blocker};
    use crate::pages::{self, Problem};
    use aero_core::address::display_parts;
    use aero_core::logins::safe_origin;
    use aero_core::settings::Appearance;
    use aero_core::tabs::TabId;
    use eframe::egui;
    use std::cell::{Cell, RefCell};
    use std::collections::{HashMap, HashSet};
    use std::rc::Rc;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use webview2_com::*;
    use windows::core::{w, Interface, BOOL, HSTRING, PWSTR};
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::Networking::NetworkListManager::{INetworkListManager, NetworkListManager};
    use windows::Win32::System::Com::{CoCreateInstance, IStream, CLSCTX_ALL, STREAM_SEEK_SET};

    /// All the bytes of a small COM stream (a site icon: a few KB; capped at 1 MB).
    fn read_stream(stream: &IStream) -> Vec<u8> {
        let mut out = Vec::new();
        let mut buf = [0u8; 16 * 1024];
        unsafe {
            let _ = stream.Seek(0, STREAM_SEEK_SET, None);
            loop {
                let mut n = 0u32;
                let ok = stream.Read(buf.as_mut_ptr().cast(), buf.len() as u32, Some(&mut n)).is_ok();
                if !ok || n == 0 || out.len() > 1 << 20 {
                    break;
                }
                out.extend_from_slice(&buf[..n as usize]);
            }
        }
        out
    }
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_MENU, VK_SHIFT};

    /// A hidden tab's page is paused after this long, and let go of entirely (its memory freed;
    /// it loads again when you come back) after the longer time. Pages playing sound are kept.
    const SUSPEND_AFTER: Duration = Duration::from_secs(5 * 60);
    const DISCARD_AFTER: Duration = Duration::from_secs(30 * 60);
    const LOW_MEMORY_SUSPEND: Duration = Duration::from_secs(60);
    const LOW_MEMORY_DISCARD: Duration = Duration::from_secs(5 * 60);

    fn discard_after(low_memory: bool, most_recent: bool) -> Duration {
        if low_memory && !most_recent { LOW_MEMORY_DISCARD } else { DISCARD_AFTER }
    }

    #[test]
    fn only_older_background_pages_expire_early_in_low_memory_mode() {
        assert_eq!(discard_after(true, false), Duration::from_secs(300));
        assert_eq!(discard_after(true, true), Duration::from_secs(1800));
        assert_eq!(discard_after(false, false), Duration::from_secs(1800));
        assert_eq!(discard_after(false, true), Duration::from_secs(1800));
    }

    /// A new page is shown this long after its content starts arriving (or sooner, once it's
    /// fully parsed): long enough to skip the blank white flash, short enough on slow sites.
    const SHOW_AFTER: Duration = Duration::from_millis(350);

    /// Runs first in every page: the top-edge colour, the ad blocker's class/id list, and the
    /// bridge for Aero's own pages. It hides WebView2's message bridge from the page itself.
    const PAGE_SCRIPT: &str = include_str!("../assets/page.js");

    /// Runs in an extension's bare file: finds the marked page among the tabs, by its address where
    /// extensions may not look inside, and opens the panel for it.
    const FIND_TAB: &str = r#"async (mark, url, path) => {
  const go = id => {
    sessionStorage.setItem('aeroPanel', '1'); // for claude-shim.js: this is the panel, not a tab
    location.replace(path + id);
  };
  const wait = ms => new Promise(r => setTimeout(r, ms));
  const has = m => {
    const e = document.documentElement, yes = e.getAttribute('data-aero-tab') === m;
    if (yes) e.removeAttribute('data-aero-tab');
    return yes;
  };
  for (let i = 0; i < 10; i++) {
    const tabs = await chrome.tabs.query({});
    const looks = tabs.map(t => Promise.race([
      chrome.scripting.executeScript({ target: { tabId: t.id }, func: has, args: [mark] }).then(r => r[0].result ? t.id : null, () => null),
      wait(700).then(() => null),
    ]));
    const id = (await Promise.all(looks)).find(Boolean);
    if (id) return go(id);
    const same = tabs.filter(t => t.url === url);
    if (i > 2 && same.length === 1) return go(same[0].id);
    await wait(150);
  }
  go('');
}"#;

    /// What WebView2 reported, acted on at the next frame.
    enum Note {
        EnvReady(ICoreWebView2Environment),
        EnvFailed(String),
        Created(TabId, ICoreWebView2Controller),
        CreateFailed(TabId),
        App(WebEvent),
        Source(TabId, String),
        Started(TabId),
        /// The page's content started arriving.
        Content(TabId),
        /// The page has something to show.
        Ready(TabId),
        Finished(TabId, bool, COREWEBVIEW2_WEB_ERROR_STATUS),
        Message(TabId, String),
        RendererGone(TabId),
        BrowserGone,
        Media(TabId, u8),
        /// The same from a frame in the page (its number); 0 also once it's gone or loads something else.
        FrameMedia(TabId, u64, Option<ICoreWebView2Frame2>, u8),
        Audio(TabId, bool),
        Popup(TabId, PopupId, String, ICoreWebView2NewWindowRequestedEventArgs, ICoreWebView2Deferral),
    }

    /// Shared with the callbacks.
    struct Shared {
        notes: RefCell<Vec<Note>>,
        ctx: egui::Context,
        blocker: RefCell<Blocker>,
        /// The page each tab shows or is loading; the ad blocker's rules depend on it.
        page: RefCell<HashMap<TabId, String>>,
        blocked: RefCell<HashMap<TabId, u32>>,
        /// Sites the user chose to visit despite a bad certificate, until Aero closes.
        cert_ok: RefCell<HashSet<String>>,
        /// Tabs whose page was just stopped for a bad certificate.
        cert_stopped: RefCell<HashSet<TabId>>,
        /// Extensions the engine should have, and whether each is on. `None`: never had any.
        extensions: RefCell<Option<Vec<(String, bool)>>>,
        /// The right-click the engine is waiting to hear about.
        menu: RefCell<Option<(ICoreWebView2ContextMenuRequestedEventArgs, ICoreWebView2Deferral)>>,
        /// Aero's light or dark, which pages are told to prefer.
        appearance: Cell<Appearance>,
        /// Ctrl+E opens a side panel.
        side_key: Cell<bool>,
        next_popup: Cell<u64>,
        next_frame: Cell<u64>,
        next_download: Cell<u64>,
        /// Downloads still running, and the tab each came from.
        downloads: RefCell<HashMap<u64, (TabId, ICoreWebView2DownloadOperation)>>,
    }

    /// Whether the page really is what its address says: https, with a good certificate.
    fn secure(shared: &Shared, url: &str) -> bool {
        url.starts_with("https://") && !shared.cert_ok.borrow().contains(&display_parts(url).0)
    }

    impl Shared {
        fn note(&self, n: Note) {
            self.notes.borrow_mut().push(n);
            self.ctx.request_repaint();
        }
    }

    enum Env {
        Off,
        Starting,
        Ready(ICoreWebView2Environment),
        Failed,
    }

    enum Pending {
        Url(String),
        Popup(ICoreWebView2NewWindowRequestedEventArgs, ICoreWebView2Deferral),
    }

    struct View {
        controller: ICoreWebView2Controller,
        webview: ICoreWebView2,
        /// The window it's in.
        parent: isize,
        /// Has had something to show; until then Aero's own backdrop shows, not a blank page.
        ready: bool,
        content_at: Option<Instant>,
        shown: bool,
        bounds: Option<PxRect>,
        hidden_since: Instant,
        capture: u8,
        /// Frames in the page using the microphone, camera or screen now.
        frames: HashMap<u64, (ICoreWebView2Frame2, u8)>,
        audible: bool,
        suspended: bool,
        /// The global blocking setting changed since this page was loaded.
        reload_for_blocking: bool,
        /// The address and problem of the Aero page now showing instead of the site.
        problem: Option<(String, Problem)>,
    }

    impl View {
        /// What the page and its frames use now: 1 microphone, 2 camera, 4 screen.
        fn capturing(&self) -> u8 {
            self.frames.values().fold(self.capture, |all, f| all | f.1)
        }
    }

    pub struct Web {
        shared: Rc<Shared>,
        env: Env,
        parent: isize,
        views: HashMap<TabId, View>,
        pending: HashMap<TabId, Pending>,
        starting: HashSet<TabId>,
        popups: HashMap<PopupId, (ICoreWebView2NewWindowRequestedEventArgs, ICoreWebView2Deferral)>,
        /// Closed tabs whose page is kept, hidden and empty, until its download ends.
        closing: HashSet<TabId>,
        /// Draw pages without the graphics card (see [`aero_core::settings::Settings`]).
        low_memory: bool,
        /// Secret word for Aero's own pages, so web pages can't press their buttons.
        token: String,
        filters: mpsc::Receiver<Vec<u8>>,
        /// The running engine has been given the extensions.
        extensions_set: bool,
        sides: HashMap<TabId, Side>,
        /// Tabs an extension opened to work in: drawn also while another tab shows.
        muted_tabs: HashSet<TabId>,
        kept: HashMap<TabId, TabId>,
        /// Tabs of private windows: their pages keep nothing once closed (the engine's InPrivate mode).
        private: HashSet<TabId>,
    }

    /// An extension's panel beside a page. It has to be told the engine's own number for the page's tab,
    /// which only extensions can ask for. So the panel first opens a bare file of the extension,
    /// looks for the page Aero has marked, and goes on from there.
    struct Side {
        page: TabId,
        path: String,
        for_tab: bool,
        /// On its way to the panel's own page.
        found: bool,
    }

    impl Web {
        pub fn new(ctx: &egui::Context, low_memory: bool) -> Self {
            let dir = data_dir().join("Filters");
            let (tx, filters) = mpsc::channel();
            let wake = ctx.clone();
            blocker::load_in_background(dir.clone(), move |bytes| {
                let _ = tx.send(bytes);
                wake.request_repaint();
            });
            let shared = Rc::new(Shared {
                notes: RefCell::default(),
                ctx: ctx.clone(),
                blocker: RefCell::new(Blocker::new(dir)),
                page: RefCell::default(),
                blocked: RefCell::default(),
                cert_ok: RefCell::default(),
                cert_stopped: RefCell::default(),
                extensions: RefCell::default(),
                menu: RefCell::new(None),
                appearance: Cell::default(),
                side_key: Cell::new(false),
                next_popup: Cell::new(1),
                next_frame: Cell::new(1),
                next_download: Cell::new(1),
                downloads: RefCell::default(),
            });
            Self {
                shared,
                env: Env::Off,
                parent: 0,
                views: HashMap::new(),
                pending: HashMap::new(),
                starting: HashSet::new(),
                popups: HashMap::new(),
                closing: HashSet::new(),
                low_memory,
                token: secret(),
                filters,
                extensions_set: false,
                sides: HashMap::new(),
                muted_tabs: HashSet::new(),
                kept: HashMap::new(),
                private: HashSet::new(),
            }
        }

        /// Starts the engine before the first page is asked for (while the user types), so
        /// that page opens sooner. Until then Aero runs no engine at all.
        pub fn warm_up(&mut self) {
            if !self.low_memory && matches!(self.env, Env::Off) {
                self.start_env();
            }
        }

        fn start_env(&mut self) {
            self.env = Env::Starting;
            let shared = self.shared.clone();
            let handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |result, env| {
                match (result, env) {
                    (Ok(()), Some(env)) => shared.note(Note::EnvReady(env)),
                    (result, _) => shared.note(Note::EnvFailed(format!("{result:?}"))),
                }
                Ok(())
            }));
            let options = CoreWebView2EnvironmentOptions::default();
            // The processor draws the pages' pictures and text, the graphics card only puts them on screen:
            // 30–50 MB less, and scrolling is as smooth. See "Memory" in CLAUDE.md for the measurements.
            let flags = if self.low_memory { "--disable-gpu --enable-low-end-device-mode" } else { "--disable-gpu-rasterization" };
            unsafe { options.set_additional_browser_arguments(flags.to_owned()) };
            unsafe { options.set_are_browser_extensions_enabled(true) }; // costs no memory until one is added
            self.extensions_set = false;
            let options: ICoreWebView2EnvironmentOptions = options.into();
            let folder = HSTRING::from(data_dir().join("WebView").as_os_str());
            let started = unsafe { CreateCoreWebView2EnvironmentWithOptions(None, &folder, &options, &handler) };
            if let Err(e) = started {
                self.env = Env::Failed;
                self.shared.note(Note::App(WebEvent::EngineMissing(e.message())));
            }
        }

        pub fn navigate(&mut self, parent: isize, tab: TabId, url: &str) {
            self.parent = parent;
            self.shared.page.borrow_mut().insert(tab, url.to_owned());
            if let Some(v) = self.views.get_mut(&tab) {
                v.problem = None;
                unsafe {
                    if v.webview.Navigate(&HSTRING::from(url)).is_ok() {
                        v.reload_for_blocking = false;
                    }
                    let _ = v.controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                }
                return;
            }
            self.pending.insert(tab, Pending::Url(url.to_owned()));
            self.create(tab);
        }

        /// Opens a page's new window (see [`WebEvent::Popup`]) in `tab`.
        pub fn adopt(&mut self, popup: PopupId, tab: TabId) {
            if let Some((args, deferral)) = self.popups.remove(&popup) {
                self.pending.insert(tab, Pending::Popup(args, deferral));
                self.create(tab);
            }
        }

        fn create(&mut self, tab: TabId) {
            let env = match &self.env {
                Env::Ready(env) => env.clone(),
                Env::Off => return self.start_env(), // pending tabs are made once it's ready
                Env::Starting | Env::Failed => return,
            };
            if self.parent == 0 || !self.starting.insert(tab) {
                return;
            }
            let shared = self.shared.clone();
            let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |result, controller| {
                match (result, controller) {
                    (Ok(()), Some(c)) => shared.note(Note::Created(tab, c)),
                    _ => shared.note(Note::CreateFailed(tab)),
                }
                Ok(())
            }));
            let hwnd = HWND(self.parent as _);
            let made = if self.private.contains(&tab) {
                // Never a normal page in a private window: if the engine can't, the tab stays empty.
                env.cast::<ICoreWebView2Environment10>().and_then(|e| unsafe {
                    let options = e.CreateCoreWebView2ControllerOptions()?;
                    options.SetIsInPrivateModeEnabled(true)?;
                    e.CreateCoreWebView2ControllerWithOptions(hwnd, &options, &handler)
                })
            } else {
                unsafe { env.CreateCoreWebView2Controller(hwnd, &handler) }
            };
            if made.is_err() {
                self.starting.remove(&tab);
            }
        }

        fn created(&mut self, tab: TabId, controller: ICoreWebView2Controller) {
            self.starting.remove(&tab);
            let Some(pending) = self.pending.remove(&tab) else {
                let _ = unsafe { controller.Close() }; // the tab was closed meanwhile
                return;
            };
            let Ok(webview) = (unsafe { controller.CoreWebView2() }) else { return };
            let Env::Ready(env) = &self.env else { return };
            if let Err(e) = unsafe { wire(&self.shared, env, tab, &controller, &webview, self.sides.contains_key(&tab)) } {
                eprintln!("aero: setting up a page failed: {e:?}");
            }
            if !self.private.contains(&tab) && !std::mem::replace(&mut self.extensions_set, true) {
                let _ = unsafe { give_extensions(&self.shared, &webview) };
            }
            if !self.private.contains(&tab) && forget_file().exists() {
                let _ = unsafe { forget_visits(&webview) };
            }
            unsafe {
                let _ = controller.SetIsVisible(false);
                match pending {
                    Pending::Url(url) => {
                        let _ = webview.Navigate(&HSTRING::from(url));
                    }
                    Pending::Popup(args, deferral) => {
                        let _ = args.SetNewWindow(&webview);
                        let _ = args.SetHandled(true);
                        let _ = deferral.Complete();
                    }
                }
            }
            let mut parent = HWND::default();
            let _ = unsafe { controller.ParentWindow(&mut parent) };
            let view = View {
                parent: parent.0 as isize,
                controller,
                webview,
                ready: false,
                content_at: None,
                shown: false,
                bounds: None,
                hidden_since: Instant::now(),
                capture: 0,
                frames: HashMap::new(),
                audible: false,
                suspended: false,
                reload_for_blocking: false,
                problem: None,
            };
            self.views.insert(tab, view);
            if self.muted_tabs.contains(&tab) { self.mute(tab, true); }
        }

        /// The tab's pages are private; call before its first page opens.
        pub fn set_private(&mut self, tab: TabId) {
            self.private.insert(tab);
        }

        pub fn close(&mut self, tab: TabId) {
            self.pending.remove(&tab);
            self.private.remove(&tab);
            self.muted_tabs.remove(&tab);
            self.kept.remove(&tab);
            if let Some(panel) = self.sides.remove(&tab) {
                self.kept.retain(|_, owner| *owner != panel.page);
            }
            if self.shared.downloads.borrow().values().any(|d| d.0 == tab) {
                if let Some(v) = self.views.get(&tab) {
                    let _ = unsafe { v.webview.Navigate(w!("about:blank")) };
                }
                self.closing.insert(tab);
            } else if let Some(v) = self.views.remove(&tab) {
                let _ = unsafe { v.controller.Close() };
            }
            self.shared.page.borrow_mut().remove(&tab);
            self.shared.blocked.borrow_mut().remove(&tab);
        }

        /// Clears the engine's own record of the pages you've opened: at once, or when it next starts if it's off.
        pub fn forget_history(&self) {
            let _ = std::fs::write(forget_file(), "");
            if let Some((_, v)) = self.views.iter().find(|(tab, _)| !self.private.contains(tab)) {
                let _ = unsafe { forget_visits(&v.webview) };
            }
        }

        /// Keeps a background tab drawn, as an extension works in it.
        pub fn keep(&mut self, tab: TabId, owner: TabId) {
            self.kept.insert(tab, owner);
        }

        /// Whether the tab's page has something to show.
        pub fn ready(&self, tab: TabId) -> bool {
            self.views.get(&tab).is_some_and(|v| v.ready)
        }

        /// The tab's page exists or is being made.
        pub fn has(&self, tab: TabId) -> bool {
            self.views.contains_key(&tab) || self.pending.contains_key(&tab)
        }

        pub fn side_key(&self, on: bool) {
            self.shared.side_key.set(on);
        }

        /// Opens an extension's panel, as `side`, for the page in the tab `page`.
        pub fn chat(&self, page: TabId) -> bool {
            self.sides.values().any(|s| s.page == page && s.path.is_empty())
        }

        pub fn open_chat(&mut self, parent: isize, side: TabId, page: TabId, site: &str) {
            self.sides.insert(side, Side { page, path: String::new(), for_tab: false, found: true });
            self.navigate(parent, side, site);
        }

        pub fn open_side(&mut self, parent: isize, side: TabId, page: TabId, ext: &crate::extensions::Side) {
            self.sides.insert(side, Side { page, path: ext.page.clone(), for_tab: ext.for_tab, found: false });
            self.navigate(parent, side, &format!("chrome-extension://{}/manifest.json", ext.id));
        }

        /// The bare file has loaded: looks for the page and opens the panel for it.
        fn find_page(&mut self, side: TabId) {
            let (Some(panel), Some(s)) = (self.views.get(&side), self.sides.get_mut(&side)) else { return };
            s.found = true;
            let run = |v: &View, script: String| {
                let done = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
                let _ = unsafe { v.webview.ExecuteScript(&HSTRING::from(script), &done) };
            };
            if !s.for_tab {
                return run(panel, format!("location.replace({})", js_string(&s.path)));
            }
            let mark = js_string(&secret());
            if let Some(page) = self.views.get(&s.page) {
                run(page, format!("document.documentElement.setAttribute('data-aero-tab', {mark})"));
            }
            let url = js_string(self.shared.page.borrow().get(&s.page).map_or("", |u| u));
            run(panel, format!("({FIND_TAB})({mark}, {url}, {})", js_string(&s.path)));
        }

        /// Puts these tabs' pages, as they are, into another of Aero's windows. Needed before a window
        /// closes: its pages would go with it.
        pub fn move_to(&mut self, parent: isize, mine: &dyn Fn(TabId) -> bool) {
            for (_, v) in self.views.iter_mut().filter(|(id, v)| v.parent != parent && mine(**id)) {
                let _ = unsafe { v.controller.SetParentWindow(HWND(parent as _)) };
                v.parent = parent;
                v.bounds = None;
            }
        }

        /// How safe the tab's connection is: see [`crate::chrome::ChromeState::secure`].
        pub fn secure(&self, tab: TabId, url: &str) -> Option<bool> {
            match self.views.get(&tab).and_then(|v| v.problem.as_ref()) {
                Some((_, Problem::Unsafe)) => return Some(false),
                Some(_) => return None, // Aero's own page, not the site
                None => {}
            }
            let this_pc = safe_origin(url).is_some_and(|o| o.starts_with("http://"));
            (url.starts_with("http") && !this_pc).then(|| secure(&self.shared, url))
        }

        /// Call every frame for each window: of the tabs that are `mine`, shows the active one's
        /// page at `rect` (when `visible`) and hides the rest. The active tab's page is made here when it has none yet: a tab restored
        /// from last time, one let go of to save memory, or after the engine restarted.
        pub fn layout(&mut self, parent: isize, mine: &dyn Fn(TabId) -> bool, active: Option<(TabId, &str)>, rect: PxRect, side: Option<(TabId, PxRect)>, visible: bool) {
            self.parent = parent;
            self.move_to(parent, mine);
            if let Some((tab, url)) = active {
                if visible && !url.is_empty() && !self.views.contains_key(&tab) && !self.pending.contains_key(&tab) {
                    self.shared.page.borrow_mut().insert(tab, url.to_owned());
                    self.pending.insert(tab, Pending::Url(url.to_owned()));
                }
                if self.pending.contains_key(&tab) {
                    self.create(tab);
                }
            }
            let now = Instant::now();
            let active = active.map(|a| a.0);
            // Keep one recently used background page available for quick switching.
            let recent = if self.low_memory {
                self.views.iter()
                    .filter(|(id, _)| mine(**id) && Some(**id) != active && !self.closing.contains(*id))
                    .max_by_key(|(_, view)| view.hidden_since)
                    .map(|(&id, _)| id)
            } else {
                None
            };
            let suspend_after = if self.low_memory { LOW_MEMORY_SUSPEND } else { SUSPEND_AFTER };
            let mut discard = Vec::new();
            for (&tab, v) in self.views.iter_mut().filter(|(id, _)| mine(**id)) {
                v.ready |= v.content_at.is_some_and(|t| t.elapsed() >= SHOW_AFTER);
                unsafe {
                    let place = if active == Some(tab) { Some(rect) } else { side.filter(|s| s.0 == tab).map(|s| s.1) };
                    // Pages an extension works on go on being drawn below the window, or it couldn't see them.
                    let worked_on = self.kept.contains_key(&tab) || self.sides.iter().any(|(s, of)| *s == tab || of.page == tab);
                    let aside = worked_on.then_some(PxRect { y: rect.y + 2 * rect.h.max(1), ..rect });
                    let shows = place.is_some();
                    if let Some(rect) = place.or(aside).filter(|_| visible) {
                        // Until it's ready the page is drawn just below the window, out of sight. Hidden
                        // pages aren't drawn at all, so it would only start once it was shown.
                        let at = if v.ready { rect } else { PxRect { y: rect.y + rect.h, ..rect } };
                        if v.bounds != Some(at) {
                            let r = RECT { left: at.x, top: at.y, right: at.x + at.w, bottom: at.y + at.h };
                            let _ = v.controller.SetBounds(r);
                            let _ = v.controller.NotifyParentWindowPositionChanged();
                            v.bounds = Some(at);
                        }
                        if !v.shown {
                            if v.suspended {
                                if let Ok(w3) = v.webview.cast::<ICoreWebView2_3>() {
                                    let _ = w3.Resume();
                                }
                                v.suspended = false;
                            }
                            memory_target(&v.webview, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL);
                            let _ = v.controller.SetIsVisible(true);
                            // Its video comes back from the floating window.
                            if shows {
                                let done = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
                                let _ = v.webview.ExecuteScript(w!("document.pictureInPictureElement&&document.exitPictureInPicture()"), &done);
                            }
                            if shows {
                                let _ = v.controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                            }
                            v.shown = true;
                        }
                        if std::mem::take(&mut v.reload_for_blocking) && v.problem.is_none() {
                            let _ = v.webview.Reload();
                        }
                        v.hidden_since = now;
                        continue;
                    }
                    if v.shown {
                        // Leaving a tab that plays a video (another tab, a new tab, minimizing): it goes on in a floating window.
                        if playing_audio(&v.webview) {
                            float_video(&v.webview);
                        }
                        let _ = v.controller.SetIsVisible(false);
                        memory_target(&v.webview, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW);
                        v.shown = false;
                        v.hidden_since = now;
                    }
                    // Only background tabs sleep, and not while an extension's panel works on them.
                    if active == Some(tab) || v.capturing() != 0 || self.sides.iter().any(|(s, of)| *s == tab || of.page == tab) {
                        continue;
                    }
                    let hidden = now - v.hidden_since;
                    let downloading = self.shared.downloads.borrow().values().any(|d| d.0 == tab);
                    if !downloading && self.closing.remove(&tab) {
                        discard.push(tab);
                        continue;
                    }
                    // Aero draws nothing while you only read, but sleeping is decided here.
                    self.shared.ctx.request_repaint_after(Duration::from_secs(60));
                    let discard_after = discard_after(self.low_memory, recent == Some(tab));
                    if hidden < suspend_after || (v.suspended && hidden < discard_after) {
                        continue;
                    }
                    if downloading || playing_audio(&v.webview) {
                        continue;
                    }
                    if hidden >= discard_after {
                        discard.push(tab);
                    } else if let Ok(w3) = v.webview.cast::<ICoreWebView2_3>() {
                        let done = TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())));
                        v.suspended = w3.TrySuspend(&done).is_ok();
                    }
                }
            }
            for tab in discard {
                if let Some(v) = self.views.remove(&tab) {
                    let _ = unsafe { v.controller.Close() };
                }
            }
            if self.low_memory && matches!(self.env, Env::Ready(_))
                && self.views.is_empty() && self.pending.is_empty() && self.starting.is_empty()
                && self.popups.is_empty() && self.shared.downloads.borrow().is_empty()
            {
                self.env = Env::Off;
            }
        }

        pub fn events(&mut self) -> Vec<WebEvent> {
            while let Ok(bytes) = self.filters.try_recv() {
                self.shared.blocker.borrow_mut().load(&bytes);
            }
            let notes = std::mem::take(&mut *self.shared.notes.borrow_mut());
            let mut out = Vec::new();
            for note in notes {
                match note {
                    Note::EnvReady(env) => {
                        self.env = Env::Ready(env);
                        let waiting: Vec<TabId> = self.pending.keys().copied().collect();
                        for tab in waiting {
                            self.create(tab);
                        }
                    }
                    Note::EnvFailed(why) => {
                        self.env = Env::Failed;
                        out.push(WebEvent::EngineMissing(why));
                    }
                    Note::Created(tab, controller) => self.created(tab, controller),
                    Note::CreateFailed(tab) => {
                        self.starting.remove(&tab);
                    }
                    Note::App(event) => out.push(event),
                    Note::Source(tab, url) => {
                        // Aero's own pages load as about:blank; keep showing the address they stand for.
                        let url = match self.views.get(&tab).and_then(|v| v.problem.as_ref()) {
                            Some((failed, _)) if url == "about:blank" => failed.clone(),
                            // Some data documents report an empty Source. An empty address means
                            // a new tab to Aero, so never turn a loaded document into one.
                            _ if url.is_empty() => self.shared.page.borrow().get(&tab)
                                .filter(|u| u.starts_with("data:")).cloned().unwrap_or_else(|| "about:blank".to_owned()),
                            _ => {
                                self.shared.page.borrow_mut().insert(tab, url.clone());
                                // A site can go to another of its pages without loading one: the boxes hidden change too.
                                if !self.private.contains(&tab) { self.tell_hidden(tab, &url); }
                                url
                            }
                        };
                        out.push(WebEvent::Address(tab, url));
                    }
                    Note::Media(tab, bits) => if let Some(v) = self.views.get_mut(&tab) { v.capture = bits; },
                    Note::FrameMedia(tab, id, frame, bits) => if let Some(v) = self.views.get_mut(&tab) {
                        v.frames.remove(&id);
                        if let Some(frame) = frame.filter(|_| bits != 0) { v.frames.insert(id, (frame, bits)); }
                    },
                    Note::Audio(tab, audible) => if let Some(v) = self.views.get_mut(&tab) { v.audible = audible; },
                    Note::Started(tab) => {
                        out.push(WebEvent::Loading(tab, true));
                        out.push(WebEvent::Blocked(tab, 0));
                    }
                    // A panel isn't shown before its own page.
                    Note::Content(tab) if self.sides.get(&tab).is_some_and(|s| !s.found) => {}
                    Note::Finished(tab, ..) if self.sides.get(&tab).is_some_and(|s| !s.found) => self.find_page(tab),
                    Note::Ready(tab) if self.sides.get(&tab).is_some_and(|s| !s.found) => {}
                    Note::Content(tab) => {
                        if let Some(v) = self.views.get_mut(&tab) {
                            v.capture = 0;
                            v.frames.clear();
                            v.content_at = Some(Instant::now());
                            self.shared.ctx.request_repaint_after(SHOW_AFTER);
                        }
                    }
                    Note::Ready(tab) => {
                        if let Some(v) = self.views.get_mut(&tab) {
                            v.ready = true;
                        }
                    }
                    Note::Finished(tab, ok, status) => {
                        if let Some(v) = self.views.get_mut(&tab) {
                            v.ready = true;
                        }
                        out.push(WebEvent::Loading(tab, false));
                        if !ok {
                            self.failed(tab, status);
                        } else if let Some(url) = self.shared.page.borrow().get(&tab) {
                            out.push(WebEvent::Visited(tab, url.clone()));
                        }
                    }
                    Note::Message(tab, msg) => self.message(tab, &msg, &mut out),
                    Note::RendererGone(tab) => {
                        let url = self.shared.page.borrow().get(&tab).cloned().unwrap_or_default();
                        self.show_problem(tab, Problem::Crashed, url);
                        out.push(WebEvent::Loading(tab, false));
                    }
                    Note::BrowserGone => self.restart(&mut out),
                    Note::Popup(opener, id, url, args, deferral) => {
                        if !self.views.contains_key(&opener) {
                            unsafe { let _ = args.SetHandled(true); let _ = deferral.Complete(); }
                            continue;
                        }
                        self.popups.insert(id, (args, deferral));
                        out.push(WebEvent::Popup(self.sides.get(&opener).map_or(opener, |s| s.page), id, url));
                    }
                }
            }
            out
        }

        /// The page failed to load: show Aero's page saying why, unless the user stopped it.
        fn failed(&mut self, tab: TabId, status: COREWEBVIEW2_WEB_ERROR_STATUS) {
            let url = self.shared.page.borrow().get(&tab).cloned().unwrap_or_default();
            // Aero's own error pages load as "data:" addresses.
            if url == "about:blank" || url.is_empty() || url.starts_with("data:") {
                return;
            }
            let problem = if self.shared.cert_stopped.borrow_mut().remove(&tab) {
                Problem::Unsafe
            } else {
                match status {
                    // Stopped, or replaced by a new address: reported before the new page starts, so an
                    // error page here would take the new page's place.
                    COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED | COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED => return,
                    COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT
                    | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED
                    | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID
                    | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED
                    | COREWEBVIEW2_WEB_ERROR_STATUS_CLIENT_CERTIFICATE_CONTAINS_ERRORS => Problem::Unsafe,
                    _ if !online() => Problem::Offline,
                    _ => Problem::CantReach,
                }
            };
            self.show_problem(tab, problem, url);
        }

        fn show_problem(&mut self, tab: TabId, problem: Problem, url: String) {
            let Some(v) = self.views.get_mut(&tab) else { return };
            let html = pages::html(problem, &url, &self.token);
            v.problem = Some((url, problem));
            v.ready = true;
            let _ = unsafe { v.webview.NavigateToString(&HSTRING::from(html)) };
        }

        fn message(&mut self, tab: TabId, msg: &str, out: &mut Vec<WebEvent>) {
            if let Some(c) = msg.strip_prefix("color:") {
                let rgb: Vec<u8> = c.split(',').filter_map(|v| v.parse().ok()).collect();
                if let [r, g, b] = rgb[..] {
                    out.push(WebEvent::Color(tab, [r, g, b]));
                }
            } else if let Some(rest) = msg.strip_prefix("cosmetic:") {
                self.hide_elements(tab, rest);
            } else if let Some((hide, sel)) = msg.strip_prefix("hide:").map(|s| (true, s)).or_else(|| msg.strip_prefix("unhide:").map(|s| (false, s))) {
                // A box you clicked away (Ctrl+Shift+H) stays away on that site; a private window keeps nothing.
                let page = self.shared.page.borrow().get(&tab).cloned();
                if let Some(page) = page.filter(|_| !self.private.contains(&tab)) {
                    self.shared.blocker.borrow_mut().set_hidden(&page, sel, hide);
                }
            } else if msg == "article:1" {
                out.push(WebEvent::Article(tab));
            } else if let Some(on) = msg.strip_prefix("reading:") {
                out.push(WebEvent::Reading(tab, on == "1"));
            } else if msg == "pip:back" {
                out.push(WebEvent::BackToTab(tab));
            } else if msg == "store:add" {
                out.push(WebEvent::AddExtension(tab));
            } else if let Some(pic) = msg.strip_prefix("account:").filter(|_| !self.private.contains(&tab)) {
                // Only Google's pages get this far (checked where messages arrive). A private
                // window's account isn't yours everywhere else.
                if pic.is_empty() {
                    out.push(WebEvent::Account(None));
                } else if pic.starts_with("https://lh3.googleusercontent.com/") && !pic.contains(|c: char| c.is_whitespace() || c == '"') {
                    // Google picture addresses end in "=s32-c"-style size options: ask for 96 px.
                    let base = match (pic.rfind('='), pic.rfind('/')) {
                        (Some(eq), Some(slash)) if eq > slash => &pic[..eq],
                        _ => pic,
                    };
                    out.push(WebEvent::Account(Some(format!("{base}=s96-c"))));
                }
            } else if let Some(action) = msg.strip_prefix("page:").and_then(|m| m.strip_prefix(self.token.as_str())).and_then(|m| m.strip_prefix(':')) {
                let Some((url, problem)) = self.views.get(&tab).and_then(|v| v.problem.clone()) else { return };
                match action {
                    "retry" => self.navigate(self.parent, tab, &url),
                    "proceed" if problem == Problem::Unsafe => {
                        self.shared.cert_ok.borrow_mut().insert(display_parts(&url).0);
                        self.navigate(self.parent, tab, &url);
                    }
                    "back" => {
                        let v = &self.views[&tab];
                        let mut can = BOOL(0);
                        let _ = unsafe { v.webview.CanGoBack(&mut can) };
                        if can.as_bool() {
                            let _ = unsafe { v.webview.GoBack() };
                        } else {
                            out.push(WebEvent::Leave(tab));
                        }
                    }
                    _ => {}
                }
            }
        }

        /// Ad blocker, second half: hides ads and cookie banners the network rules can't stop.
        fn hide_elements(&self, tab: TabId, rest: &str) {
            if rest.len() > 400_000 {
                return;
            }
            let mut parts = rest.splitn(3, '\n');
            let first = parts.next() == Some("1");
            let classes: Vec<&str> = parts.next().unwrap_or("").split(' ').filter(|w| !w.is_empty()).collect();
            let ids: Vec<&str> = parts.next().unwrap_or("").split(' ').filter(|w| !w.is_empty()).collect();
            let Some(page) = self.shared.page.borrow().get(&tab).cloned() else { return };
            let blocker = self.shared.blocker.borrow();
            let css = blocker.cosmetic_css(&page, &classes, &ids, first);
            drop(blocker);
            if first { self.tell_hidden(tab, &page); }
            let (Some(v), false) = (self.views.get(&tab), css.is_empty()) else { return };
            let script = format!(
                "(()=>{{const s=document.createElement('style');s.textContent={};(document.head||document.documentElement).appendChild(s)}})()",
                js_string(&css)
            );
            let done = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
            let _ = unsafe { v.webview.ExecuteScript(&HSTRING::from(script), &done) };
        }

        /// The engine's main process ended (crash or update): start it again, and remake
        /// pages as their tabs are shown.
        fn restart(&mut self, out: &mut Vec<WebEvent>) {
            if self.views.is_empty() && !matches!(self.env, Env::Ready(_)) {
                return; // already restarting
            }
            for (_, v) in self.views.drain() {
                let _ = unsafe { v.controller.Close() };
            }
            self.starting.clear();
            self.closing.clear();
            self.shared.downloads.borrow_mut().clear();
            out.push(WebEvent::DownloadsLost);
            self.env = Env::Off;
        }

        pub fn back(&mut self, tab: TabId) {
            if let Some(v) = self.views.get(&tab) {
                let _ = unsafe { v.webview.GoBack() };
            }
        }

        pub fn forward(&mut self, tab: TabId) {
            if let Some(v) = self.views.get(&tab) {
                let _ = unsafe { v.webview.GoForward() };
            }
        }

        /// Finds `text` in the tab's page and marks every match; empty text stops finding.
        /// Answers come as [`WebEvent::Found`].
        pub fn find(&mut self, tab: TabId, text: &str) {
            let (Some(v), Env::Ready(env)) = (self.views.get(&tab), &self.env) else { return };
            let start = || -> windows::core::Result<()> {
                unsafe {
                    let find = v.webview.cast::<ICoreWebView2_28>()?.Find()?;
                    find.Stop()?;
                    if text.is_empty() {
                        return Ok(());
                    }
                    let options = env.cast::<ICoreWebView2Environment15>()?.CreateFindOptions()?;
                    options.SetFindTerm(&HSTRING::from(text))?;
                    options.SetShouldHighlightAllMatches(true)?;
                    options.SetSuppressDefaultFindDialog(true)?;
                    let done = FindStartCompletedHandler::create(Box::new(|_| Ok(())));
                    find.Start(&options, &done)
                }
            };
            if let Err(e) = start() {
                eprintln!("aero: find in page failed: {e}");
            }
        }

        pub fn find_next(&mut self, tab: TabId, forward: bool) {
            let find = self.views.get(&tab).and_then(|v| v.webview.cast::<ICoreWebView2_28>().ok()).and_then(|w| unsafe { w.Find() }.ok());
            if let Some(find) = find {
                let _ = unsafe { if forward { find.FindNext() } else { find.FindPrevious() } };
            }
        }

        /// Fills in the login box that was clicked, if the tab is still on `origin`.
        pub fn fill_login(&self, tab: TabId, origin: &str, user: &str, password: &str) {
            if let Some(v) = self.shows(tab, origin) {
                let json = format!("{{\"fill\":[{},{}],\"origin\":{}}}", js_string(user), js_string(password), js_string(origin));
                let _ = unsafe { v.webview.PostWebMessageAsJson(&HSTRING::from(json)) };
            }
        }

        /// Gives the keyboard to the tab's page.
        pub fn focus(&mut self, tab: TabId) {
            if let Some(v) = self.views.get(&tab) {
                let _ = unsafe { v.controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC) };
            }
        }

        pub fn status(&self, tab: TabId) -> (u8, bool, bool) {
            self.views.get(&tab).map_or((0, false, true), |v| (v.capturing(), v.audible, false))
        }

        pub fn cancel_download(&self, id: u64) {
            let op = self.shared.downloads.borrow().get(&id).map(|d| d.1.clone());
            if let Some(op) = op { let _ = unsafe { op.Cancel() }; }
        }

        /// Runs the picked command of a page's right-click menu, or none.
        pub fn page_menu(&self, pick: Option<i32>) {
            if let Some((args, waiting)) = self.shared.menu.take() {
                unsafe {
                    if let Some(id) = pick {
                        let _ = args.SetSelectedCommandId(id);
                    }
                    let _ = waiting.Complete();
                }
            }
        }

        /// A point in the tab's page as a point on the screen, in physical pixels.
        pub fn on_screen(&self, tab: TabId, (x, y): (i32, i32)) -> Option<(i32, i32)> {
            let v = self.views.get(&tab)?;
            let b = v.bounds?;
            Some(crate::platform::on_screen(v.parent, b.x + x, b.y + y))
        }

        pub fn script(&self, tab: TabId, code: &str) {
            if let Some(v) = self.views.get(&tab) {
                let done = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
                let _ = unsafe { v.webview.ExecuteScript(&HSTRING::from(code), &done) };
            }
        }

        /// Stops the microphone, camera and screen sharing in the page and its frames.
        pub fn stop_sharing(&self, tab: TabId) {
            const STOP: &str = "window.dispatchEvent(new Event('aero-stop-media'))";
            self.script(tab, STOP);
            for (frame, _) in self.views.get(&tab).into_iter().flat_map(|v| v.frames.values()) {
                let done = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
                let _ = unsafe { frame.ExecuteScript(&HSTRING::from(STOP), &done) };
            }
        }

        /// Whether the tab still shows a page of `origin`.
        fn shows(&self, tab: TabId, origin: &str) -> Option<&View> {
            let v = self.views.get(&tab)?;
            let mut p = PWSTR::null();
            unsafe { v.webview.Source(&mut p) }.ok()?;
            (safe_origin(&take_pwstr(p)).as_deref() == Some(origin)).then_some(v)
        }

        /// The site has to ask again for everything you allowed it or refused it.
        pub fn reset_permissions(&self, tab: TabId, origin: &str) -> bool {
            let profile = self.shows(tab, origin).and_then(|v| unsafe { v.webview.cast::<ICoreWebView2_13>().ok()?.Profile().ok()?.cast::<ICoreWebView2Profile4>().ok() });
            let Some(profile) = profile else { return false };
            [
                COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
                COREWEBVIEW2_PERMISSION_KIND_CAMERA,
                COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION,
                COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS,
                COREWEBVIEW2_PERMISSION_KIND_OTHER_SENSORS,
                COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ,
                COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS,
                COREWEBVIEW2_PERMISSION_KIND_FILE_READ_WRITE,
                COREWEBVIEW2_PERMISSION_KIND_AUTOPLAY,
                COREWEBVIEW2_PERMISSION_KIND_LOCAL_FONTS,
                COREWEBVIEW2_PERMISSION_KIND_MIDI_SYSTEM_EXCLUSIVE_MESSAGES,
                COREWEBVIEW2_PERMISSION_KIND_WINDOW_MANAGEMENT,
            ].into_iter().fold(true, |ok, kind| {
                let done = SetPermissionStateCompletedHandler::create(Box::new(|result| {
                    if result.is_err() { crate::platform::message("Site permissions", "A permission couldn't be reset."); }
                    Ok(())
                }));
                unsafe { profile.SetPermissionState(kind, &HSTRING::from(origin), COREWEBVIEW2_PERMISSION_STATE_DEFAULT, &done) }.is_ok() && ok
            })
        }

        /// Clears the site's cookies and everything it stored.
        pub fn clear_site_data(&self, tab: TabId, origin: &str) -> bool {
            let args = serde_json::json!({"origin": origin, "storageTypes": "all"}).to_string();
            let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|result, _| {
                if result.is_err() { crate::platform::message("Site data", "The site's data couldn't be cleared."); }
                Ok(())
            }));
            self.shows(tab, origin).is_some_and(|v| unsafe { v.webview.CallDevToolsProtocolMethod(w!("Storage.clearDataForOrigin"), &HSTRING::from(args), &done) }.is_ok())
        }

        pub fn muted(&self, tab: TabId) -> bool {
            if self.muted_tabs.contains(&tab) { return true; }
            let mut muted = Default::default();
            self.views.get(&tab).is_some_and(|v| unsafe {
                v.webview.cast::<ICoreWebView2_8>().is_ok_and(|w| w.IsMuted(&mut muted).is_ok() && muted.as_bool())
            })
        }

        pub fn mute(&mut self, tab: TabId, value: bool) {
            if value { self.muted_tabs.insert(tab); } else { self.muted_tabs.remove(&tab); }
            if let Some(w) = self.views.get(&tab).and_then(|v| v.webview.cast::<ICoreWebView2_8>().ok()) {
                let _ = unsafe { w.SetIsMuted(value) };
            }
        }

        /// Zooms the page to `percent`, and says where it is now. Read back rather than waited
        /// for: the engine doesn't send `ZoomFactorChanged` for zooms asked of it.
        pub fn zoom(&self, tab: TabId, percent: u32) -> Option<u32> {
            let v = self.views.get(&tab)?;
            let mut now = 0.0;
            unsafe {
                v.controller.SetZoomFactor(percent as f64 / 100.0).ok()?;
                v.controller.ZoomFactor(&mut now).ok()?;
            }
            Some((now * 100.0).round() as u32)
        }

        pub fn reload(&mut self, tab: TabId) {
            let retry = self.views.get(&tab).and_then(|v| v.problem.as_ref().map(|p| p.0.clone()));
            match (retry, self.views.get_mut(&tab)) {
                (Some(url), _) => self.navigate(self.parent, tab, &url),
                (None, Some(v)) => {
                    if unsafe { v.webview.Reload() }.is_ok() {
                        v.reload_for_blocking = false;
                    }
                }
                _ => {}
            }
        }

        pub fn blocking_off(&self, url: &str) -> bool {
            self.shared.blocker.borrow().is_off(url)
        }

        /// The engine's own programs: all but the ones pages run in.
        pub fn helpers(&self) -> Vec<u32> {
            let Env::Ready(env) = &self.env else { return Vec::new() };
            let read = || -> windows::core::Result<Vec<u32>> {
                let list = unsafe { env.cast::<ICoreWebView2Environment8>()?.GetProcessInfos()? };
                let mut n = 0;
                unsafe { list.Count(&mut n)? };
                let mut out = Vec::new();
                for i in 0..n {
                    let (mut id, mut kind) = (0, COREWEBVIEW2_PROCESS_KIND::default());
                    unsafe {
                        let info = list.GetValueAtIndex(i)?;
                        info.ProcessId(&mut id)?;
                        info.Kind(&mut kind)?;
                    }
                    if kind != COREWEBVIEW2_PROCESS_KIND_RENDERER {
                        out.push(id as u32);
                    }
                }
                Ok(out)
            };
            read().unwrap_or_default()
        }

        /// Changes blocking for all requests. Loaded pages refresh when they are shown.
        pub fn set_blocking(&mut self, on: bool) {
            let mut blocker = self.shared.blocker.borrow_mut();
            if blocker.on != on {
                blocker.on = on;
                for view in self.views.values_mut() {
                    view.reload_for_blocking = true;
                }
            }
        }

        /// Pages, and Aero's error pages, prefer the same light or dark as Aero; open ones change at once.
        pub fn set_appearance(&self, to: Appearance) {
            if self.shared.appearance.replace(to) != to {
                for v in self.views.values() {
                    let _ = unsafe { give_appearance(to, &v.webview) };
                }
            }
        }

        /// Which extensions there are, and whether each is on. The engine gets them with its first page.
        pub fn set_extensions(&mut self, wanted: Vec<(String, bool)>) {
            *self.shared.extensions.borrow_mut() = Some(wanted);
            if let Some(v) = self.views.values().next() {
                let _ = unsafe { give_extensions(&self.shared, &v.webview) };
            }
        }

        /// Turns the ad blocker off for the tab's site (or back on) and reloads the page.
        pub fn toggle_blocking(&mut self, tab: TabId, url: &str) {
            self.shared.blocker.borrow_mut().toggle(url);
            self.reload(tab);
        }

        /// Ctrl+Shift+P: the tab's playing video in a floating window.
        pub fn float_video(&self, tab: TabId) {
            if let Some(v) = self.views.get(&tab) {
                float_video(&v.webview);
            }
        }

        /// Lets you point at a box on the page and click it away (the page script does the rest).
        pub fn pick_hide(&self, tab: TabId) {
            self.tell_page(tab, "\"pick\":true");
        }

        /// Reading mode on or off; `style` is the reading look as JSON.
        pub fn read(&self, tab: TabId, style: &str) {
            self.tell_page(tab, &format!("\"read\":{style}"));
        }

        /// Gives the page script the boxes you hid on this page.
        fn tell_hidden(&self, tab: TabId, page: &str) {
            let css = self.shared.blocker.borrow().hidden_css(page);
            self.tell_page(tab, &format!("\"hidden\":{}", js_string(&css)));
        }

        /// A message for the page script, naming the page's origin so it lands only on that page.
        fn tell_page(&self, tab: TabId, what: &str) {
            let Some(v) = self.views.get(&tab) else { return };
            let mut p = PWSTR::null();
            // Any http(s) page, as its own `location.origin` spells it (the page script checks it).
            let origin = unsafe { v.webview.Source(&mut p) }.ok().and_then(|()| {
                let url = take_pwstr(p);
                let (scheme, rest) = url.split_once("://")?;
                let host = rest.split(['/', '?', '#']).next()?.to_ascii_lowercase();
                let host = host.strip_suffix(if scheme == "https" { ":443" } else { ":80" }).unwrap_or(&host).to_owned();
                (matches!(scheme, "http" | "https") && !host.is_empty() && !host.contains('@')).then(|| format!("{scheme}://{host}"))
            });
            if let Some(origin) = origin {
                let json = format!("{{{what},\"origin\":{}}}", js_string(&origin));
                let _ = unsafe { v.webview.PostWebMessageAsJson(&HSTRING::from(json)) };
            }
        }

        /// How many boxes you hid on this page's site.
        pub fn hidden_count(&self, url: &str) -> usize {
            self.shared.blocker.borrow().hidden_count(url)
        }

        /// Shows the boxes you hid on the site again.
        pub fn show_hidden(&mut self, tab: TabId, url: &str) {
            self.shared.blocker.borrow_mut().clear_hidden(url);
            self.reload(tab);
        }
    }

    impl Drop for Web {
        fn drop(&mut self) {
            for (_, v) in self.views.drain() {
                let _ = unsafe { v.controller.Close() };
            }
        }
    }

    /// There while "Clear history" still has to reach the engine, which has to be running for it.
    fn forget_file() -> std::path::PathBuf {
        data_dir().join("forget-history")
    }

    unsafe fn forget_visits(webview: &ICoreWebView2) -> windows::core::Result<()> {
        let profile: ICoreWebView2Profile2 = webview.cast::<ICoreWebView2_13>()?.Profile()?.cast()?;
        let kinds = COREWEBVIEW2_BROWSING_DATA_KINDS_BROWSING_HISTORY.0 | COREWEBVIEW2_BROWSING_DATA_KINDS_DOWNLOAD_HISTORY.0 | COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE.0;
        let done = ClearBrowsingDataCompletedHandler::create(Box::new(|result| {
            result?;
            let _ = std::fs::remove_file(forget_file());
            Ok(())
        }));
        profile.ClearBrowsingData(COREWEBVIEW2_BROWSING_DATA_KINDS(kinds), &done)
    }

    /// Hears when a frame (and the frames in it) uses the microphone, camera or screen. Nothing else is taken from frames.
    unsafe fn watch_frame(shared: &Rc<Shared>, tab: TabId, frame: &ICoreWebView2Frame) -> windows::core::Result<()> {
        let id = shared.next_frame.replace(shared.next_frame.get() + 1);
        let say = move |s: &Rc<Shared>, frame: Option<ICoreWebView2Frame>, bits: u8| {
            s.note(Note::FrameMedia(tab, id, frame.and_then(|f| f.cast().ok()), bits));
        };
        let mut token = 0;
        let s = shared.clone();
        frame.add_Destroyed(&FrameDestroyedEventHandler::create(Box::new(move |f, _| {
            say(&s, f, 0);
            Ok(())
        })), &mut token)?;
        let frame2: ICoreWebView2Frame2 = frame.cast()?;
        let s = shared.clone();
        frame2.add_ContentLoading(&FrameContentLoadingEventHandler::create(Box::new(move |f, _| {
            say(&s, f, 0);
            Ok(())
        })), &mut token)?;
        let s = shared.clone();
        frame2.add_WebMessageReceived(&FrameWebMessageReceivedEventHandler::create(Box::new(move |f, args| {
            let mut p = PWSTR::null();
            if args.is_some_and(|a| a.TryGetWebMessageAsString(&mut p).is_ok()) {
                if let Some(bits) = media_bits(&take_pwstr(p)) {
                    say(&s, f, bits);
                }
            }
            Ok(())
        })), &mut token)?;
        let s = shared.clone();
        frame.cast::<ICoreWebView2Frame7>()?.add_FrameCreated(&FrameChildFrameCreatedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                let _ = watch_frame(&s, tab, &args.Frame()?);
            }
            Ok(())
        })), &mut token)
    }

    /// "media:3", what the page script says is in use: 1 microphone, 2 camera, 4 screen.
    fn media_bits(msg: &str) -> Option<u8> {
        msg.strip_prefix("media:")?.parse().ok().filter(|n| *n <= 7)
    }

    unsafe fn give_appearance(to: Appearance, webview: &ICoreWebView2) -> windows::core::Result<()> {
        webview.cast::<ICoreWebView2_13>()?.Profile()?.SetPreferredColorScheme(match to {
            Appearance::System => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO,
            Appearance::Light => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
            Appearance::Dark => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK,
        })
    }

    /// Adds, removes and switches the engine's extensions until they match `shared.extensions`.
    unsafe fn give_extensions(shared: &Rc<Shared>, webview: &ICoreWebView2) -> windows::core::Result<()> {
        if shared.extensions.borrow().is_none() {
            return Ok(());
        }
        let profile: ICoreWebView2Profile7 = webview.cast::<ICoreWebView2_13>()?.Profile()?.cast()?;
        let (s, p) = (shared.clone(), profile.clone());
        let have = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |result, list| {
            result?;
            let (Some(list), Some(mut wanted)) = (list, s.extensions.borrow().clone()) else { return Ok(()) };
            let mut n = 0;
            list.Count(&mut n)?;
            for i in 0..n {
                let ext = list.GetValueAtIndex(i)?;
                let (mut id, mut on) = (PWSTR::null(), BOOL(0));
                ext.Id(&mut id)?;
                ext.IsEnabled(&mut on)?;
                let id = take_pwstr(id);
                match wanted.iter().position(|w| w.0 == id).map(|i| wanted.swap_remove(i).1) {
                    Some(want) if want != on.as_bool() => {
                        ext.Enable(want, &BrowserExtensionEnableCompletedHandler::create(Box::new(|_| Ok(()))))?;
                    }
                    Some(true) if crate::extensions::outdated(&id) => wanted.push((id, true)), // loaded again below
                    Some(_) => {}
                    // One you removed. The engine lists its own as well (its PDF viewer), which have no folder here.
                    None if crate::extensions::folder(&id).is_dir() => {
                        let gone = BrowserExtensionRemoveCompletedHandler::create(Box::new(move |result| {
                            if result.is_ok() {
                                let _ = std::fs::remove_dir_all(crate::extensions::folder(&id));
                            }
                            Ok(())
                        }));
                        ext.Remove(&gone)?;
                    }
                    None => {}
                }
            }
            for (id, _) in wanted.into_iter().filter(|w| w.1) {
                let folder = HSTRING::from(crate::extensions::folder(&id).as_os_str());
                let s = s.clone();
                let added = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |result, _| {
                    match result {
                        Ok(()) => crate::extensions::loaded(&id),
                        Err(_) => s.note(Note::App(WebEvent::ExtensionFailed(id))),
                    }
                    Ok(())
                }));
                p.AddBrowserExtension(&folder, &added)?;
            }
            Ok(())
        }));
        profile.GetBrowserExtensions(&have)
    }

    /// The engine's menu for a right-click, read into Aero's lines. Items that can't be used now are
    /// left out, and what's in a submenu is listed in its place.
    unsafe fn page_items(list: &ICoreWebView2ContextMenuItemCollection, out: &mut Vec<PageItem>) -> windows::core::Result<()> {
        let divider = || PageItem { label: String::new(), key: String::new(), checked: false, does: PageDoes::Command(0) };
        let mut count = 0;
        list.Count(&mut count)?;
        for i in 0..count {
            let item = list.GetValueAtIndex(i)?;
            let mut kind = COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND;
            item.Kind(&mut kind)?;
            let (mut on, mut checked, mut id) = (BOOL(0), BOOL(0), 0);
            item.IsEnabled(&mut on)?;
            if kind == COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR {
                out.push(divider());
            } else if !on.as_bool() {
                continue;
            } else if kind == COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SUBMENU {
                out.push(divider());
                page_items(&item.Children()?, out)?;
                out.push(divider());
            } else {
                let (mut label, mut key) = (PWSTR::null(), PWSTR::null());
                item.Label(&mut label)?;
                item.ShortcutKeyDescription(&mut key)?;
                item.IsChecked(&mut checked)?;
                item.CommandId(&mut id)?;
                out.push(PageItem { label: plain_label(&take_pwstr(label)), key: take_pwstr(key), checked: checked.as_bool(), does: PageDoes::Command(id) });
            }
        }
        Ok(())
    }

    /// Settings and event handlers for a new page.
    unsafe fn wire(
        shared: &Rc<Shared>,
        env: &ICoreWebView2Environment,
        tab: TabId,
        controller: &ICoreWebView2Controller,
        webview: &ICoreWebView2,
        panel: bool,
    ) -> windows::core::Result<()> {
        let mut token = 0i64;
        if panel {
            if let Ok(c2) = controller.cast::<ICoreWebView2Controller2>() {
                let _ = c2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 255, R: 24, G: 24, B: 26 });
            }
        }
        if let Ok(w11) = webview.cast::<ICoreWebView2_11>() {
            // Aero draws the menu; if anything about it can't be read, the engine shows its own.
            let s = shared.clone();
            let menu = ContextMenuRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut items = Vec::new();
                let target = args.ContextMenuTarget()?;
                let mut selected = BOOL(0);
                target.HasSelection(&mut selected)?;
                if selected.as_bool() {
                    let mut text = PWSTR::null();
                    target.SelectionText(&mut text)?;
                    let query: String = take_pwstr(text).trim().chars().take(2048).collect();
                    if !query.is_empty() {
                        items.push(PageItem { label: "Search the web for selection".into(), key: String::new(), checked: false, does: PageDoes::Search(query) });
                    }
                }
                page_items(&args.MenuItems()?, &mut items)?;
                items = tidy_items(items);
                if items.is_empty() {
                    return Ok(());
                }
                let mut at = POINT::default();
                args.Location(&mut at)?;
                let waiting = args.GetDeferral()?;
                args.SetHandled(true)?;
                if let Some((_, old)) = s.menu.replace(Some((args, waiting))) {
                    let _ = old.Complete();
                }
                s.note(Note::App(WebEvent::PageMenu(tab, (at.x, at.y), items)));
                Ok(())
            }));
            let _ = w11.add_ContextMenuRequested(&menu, &mut token);
        }
        let s = shared.clone();
        let h = ContainsFullScreenElementChangedEventHandler::create(Box::new(move |wv, _| {
            if let Some(w) = wv {
                let mut full = BOOL(0);
                w.ContainsFullScreenElement(&mut full)?;
                s.note(Note::App(WebEvent::Video(tab, full.as_bool())));
            }
            Ok(())
        }));
        webview.add_ContainsFullScreenElementChanged(&h, &mut token)?;
        if let Ok(w) = webview.cast::<ICoreWebView2_8>() {
            let s = shared.clone();
            let h = IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |wv, _| {
                if let Some(w) = wv { s.note(Note::Audio(tab, playing_audio(&w))); }
                Ok(())
            }));
            let _ = w.add_IsDocumentPlayingAudioChanged(&h, &mut token);
        }
        let _ = give_appearance(shared.appearance.get(), webview);
        // Offer to save passwords and fill in forms, like any browser.
        if let Ok(profile) = webview.cast::<ICoreWebView2_13>().and_then(|w| w.Profile()).and_then(|p| p.cast::<ICoreWebView2Profile6>()) {
            // Aero saves passwords itself. What the engine saved before still fills in.
            let _ = profile.SetIsPasswordAutosaveEnabled(false);
            let _ = profile.SetIsGeneralAutofillEnabled(true);
        }
        let s = shared.clone();
        let h = FrameCreatedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                let _ = watch_frame(&s, tab, &args.Frame()?);
            }
            Ok(())
        }));
        webview.cast::<ICoreWebView2_4>()?.add_FrameCreated(&h, &mut token)?;
        let added = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(|_, _| Ok(())));
        webview.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(PAGE_SCRIPT), &added)?;

        let s = shared.clone();
        let h = DocumentTitleChangedEventHandler::create(Box::new(move |wv, _| {
            if let Some(wv) = wv {
                let mut p = PWSTR::null();
                wv.DocumentTitle(&mut p)?;
                s.note(Note::App(WebEvent::Title(tab, take_pwstr(p))));
            }
            Ok(())
        }));
        webview.add_DocumentTitleChanged(&h, &mut token)?;

        let s = shared.clone();
        let h = SourceChangedEventHandler::create(Box::new(move |wv, _| {
            if let Some(wv) = wv {
                let mut p = PWSTR::null();
                wv.Source(&mut p)?;
                s.note(Note::Source(tab, take_pwstr(p)));
            }
            Ok(())
        }));
        webview.add_SourceChanged(&h, &mut token)?;

        let s = shared.clone();
        let h = HistoryChangedEventHandler::create(Box::new(move |wv, _| {
            if let Some(wv) = wv {
                let mut back = BOOL(0);
                wv.CanGoBack(&mut back)?;
                s.note(Note::App(WebEvent::History { tab, back: back.as_bool() }));
            }
            Ok(())
        }));
        webview.add_HistoryChanged(&h, &mut token)?;

        let s = shared.clone();
        let h = NavigationStartingEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                let mut p = PWSTR::null();
                args.Uri(&mut p)?;
                s.page.borrow_mut().insert(tab, take_pwstr(p));
                s.blocked.borrow_mut().insert(tab, 0);
                s.note(Note::Started(tab));
            }
            Ok(())
        }));
        webview.add_NavigationStarting(&h, &mut token)?;

        let s = shared.clone();
        let h = ContentLoadingEventHandler::create(Box::new(move |_, _| {
            s.note(Note::Content(tab));
            Ok(())
        }));
        webview.add_ContentLoading(&h, &mut token)?;

        // Downloads go to Windows' Downloads folder; Aero shows its own ring instead of Edge's list.
        if let Ok(w4) = webview.cast::<ICoreWebView2_4>() {
            let s = shared.clone();
            let h = DownloadStartingEventHandler::create(Box::new(move |wv, args| {
                let Some(args) = args else { return Ok(()) };
                args.SetHandled(true)?;
                // The tab stays on its page, so it gets that page's name and address back.
                if let Some(wv) = wv {
                    let (mut url, mut title) = (PWSTR::null(), PWSTR::null());
                    wv.Source(&mut url)?;
                    wv.DocumentTitle(&mut title)?;
                    let (url, title) = (take_pwstr(url), take_pwstr(title));
                    if url.is_empty() || url.starts_with("about:") {
                        s.note(Note::App(WebEvent::Leave(tab)));
                    } else {
                        s.note(Note::App(WebEvent::Address(tab, url)));
                        s.note(Note::App(WebEvent::Title(tab, title)));
                    }
                }
                let op = args.DownloadOperation()?;
                let id = s.next_download.get();
                s.next_download.set(id + 1);
                let mut p = PWSTR::null();
                args.ResultFilePath(&mut p)?;
                let file = std::path::PathBuf::from(take_pwstr(p));
                let report = move |s: &Shared, op: Option<ICoreWebView2DownloadOperation>, file: &std::path::Path| {
                    let Some(op) = op else { return Ok(()) };
                    let (mut got, mut total, mut state) = (0i64, 0i64, COREWEBVIEW2_DOWNLOAD_STATE::default());
                    op.BytesReceived(&mut got)?;
                    op.TotalBytesToReceive(&mut total)?;
                    op.State(&mut state)?;
                    let done = match state {
                        COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED => Some(true),
                        COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED => Some(false),
                        _ => None,
                    };
                    if done.is_some() {
                        s.downloads.borrow_mut().remove(&id);
                    }
                    let mut p = PWSTR::null();
                    let _ = op.Uri(&mut p);
                    s.note(Note::App(WebEvent::Download(Download { id, url: take_pwstr(p), file: file.to_owned(), got, total, done })));
                    Ok(())
                };
                s.downloads.borrow_mut().insert(id, (tab, op.clone()));
                report(&s, Some(op.clone()), &file)?;
                let mut token = 0;
                let (s2, f2) = (s.clone(), file.clone());
                op.add_BytesReceivedChanged(&BytesReceivedChangedEventHandler::create(Box::new(move |op, _| report(&s2, op, &f2))), &mut token)?;
                let s2 = s.clone();
                op.add_StateChanged(&StateChangedEventHandler::create(Box::new(move |op, _| report(&s2, op, &file))), &mut token)
            }));
            w4.add_DownloadStarting(&h, &mut token)?;
        }

        // Find in page (missing in older engines: then Ctrl+F finds nothing).
        if let Ok(find) = webview.cast::<ICoreWebView2_28>().and_then(|w| w.Find()) {
            let found = move |s: &Shared, find: Option<ICoreWebView2Find>| {
                let (mut at, mut of) = (0i32, 0i32);
                if let Some(f) = find {
                    f.ActiveMatchIndex(&mut at)?;
                    f.MatchCount(&mut of)?;
                }
                s.note(Note::App(WebEvent::Found(tab, at.max(0), of.max(0))));
                Ok(())
            };
            let s = shared.clone();
            find.add_MatchCountChanged(&FindMatchCountChangedEventHandler::create(Box::new(move |f, _| found(&s, f))), &mut token)?;
            let s = shared.clone();
            find.add_ActiveMatchIndexChanged(&FindActiveMatchIndexChangedEventHandler::create(Box::new(move |f, _| found(&s, f))), &mut token)?;
        }

        // The site's icon for its tab: WebView2 says when it changes and hands it over as PNG.
        if let Ok(w15) = webview.cast::<ICoreWebView2_15>() {
            let s = shared.clone();
            let h = FaviconChangedEventHandler::create(Box::new(move |sender, _| {
                let Some(sender) = sender else { return Ok(()) };
                let s = s.clone();
                let done = GetFaviconCompletedHandler::create(Box::new(move |result, stream| {
                    let png = match (result, stream) {
                        (Ok(()), Some(stream)) => read_stream(&stream),
                        _ => Vec::new(),
                    };
                    s.note(Note::App(WebEvent::Icon(tab, png)));
                    Ok(())
                }));
                unsafe { sender.cast::<ICoreWebView2_15>()?.GetFavicon(COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG, &done) }
            }));
            w15.add_FaviconChanged(&h, &mut token)?;
        }

        let s = shared.clone();
        let h = DOMContentLoadedEventHandler::create(Box::new(move |_, _| {
            s.note(Note::Ready(tab));
            Ok(())
        }));
        webview.cast::<ICoreWebView2_2>()?.add_DOMContentLoaded(&h, &mut token)?;

        let s = shared.clone();
        let h = NavigationCompletedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                let mut ok = BOOL(0);
                args.IsSuccess(&mut ok)?;
                let mut status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                args.WebErrorStatus(&mut status)?;
                // A page the site sent with an error code (Google's robot check is a 429) is
                // still a page to show: only failures with no answer get Aero's error page.
                let mut code = 0;
                if let Ok(a2) = args.cast::<ICoreWebView2NavigationCompletedEventArgs2>() {
                    let _ = a2.HttpStatusCode(&mut code);
                }
                s.note(Note::Finished(tab, ok.as_bool() || code >= 400, status));
            }
            Ok(())
        }));
        webview.add_NavigationCompleted(&h, &mut token)?;

        let s = shared.clone();
        let h = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                let mut p = PWSTR::null();
                if args.TryGetWebMessageAsString(&mut p).is_ok() {
                    let msg = take_pwstr(p);
                    let mut src = PWSTR::null();
                    let _ = args.Source(&mut src);
                    let src = take_pwstr(src);
                    let host = display_parts(&src).0;
                    let google = src.starts_with("https://") && (host == "google.com" || host.ends_with(".google.com"));
                    if let Some(bits) = media_bits(&msg) {
                        s.note(Note::Media(tab, bits));
                    } else if let Some(used) = msg.strip_prefix("used:") {
                        let used = serde_json::from_str::<[String; 2]>(used).ok().filter(|u| u.iter().all(|t| t.len() <= 1000 && !t.contains(char::is_control)));
                        let bad_cert = src.starts_with("https://") && !secure(&s, &src);
                        if let (Some([user, password]), Some(origin), false) = (used, safe_origin(&src), bad_cert) {
                            s.note(Note::App(WebEvent::LoginUsed(tab, aero_core::logins::Login { origin, user, password })));
                        }
                    } else if let Some(ask) = msg.strip_prefix("login:") {
                        // "password box, keyboard, left, bottom, width", or "close".
                        let n: Vec<f32> = ask.split(',').filter_map(|v| v.parse().ok()).filter(|v: &f32| v.is_finite()).collect();
                        // No passwords for a site whose certificate is bad, even if you went on to it.
                        let bad_cert = src.starts_with("https://") && !secure(&s, &src);
                        match (&n[..], safe_origin(&src)) {
                            (&[password, keyboard, x, y, w], Some(origin)) if !bad_cert => {
                                let ask = LoginBox { origin, password: password > 0.0, keyboard: keyboard > 0.0, place: [x, y, w] };
                                s.note(Note::App(WebEvent::LoginAsk(tab, ask)));
                            }
                            _ => s.note(Note::App(WebEvent::LoginClose(tab))),
                        }
                    } else if msg == "store:add" && !(src.starts_with("https://chromewebstore.google.com/") && secure(&s, &src)) {
                        // Only the store itself may ask for that.
                    } else if google || !msg.starts_with("account:") {
                        s.note(Note::Message(tab, msg));
                    }
                }
            }
            Ok(())
        }));
        webview.add_WebMessageReceived(&h, &mut token)?;

        let s = shared.clone();
        let h = NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                // WebView2 has Edge's popup blocker off: only windows the user clicked for may open.
                let mut clicked = BOOL(0);
                args.IsUserInitiated(&mut clicked)?;
                if !clicked.as_bool() {
                    return args.SetHandled(true);
                }
                let mut p = PWSTR::null();
                args.Uri(&mut p)?;
                let id = PopupId(s.next_popup.get());
                s.next_popup.set(id.0 + 1);
                let deferral = args.GetDeferral()?;
                s.note(Note::Popup(tab, id, take_pwstr(p), args, deferral));
            }
            Ok(())
        }));
        webview.add_NewWindowRequested(&h, &mut token)?;

        // A window the page opened closes itself when it's done, as Google's sign-in does.
        let s = shared.clone();
        let h = WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
            s.note(Note::App(WebEvent::Leave(tab)));
            Ok(())
        }));
        webview.add_WindowCloseRequested(&h, &mut token)?;

        let s = shared.clone();
        let h = ProcessFailedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                args.ProcessFailedKind(&mut kind)?;
                match kind {
                    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => s.note(Note::RendererGone(tab)),
                    COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => s.note(Note::BrowserGone),
                    _ => {} // helper processes restart by themselves
                }
            }
            Ok(())
        }));
        webview.add_ProcessFailed(&h, &mut token)?;

        // Ad blocker, first half: stop requests to ad and tracker servers before they're made.
        let s = shared.clone();
        let env = env.clone();
        let h = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut p = PWSTR::null();
            args.Request()?.Uri(&mut p)?;
            let url = take_pwstr(p);
            let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
            args.ResourceContext(&mut context)?;
            let Some(page) = s.page.try_borrow().ok().and_then(|p| p.get(&tab).cloned()) else { return Ok(()) };
            if page.starts_with("chrome-extension://") {
                return Ok(()); // an extension's own page
            }
            let kind = match context {
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT if url == page => return Ok(()), // the page itself
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => "subdocument",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "xmlhttprequest",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET => "websocket",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING => "ping",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_CSP_VIOLATION_REPORT => "csp_report",
                _ => "other",
            };
            let block = s.blocker.try_borrow().is_ok_and(|b| b.should_block(&url, &page, kind));
            if block {
                let response = env.CreateWebResourceResponse(None, 403, w!("Blocked"), w!(""))?;
                args.SetResponse(&response)?;
                let count = {
                    let mut counts = s.blocked.borrow_mut();
                    let n = counts.entry(tab).or_default();
                    *n += 1;
                    *n
                };
                s.note(Note::App(WebEvent::Blocked(tab, count)));
            }
            Ok(())
        }));
        webview.add_WebResourceRequested(&h, &mut token)?;
        // Requests from frames and workers too, where the engine supports it.
        match webview.cast::<ICoreWebView2_22>() {
            Ok(w22) => w22.AddWebResourceRequestedFilterWithRequestSourceKinds(
                w!("*"),
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
            )?,
            Err(_) => webview.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?,
        }

        // A bad certificate on the page itself: stop, and show Aero's warning instead.
        if let Ok(w14) = webview.cast::<ICoreWebView2_14>() {
            let s = shared.clone();
            let h = ServerCertificateErrorDetectedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut p = PWSTR::null();
                args.RequestUri(&mut p)?;
                let url = take_pwstr(p);
                if s.cert_ok.borrow().contains(&display_parts(&url).0) {
                    args.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_ALWAYS_ALLOW)?;
                } else if s.page.borrow().get(&tab) == Some(&url) {
                    args.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL)?;
                    s.cert_stopped.borrow_mut().insert(tab);
                }
                Ok(())
            }));
            w14.add_ServerCertificateErrorDetected(&h, &mut token)?;
        }

        let s = shared.clone();
        let h = ZoomFactorChangedEventHandler::create(Box::new(move |c, _| {
            if let Some(c) = c {
                let mut zoom = 1.0;
                c.ZoomFactor(&mut zoom)?;
                s.note(Note::App(WebEvent::Zoom(tab, (zoom * 100.0).round() as u32)));
            }
            Ok(())
        }));
        controller.add_ZoomFactorChanged(&h, &mut token)?;

        // Aero's shortcuts keep working while the page has the keyboard.
        let s = shared.clone();
        let h = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
            args.KeyEventKind(&mut kind)?;
            if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN {
                return Ok(());
            }
            let mut vk = 0u32;
            args.VirtualKey(&mut vk)?;
            let down = |k: VIRTUAL_KEY| GetKeyState(k.0 as i32) < 0;
            let ours = super::shortcut(vk, down(VK_CONTROL), down(VK_SHIFT), down(VK_MENU));
            // Ctrl+E is the page's own, unless an extension has a side panel to open.
            if let Some((mods, key)) = ours.filter(|(_, k)| *k != egui::Key::E || s.side_key.get() || down(VK_SHIFT)) {
                args.SetHandled(true)?;
                s.note(Note::App(WebEvent::Key(mods, key)));
            }
            Ok(())
        }));
        controller.add_AcceleratorKeyPressed(&h, &mut token)?;
        Ok(())
    }

    /// Hidden tabs ask the engine to keep their memory small.
    unsafe fn memory_target(webview: &ICoreWebView2, level: COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL) {
        if let Ok(w19) = webview.cast::<ICoreWebView2_19>() {
            let _ = w19.SetMemoryUsageTargetLevel(level);
        }
    }

    /// Puts the page's playing video in a floating window over every app. The engine allows that
    /// only after a click on the page, so it's asked as if there had been one (DevTools'
    /// `userGesture`); the script only looks for a playing video.
    fn float_video(webview: &ICoreWebView2) {
        const FLOAT: &str = "(()=>{const v=[...document.querySelectorAll('video')].find(v=>!v.paused&&!v.ended&&v.readyState>2&&v.offsetWidth>0&&!v.disablePictureInPicture);if(v&&document.pictureInPictureEnabled&&!document.pictureInPictureElement)v.requestPictureInPicture().catch(()=>{})})()";
        let args = format!("{{\"expression\":{},\"userGesture\":true}}", js_string(FLOAT));
        let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
        let _ = unsafe { webview.CallDevToolsProtocolMethod(w!("Runtime.evaluate"), &HSTRING::from(args), &done) };
    }

    unsafe fn playing_audio(webview: &ICoreWebView2) -> bool {
        let mut playing = BOOL(0);
        webview.cast::<ICoreWebView2_8>().is_ok_and(|w8| w8.IsDocumentPlayingAudio(&mut playing).is_ok()) && playing.as_bool()
    }

    /// Whether Windows thinks it's connected to the internet (to tell "you're offline" apart
    /// from "this site isn't answering"). Unknown counts as online.
    fn online() -> bool {
        unsafe {
            CoCreateInstance::<_, INetworkListManager>(&NetworkListManager, None, CLSCTX_ALL)
                .and_then(|m| m.IsConnectedToInternet())
                .map_or(true, |b| b.as_bool())
        }
    }

    fn secret() -> String {
        use std::hash::{BuildHasher, Hasher};
        let mut a = std::collections::hash_map::RandomState::new().build_hasher();
        a.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
        let b = std::collections::hash_map::RandomState::new().build_hasher();
        format!("{:016x}{:016x}", a.finish(), b.finish())
    }

    /// A JavaScript string literal.
    fn js_string(s: &str) -> String {
        let mut out = String::with_capacity(s.len() + 2);
        out.push('"');
        for c in s.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
                '<' => out.push_str("\\u003c"),
                '\u{2028}' => out.push_str("\\u2028"),
                '\u{2029}' => out.push_str("\\u2029"),
                c => out.push(c),
            }
        }
        out.push('"');
        out
    }
}

/// Not Windows: pages aren't supported yet, so nothing opens.
#[cfg(not(windows))]
mod imp_stub {
    use super::{PopupId, PxRect, WebEvent};
    use aero_core::tabs::TabId;

    pub struct Web;
    impl Web {
        pub fn new(_ctx: &eframe::egui::Context, _low_memory: bool) -> Self {
            Web
        }
        pub fn warm_up(&mut self) {}
        pub fn navigate(&mut self, _parent: isize, _tab: TabId, _url: &str) {}
        pub fn adopt(&mut self, _popup: PopupId, _tab: TabId) {}
        pub fn close(&mut self, _tab: TabId) {}
        pub fn move_to(&mut self, _parent: isize, _mine: &dyn Fn(TabId) -> bool) {}
        pub fn layout(&mut self, _parent: isize, _mine: &dyn Fn(TabId) -> bool, _active: Option<(TabId, &str)>, _rect: PxRect, _side: Option<(TabId, PxRect)>, _visible: bool) {}
        pub fn ready(&self, _tab: TabId) -> bool { false }
        pub fn has(&self, _tab: TabId) -> bool { false }
        pub fn side_key(&self, _on: bool) {}
        pub fn keep(&mut self, _tab: TabId, _: TabId) {}
        pub fn forget_history(&self) {}
        pub fn chat(&self, _: TabId) -> bool { false }
        pub fn open_chat(&mut self, _: isize, _: TabId, _: TabId, _: &str) {}
        pub fn open_side(&mut self, _parent: isize, _side: TabId, _page: TabId, _ext: &crate::extensions::Side) {}
        pub fn events(&mut self) -> Vec<WebEvent> {
            Vec::new()
        }
        pub fn back(&mut self, _tab: TabId) {}
        pub fn forward(&mut self, _tab: TabId) {}
        pub fn status(&self, _: TabId) -> (u8, bool, bool) { (0, false, false) }
        pub fn cancel_download(&self, _: u64) {}
        pub fn script(&self, _: TabId, _: &str) {}
        pub fn page_menu(&self, _: Option<i32>) {}
        pub fn on_screen(&self, _: TabId, _: (i32, i32)) -> Option<(i32, i32)> { None }
        pub fn stop_sharing(&self, _: TabId) {}
        pub fn reset_permissions(&self, _: TabId, _: &str) -> bool { false }
        pub fn clear_site_data(&self, _: TabId, _: &str) -> bool { false }
        pub fn muted(&self, _: TabId) -> bool { false }
        pub fn mute(&self, _: TabId, _: bool) {}
        pub fn zoom(&self, _: TabId, _: u32) -> Option<u32> {
            None
        }
        pub fn set_private(&mut self, _: TabId) {}
        pub fn reload(&mut self, _tab: TabId) {}
        pub fn find(&mut self, _tab: TabId, _text: &str) {}
        pub fn find_next(&mut self, _tab: TabId, _forward: bool) {}
        pub fn focus(&mut self, _tab: TabId) {}
        pub fn secure(&self, _tab: TabId, _url: &str) -> Option<bool> {
            None
        }
        pub fn fill_login(&self, _tab: TabId, _origin: &str, _user: &str, _password: &str) {}
        pub fn blocking_off(&self, _url: &str) -> bool {
            false
        }
        pub fn toggle_blocking(&mut self, _tab: TabId, _url: &str) {}
        pub fn pick_hide(&self, _tab: TabId) {}
        pub fn read(&self, _tab: TabId, _style: &str) {}
        pub fn float_video(&self, _tab: TabId) {}
        pub fn hidden_count(&self, _url: &str) -> usize { 0 }
        pub fn show_hidden(&mut self, _tab: TabId, _url: &str) {}
        pub fn set_blocking(&mut self, _on: bool) {}
        pub fn set_appearance(&self, _to: aero_core::settings::Appearance) {}
        pub fn helpers(&self) -> Vec<u32> {
            Vec::new()
        }
        pub fn set_extensions(&mut self, _wanted: Vec<(String, bool)>) {}
    }
}
#[cfg(not(windows))]
pub use imp_stub::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_menu_has_no_stray_dividers_or_marks() {
        let item = |l: &str| PageItem { label: plain_label(l), key: String::new(), checked: false, does: PageDoes::Command(1) };
        let names = |l: &[&str]| tidy_items(l.iter().map(|l| item(l)).collect()).into_iter().map(|i| i.label).collect::<Vec<_>>();
        assert_eq!(names(&["", "&Copy", "", "", "R&&D", ""]), ["Copy", "", "R&D"]);
        assert!(names(&["", ""]).is_empty());
    }

    #[test]
    fn page_shortcuts_map_to_aero_keys() {
        assert_eq!(shortcut(0x54, true, false, false).map(|s| s.1), Some(egui::Key::T));
        assert_eq!(shortcut(0x33, true, false, false).map(|s| s.1), Some(egui::Key::Num3));
        assert_eq!(shortcut(0x27, false, false, true).map(|s| s.1), Some(egui::Key::ArrowRight));
        assert_eq!(shortcut(0x74, false, false, false).map(|s| s.1), Some(egui::Key::F5));
        assert_eq!(shortcut(0xBB, true, false, false).map(|s| s.1), Some(egui::Key::Plus));
        assert!(shortcut(0x41, true, false, false).is_none()); // Ctrl+A stays with the page
        assert!(shortcut(0x54, false, false, false).is_none()); // typing "t"
    }
}
