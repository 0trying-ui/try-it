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
    /// The colour along the page's top edge, for the top row.
    Color(TabId, [u8; 3]),
    /// Requests blocked on the tab's current page.
    Blocked(TabId, u32),
    /// A page opened a new window (a link with target=_blank, a sign-in popup): open it as a tab
    /// with [`Web::adopt`].
    Popup(PopupId, String),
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
    /// that was only opened to download a file.
    Leave(TabId),
    /// One of Aero's shortcuts, pressed while the page had the keyboard.
    Key(egui::Modifiers, egui::Key),
    /// WebView2 is missing or won't start; pages can't open.
    EngineMissing(String),
}

impl WebEvent {
    /// The tab it's about, if it's about one.
    pub fn tab(&self) -> Option<TabId> {
        use WebEvent::*;
        match self {
            Title(t, _) | Address(t, _) | Loading(t, _) | Color(t, _) | Blocked(t, _) | Icon(t, _) | Found(t, ..) | Visited(t, _) => Some(*t),
            History { tab, .. } | LoginAsk(tab, _) | LoginClose(tab) | Leave(tab) | AddExtension(tab) | LoginUsed(tab, _) => Some(*tab),
            Popup(..) | Download(_) | DownloadsLost | ExtensionFailed(_) | Account(_) | Key(..) | EngineMissing(_) => None,
        }
    }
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
        (false, false, 0x74) => Key::F5,
        (true, false, 0x09) => Key::Tab,
        (true, false, 0x45) => Key::E,
        (true, false, 0x46) => Key::F,
        (true, false, 0x4E) => Key::N,
        (true, false, 0x4C) => Key::L,
        (true, false, 0x52) => Key::R,
        (true, false, 0x54) => Key::T,
        (true, false, 0x57) => Key::W,
        (true, false, 0x31..=0x39) => Key::from_name(&(vk - 0x30).to_string())?,
        _ => return None,
    };
    Some((egui::Modifiers { alt, ctrl, shift, mac_cmd: false, command: ctrl }, key))
}

/// Where Aero keeps its data: `%LOCALAPPDATA%\Aero`.
pub fn data_dir() -> std::path::PathBuf {
    std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Aero")
}

#[cfg(windows)]
pub use imp::*;

#[cfg(windows)]
mod imp {
    use super::{data_dir, Download, LoginBox, PopupId, PxRect, WebEvent};
    use crate::blocker::{self, Blocker};
    use crate::pages::{self, Problem};
    use aero_core::address::display_parts;
    use aero_core::logins::safe_origin;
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
    use windows::Win32::Foundation::{HWND, RECT};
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
    const PAGE_SCRIPT: &str = r#"(() => {
  const bridge = window.chrome && window.chrome.webview;
  if (!bridge) return;
  const post = m => bridge.postMessage(m);
  try { delete window.chrome.webview; } catch (_) {}
  addEventListener('aero', e => post('page:' + String(e.detail).slice(0, 200)));
  if (window.top !== window) return;

  const rgb = c => {
    const m = /rgba?\(([\d.]+),\s*([\d.]+),\s*([\d.]+)(?:,\s*([\d.]+))?/.exec(c || '');
    return m && (m[4] === undefined || +m[4] > 0.9) ? m.slice(1, 4).map(v => Math.round(+v)).join(',') : null;
  };
  // The colour scheme the page asks for, in its styles or in a <meta>; 'normal' = it says nothing.
  const scheme = () => {
    const css = getComputedStyle(document.documentElement).colorScheme;
    const meta = document.querySelector('meta[name="color-scheme" i]');
    return css === 'normal' && meta ? meta.content : css;
  };
  const colorAt = x => {
    for (let el = document.elementFromPoint(x, 1); el; el = el.parentElement) {
      const s = getComputedStyle(el);
      const c = rgb(s.backgroundColor);
      if (c) return c;
      if (s.backgroundImage !== 'none') return null;
    }
    // Over the body's margin: its background fills the whole page.
    const body = rgb(getComputedStyle(document.body).backgroundColor);
    if (body) return body;
    const dark = matchMedia('(prefers-color-scheme: dark)').matches &&
      /dark/.test(scheme());
    return dark ? '18,18,18' : '255,255,255';
  };
  // With Windows set to dark, the engine gives a page that names no colour scheme a dark scrollbar,
  // even a white page. So a light one is told it's light, which is how it's drawn anyway.
  let toldLight = false;
  const fixScrollbar = () => {
    const root = document.documentElement;
    const c = rgb(getComputedStyle(document.body).backgroundColor) || rgb(getComputedStyle(root).backgroundColor) || '255,255,255';
    const light = c.split(',').reduce((a, v) => a + +v, 0) > 384;
    if (light && scheme() === 'normal') { root.style.colorScheme = 'light'; toldLight = true; }
    else if (!light && toldLight) { root.style.colorScheme = ''; toldLight = false; }
  };
  let sent = '', colorTimer = 0;
  const sendColor = () => {
    if (!document.body) return;
    fixScrollbar();
    const counts = {}, w = innerWidth;
    for (let i = 0; i < 7; i++) { const c = colorAt(4 + (w - 28) * i / 6); if (c) counts[c] = (counts[c] || 0) + 1; }
    let best = null, n = 0;
    for (const c in counts) if (counts[c] > n) { best = c; n = counts[c]; }
    if (best && n >= 5 && best !== sent) { sent = best; post('color:' + best); }
  };
  const colorSoon = () => { if (!colorTimer) colorTimer = setTimeout(() => { colorTimer = 0; sendColor(); }, 150); };
  addEventListener('DOMContentLoaded', sendColor);
  addEventListener('load', sendColor);
  addEventListener('scroll', colorSoon, { passive: true });
  addEventListener('resize', colorSoon);

  // On Google's own pages: your account picture from Google's top bar, or '' once signed out.
  if (location.protocol === 'https:' && /(^|\.)google\.com$/.test(location.hostname)) {
    let account = null;
    const sendAccount = () => {
      const pic = document.querySelector('a[href*="accounts.google.com/SignOutOptions"] img');
      const v = pic ? pic.src : document.querySelector('a[href*="accounts.google.com/ServiceLogin"]') ? '' : null;
      if (v !== null && v !== account) { account = v; post('account:' + v); }
    };
    addEventListener('load', () => [0, 1500, 5000].forEach(ms => setTimeout(sendAccount, ms)));
  }

  // The Chrome Web Store's own "Add to Chrome" button asks the browser to install, which this engine
  // starts and then breaks off. Aero does it instead, and tells the store it was called off.
  if (location.origin === 'https://chromewebstore.google.com') {
    const take = (...args) => {
      post('store:add');
      const done = args.find(a => typeof a === 'function');
      return done ? void done('user_cancelled') : Promise.resolve('user_cancelled');
    };
    const store = window.chrome && chrome.webstorePrivate;
    for (const name of ['beginInstallWithManifest3', 'install', 'completeInstall']) {
      if (store && store[name]) Object.defineProperty(store, name, { value: take });
    }
  }

  // Saved logins: says where a clicked login box is, so Aero can list your names under it. The list
  // is Aero's own window: the page can't see it, hide it or press it. Only the picked login comes back.
  if (location.protocol === 'https:' || /^(localhost|127\.0\.0\.1)$/.test(location.hostname)) {
    const setValue = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
    const isPassword = el => el instanceof HTMLInputElement && el.type === 'password' && el.autocomplete !== 'new-password';
    const isText = el => el instanceof HTMLInputElement && /^(text|email|tel)$/.test(el.type);
    const visible = el => el.offsetWidth > 0 && !el.disabled && !el.readOnly;
    const inputs = el => [...(el.form || document).querySelectorAll('input')].filter(visible);
    const isName = el => isText(el) && (el.type === 'email' || /user|email/.test(el.autocomplete) ||
      /user|e-?mail|login/i.test(el.name + ' ' + el.id) || (el.form && inputs(el).some(isPassword)));
    let field = null, asked = false;
    const close = () => { if (asked) post('login:close'); asked = false; };
    const ask = (e, keyboard) => {
      const el = e.composedPath()[0];
      if (!e.isTrusted || !(isPassword(el) || isName(el))) return;
      field = el;
      asked = true;
      const r = el.getBoundingClientRect(), px = devicePixelRatio;
      post('login:' + [inputs(el).some(isPassword) ? 1 : 0, keyboard, r.left * px, r.bottom * px, r.width * px]);
    };
    addEventListener('click', e => { if (!e.composedPath()[0].value) ask(e, 0); }, true);
    addEventListener('keydown', e => { if (e.key === 'ArrowDown') ask(e, 1); else close(); }, true);
    addEventListener('pointerdown', close, true);
    addEventListener('scroll', close, true);
    addEventListener('resize', close);

    // Logging in: Enter or a button, with a password typed. Aero then offers to save it.
    let used = '';
    const sendUsed = e => {
      if (!e.isTrusted) return;
      const all = [...document.querySelectorAll('input')];
      const pass = all.filter(i => i.type === 'password' && i.value && visible(i)).pop(); // of a new one and its repeat, the last
      if (!pass) return;
      const near = pass.form ? all.filter(i => i.form === pass.form) : all;
      const names = near.slice(0, near.indexOf(pass)).filter(i => i.value && (isText(i) || /user|email/.test(i.autocomplete)));
      const name = names.filter(isName).pop() || names.pop();
      const now = JSON.stringify([name ? name.value.trim() : '', pass.value]);
      if (now !== used) { used = now; post('used:' + now); }
    };
    addEventListener('submit', sendUsed, true);
    addEventListener('keydown', e => { if (e.key === 'Enter' && e.composedPath()[0] instanceof HTMLInputElement) sendUsed(e); }, true);
    addEventListener('click', e => {
      const b = e.composedPath().find(n => n instanceof Element && n.matches('button, input[type=submit], [role=button]'));
      // A button right beside a box is for that box, like the eye that shows the password.
      if (b && ![...b.parentElement.children].some(n => n instanceof HTMLInputElement && n !== b && n.type === 'password')) sendUsed(e);
    }, true);

    const put = (el, v) => {
      setValue.call(el, v);
      el.dispatchEvent(new Event('input', { bubbles: true }));
      el.dispatchEvent(new Event('change', { bubbles: true }));
    };
    bridge.addEventListener('message', e => {
      const m = e.data;
      if (m.origin !== location.origin) return;
      if (m.fill && field && field.isConnected) {
        const all = inputs(field), pass = isPassword(field) ? field : all.find(isPassword);
        const name = pass === field ? all.slice(0, all.indexOf(field)).filter(isText).pop() : field;
        if (name && m.fill[0]) put(name, m.fill[0]);
        if (pass) { put(pass, m.fill[1]); pass.focus(); }
      }
    });
  }

  const seenClasses = new Set(), seenIds = new Set();
  let newClasses = [], newIds = [], flushTimer = 0;
  const note = el => {
    if (el.id && !seenIds.has(el.id)) { seenIds.add(el.id); newIds.push(el.id); }
    if (el.classList) for (const c of el.classList) if (!seenClasses.has(c)) { seenClasses.add(c); newClasses.push(c); }
  };
  const scan = root => { note(root); for (const el of root.querySelectorAll('[id],[class]')) note(el); };
  const flush = () => {
    if (!newClasses.length && !newIds.length) return;
    post('cosmetic:0\n' + newClasses.splice(0, 3000).join(' ') + '\n' + newIds.splice(0, 3000).join(' '));
    if (newClasses.length || newIds.length) setTimeout(flush, 50);
  };
  post('cosmetic:1\n\n');
  addEventListener('DOMContentLoaded', () => {
    scan(document.documentElement);
    flush();
    new MutationObserver(list => {
      for (const m of list) for (const n of m.addedNodes) if (n.nodeType === 1) scan(n);
      if (!flushTimer) flushTimer = setTimeout(() => { flushTimer = 0; flush(); colorSoon(); }, 300);
    }).observe(document.documentElement, { childList: true, subtree: true });
  });
})();"#;

    /// Runs in an extension's bare file: finds the marked page among the tabs, by its address where
    /// extensions may not look inside, and opens the panel for it.
    const FIND_TAB: &str = r#"async (mark, url, path) => {
  const go = id => location.replace(path + id);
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
        Popup(PopupId, String, ICoreWebView2NewWindowRequestedEventArgs, ICoreWebView2Deferral),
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
        /// Ctrl+E opens a side panel.
        side_key: Cell<bool>,
        next_popup: Cell<u64>,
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
        suspended: bool,
        /// The global blocking setting changed since this page was loaded.
        reload_for_blocking: bool,
        /// The address and problem of the Aero page now showing instead of the site.
        problem: Option<(String, Problem)>,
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
        kept: HashSet<TabId>,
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
                side_key: Cell::new(false),
                next_popup: Cell::new(1),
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
                kept: HashSet::new(),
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
            if unsafe { env.CreateCoreWebView2Controller(HWND(self.parent as _), &handler) }.is_err() {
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
            if let Err(e) = unsafe { wire(&self.shared, env, tab, &controller, &webview) } {
                eprintln!("aero: setting up a page failed: {e:?}");
            }
            if !std::mem::replace(&mut self.extensions_set, true) {
                let _ = unsafe { give_extensions(&self.shared, &webview) };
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
                suspended: false,
                reload_for_blocking: false,
                problem: None,
            };
            self.views.insert(tab, view);
        }

        pub fn close(&mut self, tab: TabId) {
            self.pending.remove(&tab);
            self.kept.remove(&tab);
            if self.sides.remove(&tab).is_some() && self.sides.is_empty() {
                self.kept.clear(); // its work ends with it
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

        /// Keeps a background tab drawn, as an extension works in it.
        pub fn keep(&mut self, tab: TabId) {
            self.kept.insert(tab);
        }

        pub fn side_key(&self, on: bool) {
            self.shared.side_key.set(on);
        }

        /// Opens an extension's panel, as `side`, for the page in the tab `page`.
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
                    let worked_on = self.kept.contains(&tab) || self.sides.iter().any(|(s, of)| *s == tab || of.page == tab);
                    let aside = worked_on.then_some(PxRect { y: rect.y + 2 * rect.h.max(1), ..rect });
                    let shows = place.is_some();
                    if let Some(rect) = place.or(aside).filter(|_| visible) {
                        // Until it's ready the page is drawn just below the window, out of sight. Hidden
                        // pages aren't drawn at all, so it would only start once it was shown.
                        let at = if v.ready { rect } else { PxRect { y: rect.y + rect.h, ..rect } };
                        if v.bounds != Some(at) {
                            let r = RECT { left: at.x, top: at.y, right: at.x + at.w, bottom: at.y + at.h };
                            let _ = v.controller.SetBounds(r);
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
                        let _ = v.controller.SetIsVisible(false);
                        memory_target(&v.webview, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW);
                        v.shown = false;
                        v.hidden_since = now;
                    }
                    // Only background tabs sleep, and not while an extension's panel works on them.
                    if active == Some(tab) || self.sides.iter().any(|(s, of)| *s == tab || of.page == tab) {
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
                            _ => {
                                self.shared.page.borrow_mut().insert(tab, url.clone());
                                url
                            }
                        };
                        out.push(WebEvent::Address(tab, url));
                    }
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
                    Note::Popup(id, url, args, deferral) => {
                        self.popups.insert(id, (args, deferral));
                        out.push(WebEvent::Popup(id, url));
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
            } else if msg == "store:add" {
                out.push(WebEvent::AddExtension(tab));
            } else if let Some(pic) = msg.strip_prefix("account:") {
                // Only Google's pages get this far (checked where messages arrive).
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
            let css = self.shared.blocker.borrow().cosmetic_css(&page, &classes, &ids, first);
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
            let Some(v) = self.views.get(&tab) else { return };
            let mut p = PWSTR::null();
            let here = unsafe { v.webview.Source(&mut p) }.ok().and_then(|()| safe_origin(&take_pwstr(p)));
            if here.as_deref() == Some(origin) {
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
    }

    impl Drop for Web {
        fn drop(&mut self) {
            for (_, v) in self.views.drain() {
                let _ = unsafe { v.controller.Close() };
            }
        }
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
                    if result.is_err() {
                        s.note(Note::App(WebEvent::ExtensionFailed(id)));
                    }
                    Ok(())
                }));
                p.AddBrowserExtension(&folder, &added)?;
            }
            Ok(())
        }));
        profile.GetBrowserExtensions(&have)
    }

    /// Settings and event handlers for a new page.
    unsafe fn wire(
        shared: &Rc<Shared>,
        env: &ICoreWebView2Environment,
        tab: TabId,
        controller: &ICoreWebView2Controller,
        webview: &ICoreWebView2,
    ) -> windows::core::Result<()> {
        let mut token = 0i64;
        if let Ok(c2) = controller.cast::<ICoreWebView2Controller2>() {
            c2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 255, R: 255, G: 255, B: 255 })?;
        }
        // Offer to save passwords and fill in forms, like any browser.
        if let Ok(profile) = webview.cast::<ICoreWebView2_13>().and_then(|w| w.Profile()).and_then(|p| p.cast::<ICoreWebView2Profile6>()) {
            // Aero saves passwords itself. What the engine saved before still fills in.
            let _ = profile.SetIsPasswordAutosaveEnabled(false);
            let _ = profile.SetIsGeneralAutofillEnabled(true);
        }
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
                    s.note(Note::App(WebEvent::Download(Download { id, file: file.to_owned(), got, total, done })));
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
                s.note(Note::Finished(tab, ok.as_bool(), status));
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
                    if let Some(used) = msg.strip_prefix("used:") {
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
                s.note(Note::Popup(id, take_pwstr(p), args, deferral));
            }
            Ok(())
        }));
        webview.add_NewWindowRequested(&h, &mut token)?;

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
            if let Some((mods, key)) = ours.filter(|(_, k)| *k != egui::Key::E || s.side_key.get()) {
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
        pub fn side_key(&self, _on: bool) {}
        pub fn keep(&mut self, _tab: TabId) {}
        pub fn open_side(&mut self, _parent: isize, _side: TabId, _page: TabId, _ext: &crate::extensions::Side) {}
        pub fn events(&mut self) -> Vec<WebEvent> {
            Vec::new()
        }
        pub fn back(&mut self, _tab: TabId) {}
        pub fn forward(&mut self, _tab: TabId) {}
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
        pub fn set_blocking(&mut self, _on: bool) {}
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
    fn page_shortcuts_map_to_aero_keys() {
        assert_eq!(shortcut(0x54, true, false, false).map(|s| s.1), Some(egui::Key::T));
        assert_eq!(shortcut(0x33, true, false, false).map(|s| s.1), Some(egui::Key::Num3));
        assert_eq!(shortcut(0x27, false, false, true).map(|s| s.1), Some(egui::Key::ArrowRight));
        assert_eq!(shortcut(0x74, false, false, false).map(|s| s.1), Some(egui::Key::F5));
        assert!(shortcut(0x41, true, false, false).is_none()); // Ctrl+A stays with the page
        assert!(shortcut(0x54, false, false, false).is_none()); // typing "t"
    }
}
