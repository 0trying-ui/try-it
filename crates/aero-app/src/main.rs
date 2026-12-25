// Hide the console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod blocker;
mod chrome;
mod extensions;
#[cfg(windows)]
mod install;
mod pages;
mod platform;
mod theme;
#[cfg(windows)]
mod update;
mod web;

use aero_core::address;
use aero_core::bookmarks::{self, Bookmark, Bookmarks, Zooms};
use aero_core::history::{self, History};
use aero_core::extensions::{self as ext, Extension};
use aero_core::logins::{self, Login};
use aero_core::session;
use aero_core::settings::{Settings, SEARCH, SIDE_W};
use aero_core::sites::Sites;
use aero_core::tabs::{CloseOutcome, TabId, TabStrip, NEW_TAB_TITLE};
use chrome::{Action, Banner, ChromeState, ExtensionClick, PasswordClick, Pick, Ring, SaveAnswer, Setting, Store};
use eframe::egui::{self, Pos2, Rect, Vec2, ViewportCommand};
use std::collections::HashMap;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use web::{Download, PxRect, Web, WebEvent};

/// What's shared by all of Aero's windows, and the windows.
struct Aero {
    /// The window being drawn or acted on: the first one, except while another has its turn.
    win: Win,
    /// The other windows. While one of them has its turn, the first is here in its place.
    others: Vec<Win>,
    next_window: u64,
    /// The window in front, or the last one that was: pages' news about no tab in particular goes there.
    front: u64,
    /// News from the pages, until the window it's for has its turn.
    inbox: Vec<WebEvent>,
    moves: Vec<Move>,
    /// The tabs of a window closed moments ago, as saved text. Closing the windows one after the
    /// other is how you quit, so they're kept with the last window's.
    just_closed: Option<(Instant, String)>,
    /// When to hand unused memory back to Windows: a little after starting, and after each page load.
    tidy_at: Option<Instant>,
    icon: std::sync::Arc<egui::IconData>,
    web: Web,
    sites: Sites,
    /// This round's downloads, kept until the ring is clicked after they end.
    downloads: Vec<Download>,
    /// When Windows Hello last said it's you; asked again after a while.
    unlocked: Option<Instant>,
    settings: Settings,
    /// The greeting's choices while it's open, on the very first start; kept only on "Start browsing".
    welcome: Option<Settings>,
    /// The greeting's window has lost winit's sliver of frame.
    welcome_styled: bool,
    /// The greeting's "Make Aero my default browser".
    make_default: bool,
    extensions: Vec<Extension>,
    /// The extension that has a side panel, and its picture.
    side: Option<(extensions::Side, Option<egui::TextureHandle>)>,
    /// The open side panels: for each tab with one, the panel's own id and when it began to slide in.
    sides: HashMap<TabId, (TabId, Instant)>,
    /// ChatGPT's and Claude's marks for the side panel button, made when first drawn.
    panel_icons: Option<[egui::TextureHandle; 2]>,
    /// The colour of the panel as it's shown, which the row above it takes on, and when Aero last looked.
    motion: bool,
    side_color: HashMap<TabId, [u8; 3]>,
    side_seen: Instant,
    side_changed: bool,
    /// The extension being downloaded, its name, and where the result arrives.
    adding: Option<(String, String, mpsc::Receiver<Result<extensions::Ready, &'static str>>)>,
    /// Questions and notices; the first one shows.
    asks: std::collections::VecDeque<Ask>,
    /// You said yes to closing while files download.
    quit_ok: bool,
    /// Your own picture behind the block, and the least darkening it needs.
    banner: Option<(egui::TextureHandle, f32)>,
    /// What each tab's page last reported.
    pages: HashMap<TabId, PageInfo>,
    /// History, sites and settings are kept (not with --demo).
    remember: bool,
    /// Tabs are saved for next time (not with --demo or --private).
    keep_tabs: bool,
    saved: String,
    saved_at: Instant,
    /// Your Google picture (see [`WebEvent::Account`]), its address, and downloads arriving.
    avatar: Option<egui::TextureHandle>,
    avatar_url: String,
    avatar_got: (mpsc::Sender<Vec<u8>>, mpsc::Receiver<Vec<u8>>),
    /// Pages opened, newest first (`history.txt`), saved with the tabs when it changed.
    history: History,
    history_changed: bool,
    bookmarks: Bookmarks,
    /// How far each site is zoomed (`zoom.txt`); private windows keep their own, unsaved.
    zooms: Zooms,
    /// Site icons for the history list and the bookmarks row, by site; `None` for a site without one.
    site_icons: HashMap<String, Option<egui::TextureHandle>>,
}

/// Address commands: type ">" in the search bar or the address and these show under it.
/// Name, key, and whether it needs a page open.
const COMMANDS: [(&str, &str, bool); 16] = [
    ("Split view", "Ctrl+\\", true),
    ("Reading mode", "Ctrl+Shift+R", true),
    ("Hide a box", "Ctrl+Shift+H", true),
    ("Floating video", "Ctrl+Shift+P", true),
    ("Find in page", "Ctrl+F", true),
    ("Bookmark this page", "Ctrl+D", true),
    ("Print", "Ctrl+P", true),
    ("Zoom in", "Ctrl +", true),
    ("Zoom out", "Ctrl −", true),
    ("Reset zoom", "Ctrl+0", true),
    ("Reopen closed tab", "Ctrl+Shift+T", false),
    ("History", "Ctrl+H", false),
    ("Downloads", "Ctrl+J", false),
    ("New window", "Ctrl+N", false),
    ("New private window", "Ctrl+Shift+N", false),
    ("Settings", "", false),
];

fn command_action(name: &str) -> Option<Action> {
    Some(match name {
        "Split view" => Action::Split,
        "Reading mode" => Action::Reading,
        "Hide a box" => Action::HideBox,
        "Floating video" => Action::FloatVideo,
        "Find in page" => Action::Find,
        "Bookmark this page" => Action::Bookmark,
        "Print" => Action::Print,
        "Zoom in" => Action::Zoom(1),
        "Zoom out" => Action::Zoom(-1),
        "Reset zoom" => Action::Zoom(0),
        "Reopen closed tab" => Action::ReopenTab,
        "History" => Action::History,
        "Downloads" => Action::Downloads,
        "New window" => Action::NewWindow,
        "New private window" => Action::NewPrivateWindow,
        "Settings" => Action::Settings,
        _ => return None,
    })
}

/// The commands matching what's typed after ">" (every word somewhere in the name), in list order.
fn find_commands(typed: &str, page: bool) -> Vec<(&'static str, &'static str)> {
    let words: Vec<String> = typed.split_whitespace().map(str::to_lowercase).collect();
    COMMANDS.iter().filter(|c| page || !c.2).filter(|c| words.iter().all(|w| c.0.to_lowercase().contains(w.as_str()))).map(|c| (c.0, c.1)).collect()
}

/// History under the search bar (or the address), while it's open.
#[derive(Default)]
struct Suggest {
    open: bool,
    /// Something was typed since it opened, so it narrows to that; otherwise it shows the latest.
    typed: bool,
    /// The row picked with ↑ ↓.
    selected: Option<usize>,
    /// Its rows' addresses as last shown.
    urls: Vec<String>,
    /// The list itself had the keyboard (it was clicked).
    list_focused: bool,
    /// When neither the text box nor the list had the keyboard any more.
    lost: Option<Instant>,
}

/// Which of Aero's own menus is open.
#[derive(Clone)]
enum MenuKind {
    Address,
    Panel,
    Tab(TabId),
    /// One bookmark (its place), and all of them.
    Bookmark(usize),
    Bookmarks,
    Downloads,
    /// Whose microphone, camera or screen to stop, when several are on.
    Sharing(Vec<(TabId, String)>),
    /// A right-click in this page.
    Page(TabId, Vec<web::PageItem>),
}

/// What happens with the answer to an [`Ask`]; true for yes.
type Then = Box<dyn FnOnce(&mut Aero, &egui::Context, bool)>;

/// A question, or (without `then`) a notice, in Aero's own window until it's answered.
struct Ask {
    title: String,
    text: String,
    yes: String,
    then: Option<Then>,
    /// When it first showed, and whether it has had the keyboard.
    since: Option<Instant>,
    used: bool,
}

/// An open right-click menu: which, where on the screen, since when, whether it has had the keyboard.
struct Menu { kind: MenuKind, at: Pos2, since: Instant, used: bool }

/// One of Aero's windows.
struct Win {
    /// 0 is the first window, which egui needs for as long as Aero runs.
    number: u64,
    /// Where it opens (points on the screen), for windows after the first.
    place: Rect,
    tabs: TabStrip,
    /// OS window tweaks are applied once, on the first frame.
    window_styled: bool,
    /// Text typed in the search bar or address pill.
    input: String,
    panel_exit: Option<(TabId, Instant)>,
    video: Option<TabId>,
    fullscreen: Option<platform::Fullscreen>,
    // Fullscreen and maximized windows show the search block without resizing.
    inset_tab: Option<TabId>,
    focus_input: bool,
    /// Finding in this tab's page: the selected match and how many. `input` holds the text.
    find: Option<(TabId, i32, i32)>,
    /// Split view: two tabs side by side, and the left one's share of the width. Shown while one
    /// of them is the active tab.
    split: Option<(TabId, TabId, f32)>,
    /// The split half whose address pill was clicked: it becomes the active tab.
    split_pick: Option<TabId>,
    offer: Option<Offer>,
    /// The file with passwords is to be picked; done next frame, once the question is gone.
    import: bool,
    /// When the settings were opened, while they are.
    settings_open: Option<Instant>,
    /// The settings have had the keyboard since they were opened.
    settings_used: bool,
    /// What's open: the settings, or something else in their place.
    panel: Panel,
    /// The one last closed by pressing somewhere else, and when.
    left_panel: Option<(Panel, Instant)>,
    /// The password list, with the passwords, only while it's open.
    passwords: chrome::Passwords,
    /// Windows Hello is asking; its answer arrives here.
    asking: Option<mpsc::Receiver<bool>>,
    /// A login just used, offered for saving: the tab, whether it replaces a password, and since when.
    save_offer: Option<(TabId, Login, bool, Instant)>,
    /// "Choose picture…" was clicked; done next frame, like `import`.
    choose_banner: bool,
    /// The window is being dragged; the page gets the keyboard back afterwards.
    dragging: bool,
    /// It was made by dragging a tab out of this window (HWND), and goes on being dragged once it shows.
    torn_from: Option<isize>,
    /// Dragged by its only tab: dropped on another window, the tab goes into that one.
    by_tab: bool,
    closing: bool,
    /// The window itself, which the pages are placed inside (Windows HWND; 0 elsewhere, or not yet).
    hwnd: isize,
    /// Which layout is drawn: the one-row page layout, or the floating block.
    layout_page: bool,
    grow: Option<Grow>,
    /// Where the page window was before it last shrank to the block, and whether it was maximized.
    page_window: Option<(Rect, bool)>,
    /// A private window: its pages keep nothing, and it isn't saved with the tabs.
    private: bool,
    /// A private window's zooms, forgotten with it.
    zooms: Zooms,
    suggest: Suggest,
    menu: Option<Menu>,
    /// How far open the bookmarks row is now, in points (it slides open and shut).
    bookmarks_h: f32,
}

impl Win {
    fn new(number: u64, tabs: TabStrip, place: Rect) -> Self {
        let page = number > 0 && tabs.active().is_some_and(|t| !t.url.is_empty());
        Self {
            number,
            place,
            layout_page: page,
            tabs,
            window_styled: false,
            input: String::new(),
            panel_exit: None,
            video: None,
            fullscreen: None,
            inset_tab: None,
            focus_input: !page,
            split: None,
            split_pick: None,
            find: None,
            offer: None,
            import: false,
            settings_open: None,
            settings_used: false,
            panel: Panel::Settings,
            left_panel: None,
            passwords: Default::default(),
            asking: None,
            save_offer: None,
            choose_banner: false,
            dragging: false,
            torn_from: None,
            by_tab: false,
            closing: false,
            hwnd: 0,
            grow: None,
            page_window: None,
            private: false,
            zooms: Zooms::default(),
            suggest: Suggest::default(),
            menu: None,
            bookmarks_h: 0.0,
        }
    }
}

/// What can hang from the top right.
#[derive(Clone, Copy, PartialEq)]
enum Panel {
    Settings,
    Extensions,
    Passwords,
    /// The first start's greeting.
    Welcome,
}

impl Win {
    /// Whether this page is one of the window's: a tab's, or the panel beside one.
    fn owns(&self, sides: &HashMap<TabId, (TabId, Instant)>, id: TabId) -> bool {
        self.tabs.has(id) || sides.iter().any(|(page, side)| side.0 == id && self.tabs.has(*page))
    }
}

/// Changes to which windows there are, made once every window has had its turn.
enum Move {
    /// A new window with a new tab.
    Open(Win),
    /// Puts all tabs of one window (number) into another.
    Join(u64, u64),
}

/// The saved names now listed under a login box.
struct Offer {
    tab: TabId,
    origin: String,
    /// Empty: "Import from Firefox…" is offered instead.
    users: Vec<String>,
    /// Where the list goes (points on the screen), its width, and where Aero's window was then.
    at: Pos2,
    width: f32,
    window: Option<Rect>,
    selected: Option<usize>,
    focus: bool,
    since: Instant,
}

#[derive(Default)]
struct PageInfo {
    can_go_back: bool,
    /// The site last counted as visited in this tab, so moving around inside it counts once.
    visited: String,
    /// When the current load started, while it is loading.
    loading: Option<Instant>,
    /// The colour along the page's top edge, which the row takes on.
    color: Option<[u8; 3]>,
    blocked: u32,
    /// The site's icon for the tab, and how light it is (0–1).
    icon: Option<(egui::TextureHandle, f32)>,
    /// The page's zoom in percent (0 until the engine says: 100), when you last changed it, and the
    /// zoom Aero itself just asked for (that change isn't news).
    zoom: u32,
    zoom_at: Option<Instant>,
    zoom_expect: Option<u32>,
    /// The page holds an article (reading mode can show it), and whether reading mode is on.
    article: bool,
    reading: bool,
}

impl PageInfo {
    fn zoom(&self) -> u32 {
        if self.zoom == 0 { 100 } else { self.zoom }
    }
}

/// The window growing into the page layout, or shrinking back to the block.
struct Grow {
    start: Instant,
    from: Rect,
    to: Rect,
    to_page: bool,
    maximize: bool,
    /// The page has been laid out for its final size (see `window`); the clock starts then.
    prepared: bool,
}

impl Grow {
    /// How long after the start `progress` reaches `k`.
    fn time_at(&self, k: f32) -> f32 {
        let k = k.clamp(0.0, 1.0);
        let t = if self.to_page {
            1.0 - (1.0 - k).cbrt()
        } else if k < 0.5 {
            (k / 4.0).cbrt()
        } else {
            1.0 - (2.0 * (1.0 - k)).cbrt() / 2.0
        };
        t * if self.to_page { theme::GROW_SECS } else { theme::SHRINK_SECS }
    }

    /// 0 → 1. Growing: eased out, so Enter gets an answer at once. Shrinking: slower and eased
    /// in and out, so the search bar's return can be followed.
    fn progress(&self) -> f32 {
        let secs = if self.to_page { theme::GROW_SECS } else { theme::SHRINK_SECS };
        let t = (self.start.elapsed().as_secs_f32() / secs).min(1.0);
        if self.to_page {
            1.0 - (1.0 - t).powi(3)
        } else if t < 0.5 {
            4.0 * t * t * t
        } else {
            1.0 - (2.0 - 2.0 * t).powi(3) / 2.0
        }
    }
}

impl Aero {
    fn new(cc: &eframe::CreationContext<'_>, demo: bool) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        theme::style_tips(&cc.egui_ctx);
        *platform::NOTICES.lock().unwrap() = Some((cc.egui_ctx.clone(), Vec::new()));
        // Ctrl + and Ctrl − zoom the page, not Aero.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let saved_settings = std::fs::read_to_string(settings_file());
        // No settings saved yet: Aero's very first start, so it greets you (not in a test or a private window).
        let first_start = saved_settings.is_err() && !demo && !std::env::args().any(|a| a == "--private");
        let settings = Settings::from_text(&saved_settings.unwrap_or_default());
        let read = |name: &str| if demo { String::new() } else { std::fs::read_to_string(web::data_dir().join(name)).unwrap_or_default() };
        cc.egui_ctx.set_theme(chrome::theme_preference(settings.appearance));
        // `--private` starts with a private window and leaves last time's tabs alone, saved for later.
        let private = std::env::args().any(|a| a == "--private");
        let saved = if demo || private { String::new() } else { std::fs::read_to_string(session_file()).unwrap_or_default() };
        let mut tabs = TabStrip::new();
        let mut others = Vec::new();
        let mut first_place = None;
        if demo {
            // Same tabs as the design mockup; used for screenshots.
            let first = tabs.active().unwrap().id;
            tabs.set_title(first, "Rust async book");
            tabs.open("Weather — 7 day forecast", "");
            tabs.open("Recipe: miso ramen", "");
            tabs.open("Hacker News", "");
            tabs.activate(first);
        } else if settings.restore && !private {
            // Last time's tabs come back, with the new tab last and active, so Aero starts as the
            // small block. Their pages load when you open them.
            for (bounds, strip) in session::windows(&saved) {
                let ppp = cc.egui_ctx.pixels_per_point();
                let place = bounds.filter(|&r| platform::visible_rect(r)).map(|[l,t,r,b]| {
                    Rect::from_min_max(Pos2::new(l as f32, t as f32) / ppp, Pos2::new(r as f32, b as f32) / ppp)
                }).unwrap_or_else(|| Rect::from_min_size(Pos2::new(80.0, 80.0), Vec2::new(theme::WINDOW_W, theme::WINDOW_H)));
                if first_place.is_none() {
                    first_place = Some(place);
                    tabs = strip;
                } else {
                    let small = Rect::from_min_size(place.min, Vec2::new(theme::WINDOW_W, theme::WINDOW_H));
                    others.push(Win::new(others.len() as u64 + 1, strip, small));
                }
            }
        }
        // Restored tabs show their site's icon from last time until they load.
        let mut pages: HashMap<TabId, PageInfo> = HashMap::new();
        for tab in tabs.tabs() {
            if let Some(png) = icon_file(&tab.url).and_then(|f| std::fs::read(f).ok()) {
                pages.entry(tab.id).or_default().icon = icon_texture(&cc.egui_ctx, &png);
            }
        }
        #[cfg(windows)]
        if !demo {
            update::check_in_background();
        }
        let mut web = Web::new(&cc.egui_ctx, settings.low_memory);
        web.set_blocking(settings.block_ads);
        web.set_appearance(settings.appearance);
        let mut extensions = std::fs::read_to_string(extensions_file()).map(|t| ext::from_text(&t));
        if let (Ok(list), false) = (&mut extensions, demo) {
            let mut updated = false;
            for e in list.iter_mut() {
                if let Some(page) = extensions::take_update(&e.id) {
                    e.page = page;
                    updated = true;
                }
            }
            if updated {
                let _ = blocker::write_atomic(&extensions_file(), ext::to_text(list).as_bytes());
            }
            extensions::update_in_background(list.iter().filter(|e| e.on).map(|e| e.id.clone()).collect());
        }
        if let Ok(list) = &extensions {
            web.set_extensions(list.iter().map(|e| (e.id.clone(), e.on)).collect());
        }
        let mut win = Win { private, ..Win::new(0, tabs, first_place.unwrap_or(Rect::NOTHING)) };
        if first_start {
            win.panel = Panel::Welcome;
            win.settings_open = Some(Instant::now());
        }
        Self {
            welcome: first_start.then(|| settings.clone()),
            welcome_styled: false,
            make_default: true,
            win,
            next_window: others.len() as u64 + 1,
            others,
            front: 0,
            inbox: Vec::new(),
            moves: Vec::new(),
            just_closed: None,
            tidy_at: Some(Instant::now() + TIDY_AFTER),
            icon: std::sync::Arc::new(icon()),
            sites: if demo { Sites::default() } else { Sites::from_text(&std::fs::read_to_string(sites_file()).unwrap_or_default()) },
            downloads: Vec::new(),
            unlocked: None,
            web,
            settings,
            extensions: extensions.unwrap_or_default(),
            side: None,
            sides: HashMap::new(),
            panel_icons: None,
            motion: platform::animations(),
            side_color: HashMap::new(),
            side_seen: Instant::now(),
            side_changed: true,
            adding: None,
            asks: Default::default(),
            quit_ok: false,
            banner: std::fs::read(banner_file()).ok().and_then(|b| banner_texture(&cc.egui_ctx, &b)),
            pages,
            remember: !demo,
            keep_tabs: !demo && !private,
            saved,
            saved_at: Instant::now(),
            avatar: std::fs::read(avatar_file()).ok().and_then(|b| avatar_texture(&cc.egui_ctx, &b)),
            avatar_url: String::new(),
            avatar_got: mpsc::channel(),
            history: History::from_text(&read("history.txt")),
            history_changed: false,
            bookmarks: load_bookmarks(&read("bookmarks.txt"), &read("bookmarks.json")),
            zooms: Zooms::from_text(&read("zoom.txt")),
            site_icons: HashMap::new(),
        }
    }

    fn apply(&mut self, ctx: &egui::Context, action: Action) {
        let active = self.win.tabs.active().map(|t| t.id);
        self.win.offer = None;
        // Going anywhere else ends finding.
        if matches!(action, Action::ActivateTab(_) | Action::CloseTab(_) | Action::NewTab | Action::ReopenTab | Action::FocusAddress | Action::Login) {
            self.stop_finding();
        }
        match action {
            Action::Minimize => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
            Action::ToggleMaximize => {
                let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
            }
            Action::Close if self.others.is_empty() => {
                if self.may_quit(|a, ctx| a.apply(ctx, Action::Close)) {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            Action::Close => self.win.closing = true,
            Action::Side | Action::Chat => {
                let Some(page) = active.filter(|_| self.win.layout_page && !self.win.private) else { return };
                // Claude's extension when it's chosen and added; otherwise a web page: ChatGPT, or Claude's site.
                let chat = action == Action::Chat || !self.settings.claude || self.side.is_none();
                if self.web.chat(page) != chat {
                    if let Some((side, _)) = self.sides.remove(&page) {
                        self.web.close(side);
                        self.side_color.remove(&page);
                        self.win.panel_exit = None;
                    }
                }
                match self.sides.get(&page).copied() {
                    Some((side, _)) => {
                        if self.win.panel_exit.take().is_some() { return; }
                        if self.web.ready(side) && self.motion && self.settings.animations {
                            self.win.panel_exit = Some((page, Instant::now()));
                        } else {
                            self.sides.remove(&page);
                            self.side_color.remove(&page);
                            self.web.close(side);
                        }
                        self.web.focus(page);
                    }
                    None => {
                        let side = TabId::fresh();
                        self.sides.insert(page, (side, Instant::now()));
                        let site = if self.settings.claude && action != Action::Chat { "https://claude.ai/" } else { "https://chatgpt.com/" };
                        if chat { self.web.open_chat(self.win.hwnd, side, page, site); }
                        else if let Some((ext, _)) = &self.side { self.web.open_side(self.win.hwnd, side, page, ext); }
                    }
                }
                ctx.request_repaint();
            }
            Action::NewWindow => {
                let at = ctx.input(|i| i.viewport().outer_rect).map_or(Pos2::new(80.0, 80.0), |r| r.min + Vec2::splat(40.0));
                self.open_window(TabStrip::new(), at, Vec2::new(theme::WINDOW_W, theme::WINDOW_H), None, self.win.private);
            }
            Action::NewPrivateWindow => {
                let at = ctx.input(|i| i.viewport().outer_rect).map_or(Pos2::new(80.0, 80.0), |r| r.min + Vec2::splat(40.0));
                self.open_window(TabStrip::new(), at, Vec2::new(theme::WINDOW_W, theme::WINDOW_H), None, true);
            }
            Action::TearTab(id) => self.tear(ctx, id),
            Action::MoveTab(id, to) => {
                self.win.tabs.move_tab(id, to);
            }
            Action::DragLastTab => {
                platform::carry(self.win.hwnd, self.win.hwnd);
                self.win.by_tab = true;
            }
            Action::Settings | Action::Extensions | Action::Passwords => {
                let panel = match action {
                    Action::Extensions => Panel::Extensions,
                    Action::Passwords => Panel::Passwords,
                    _ => Panel::Settings,
                };
                // Pressing its own button already closed it, as a press anywhere else does: leave it closed.
                let just_closed = self.win.left_panel.take().is_some_and(|(p, at)| p == panel && at.elapsed() < Duration::from_millis(600));
                let was_open = self.win.settings_open.is_some() && self.win.panel == panel;
                self.close_settings();
                if was_open || just_closed {
                    return;
                }
                if panel == Panel::Passwords {
                    return self.ask_for_passwords(ctx);
                }
                self.win.panel = panel;
                self.win.settings_open = Some(Instant::now());
                self.win.settings_used = false;
            }
            Action::Downloads => {
                if self.downloads.is_empty() { return platform::info("Downloads", "No downloads this session."); }
                self.open_menu(ctx, MenuKind::Downloads);
            }
            Action::Print => if let Some(id) = active { self.web.script(id, "window.print()"); },
            Action::Bookmark => {
                let Some(tab) = self.win.tabs.active().cloned() else { return };
                self.bookmarks.toggle(&tab.url, &tab.title);
                self.save_bookmarks();
            }
            Action::Bookmarks => {
                if self.bookmarks.list.is_empty() {
                    return platform::info("Bookmarks", "Press Ctrl+D, or the star in the address, to keep a page here.");
                }
                self.open_menu(ctx, MenuKind::Bookmarks);
            }
            Action::BookmarkMenu(i) => self.open_menu(ctx, MenuKind::Bookmark(i)),
            // Ctrl+H: the list under the search bar (or the address), with the latest pages.
            Action::History => {
                if self.win.suggest.open {
                    self.win.suggest = Suggest::default();
                    return;
                }
                self.apply(ctx, Action::FocusAddress);
                self.win.suggest = Suggest { open: true, ..Default::default() };
            }
            Action::Suggest => {
                if !self.win.layout_page && !self.win.suggest.open {
                    self.win.suggest = Suggest { open: true, ..Default::default() };
                }
            }
            Action::Zoom(change) => {
                let Some(id) = active.filter(|_| self.win.layout_page) else { return };
                let page = self.pages.entry(id).or_default();
                let to = if change == 0 { 100 } else { bookmarks::step(page.zoom(), change > 0) };
                page.zoom_expect = None; // this one is yours
                if to == page.zoom() {
                    page.zoom_at = Some(Instant::now()); // nothing to change: still show where it is
                }
                if let Some(now) = self.web.zoom(id, to) {
                    self.on_web_event(ctx, WebEvent::Zoom(id, now));
                }
            }
            Action::OpenUrl(url, new_tab) => {
                self.win.suggest = Suggest::default();
                match active {
                    Some(here) if new_tab && self.win.layout_page => {
                        let id = self.win.tabs.open(&address::display_parts(&url).0, "");
                        self.open(id, &url);
                        self.win.tabs.activate(here); // behind this one
                    }
                    Some(id) => self.open(id, &url),
                    None => {}
                }
            }
            Action::StartDrag => {
                // Ignored unless Aero's own window has the keyboard, which a page usually has.
                platform::take_keyboard(self.win.hwnd);
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                self.win.dragging = true;
            }
            Action::ActivateTab(id) => {
                self.win.tabs.activate(id);
                self.win.input.clear();
            }
            Action::CloseTab(id) => self.close_tab(ctx, id),
            Action::NewTab => {
                self.win.tabs.open_new_tab();
                self.win.input.clear();
                self.win.focus_input = true;
            }
            Action::ReopenTab => {
                self.just_closed = None; // or it would be saved twice
                if let Some(id) = self.win.tabs.reopen() {
                    self.win.input.clear();
                    // Its page loads once the tab is shown, like a tab from last time.
                    let png = self.win.tabs.active().and_then(|t| icon_file(&t.url)).and_then(|f| std::fs::read(f).ok());
                    self.pages.entry(id).or_default().icon = png.and_then(|p| icon_texture(ctx, &p));
                }
            }
            Action::Find => {
                if let (Some(tab), true) = (active, self.win.layout_page && self.win.grow.is_none()) {
                    if self.win.find.is_none() {
                        self.win.input.clear();
                        self.win.find = Some((tab, 0, 0));
                    }
                    self.win.focus_input = true;
                }
            }
            Action::FindText(text) => active.into_iter().for_each(|t| {
                self.win.find = Some((t, 0, 0));
                self.web.find(t, &text);
            }),
            Action::FindNext(forward) => active.into_iter().for_each(|t| self.web.find_next(t, forward)),
            Action::FindClose => {
                self.stop_finding();
                active.into_iter().for_each(|t| self.web.focus(t));
            }
            Action::FocusAddress => {
                platform::take_keyboard(self.win.hwnd);
                self.win.focus_input = true;
                ctx.request_repaint();
            }
            Action::PageFocus => {
                if let Some(id) = active { self.web.focus(id); }
            }
            Action::Fullscreen => {
                if self.win.layout_page && self.win.grow.is_none() {
                    if let Some(video) = self.win.video.take() {
                        self.web.script(video, "if(document.fullscreenElement) document.exitFullscreen()");
                    }
                    if let Some(placement) = self.win.fullscreen.take() {
                        placement.restore(self.win.hwnd);
                    } else {
                        platform::resize_edges(self.win.hwnd, None);
                        self.win.fullscreen = platform::Fullscreen::enter(self.win.hwnd);
                    }
                    ctx.request_repaint();
                }
            }
            Action::TabMenu(id) => self.open_menu(ctx, MenuKind::Tab(id)),
            Action::AddressMenu | Action::PanelMenu => {
                if active.is_none() || (action == Action::PanelMenu && self.win.private) { return; }
                self.open_menu(ctx, if action == Action::PanelMenu { MenuKind::Panel } else { MenuKind::Address });
            }
            Action::Back => active.into_iter().for_each(|t| self.web.back(t)),
            Action::Forward => active.into_iter().for_each(|t| self.web.forward(t)),
            Action::Reload => active.into_iter().for_each(|t| self.web.reload(t)),
            Action::Reading => {
                if let Some(tab) = active.filter(|_| self.win.layout_page) {
                    let dark = ctx.theme() == egui::Theme::Dark;
                    let sans = "'Segoe UI Variable Text','Segoe UI',system-ui,sans-serif";
                    let (bg, fg, dim, font) = match self.settings.reading {
                        0 => ("#f6f1e7", "#2b2620", "#8a8170", "Georgia,'Times New Roman',serif"),
                        1 if dark => ("#1b1c1f", "#e6e6e8", "#8a8c93", sans),
                        1 => ("#f4f4f5", "#1d1d1f", "#6e6e73", sans),
                        _ => ("#ffffff", "#111111", "#888888", sans),
                    };
                    self.web.read(tab, &format!("{{\"bg\":\"{bg}\",\"fg\":\"{fg}\",\"dim\":\"{dim}\",\"font\":\"{font}\"}}"));
                }
            }
            Action::Split => {
                let Some(here) = active.filter(|_| self.win.layout_page) else { return };
                if self.win.split.is_some_and(|(a, b, _)| a == here || b == here) {
                    self.win.split = None;
                    return;
                }
                // Next to the tab on its right with a page, else on its left; with none, the same page twice.
                let tabs = self.win.tabs.tabs();
                let at = tabs.iter().position(|t| t.id == here).unwrap_or(0);
                let partner = tabs[at + 1..].iter().chain(tabs[..at].iter().rev()).find(|t| !t.url.is_empty()).map(|t| t.id);
                let partner = match partner {
                    Some(p) => p,
                    None => {
                        let url = tabs[at].url.clone();
                        let id = self.win.tabs.open(&address::display_parts(&url).0, "");
                        self.open(id, &url);
                        self.win.tabs.activate(here);
                        id
                    }
                };
                self.win.split = Some((here, partner, 0.5));
            }
            Action::FloatVideo => active.into_iter().for_each(|t| self.web.float_video(t)),
            Action::HideBox => {
                if let Some(tab) = active.filter(|_| self.win.layout_page) {
                    self.web.focus(tab);
                    self.web.pick_hide(tab);
                }
            }
            Action::ToggleBlocking => {
                if let Some(tab) = self.win.tabs.active() {
                    let (id, url) = (tab.id, tab.url.clone());
                    self.web.toggle_blocking(id, &url);
                }
            }
            Action::Go(text) if text.trim_start().starts_with('>') => {
                self.win.suggest = Suggest::default();
                self.win.input.clear();
                let typed = text.trim_start()[1..].trim();
                // The exact name (a picked row) first, else the first that matches.
                let name = COMMANDS.iter().find(|c| c.0 == typed).map(|c| c.0)
                    .or_else(|| find_commands(typed, self.win.layout_page).first().map(|c| c.0));
                if let Some(action) = name.and_then(command_action) {
                    self.apply(ctx, action);
                }
            }
            Action::Go(text) => {
                self.win.suggest = Suggest::default();
                if let (Some(url), Some(id)) = (address::resolve(&text, SEARCH[self.settings.search].1), active) {
                    self.open(id, &url);
                }
            }
            // Signs you in to Google inside Aero, so Google sites know you.
            // shortcut: no Aero account yet; the profile picture comes with Aero's own sync accounts.
            Action::Login => {
                let id = self.win.tabs.open(NEW_TAB_TITLE, "");
                self.open(id, "https://accounts.google.com/");
            }
        }
    }

    fn open(&mut self, tab: TabId, url: &str) {
        self.win.tabs.set_url(tab, url);
        self.win.tabs.set_title(tab, &address::display_parts(url).0); // until the page sends its title
        self.win.input.clear();
        if self.win.private {
            self.web.set_private(tab);
        }
        self.web.navigate(self.win.hwnd, tab, url);
    }

    fn save_bookmarks(&self) {
        if self.remember && blocker::write_atomic(&web::data_dir().join("bookmarks.txt"), self.bookmarks.to_text().as_bytes()).is_err() {
            platform::message("Bookmarks", "Aero couldn't save the bookmarks.");
        }
    }

    /// The site's icon as last saved (see `icon_file`), for the history list and bookmarks.
    fn site_icon(&mut self, ctx: &egui::Context, url: &str) -> Option<egui::TextureId> {
        let host = address::display_parts(url).0;
        self.site_icons
            .entry(host)
            .or_insert_with(|| icon_file(url).and_then(|f| std::fs::read(f).ok()).and_then(|png| icon_texture(ctx, &png)).map(|i| i.0))
            .as_ref()
            .map(|t| t.id())
    }

    /// Before the chrome is drawn: typing opens the history list and narrows it; ↑ ↓ pick a row,
    /// Enter opens it, Shift+Delete forgets it, Esc closes the list.
    fn suggest_keys(&mut self, ctx: &egui::Context, typing: bool, actions: &mut Vec<Action>) {
        use egui::{Event, Key, Modifiers};
        let typed = typing && ctx.input(|i| i.events.iter().any(|e| matches!(e, Event::Text(_) | Event::Paste(_) | Event::Key { key: Key::Backspace, pressed: true, .. })));
        let s = &mut self.win.suggest;
        if typed {
            *s = Suggest { open: true, typed: true, urls: std::mem::take(&mut s.urls), ..Default::default() };
        }
        if !s.open || s.urls.is_empty() || !typing {
            return;
        }
        let last = s.urls.len() - 1;
        let mut forget = None;
        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                s.selected = Some(s.selected.map_or(0, |n| (n + 1).min(last)));
            }
            if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                s.selected = s.selected.and_then(|n| n.checked_sub(1));
            }
            if let Some(n) = s.selected.filter(|n| *n <= last) {
                if i.consume_key(Modifiers::NONE, Key::Enter) {
                    let url = s.urls[n].clone();
                    actions.push(if url.starts_with('>') { Action::Go(url) } else { Action::OpenUrl(url, false) });
                }
                if i.consume_key(Modifiers::SHIFT, Key::Delete) {
                    forget = Some(s.urls[n].clone());
                }
            }
            if i.consume_key(Modifiers::NONE, Key::Escape) {
                s.open = false;
            }
        });
        if let Some(url) = forget {
            self.history.remove(&url);
            self.history_changed = true;
        }
    }

    /// After the chrome is drawn: the history list under the search bar or address, while open.
    fn show_suggestions(&mut self, ctx: &egui::Context, typing: bool) {
        let s = &mut self.win.suggest;
        // It stays while the text box or the list has the keyboard; a click on the list takes the
        // keyboard there a moment after the text box lets go.
        if s.open && (self.win.grow.is_some() || !(typing || s.list_focused)) {
            if s.lost.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(250) {
                s.open = false;
            }
            ctx.request_repaint();
        } else {
            s.lost = None;
        }
        let quick = if self.motion && self.settings.animations { 0.14 } else { 0.0 };
        let shown = ctx.animate_bool_with_time(chrome::uid("suggest-shown"), s.open, quick);
        let anchor = ctx.data(|d| d.get_temp::<Rect>(chrome::uid("suggest-anchor")));
        let inner = ctx.input(|i| i.viewport().inner_rect);
        let (Some(anchor), Some(inner), true) = (anchor, inner, shown > 0.0) else {
            if !s.open { s.urls.clear(); }
            return;
        };
        let query = if s.typed { self.win.input.trim().to_owned() } else { String::new() };
        // ">": Aero's commands instead of history; the row's "address" is ">" and its name.
        if let Some(typed) = query.strip_prefix('>') {
            let cmds = find_commands(typed, self.win.layout_page);
            let rows: Vec<chrome::Suggestion> = cmds.iter().map(|(name, key)| chrome::Suggestion {
                title: name.to_string(), host: String::new(), when: key.to_string(), icon: None, bookmark: false, command: true,
            }).collect();
            let s = &mut self.win.suggest;
            s.urls = cmds.iter().map(|c| format!(">{}", c.0)).collect();
            s.selected = s.selected.filter(|n| *n < s.urls.len()).or(Some(0).filter(|_| !s.urls.is_empty()));
            if rows.is_empty() { return; }
            let width = anchor.width().clamp(300.0, 380.0).min(inner.width() - 16.0);
            let left = anchor.left().min(inner.width() - width - 8.0).max(8.0);
            let at = inner.min + Vec2::new(left, anchor.bottom() + 6.0);
            let (pick, focused) = chrome::suggestions(ctx, at, width, &rows, s.selected, shown);
            s.list_focused = focused;
            if let Some(chrome::SuggestPick::Open(i, _)) = pick {
                let go = s.urls[i].clone();
                self.apply(ctx, Action::Go(go));
                platform::to_front(self.win.hwnd);
            }
            if shown < 1.0 { ctx.request_repaint(); }
            return;
        }
        let mut found: Vec<(String, String, String, bool)> = Vec::new(); // address, title, when, bookmark
        if !query.is_empty() {
            let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
            let hit = |b: &&Bookmark| words.iter().all(|w| b.name.to_lowercase().contains(w.as_str()) || b.url.to_lowercase().contains(w.as_str()));
            found.extend(self.bookmarks.list.iter().filter(hit).take(3).map(|b| (b.url.clone(), b.name.clone(), String::new(), true)));
        }
        let now = platform::local_now();
        for e in self.history.find(&query, 8) {
            if found.len() < 8 && !found.iter().any(|f| f.0 == e.url) {
                found.push((e.url.clone(), e.title.clone(), history::when(e.at, now), false));
            }
        }
        if found.is_empty() {
            self.win.suggest.urls.clear();
            return;
        }
        let rows: Vec<chrome::Suggestion> = found.iter().map(|(url, title, when, bookmark)| chrome::Suggestion {
            title: title.clone(),
            host: address::display_parts(url).0,
            when: when.clone(),
            icon: self.site_icon(ctx, url),
            bookmark: *bookmark,
            command: false,
        }).collect();
        let s = &mut self.win.suggest;
        s.urls = found.into_iter().map(|f| f.0).collect();
        s.selected = s.selected.filter(|n| *n < s.urls.len());
        // Under the search bar, as wide; under the address, wider than it, inside the window.
        let width = if self.win.layout_page { anchor.width().max(480.0).min(inner.width() - 16.0) } else { anchor.width() };
        let left = anchor.left().min(inner.width() - width - 8.0).max(8.0);
        let at = inner.min + Vec2::new(left, anchor.bottom() + 6.0);
        let (pick, focused) = chrome::suggestions(ctx, at, width, &rows, s.selected, shown);
        s.list_focused = focused;
        match pick {
            Some(chrome::SuggestPick::Open(i, new_tab)) => {
                let url = s.urls[i].clone();
                self.apply(ctx, Action::OpenUrl(url, new_tab));
                platform::to_front(self.win.hwnd);
            }
            Some(chrome::SuggestPick::Forget(i)) => {
                self.history.remove(&s.urls[i]);
                self.history_changed = true;
                platform::to_front(self.win.hwnd); // the keyboard back to the text box
            }
            None => {}
        }
        if shown < 1.0 {
            ctx.request_repaint();
        }
    }

    fn ring(&self) -> Option<Ring> {
        let running: Vec<&Download> = self.downloads.iter().filter(|d| d.done.is_none()).collect();
        Some(if !running.is_empty() {
            if running.iter().any(|d| d.total <= 0) {
                Ring::Busy
            } else {
                Ring::Part(running.iter().map(|d| d.got).sum::<i64>() as f32 / running.iter().map(|d| d.total).sum::<i64>() as f32)
            }
        } else if self.downloads.iter().any(|d| d.done == Some(false)) {
            Ring::Failed
        } else if !self.downloads.is_empty() {
            Ring::Done
        } else {
            return None;
        })
    }

    fn stop_finding(&mut self) {
        if let Some((tab, ..)) = self.win.find.take() {
            self.web.find(tab, "");
            self.win.input.clear();
        }
    }

    /// Closing Aero stops running downloads, so ask first.
    /// False while the question is open; a yes does `again`.
    fn may_quit(&mut self, again: impl FnOnce(&mut Aero, &egui::Context) + 'static) -> bool {
        if self.quit_ok || self.downloads.iter().all(|d| d.done.is_some()) {
            return true;
        }
        self.ask("Still downloading", "A file is still downloading. Close Aero and stop it?", "Close Aero", move |a, ctx, yes| if yes {
            a.quit_ok = true;
            again(a, ctx);
            a.quit_ok = false;
        });
        false
    }

    /// Asks in Aero's own window; `then` gets the answer.
    fn ask(&mut self, title: &str, text: &str, yes: &str, then: impl FnOnce(&mut Aero, &egui::Context, bool) + 'static) {
        self.asks.push_back(Ask { title: title.into(), text: text.into(), yes: yes.into(), then: Some(Box::new(then)), since: None, used: false });
    }

    /// The first question or notice, in the window used last. Pressing anywhere else is a no.
    fn show_ask(&mut self, ctx: &egui::Context) {
        if self.front != self.win.number || self.win.grow.is_some() {
            return;
        }
        let Some((toolbar, work_area)) = self.toolbar(ctx) else { return };
        let Some(a) = self.asks.front_mut() else { return };
        let since = *a.since.get_or_insert_with(Instant::now);
        let armed = since.elapsed() > Duration::from_millis(300);
        if since.elapsed() < Duration::from_millis(600) {
            ctx.request_repaint(); // its window isn't ready for the first frames
        }
        let (answer, focused) = chrome::dialog(ctx, toolbar, work_area, &a.title, &a.text, &a.yes, a.then.is_some(), armed);
        let left = a.used && !focused;
        a.used |= focused;
        let Some(answer) = answer.or(left.then_some(false)) else { return };
        let a = self.asks.pop_front().unwrap();
        if !left {
            platform::to_front(self.win.hwnd);
        }
        if let Some(then) = a.then {
            then(self, ctx, answer);
        }
        ctx.request_repaint();
    }

    /// The list of saved names under a login box, while it's open.
    fn show_offer(&mut self, ctx: &egui::Context) {
        let Some(o) = &mut self.win.offer else { return };
        let import = o.users.is_empty();
        let rows = if import { vec!["Import from Firefox…".to_owned()] } else { o.users.clone() };
        // Not at once, so a page can't slip the list under a click already on its way.
        let armed = o.since.elapsed() > Duration::from_millis(300);
        let pick = chrome::login_list(ctx, o.at, o.width, &rows, &mut o.selected, std::mem::take(&mut o.focus), armed);
        let row = match pick {
            Pick::Row(row) => row,
            Pick::Wait(focused) => {
                let moved = ctx.input(|i| i.viewport().outer_rect) != o.window;
                if moved || (armed && !focused && !platform::is_foreground(self.win.hwnd)) {
                    self.win.offer = None;
                }
                return;
            }
            Pick::Close => {
                self.win.offer = None;
                platform::to_front(self.win.hwnd);
                return;
            }
        };
        let Some(o) = self.win.offer.take() else { return };
        platform::to_front(self.win.hwnd);
        if import {
            return self.ask_import();
        }
        self.web.focus(o.tab);
        let saved = load_logins().unwrap_or_default();
        if let Some(l) = logins::for_origin(&saved, &o.origin).into_iter().find(|l| l.user == o.users[row]) {
            self.web.fill_login(o.tab, &o.origin, &l.user, &l.password);
        }
    }

    fn close_settings(&mut self) {
        if self.win.settings_open.take().is_some() {
            self.win.passwords = Default::default(); // not kept around unlocked
            self.save_settings();
        }
    }

    fn save_settings(&self) {
        self.web.set_appearance(self.settings.appearance);
        if let Err(e) = blocker::write_atomic(&settings_file(), self.settings.to_text().as_bytes()) {
            eprintln!("aero: couldn't save settings: {e}");
        }
    }

    /// The block or the page row on the screen, which panels hang from, and the usable screen.
    fn toolbar(&self, ctx: &egui::Context) -> Option<(Rect, Option<Rect>)> {
        let window = ctx.input(|i| i.viewport().outer_rect)?;
        let toolbar = if self.win.inset_tab.is_some() {
            Rect::from_center_size(window.center(), Vec2::new(theme::BLOCK_W, theme::BAR_H + theme::STRIP_H))
        } else if self.win.layout_page {
            Rect::from_min_max(window.min, Pos2::new(window.right() - 8.0, window.top() + theme::ROW_H))
        } else {
            Rect::from_min_size(
                Pos2::new(window.center().x - theme::BLOCK_W / 2.0, window.top() + theme::PAD),
                Vec2::new(theme::BLOCK_W, theme::BAR_H + theme::STRIP_H),
            )
        };
        let work_area = platform::work_area(self.win.hwnd, ctx.pixels_per_point())
            .or_else(|| ctx.input(|i| i.viewport().monitor_size.map(|size| Rect::from_min_size(Pos2::ZERO, size))));
        Some((toolbar, work_area))
    }

    /// The settings (or the extensions), under the right end of the block or the page row while they're open.
    fn show_settings(&mut self, ctx: &egui::Context) {
        let (Some(since), Some((toolbar, work_area))) = (self.win.settings_open, self.toolbar(ctx)) else { return };
        if since.elapsed() < Duration::from_millis(600) {
            ctx.request_repaint(); // its window isn't ready for the first frames
        }
        if self.win.panel == Panel::Passwords {
            let (click, focused) = chrome::passwords_panel(ctx, toolbar, work_area, &mut self.win.passwords);
            let closes = self.panel_left(since, focused);
            return match click {
                Some(click) => self.on_password(ctx, click),
                None if closes => self.close_settings(),
                None => {}
            };
        }
        if self.win.panel == Panel::Welcome {
            // Centred under the block rather than at its right end.
            let toolbar = Rect::from_center_size(toolbar.center(), Vec2::new(chrome::WELCOME_W, toolbar.height()));
            let Some(draft) = self.welcome.as_mut() else { return self.close_settings() };
            let (click, _) = chrome::welcome_panel(ctx, toolbar, work_area, draft, &mut self.make_default);
            // winit leaves a sliver of frame round the window; take it away once.
            if !self.welcome_styled {
                let hwnd = platform::window_titled("Welcome to Aero");
                if hwnd != 0 {
                    platform::style_window(None, hwnd, false);
                    self.welcome_styled = true;
                }
            }
            // It stays until a choice is made: clicking elsewhere doesn't close it.
            if matches!(click, Some(chrome::Welcome::Import)) {
                self.ask_import();
                return;
            }
            if matches!(click, Some(chrome::Welcome::Start | chrome::Welcome::Login)) {
                let draft = self.welcome.take().unwrap();
                if draft.block_ads != self.settings.block_ads {
                    self.web.set_blocking(draft.block_ads);
                }
                self.settings = draft;
            }
            if click.is_some() {
                self.welcome = None;
                self.win.focus_input = true;
                self.close_settings(); // saves the settings, so the greeting doesn't come back
                platform::to_front(self.win.hwnd);
                if matches!(click, Some(chrome::Welcome::Login)) {
                    self.apply(ctx, Action::Login);
                }
                // Last, so Windows' Default apps page opens on top of Aero.
                #[cfg(windows)]
                if self.make_default && matches!(click, Some(chrome::Welcome::Start | chrome::Welcome::Login)) {
                    install::make_default();
                }
            }
            return;
        }
        if self.win.panel == Panel::Extensions {
            let store = self.store();
            let (click, focused) = chrome::extensions_panel(ctx, toolbar, work_area, &self.extensions, &store);
            let closes = self.panel_left(since, focused);
            return match click {
                Some(click) => self.on_extension(ctx, click),
                None if closes => self.close_settings(),
                None => {}
            };
        }
        let before = self.settings.clone();
        let (click, focused) = chrome::settings_panel(ctx, toolbar, work_area, &mut self.settings, self.banner.as_ref().map(|b| b.1));
        if self.settings != before {
            // The settings window sets the theme itself, spreading out from its button.
            self.save_settings();
            ctx.request_repaint();
        }
        if self.settings.block_ads != before.block_ads {
            self.web.set_blocking(self.settings.block_ads);
        }
        let closes = self.panel_left(since, focused);
        match click {
            Some(Setting::Choose) => {
                self.win.choose_banner = true;
                self.close_settings(); // it would lie on top of the window for picking a file
                ctx.request_repaint();
            }
            Some(Setting::Remove) => match std::fs::remove_file(banner_file()) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => platform::message("Background picture", "The picture couldn't be removed. Please try again."),
                _ => {
                    self.banner = None;
                    ctx.request_repaint();
                }
            },
            Some(Setting::Close) => {
                self.close_settings();
                platform::to_front(self.win.hwnd);
            }
            Some(Setting::ClearHistory) => {
                self.ask("Clear history", "Forget the pages you've opened, the sites suggested as you type, their icons and their zoom?\n\nBookmarks, saved passwords, sign-ins and the boxes you hid stay.", "Clear", |a, _, yes| if yes {
                    a.clear_history();
                });
            }
            None if closes => self.close_settings(),
            None => {}
        }
    }

    fn clear_history(&mut self) {
        self.history.clear();
        self.history_changed = true;
        self.sites = Sites::default();
        let _ = blocker::write_atomic(&sites_file(), b"");
        self.zooms = Zooms::default();
        let _ = blocker::write_atomic(&web::data_dir().join("zoom.txt"), b"");
        let keep: Vec<_> = self.bookmarks.list.iter().filter_map(|b| icon_file(&b.url)).collect();
        forget_icons(&web::data_dir().join("Icons"), &keep);
        self.site_icons.clear();
        self.web.forget_history();
    }

    /// Whether you pressed anywhere outside the open panel, so it should close. Pressing elsewhere
    /// takes the keyboard from it.
    fn panel_left(&mut self, since: Instant, focused: bool) -> bool {
        self.win.settings_used |= focused;
        let left = !focused && since.elapsed() > Duration::from_millis(500) && (self.win.settings_used || !platform::is_foreground(self.win.hwnd));
        if left {
            self.win.left_panel = Some((self.win.panel, Instant::now()));
        }
        left
    }

    /// Opens the saved passwords, after Windows Hello if that was a while ago.
    fn ask_for_passwords(&mut self, ctx: &egui::Context) {
        if self.unlocked.is_some_and(|t| t.elapsed() < Duration::from_secs(5 * 60)) {
            return self.open_passwords(ctx);
        }
        if self.win.asking.is_some() {
            return;
        }
        let (send, got) = mpsc::channel();
        self.win.asking = Some(got);
        let (hwnd, ctx) = (self.win.hwnd, ctx.clone());
        std::thread::spawn(move || {
            let _ = send.send(platform::is_it_you(hwnd, "Aero wants to show your saved passwords"));
            ctx.request_repaint();
        });
    }

    fn open_passwords(&mut self, ctx: &egui::Context) {
        let Ok(all) = load_logins() else {
            return platform::message("Passwords", "Aero couldn't open your saved passwords. They only open in the Windows account that saved them.");
        };
        self.win.passwords = chrome::Passwords { all, ..Default::default() };
        self.win.panel = Panel::Passwords;
        self.win.settings_open = Some(Instant::now());
        self.win.settings_used = false;
        platform::to_front(self.win.hwnd);
        ctx.request_repaint();
    }

    fn on_password(&mut self, ctx: &egui::Context, click: PasswordClick) {
        ctx.request_repaint();
        let hwnd = self.win.hwnd;
        let p = &mut self.win.passwords;
        match click {
            PasswordClick::Import => {
                self.close_settings();
                self.ask_import();
            }
            PasswordClick::CopyName(i) => {
                ctx.copy_text(p.all[i].user.clone());
                p.note = "Name copied.".into();
            }
            PasswordClick::CopyPassword(i) => {
                let copied = platform::copy_secret(hwnd, &p.all[i].password);
                p.note = if copied { "Password copied. It's wiped from the clipboard after 30 seconds." } else { "Couldn't copy it. Please try again." }.into();
            }
            PasswordClick::Delete(i) => {
                let gone = p.all[i].clone();
                if change_logins(|all| all.retain(|l| *l != gone)) {
                    p.all.remove(i);
                    (p.open, p.shown, p.deleting, p.note) = (None, false, false, "Deleted.".into());
                } else {
                    p.note = NOT_SAVED.into();
                }
            }
            PasswordClick::Save => {
                let Some(form) = p.form.clone() else { return };
                let site = form.origin.trim();
                let site = if site.contains("://") { site.to_owned() } else { format!("https://{site}") };
                let origin = logins::safe_origin(&site).filter(|o| !o.contains(char::is_whitespace) && (o.contains('.') || o.contains("localhost")));
                let Some(origin) = origin else {
                    p.note = "Type the site's address, like example.com. Aero only fills in passwords on safe (https) sites.".into();
                    return;
                };
                if form.password.is_empty() {
                    p.note = "Type a password.".into();
                    return;
                }
                let new = Login { origin, user: form.user.trim().to_owned(), password: form.password };
                let old = p.open.and_then(|i| p.all.get(i).cloned());
                let mut now = Vec::new();
                let saved = change_logins(|all| {
                    all.retain(|l| Some(l) != old.as_ref());
                    logins::put(all, new);
                    now = all.clone();
                });
                if saved {
                    *p = chrome::Passwords { all: now, note: "Saved.".into(), ..Default::default() };
                } else {
                    p.note = NOT_SAVED.into();
                }
            }
            PasswordClick::Close => {
                self.close_settings();
                platform::to_front(hwnd);
            }
        }
    }

    /// "Save this password?", under the right end of the row, until answered or a minute has passed.
    /// The two marks for the side panel button: ChatGPT's (white, drawn in the row's ink) and Claude's.
    fn panel_icon(&mut self, ctx: &egui::Context, claude: bool) -> egui::TextureId {
        let icons = self.panel_icons.get_or_insert_with(|| {
            let load = |name, bytes: &[u8]| ctx.load_texture(name, egui::ColorImage::from_rgba_unmultiplied([64, 64], bytes), egui::TextureOptions::LINEAR);
            [load("chatgpt", include_bytes!("../assets/chatgpt-64.rgba")), load("claude", include_bytes!("../assets/claude-64.rgba"))]
        });
        icons[claude as usize].id()
    }

    /// Opens a menu at the pointer, or by the right end of the row when it was asked for with a key.
    fn open_menu(&mut self, ctx: &egui::Context, kind: MenuKind) {
        self.open_menu_at(ctx, kind, None);
    }

    fn open_menu_at(&mut self, ctx: &egui::Context, kind: MenuKind, at: Option<Pos2>) {
        if !matches!(kind, MenuKind::Page(..)) {
            self.close_menu(ctx);
        }
        let (pointer, inner) = ctx.input(|i| (i.pointer.latest_pos(), i.viewport().inner_rect));
        let Some(at) = at.or(inner.map(|w| pointer.map_or(w.right_top() + Vec2::new(-260.0, theme::ROW_H + 4.0), |p| w.min + p.to_vec2()))) else {
            return self.web.page_menu(None);
        };
        ctx.data_mut(|d| d.remove::<usize>(chrome::uid("menu-lit")));
        self.win.menu = Some(Menu { kind, at, since: Instant::now(), used: false });
        ctx.request_repaint();
    }

    fn close_menu(&mut self, ctx: &egui::Context) {
        ctx.request_repaint(); // its window goes at the next frame
        if let Some(Menu { kind: MenuKind::Page(..), .. }) = self.win.menu.take() {
            self.web.page_menu(None);
        }
    }

    fn show_menu(&mut self, ctx: &egui::Context) {
        let Some(m) = &self.win.menu else { return };
        let (kind, at, since) = (m.kind.clone(), m.at, m.since);
        let id = match kind {
            MenuKind::Tab(id) => self.win.tabs.has(id).then_some(id),
            _ => self.win.tabs.active().map(|t| t.id),
        };
        let Some(id) = id else { return self.close_menu(ctx) };
        let pal = theme::Palette::for_theme(ctx.theme());
        let muted = self.web.muted(id);
        let site = self.win.tabs.active().and_then(|t| logins::safe_origin(&t.url));
        // Name, key (or a short note), icon, ticked; no name: a divider.
        type Row = (String, String, Option<(egui::TextureId, egui::Color32)>, bool);
        let item = |label: &str, key: &str| -> Row { (label.to_owned(), key.to_owned(), None, false) };
        let short = |s: &str| if s.chars().count() > 48 { s.chars().take(47).collect::<String>() + "…" } else { s.to_owned() };
        let rows: Vec<Row> = match &kind {
            MenuKind::Address => {
                let bookmarked = self.win.tabs.active().is_some_and(|t| self.bookmarks.has(&t.url));
                let mut v = vec![item("Copy address", ""), item("Paste and go", ""), item("", "")];
                v.push(item(if bookmarked { "Remove bookmark" } else { "Bookmark this page" }, "Ctrl+D"));
                v.extend([item(if muted { "Unmute tab" } else { "Mute tab" }, ""), item("Print…", "Ctrl+P"), item("Hide a box…", "Ctrl+Shift+H")]);
                if self.web.hidden_count(&self.win.tabs.active().unwrap().url) > 0 {
                    v.push(item("Show hidden boxes", ""));
                }
                if site.is_some() {
                    v.extend([item("", ""), item("Reset site permissions", ""), item("Clear site data…", "")]);
                }
                v.extend([item("", ""), item("New private window", "Ctrl+Shift+N")]);
                v
            }
            MenuKind::Panel => {
                let (gpt, claude) = (self.panel_icon(ctx, false), self.panel_icon(ctx, true));
                vec![
                    ("ChatGPT".into(), String::new(), Some((gpt, pal.text)), !self.settings.claude),
                    ("Claude".into(), String::new(), Some((claude, egui::Color32::WHITE)), self.settings.claude),
                ]
            }
            MenuKind::Tab(_) => {
                let pinned = self.win.tabs.tabs().iter().any(|t| t.id == id && t.pinned);
                let mut v = vec![item(if pinned { "Unpin tab" } else { "Pin tab" }, ""), item(if muted { "Unmute tab" } else { "Mute tab" }, ""), item("Duplicate tab", "")];
                if self.win.tabs.len() > 1 {
                    v.push(item("Move to new window", ""));
                }
                v.extend([item("", ""), item("Reopen closed tab", "Ctrl+Shift+T"), item("Close tab", if self.win.tabs.is_active(id) { "Ctrl+W" } else { "" })]);
                v
            }
            MenuKind::Bookmark(i) => {
                let mut v = vec![item("Open in new tab", "")];
                if *i > 0 { v.push(item("Move left", "")); }
                if i + 1 < self.bookmarks.list.len() { v.push(item("Move right", "")); }
                v.extend([item("", ""), item("Remove", "")]);
                v
            }
            MenuKind::Bookmarks => self.bookmarks.list.iter().map(|b| item(&short(&b.name), "")).collect(),
            MenuKind::Downloads => {
                let mut v: Vec<Row> = self.downloads.iter().rev().map(|d| {
                    let does = match d.done {
                        Some(true) => "Show in folder".to_owned(),
                        Some(false) => "Failed · Retry".to_owned(),
                        None => format!("{} KB · Cancel", d.got / 1024),
                    };
                    item(&short(&d.file.file_name().unwrap_or_default().to_string_lossy()), &does)
                }).collect();
                v.extend([item("", ""), item("Clear finished downloads", "")]);
                v
            }
            MenuKind::Sharing(who) => who.iter().map(|w| item(&short(&w.1), "Stop")).collect(),
            MenuKind::Page(_, items) => items.iter().map(|i| (short(&i.label), i.key.clone(), None, i.checked)).collect(),
        };
        let items: Vec<chrome::MenuItem> = rows.iter().map(|(label, key, icon, checked)| chrome::MenuItem { label, key, icon: *icon, checked: *checked }).collect();
        let work = platform::work_area(self.win.hwnd, ctx.pixels_per_point());
        let quick = if self.motion && self.settings.animations { 0.12 } else { 0.0 };
        let shown = if quick > 0.0 { (since.elapsed().as_secs_f32() / quick).min(1.0) } else { 1.0 };
        let (outcome, focused) = chrome::menu(ctx, at, work, &items, shown);
        let m = self.win.menu.as_mut().unwrap();
        m.used |= focused;
        // Closes when you press anywhere else (it had the keyboard, then lost it).
        let left = !focused && since.elapsed() > Duration::from_millis(400) && (m.used || !platform::is_foreground(self.win.hwnd));
        if since.elapsed() < Duration::from_millis(600) { ctx.request_repaint(); } // its window isn't ready yet
        match outcome {
            Some(chrome::MenuOutcome::Pick(n)) => {
                platform::to_front(self.win.hwnd);
                match kind {
                    MenuKind::Page(tab, items) => {
                        self.win.menu = None;
                        self.web.focus(tab); // copy and paste are for what has the keyboard
                        match &items[n].does {
                            web::PageDoes::Command(command) => self.web.page_menu(Some(*command)),
                            web::PageDoes::Search(words) => {
                                self.web.page_menu(None);
                                let url = format!("{}{}", SEARCH[self.settings.search].1, address::encode(words));
                                let id = self.win.tabs.open_new_tab();
                                self.open(id, &url);
                            }
                        }
                    }
                    kind => {
                        self.win.menu = None;
                        self.menu_pick(ctx, kind, id, n, &rows[n].0, muted, site);
                    }
                }
                ctx.request_repaint();
            }
            Some(chrome::MenuOutcome::Close) => {
                let page = if let MenuKind::Page(tab, _) = kind { Some(tab) } else { None };
                self.close_menu(ctx);
                platform::to_front(self.win.hwnd);
                if let Some(tab) = page { self.web.focus(tab); }
            }
            None if left => self.close_menu(ctx),
            None => {}
        }
    }

    /// Line `n` (`label`) of a menu was picked; `id` is the tab it's about.
    #[allow(clippy::too_many_arguments)]
    fn menu_pick(&mut self, ctx: &egui::Context, kind: MenuKind, id: TabId, n: usize, label: &str, muted: bool, site: Option<String>) {
        match kind {
            MenuKind::Bookmarks => {
                if let Some(url) = self.bookmarks.list.get(n).map(|b| b.url.clone()) {
                    self.apply(ctx, Action::OpenUrl(url, false));
                }
                return;
            }
            MenuKind::Downloads => {
                let Some(d) = self.downloads.iter().rev().nth(n).cloned() else {
                    return self.downloads.retain(|d| d.done.is_none());
                };
                return match d.done {
                    Some(true) => platform::show_in_folder(&d.file),
                    Some(false) if d.url.starts_with("https://") || d.url.starts_with("http://") => {
                        let id = self.win.tabs.open_new_tab();
                        self.open(id, &d.url);
                    }
                    Some(false) => platform::message("Download", "Return to the original page to retry this download."),
                    None => self.web.cancel_download(d.id),
                };
            }
            MenuKind::Sharing(who) => return self.web.stop_sharing(who[n].0),
            MenuKind::Bookmark(i) => {
                let Some(b) = self.bookmarks.list.get(i).cloned() else { return };
                match label {
                    "Open in new tab" => return self.apply(ctx, Action::OpenUrl(b.url, true)),
                    "Move left" => self.bookmarks.list.swap(i, i - 1),
                    "Move right" => self.bookmarks.list.swap(i, i + 1),
                    _ => { self.bookmarks.list.remove(i); }
                }
                return self.save_bookmarks();
            }
            _ => {}
        }
        match label {
            "Copy address" => ctx.copy_text(self.win.tabs.active().unwrap().url.clone()),
            "Paste and go" => if let Some(text) = platform::clipboard_text(self.win.hwnd) { self.apply(ctx, Action::Go(text)); },
            "Bookmark this page" | "Remove bookmark" => self.apply(ctx, Action::Bookmark),
            "Mute tab" | "Unmute tab" => self.web.mute(id, !muted),
            "Print…" => self.apply(ctx, Action::Print),
            "Hide a box…" => self.apply(ctx, Action::HideBox),
            "Show hidden boxes" => {
                let url = self.win.tabs.active().unwrap().url.clone();
                self.web.show_hidden(id, &url);
            }
            "Reset site permissions" => {
                let site = site.unwrap_or_default();
                if self.web.reset_permissions(id, &site) {
                    platform::info("Site permissions", &format!("{site} has to ask again before it can use your microphone, camera, location or notifications."));
                } else {
                    platform::message("Site permissions", "Aero couldn't reset this site's permissions.");
                }
            }
            "Clear site data…" => {
                let site = site.unwrap_or_default();
                let text = format!("Clear the cookies and everything else {site} has stored? You may be signed out.");
                self.ask("Clear site data", &text, "Clear", move |a, _, yes| if yes && !a.web.clear_site_data(id, &site) {
                    platform::message("Clear site data", "Aero couldn't clear this site's data.");
                });
            }
            "New private window" => self.apply(ctx, Action::NewPrivateWindow),
            "Pin tab" | "Unpin tab" => self.win.tabs.toggle_pin(id),
            "Duplicate tab" => {
                let Some(tab) = self.win.tabs.tabs().iter().find(|t| t.id == id).cloned() else { return };
                self.stop_finding();
                self.win.tabs.activate(id);
                self.win.tabs.open(&tab.title, &tab.url);
                self.win.input.clear();
            }
            "Move to new window" => {
                self.tear(ctx, id);
                if let Some(Move::Open(w)) = self.moves.last_mut() { w.torn_from = None; }
            }
            "Reopen closed tab" => self.apply(ctx, Action::ReopenTab),
            "Close tab" => self.close_tab(ctx, id),
            "ChatGPT" | "Claude" => {
                let claude = label == "Claude";
                if claude != self.settings.claude {
                    self.settings.claude = claude;
                    self.save_settings();
                    // Panels open for the other one close; the one you look at reopens as the new one.
                    let was_open = self.sides.contains_key(&id);
                    for (_, (side, _)) in self.sides.drain() { self.web.close(side); }
                    self.side_color.clear();
                    self.win.panel_exit = None;
                    if was_open { self.apply(ctx, Action::Side); }
                }
            }
            _ => {}
        }
    }

    fn show_save_offer(&mut self, ctx: &egui::Context) {
        let Some((tab, login, update, since)) = &self.win.save_offer else { return };
        if since.elapsed() > Duration::from_secs(60) || !self.win.tabs.has(*tab) {
            self.win.save_offer = None;
            return;
        }
        let here = self.win.layout_page && self.win.grow.is_none() && self.win.tabs.is_active(*tab) && self.win.settings_open.is_none();
        let Some(window) = ctx.input(|i| i.viewport().outer_rect).filter(|_| here) else { return };
        let fresh = since.elapsed() < Duration::from_millis(600);
        // Looks for a press outside it, which the page doesn't tell Aero about.
        ctx.request_repaint_after(Duration::from_millis(if fresh { 0 } else { 80 }));
        let toolbar = Rect::from_min_max(window.min, Pos2::new(window.right() - 8.0, window.top() + theme::ROW_H));
        let area = platform::work_area(self.win.hwnd, ctx.pixels_per_point());
        let (answer, over) = chrome::save_panel(ctx, toolbar, area, login, *update, !fresh);
        // Not in the first moments, when you may still be clicking on the page you logged in to.
        let left = platform::mouse_pressed() && !over && since.elapsed() > Duration::from_millis(1500);
        let Some(answer) = answer.or(left.then_some(SaveAnswer::NotNow)) else { return };
        if left {
            self.win.save_offer = None;
            return ctx.request_repaint(); // whatever was pressed keeps the keyboard
        }
        let Some((_, login, ..)) = self.win.save_offer.take() else { return };
        ctx.request_repaint();
        platform::to_front(self.win.hwnd);
        match answer {
            SaveAnswer::Save => {
                if !change_logins(|all| logins::put(all, login)) {
                    platform::message("Passwords", NOT_SAVED);
                }
            }
            SaveAnswer::Never => {
                let list = std::fs::read_to_string(never_file()).unwrap_or_default() + &login.origin + "\n";
                if blocker::write_atomic(&never_file(), list.as_bytes()).is_err() {
                    platform::message("Passwords", "Aero couldn't remember that, so it will ask again.");
                }
            }
            SaveAnswer::NotNow => {}
        }
    }

    /// The extension on the open store page, if you don't have it.
    fn store(&self) -> Store {
        if self.adding.is_some() {
            return Store::Busy;
        }
        let Some(tab) = self.win.tabs.active() else { return Store::None };
        match ext::store_id(&tab.url) {
            Some(id) if self.extensions.iter().all(|e| e.id != id) => Store::Offer(store_name(&tab.title)),
            _ => Store::None,
        }
    }

    fn on_extension(&mut self, ctx: &egui::Context, click: ExtensionClick) {
        ctx.request_repaint();
        match click {
            ExtensionClick::Add => {
                let Some((id, name)) = self.win.tabs.active().and_then(|t| Some((ext::store_id(&t.url)?.to_owned(), store_name(&t.title)))) else { return };
                let (send, got) = mpsc::channel();
                self.adding = Some((id.clone(), name, got));
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let _ = send.send(extensions::fetch(&id));
                    ctx.request_repaint();
                });
            }
            ExtensionClick::Find => {
                self.close_settings();
                let id = self.win.tabs.open(NEW_TAB_TITLE, "");
                self.open(id, "https://chromewebstore.google.com/");
            }
            ExtensionClick::Open(i) => {
                let e = self.extensions[i].clone();
                self.close_settings();
                let id = self.win.tabs.open(&e.name, "");
                self.open(id, &format!("chrome-extension://{}/{}", e.id, e.page));
            }
            ExtensionClick::Switch(i) => {
                self.extensions[i].on ^= true;
                self.save_extensions();
            }
            ExtensionClick::Remove(i) => {
                self.extensions.remove(i);
                self.save_extensions();
            }
            ExtensionClick::Close => {
                self.close_settings();
                platform::to_front(self.win.hwnd);
            }
        }
    }

    /// Says how to get the file with passwords out of Firefox, then asks for it.
    fn ask_import(&mut self) {
        self.ask(
            IMPORT_TITLE,
            "First, in Firefox:\n\n1. Type about:logins in the address bar and press Enter.\n\
             2. Click the three dots at the top right, then \"Export passwords\".\n3. Save the file.\n\n\
             Then choose that file here.",
            "Choose file…",
            |a, ctx, yes| {
                a.win.import = yes;
                ctx.request_repaint();
            },
        );
    }

    /// Takes over the passwords in a file Firefox saved, then offers to delete it.
    fn import_logins(&mut self) {
        let Some(file) = platform::pick_file(self.win.hwnd, IMPORT_TITLE, "Exported passwords", "*.csv") else { return };
        let new = std::fs::read_to_string(&file).ok().and_then(|t| logins::from_csv(&t));
        let Some(new) = new.filter(|n| !n.is_empty()) else {
            return platform::message(IMPORT_TITLE, "There are no passwords in that file that Aero can use. Nothing was changed.");
        };
        // Never overwrite saved passwords that couldn't be read.
        let Ok(mut all) = load_logins() else {
            return platform::message(IMPORT_TITLE, "Aero couldn't open the passwords it already has, so nothing was changed.");
        };
        let count = new.len();
        logins::merge(&mut all, new);
        if !save_logins(&all) {
            return platform::message(IMPORT_TITLE, "Aero couldn't save the passwords. Nothing was changed.");
        }
        let text = format!(
            "{count} passwords are now in Aero, locked to your Windows account.\n\n\
             The exported file can be read by anyone who opens it. Delete it now?\n\n{}",
            file.display()
        );
        self.ask(IMPORT_TITLE, &text, "Delete file", move |_, _, yes| if yes && std::fs::remove_file(&file).is_err() {
            platform::message(IMPORT_TITLE, "The exported file couldn't be deleted. Please delete it yourself.");
        });
    }

    /// A downloaded extension is only given to the engine once you've said yes to what it may do.
    fn extension_arrived(&mut self) {
        let Some(result) = self.adding.as_ref().and_then(|a| a.2.try_recv().ok()) else { return };
        let Some((id, name, _)) = self.adding.take() else { return };
        let ready = match result {
            Ok(ready) => ready,
            Err(why) => return platform::message(&format!("Add {name}"), why),
        };
        let may = if ready.every_site {
            "It can see and change everything on every site you open, including what you type."
        } else {
            "It asks for access to some sites or browser features only."
        };
        self.ask(&format!("Add {name}?"), &format!("{may}\n\nOnly add extensions from makers you trust."), "Add", move |a, _, yes| {
            if yes {
                a.extensions.push(Extension { id, on: true, page: ready.page, name });
                a.save_extensions();
            } else {
                let _ = std::fs::remove_dir_all(extensions::folder(&id));
            }
        });
    }

    fn save_extensions(&mut self) {
        if let Err(e) = blocker::write_atomic(&extensions_file(), ext::to_text(&self.extensions).as_bytes()) {
            eprintln!("aero: couldn't save the extensions: {e}");
        }
        self.web.set_extensions(self.extensions.iter().map(|e| (e.id.clone(), e.on)).collect());
        self.side_changed = true;
    }

    /// Looks again for an extension with a side panel, after the list changed.
    fn find_side(&mut self, ctx: &egui::Context) {
        let side = self.extensions.iter().filter(|e| e.on).find_map(|e| extensions::side(&e.id, &e.name));
        if side.as_ref().map(|s| &s.id) != self.side.as_ref().map(|s| &s.0.id) {
            for (_, (side, _)) in self.sides.drain() {
                self.web.close(side);
            }
        }
        self.web.side_key(true);
        self.side_color.clear();
        self.side = side.map(|s| {
            let px = s.icon.as_deref().and_then(|b| platform::decode_image(b, 64));
            let icon = px.map(|px| ctx.load_texture("side", egui::ColorImage::from_rgba_unmultiplied([64, 64], &px), egui::TextureOptions::LINEAR));
            (s, icon)
        });
    }

    /// Lets you pick a picture for behind the block. Aero keeps its own copy.
    fn pick_banner(&mut self, ctx: &egui::Context) {
        const TITLE: &str = "Background picture";
        let Some(file) = platform::pick_file(self.win.hwnd, TITLE, "Pictures", "*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.gif") else { return };
        let Ok(bytes) = std::fs::read(&file) else {
            return platform::message(TITLE, "That picture couldn't be opened.");
        };
        let Some(texture) = banner_texture(ctx, &bytes) else {
            return platform::message(TITLE, "Aero can't show that file. Try a PNG or JPG picture.");
        };
        if blocker::write_atomic(&banner_file(), &bytes).is_err() {
            platform::message(TITLE, "The picture couldn't be saved, so it will be gone the next time you open Aero.");
        }
        self.banner = Some(texture);
        self.win.settings_open = Some(Instant::now()); // back to adjust it
        self.win.settings_used = false;
        self.win.panel = Panel::Settings;
    }

    fn close_tab(&mut self, ctx: &egui::Context, id: TabId) {
        let quits = self.win.tabs.len() == 1 && self.others.is_empty();
        if quits && !self.may_quit(move |a, ctx| a.close_tab(ctx, id)) {
            return;
        }
        self.web.close(id);
        self.side_color.remove(&id);
        if self.win.split.is_some_and(|(a, b, _)| a == id || b == id) {
            self.win.split = None;
        }
        if let Some((side, _)) = self.sides.remove(&id) {
            self.web.close(side);
        }
        self.pages.remove(&id);
        // A window left without tabs goes by itself, if it isn't the only one.
        if self.win.tabs.close(id) == CloseOutcome::LastTabClosed && quits {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn on_web_event(&mut self, ctx: &egui::Context, event: WebEvent) {
        match event {
            WebEvent::Title(tab, title) if !title.trim().is_empty() => {
                self.win.tabs.set_title(tab, &title);
                let url = self.win.tabs.tabs().iter().find(|t| t.id == tab).map(|t| t.url.clone()).unwrap_or_default();
                if !self.win.private && self.history.retitle(&url, &title) {
                    self.history_changed = true;
                }
            }
            WebEvent::Title(..) => {}
            WebEvent::Address(tab, url) => {
                self.win.offer.take_if(|o| o.tab == tab);
                self.win.tabs.set_url(tab, &url);
                // The site's zoom from last time (a page made again starts at 100%).
                let want = if self.win.private { self.win.zooms.get(&url) } else { self.zooms.get(&url) };
                let page = self.pages.entry(tab).or_default();
                page.zoom_expect = Some(want);
                if let Some(now) = self.web.zoom(tab, want) {
                    page.zoom = now;
                }
            }
            WebEvent::Zoom(tab, percent) => {
                let url = self.win.tabs.tabs().iter().find(|t| t.id == tab).map(|t| t.url.clone()).unwrap_or_default();
                let page = self.pages.entry(tab).or_default();
                let yours = page.zoom_expect.take() != Some(percent);
                page.zoom = percent;
                if !yours {
                    return;
                }
                page.zoom_at = Some(Instant::now());
                ctx.request_repaint();
                let zooms = if self.win.private { &mut self.win.zooms } else { &mut self.zooms };
                if zooms.set(&url, percent) && !self.win.private && self.remember {
                    let _ = blocker::write_atomic(&web::data_dir().join("zoom.txt"), self.zooms.to_text().as_bytes());
                }
                // Other tabs on the same site follow.
                let host = address::display_parts(&url).0;
                for other in self.win.tabs.tabs().iter().filter(|t| t.id != tab && address::display_parts(&t.url).0 == host) {
                    let page = self.pages.entry(other.id).or_default();
                    page.zoom_expect = Some(percent);
                    if let Some(now) = self.web.zoom(other.id, percent) {
                        page.zoom = now;
                    }
                }
            }
            WebEvent::History { tab, back } => self.pages.entry(tab).or_default().can_go_back = back,
            WebEvent::Visited(tab, url) => {
                if self.remember && self.settings.remember_sites && !self.win.private {
                    let title = self.win.tabs.tabs().iter().find(|t| t.id == tab).map(|t| t.title.clone()).unwrap_or_default();
                    self.history_changed |= self.history.visit(&url, &title, platform::local_now());
                }
                if self.win.private {
                    return;
                }
                let host = address::display_parts(&url).0;
                let page = self.pages.entry(tab).or_default();
                if self.remember && self.settings.remember_sites && page.visited != host && self.sites.visit(&url) {
                    if let Err(e) = blocker::write_atomic(&sites_file(), self.sites.to_text().as_bytes()) {
                        eprintln!("aero: couldn't save visited sites: {e}");
                    }
                }
                page.visited = host;
            }
            WebEvent::Download(d) => match self.downloads.iter_mut().find(|o| o.id == d.id) {
                Some(old) => *old = d,
                None => {
                    if self.downloads.len() >= 100 {
                        if let Some(i) = self.downloads.iter().position(|o| o.done.is_some()) { self.downloads.remove(i); }
                    }
                    self.downloads.push(d);
                }
            },
            WebEvent::LoginAsk(tab, ask) => {
                // Only the names are kept; a password is read again once its name is picked.
                let saved = load_logins();
                let none = matches!(&saved, Ok(l) if l.is_empty());
                let saved = saved.unwrap_or_default();
                let users: Vec<String> = logins::for_origin(&saved, &ask.origin).iter().map(|l| l.user.clone()).collect();
                let (window, inner) = ctx.input(|i| (i.viewport().outer_rect, i.viewport().inner_rect));
                let page = page_rect_px(ctx, self.win.bookmarks_h);
                self.win.offer = None;
                if let (true, Some(inner)) = (!users.is_empty() || (none && ask.password), inner) {
                    let ppp = ctx.pixels_per_point();
                    let [x, y, w] = ask.place;
                    // Inside Aero's own window, wherever the page says the box is.
                    let (x, y) = (x.clamp(0.0, page.w as f32), y.clamp(0.0, page.h as f32));
                    self.win.offer = Some(Offer {
                        tab,
                        origin: ask.origin,
                        users,
                        at: inner.min + Vec2::new(x, y + page.y as f32) / ppp + Vec2::new(0.0, 4.0),
                        width: (w / ppp).clamp(220.0, 480.0),
                        window,
                        selected: ask.keyboard.then_some(0),
                        focus: ask.keyboard,
                        since: Instant::now(),
                    });
                    ctx.request_repaint_after(Duration::from_millis(320));
                }
            }
            WebEvent::LoginClose(tab) => {
                self.win.offer.take_if(|o| o.tab == tab);
            }
            WebEvent::AddExtension(tab) => {
                if self.adding.is_none() && self.win.tabs.is_active(tab) {
                    if matches!(self.store(), Store::None) {
                        platform::info("Extensions", "You already have this extension. The puzzle piece at the top shows all of them.");
                    } else {
                        self.on_extension(ctx, ExtensionClick::Add);
                        // The list says "Adding…" meanwhile.
                        self.win.panel = Panel::Extensions;
                        self.win.settings_open = Some(Instant::now());
                        self.win.settings_used = false;
                    }
                }
            }
            WebEvent::ExtensionFailed(id) => {
                if let Some(i) = self.extensions.iter().position(|e| e.id == id) {
                    let dir = extensions::folder(&id);
                    if dir.with_extension("old").exists() {
                        if let Some(page) = extensions::rollback(&dir) {
                            self.extensions[i].page = page;
                            self.save_extensions();
                            platform::message("Extension update", "The update failed. Restart Aero to use the previous version.");
                        } else {
                            platform::message("Extension update", "The update failed. The previous version is still in the backup folder.");
                        }
                        return;
                    }
                    let e = self.extensions.remove(i);
                    self.save_extensions();
                    let _ = std::fs::remove_dir_all(extensions::folder(&id));
                    platform::message(&format!("Add {}", e.name), "Aero's engine can't run this extension, so it wasn't added.");
                }
            }
            WebEvent::LoginUsed(tab, login) => {
                let never = || std::fs::read_to_string(never_file()).unwrap_or_default().lines().any(|l| l == login.origin);
                if !self.settings.save_logins || !self.remember || self.win.private || never() {
                    return;
                }
                if let Some(update) = load_logins().ok().and_then(|all| logins::worth_saving(&all, &login)) {
                    self.win.save_offer = Some((tab, login, update, Instant::now()));
                    ctx.request_repaint();
                }
            }
            WebEvent::DownloadsLost => {
                self.downloads.iter_mut().filter(|d| d.done.is_none()).for_each(|d| d.done = Some(false));
            }
            WebEvent::Found(tab, at, of) => {
                if let Some(f) = self.win.find.as_mut().filter(|f| f.0 == tab) {
                    *f = (tab, at, of);
                }
            }
            WebEvent::Loading(tab, on) => {
                if on && self.win.find.is_some_and(|f| f.0 == tab) {
                    self.stop_finding();
                }
                if on {
                    let page = self.pages.entry(tab).or_default();
                    (page.article, page.reading) = (false, false); // a new page says again
                }
                if !on {
                    self.tidy_at = Some(Instant::now() + TIDY_AFTER);
                }
                let page = self.pages.entry(tab).or_default();
                page.loading = on.then(|| page.loading.unwrap_or_else(Instant::now));
            }
            WebEvent::Color(tab, c) => self.pages.entry(tab).or_default().color = Some(c),
            WebEvent::Blocked(tab, n) => self.pages.entry(tab).or_default().blocked = n,
            WebEvent::Icon(tab, png) => {
                let icon = icon_texture(ctx, &png);
                // Kept per site, so tabs brought back next time show it before they load.
                let file = self.win.tabs.tabs().iter().find(|t| t.id == tab).and_then(|t| icon_file(&t.url)).filter(|_| !self.win.private);
                if let (Some(_), Some(file)) = (&icon, file) {
                    let _ = blocker::write_atomic(&file, &png);
                    self.site_icons.remove(&address::display_parts(&self.win.tabs.tabs().iter().find(|t| t.id == tab).unwrap().url).0);
                }
                self.pages.entry(tab).or_default().icon = icon;
            }
            WebEvent::Popup(opener, popup, url) => {
                self.stop_finding();
                // Its address shows once the site answers: until then the page that opened it can write
                // whatever it likes there, and that mustn't pass for the site.
                let here = self.win.tabs.active().map(|t| t.id);
                let id = self.win.tabs.open(&address::display_parts(&url).0, "about:blank");
                if self.win.private {
                    self.web.set_private(id);
                }
                self.web.adopt(popup, id);
                // A tab Claude opens to work in, beside its panel (see claude-shim.js): not in your way.
                if let Some(here) = here.filter(|t| *t == opener && url == "about:blank#aero-background" && self.sides.contains_key(t)) {
                    self.web.keep(id, opener);
                    self.win.tabs.activate(here);
                }
            }
            WebEvent::Account(Some(url)) if url != self.avatar_url => {
                self.avatar_url = url.clone();
                let (send, ctx) = (self.avatar_got.0.clone(), ctx.clone());
                std::thread::spawn(move || {
                    if blocker::download(&url, &avatar_file(), 100) {
                        if let Ok(bytes) = std::fs::read(avatar_file()) {
                            let _ = send.send(bytes);
                            ctx.request_repaint();
                        }
                    }
                });
            }
            WebEvent::Account(Some(_)) => {}
            WebEvent::Account(None) => {
                self.avatar = None;
                self.avatar_url.clear();
                let _ = std::fs::remove_file(avatar_file());
            }
            WebEvent::Leave(tab) => {
                self.win.tabs.set_url(tab, ""); // nothing worth bringing back
                if self.win.tabs.len() == 1 {
                    self.win.tabs.open_new_tab();
                }
                // Back to the page that opened it, which is the tab before.
                if self.win.tabs.active().is_some_and(|t| t.id == tab) && self.win.tabs.tabs()[0].id != tab {
                    self.win.tabs.activate_prev();
                }
                self.close_tab(ctx, tab);
            }
            WebEvent::PageMenu(tab, at, items) => {
                let ppp = ctx.pixels_per_point();
                let at = self.web.on_screen(tab, at).map(|(x, y)| Pos2::new(x as f32, y as f32) / ppp);
                self.open_menu_at(ctx, MenuKind::Page(tab, items), at);
            }
            WebEvent::Article(id) => self.pages.entry(id).or_default().article = true,
            WebEvent::Reading(id, on) => self.pages.entry(id).or_default().reading = on,
            WebEvent::BackToTab(id) => {
                self.apply(ctx, Action::ActivateTab(id));
                platform::to_front(self.win.hwnd);
            }
            WebEvent::Video(id, full) => {
                if full && self.win.tabs.is_active(id) && self.win.fullscreen.is_none() {
                    self.apply(ctx, Action::Fullscreen);
                    if self.win.fullscreen.is_some() { self.win.video = Some(id); }
                } else if !full && self.win.video == Some(id) {
                    self.win.video = None;
                    if self.win.fullscreen.is_some() { self.apply(ctx, Action::Fullscreen); }
                }
            }
            // Hand the key to egui, where `chrome::shortcuts` picks it up this frame.
            WebEvent::Key(modifiers, key) => ctx.input_mut(|i| {
                i.events.push(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers })
            }),
            WebEvent::EngineMissing(why) => {
                eprintln!("aero: WebView2 failed to start: {why}");
                platform::message(
                    "Aero can't show web pages",
                    "Aero uses Microsoft Edge WebView2 to show pages, and it isn't working on this PC.\n\n\
                     It comes with Windows 11. On Windows 10, install \"WebView2 Runtime\" from Microsoft's website, then open Aero again.",
                );
            }
        }
    }

    /// Grows into the page layout when the active tab has a page, and shrinks back to the
    /// search block for a new tab in a normal window.
    fn update_layout(&mut self, ctx: &egui::Context, frame: Option<&eframe::Frame>) {
        let tab = self.win.tabs.active();
        let want_page = tab.is_some_and(|t| !t.url.is_empty());
        let blank = tab.filter(|t| t.url.is_empty()).map(|t| t.id);
        if self.win.video.is_some_and(|id| !self.win.tabs.is_active(id)) { self.apply(ctx, Action::Fullscreen); }
        let large = self.win.fullscreen.is_some() || ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let inset = blank.filter(|_| large && self.win.layout_page && self.win.grow.is_none());
        if self.win.inset_tab != inset {
            self.win.inset_tab = inset;
            if inset.is_some() {
                self.win.input.clear();
                self.win.focus_input = true;
                ctx.data_mut(|d| d.insert_temp(chrome::uid("address-editing"), false));
            }
        }
        if inset.is_some() { return; }
        let heading_to = self.win.grow.as_ref().map_or(self.win.layout_page, |g| g.to_page);
        if want_page != heading_to {
            let (outer, monitor, maximized) = ctx.input(|i| {
                let v = i.viewport();
                (v.outer_rect.unwrap_or(Rect::ZERO), v.monitor_size.unwrap_or(Vec2::new(1920.0, 1080.0)), v.maximized.unwrap_or(false))
            });
            if maximized {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
            }
            // Turned round half way (Ctrl+T then Ctrl+W quickly): the motion goes back from where it
            // is, instead of jumping to the end it was heading for and starting over.
            let back = self.win.grow.as_ref().map(|g| (g.from, g.to, 1.0 - g.progress()));
            let grow = if let Some((from, to, k)) = back {
                if want_page {
                    self.win.layout_page = true;
                } else {
                    platform::style_window(frame, self.win.hwnd, false);
                    ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::ZERO));
                }
                // A shrink began from the page window as it was, maximized or not.
                let maximize = if want_page { self.win.page_window.is_some_and(|p| p.1) } else { false };
                // A grow starts from the visible block; the window round it is bigger by its margin.
                let from = if want_page { from } else { Rect::from_min_size(from.min - Vec2::splat(theme::PAD), Vec2::new(theme::WINDOW_W, theme::WINDOW_H)) };
                let mut g = Grow { start: Instant::now(), from: to, to: from, to_page: want_page, maximize, prepared: true };
                g.start -= Duration::from_secs_f32(g.time_at(k));
                g
            } else if want_page {
                // From exactly where the visible block is, so the switch of layout doesn't jump.
                let from = Rect::from_min_size(outer.min + Vec2::splat(theme::PAD), Vec2::new(theme::BLOCK_W, theme::BAR_H + theme::STRIP_H));
                // Back to where the page window was, or 80% of the screen the first time.
                let work = platform::work_area(self.win.hwnd, ctx.pixels_per_point()).unwrap_or(Rect::from_min_size(Pos2::ZERO, monitor));
                let (to, maximize) = self.win.page_window.unwrap_or_else(|| {
                    (Rect::from_center_size(work.center(), work.size() * theme::PAGE_SCREEN_SHARE), false)
                });
                let to = if maximize { work } else { to };
                self.win.layout_page = true;
                Grow { start: Instant::now(), from, to, to_page: true, maximize, prepared: false }
            } else {
                if self.win.grow.is_none() {
                    self.win.page_window = Some((outer, maximized));
                }
                // See-through from the start, so the corners show the desktop as the row turns
                // into the block (the page style's shadow would outline the whole window).
                platform::style_window(frame, self.win.hwnd, false);
                ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::ZERO)); // the block is smaller
                let to = Rect::from_min_size(
                    Pos2::new(outer.center().x - theme::WINDOW_W / 2.0, outer.top() + 40.0),
                    Vec2::new(theme::WINDOW_W, theme::WINDOW_H),
                );
                Grow { start: Instant::now(), from: outer, to, to_page: false, maximize: false, prepared: true }
            };
            self.win.focus_input = !want_page;
            self.win.grow = Some(grow);
        }

        let Some(g) = &self.win.grow else { return };
        let k = if self.motion && self.settings.animations { g.progress() } else { 1.0 };
        let r = Rect::from_min_max(g.from.min.lerp(g.to.min, k), g.from.max.lerp(g.to.max, k));
        let ppp = ctx.pixels_per_point();
        let px = |v: f32| (v * ppp).round() as i32;
        platform::set_window_rect(self.win.hwnd, px(r.min.x), px(r.min.y), px(r.width()), px(r.height()));
        if k < 1.0 {
            ctx.request_repaint();
        } else {
            if g.to_page {
                platform::style_window(frame, self.win.hwnd, true);
                ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(theme::PAGE_MIN.into()));
            } else {
                self.win.layout_page = false;
            }
            if g.maximize {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
            }
            self.win.grow = None;
        }
    }

    /// How far towards the page layout the chrome is drawn: 0 = the block, 1 = the page row.
    fn page_amount(&self) -> f32 {
        match &self.win.grow {
            // Never quite 0 or 1 while moving, so every frame of it is drawn as the in-between.
            Some(g) if g.to_page => g.progress().clamp(0.001, 0.999),
            Some(g) => (1.0 - g.progress()).clamp(0.001, 0.999),
            None => self.win.layout_page as u8 as f32,
        }
    }

    /// Row colours: the active page's top-edge colour, eased in, or dark.
    fn row_palette(&self, ctx: &egui::Context) -> theme::Palette {
        let showing = self.win.layout_page && self.win.grow.is_none();
        let page = self.win.tabs.active().and_then(|t| self.pages.get(&t.id)).and_then(|p| p.color);
        let base = theme::Palette::for_theme(ctx.theme());
        let ease = |target: egui::Color32, secs: f32| -> Vec<u8> {
            let target = [target.r(), target.g(), target.b()];
            (0..3).map(|i| ctx.animate_value_with_time(chrome::uid(("row-color", ctx.theme() == egui::Theme::Dark, i)), target[i] as f32, secs).round() as u8).collect()
        };
        let Some([r, g, b]) = page.filter(|_| showing && self.settings.page_colors) else {
            // The fade starts from the plain row next time, not from the last page's colour (which
            // flashed white on the way to a dark page).
            ease(base.row, 0.0);
            return base;
        };
        let tint = egui::Color32::from_rgb(r, g, b); // the page's own top colour, as in "Adaptive Tab Bar Color"
        if !self.motion || !self.settings.animations { return theme::Palette::on(tint); }
        let c = ease(tint, 0.25);
        theme::Palette::on(egui::Color32::from_rgb(c[0], c[1], c[2]))
    }

    /// Colours for the row's right end: the open panel's, eased in, or the row's own.
    fn side_palette(&self, ctx: &egui::Context, row: theme::Palette) -> theme::Palette {
        if !self.settings.page_colors { return row; }
        let Some(&c) = self.win.tabs.active().and_then(|t| self.side_color.get(&t.id)) else { return row };
        let open = self.win.layout_page && self.win.tabs.active().is_some_and(|t| self.sides.contains_key(&t.id));
        if !self.motion || !self.settings.animations {
            return if open { theme::Palette::on(row.row.lerp_to_gamma(egui::Color32::from_rgb(c[0], c[1], c[2]), 0.18)) } else { row };
        }
        let shown = ctx.animate_bool_with_time_and_easing(chrome::uid("side-glow"), open, GLOW_SECS, egui::emath::easing::cubic_in_out);
        if shown <= 0.0 {
            return row;
        }
        let c = [0, 1, 2].map(|i| ctx.animate_value_with_time(chrome::uid(("side-color", i)), c[i] as f32, GLOW_SECS).round() as u8);
        theme::Palette::on(row.row.lerp_to_gamma(egui::Color32::from_rgb(c[0], c[1], c[2]), 0.18 * shown))
    }

    /// The loading line: creeps towards the end while loading, then fills and fades out.
    fn loading_line(&self, ctx: &egui::Context) -> Option<(f32, f32)> {
        let tab = self.win.tabs.active()?.id;
        let since = self.pages.get(&tab).and_then(|p| p.loading);
        let alpha = ctx.animate_bool_with_time(chrome::uid(("loading", tab)), since.is_some(), 0.3);
        if alpha <= 0.0 {
            return None;
        }
        let done = match since {
            Some(t) => {
                ctx.request_repaint_after(Duration::from_millis(33));
                0.1 + 0.8 * (1.0 - (-t.elapsed().as_secs_f32() / 1.5).exp())
            }
            None => 1.0,
        };
        Some((done, alpha))
    }

    /// The window that has its turn, then the others.
    fn windows(&self) -> impl Iterator<Item = &Win> {
        std::iter::once(&self.win).chain(&self.others)
    }

    fn open_window(&mut self, tabs: TabStrip, at: Pos2, size: Vec2, torn_from: Option<isize>, private: bool) {
        let win = Win { torn_from, private, ..Win::new(self.next_window, tabs, Rect::from_min_size(at, size)) };
        self.next_window += 1;
        self.moves.push(Move::Open(win));
    }

    /// Gives a tab that was dragged out of the row a window of its own, under the mouse.
    fn tear(&mut self, ctx: &egui::Context, id: TabId) {
        self.stop_finding();
        let Some(tab) = self.win.tabs.take(id) else { return };
        // The window stays a page window if it can, rather than shrink to the block for an empty tab.
        if self.win.layout_page && self.win.tabs.active().is_some_and(|t| t.url.is_empty()) {
            if let Some(page) = self.win.tabs.tabs().iter().rfind(|t| !t.url.is_empty()).map(|t| t.id) {
                self.win.tabs.activate(page);
            }
        }
        let (inner, monitor, maximized) = ctx.input(|i| {
            let v = i.viewport();
            (v.inner_rect, v.monitor_size.unwrap_or(Vec2::new(1920.0, 1080.0)), v.maximized.unwrap_or(false))
        });
        let size = match inner {
            _ if tab.url.is_empty() => Vec2::new(theme::WINDOW_W, theme::WINDOW_H),
            Some(r) if self.win.layout_page && !maximized => r.size(),
            _ => monitor * theme::PAGE_SCREEN_SHARE,
        };
        let at = self.mouse(ctx) - grip(!tab.url.is_empty());
        self.open_window(TabStrip::with(tab), at, size, Some(self.win.hwnd), self.win.private);
    }

    /// The mouse on the screen, in points.
    fn mouse(&self, ctx: &egui::Context) -> Pos2 {
        let (x, y) = platform::mouse();
        Pos2::new(x as f32, y as f32) / ctx.pixels_per_point()
    }

    /// Goes on dragging a window made from a tab, and puts a window dropped on another into that one.
    fn follow_drag(&mut self, ctx: &egui::Context) {
        if let Some(from) = self.win.torn_from {
            if !platform::is_showing(self.win.hwnd) {
                return ctx.request_repaint(); // it only shows after its first frame
            }
            self.win.torn_from = None;
            if platform::mouse_held() {
                // The mouse went on while the window was made.
                let at = (self.mouse(ctx) - grip(self.win.layout_page)) * ctx.pixels_per_point();
                let [l, t, r, b] = platform::window_rect(self.win.hwnd);
                platform::set_window_rect(self.win.hwnd, at.x as i32, at.y as i32, r - l, b - t);
                platform::carry(from, self.win.hwnd);
                self.win.by_tab = true;
            }
        }
        if !self.win.by_tab {
            return;
        }
        if platform::mouse_held() {
            return ctx.request_repaint_after(Duration::from_millis(50));
        }
        self.win.by_tab = false;
        let (x, y) = platform::mouse();
        let row = |w: &Win| {
            let [l, t, r, b] = platform::window_rect(w.hwnd);
            let pad = if w.layout_page { 0.0 } else { theme::PAD };
            let high = if w.layout_page { theme::ROW_H } else { theme::BAR_H + theme::STRIP_H };
            let px = |points: f32| (points * ctx.pixels_per_point()) as i32;
            platform::is_showing(w.hwnd) && (l + px(pad)..r - px(pad)).contains(&x) && (t + px(pad)..(t + px(pad + high)).min(b)).contains(&y)
        };
        // A private tab never joins a normal window, nor the other way round.
        match self.others.iter().find(|w| w.private == self.win.private && row(w)) {
            Some(onto) => self.moves.push(Move::Join(self.win.number, onto.number)),
            None => {
                if let (true, Some(tab)) = (self.win.layout_page, self.win.tabs.active()) {
                    self.web.focus(tab.id);
                }
            }
        }
    }

    /// Opens, joins and closes windows. The first window has its turn again here.
    fn change_windows(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        for m in std::mem::take(&mut self.moves) {
            match m {
                Move::Open(win) => self.others.push(win),
                Move::Join(from, to) => {
                    let mut all: Vec<&mut Win> = std::iter::once(&mut self.win).chain(&mut self.others).collect();
                    let Some(from) = all.iter().position(|w| w.number == from).map(|i| all.swap_remove(i)) else { continue };
                    let Some(to) = all.into_iter().find(|w| w.number == to && !w.closing && w.private == from.private) else { continue };
                    self.web.move_to(to.hwnd, &|id| from.owns(&self.sides, id));
                    while let Some(id) = from.tabs.tabs().first().map(|t| t.id) {
                        to.tabs.add(from.tabs.take(id).unwrap());
                    }
                    to.input.clear();
                    platform::to_front(to.hwnd);
                }
            }
            ctx.request_repaint();
        }
        while !self.others.is_empty() {
            let gone = |w: &Win| w.closing || w.tabs.is_empty();
            let old = if let Some(i) = self.others.iter().position(gone) {
                self.others.remove(i)
            } else if gone(&self.win) {
                // egui needs its first window, so that one takes over another's tabs and place.
                let mut next = self.others.remove(0);
                if let Some(placement) = next.fullscreen.take() { placement.restore(next.hwnd); }
                if let Some(video) = next.video.take() {
                    self.web.script(video, "if(document.fullscreenElement) document.exitFullscreen()");
                }
                platform::take_place(self.win.hwnd, next.hwnd);
                platform::style_window(Some(frame), self.win.hwnd, next.layout_page);
                ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(if next.layout_page { theme::PAGE_MIN.into() } else { Vec2::ZERO }));
                let next = Win { number: 0, hwnd: self.win.hwnd, window_styled: true, ..next };
                std::mem::replace(&mut self.win, next)
            } else {
                break;
            };
            if old.settings_open.is_some() {
                self.save_settings();
            }
            // Out of the closing window first: pages that stay, and downloads still running.
            self.web.move_to(self.win.hwnd, &|id| self.win.owns(&self.sides, id) || old.owns(&self.sides, id));
            for tab in old.tabs.tabs() {
                self.side_color.remove(&tab.id);
                if let Some((side, _)) = self.sides.remove(&tab.id) {
                    self.web.close(side);
                }
                self.web.close(tab.id);
                self.pages.remove(&tab.id);
            }
            let text = window_session(&old);
            if !text.is_empty() {
                let before = self.just_closed.take().filter(|c| c.0.elapsed() < Duration::from_secs(10)).map_or(String::new(), |c| c.1);
                self.just_closed = Some((Instant::now(), before + &text));
            }
            if old.private == self.win.private {
                self.win.tabs.remember_closed(old.tabs);
            }
            ctx.request_repaint();
        }
    }

    /// Saves the open tabs when they changed (checked every [`SAVE_EVERY`], and on exit).
    fn save_session(&mut self) {
        if !self.remember {
            return;
        }
        self.saved_at = Instant::now();
        self.just_closed.take_if(|c| c.0.elapsed() > Duration::from_secs(10));
        let closed = self.just_closed.iter().map(|c| c.1.clone());
        let text: String = closed.chain(self.windows().map(window_session)).collect();
        if !self.keep_tabs {
        } else if let Err(e) = save_tabs(&session_file(), text, &mut self.saved) {
            eprintln!("aero: couldn't save tabs: {e}");
        }
        if std::mem::take(&mut self.history_changed) {
            if let Err(e) = blocker::write_atomic(&web::data_dir().join("history.txt"), self.history.to_text().as_bytes()) {
                eprintln!("aero: couldn't save history: {e}");
            }
        }
    }
}

fn window_session(w: &Win) -> String {
    if w.private {
        return String::new();
    }
    let tabs = session::to_text(&w.tabs);
    if tabs.is_empty() { return tabs; }
    let [x, y, r, b] = platform::window_rect(w.hwnd);
    format!("#window\t{x}\t{y}\t{r}\t{b}\n{tabs}")
}


fn settings_file() -> std::path::PathBuf {
    web::data_dir().join("settings.txt")
}

fn extensions_file() -> std::path::PathBuf {
    web::data_dir().join("extensions.txt")
}

/// "uBlock Origin Lite - Chrome Web Store" → "uBlock Origin Lite" (the store's name differs by language).
fn store_name(title: &str) -> String {
    title.rsplit_once(" - ").map_or(title, |parts| parts.0).chars().take(60).collect()
}

fn save_tabs(path: &std::path::Path, text: String, saved: &mut String) -> std::io::Result<()> {
    if text != *saved {
        blocker::write_atomic(path, text.as_bytes())?;
        *saved = text;
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn only_links_and_page_files_are_opened() {
    assert_eq!(link_from_arg("https://example.com/a").as_deref(), Some("https://example.com/a"));
    assert_eq!(link_from_arg("HTTP://x.org").as_deref(), Some("HTTP://x.org"));
    assert_eq!(link_from_arg("--demo"), None);
    assert_eq!(link_from_arg("javascript:alert(1)"), None);
    assert_eq!(link_from_arg("missing-file.html"), None);
    let page = std::env::temp_dir().join(format!("aero-link-test C# 50%-{}.html", std::process::id())); // both mean something in an address
    std::fs::write(&page, "<p>hi</p>").unwrap();
    let link = link_from_arg(&page.display().to_string()).unwrap();
    let _ = std::fs::remove_file(&page);
    assert!(link.starts_with("file:///") && !link.contains('\\') && !link.contains('?') && link.contains("C%23 50%25-"), "{link}");
}

#[cfg(test)]
#[test]
fn empty_session_replaces_previous_tabs() -> std::io::Result<()> {
    let path = std::env::temp_dir().join(format!("aero-session-test-{}.txt", std::process::id()));
    let mut saved = String::from("https://example.com/\tExample\n");
    std::fs::write(&path, &saved)?;
    let result = save_tabs(&path, session::to_text(&TabStrip::new()), &mut saved)
        .and_then(|()| std::fs::read_to_string(&path));
    std::fs::remove_file(&path)?;
    assert_eq!(result?, "");
    assert!(saved.is_empty());
    Ok(())
}

fn banner_file() -> std::path::PathBuf {
    web::data_dir().join("banner.img")
}

/// Bookmarks from `bookmarks.txt`, or from the plain list of addresses an earlier Aero kept.
fn load_bookmarks(text: &str, earlier: &str) -> Bookmarks {
    if !text.is_empty() || earlier.is_empty() {
        return Bookmarks::from_text(text);
    }
    let urls: Vec<String> = serde_json::from_str(earlier).unwrap_or_default();
    let list = urls.into_iter().filter(|u| u.starts_with("http")).map(|url| Bookmark { name: address::display_parts(&url).0, url }).collect();
    Bookmarks { list }
}

/// Sharp at the block's 640 points on a screen zoomed to 200%, and no bigger, to save memory.
fn banner_texture(ctx: &egui::Context, bytes: &[u8]) -> Option<(egui::TextureHandle, f32)> {
    let (px, size) = platform::decode_picture(bytes, 1280, 2048)?;
    let image = egui::ColorImage::from_rgba_unmultiplied(size, &px);
    let dim = theme::needed_dim(&image);
    Some((ctx.load_texture("banner", image, egui::TextureOptions::LINEAR), dim))
}

fn sites_file() -> std::path::PathBuf {
    web::data_dir().join("sites.txt")
}

fn logins_file() -> std::path::PathBuf {
    web::data_dir().join("logins.dat")
}

/// The saved logins; none yet is an empty list. An error means the file is there but can't be opened.
fn load_logins() -> Result<Vec<Login>, ()> {
    let locked = match std::fs::read(logins_file()) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(_) => return Err(()),
    };
    let text = platform::unlock(&locked).and_then(|b| String::from_utf8(b).ok()).ok_or(())?;
    logins::from_csv(&text).ok_or(())
}

const NOT_SAVED: &str = "Aero couldn't change the saved passwords. Nothing was changed.";

fn save_logins(all: &[Login]) -> bool {
    platform::lock(logins::to_csv(all).as_bytes()).is_some_and(|b| blocker::write_atomic(&logins_file(), &b).is_ok())
}

/// Changes the saved logins, unless they can't be read: then they're left alone.
fn change_logins(change: impl FnOnce(&mut Vec<Login>)) -> bool {
    let Ok(mut all) = load_logins() else { return false };
    change(&mut all);
    save_logins(&all)
}

/// Sites Aero doesn't offer to save passwords for, one per line.
fn never_file() -> std::path::PathBuf {
    web::data_dir().join("never-save.txt")
}

const IMPORT_TITLE: &str = "Import passwords from Firefox";

fn session_file() -> std::path::PathBuf {
    web::data_dir().join("session.txt")
}

/// Where a site's icon is kept: `Icons\<host>.png`.
/// shortcut: never cleaned up (a few KB per site visited); prune old ones if it ever matters.
fn icon_file(url: &str) -> Option<std::path::PathBuf> {
    let host = address::display_parts(url).0;
    let safe: String = host.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect();
    (!safe.is_empty() && url.starts_with("http")).then(|| web::data_dir().join("Icons").join(format!("{safe}.png")))
}

/// Each icon is named after a site you visited, so they go with the history; `keep` is the bookmarks'.
fn forget_icons(dir: &std::path::Path, keep: &[std::path::PathBuf]) {
    for file in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()) {
        if !keep.contains(&file) {
            let _ = std::fs::remove_file(file);
        }
    }
}

#[test]
fn clearing_history_leaves_only_bookmarks_icons() {
    let dir = std::env::temp_dir().join(format!("aero-icons-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["kept.example.png", "visited.example.png"] {
        std::fs::write(dir.join(name), "x").unwrap();
    }
    forget_icons(&dir, &[dir.join("kept.example.png")]);
    let left: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(left, ["kept.example.png"]);
}

/// Site icons are drawn at 16 px; 32 keeps them sharp on zoomed screens. Also returns how
/// light the icon is, so one made for dark backgrounds can get a plate on a light row.
fn icon_texture(ctx: &egui::Context, png: &[u8]) -> Option<(egui::TextureHandle, f32)> {
    let px = platform::decode_image(png, 32)?;
    let image = egui::ColorImage::from_rgba_unmultiplied([32, 32], &px);
    let (mut light, mut seen) = (0.0, 0.0);
    for c in image.pixels() {
        let a = c.a() as f32 / 255.0;
        light += a * theme::luminance(*c);
        seen += a;
    }
    let lum = if seen > 0.0 { light / seen } else { 0.5 };
    Some((ctx.load_texture("site-icon", image, egui::TextureOptions::LINEAR), lum))
}

fn avatar_file() -> std::path::PathBuf {
    web::data_dir().join("account.img")
}

/// 96 px: sharp at the 26 px button on screens zoomed up to 300%.
fn avatar_texture(ctx: &egui::Context, bytes: &[u8]) -> Option<egui::TextureHandle> {
    let px = platform::decode_image(bytes, 96)?;
    Some(ctx.load_texture("avatar", egui::ColorImage::from_rgba_unmultiplied([96, 96], &px), egui::TextureOptions::LINEAR))
}

/// Where the page goes: everything under the top row, in physical pixels.
/// Keep both panes usable in a narrow window. The divider takes one physical pixel.
/// The page and the side panel, with a `gap` between them: the edge you drag (the pages would
/// take the mouse anywhere else).
fn split_page(full: PxRect, wanted: i32, gap: i32) -> Option<(PxRect, PxRect)> {
    let panel_width = wanted.min((full.w - gap) / 2);
    if panel_width <= 0 { return None; }
    let page = PxRect { w: full.w - panel_width - gap, ..full };
    let panel = PxRect { x: full.x + page.w + gap, w: panel_width, ..full };
    Some((page, panel))
}

#[test]
fn split_page_fits_inside_the_window() {
    let full = PxRect { x: 0, y: 44, w: 1000, h: 700 };
    for (wanted, expected) in [(400, 400), (800, 496)] {
        let (page, panel) = split_page(full, wanted, 8).unwrap();
        assert_eq!(panel.w, expected);
        assert_eq!(page.w + 8, panel.x);
        assert_eq!(panel.x + panel.w, full.w);
        assert_eq!((panel.y, panel.h), (page.y, page.h));
    }
    assert!(split_page(PxRect { w: 9, ..full }, 400, 8).is_none());
}

/// The page's place in the window: under the row, and the bookmarks row when it's open.
fn page_rect_px(ctx: &egui::Context, bookmarks_h: f32) -> PxRect {
    let ppp = ctx.pixels_per_point();
    let size = ctx.content_rect().size();
    let top = ((theme::ROW_H + bookmarks_h) * ppp).round() as i32;
    PxRect { x: 0, y: top, w: (size.x * ppp).round() as i32, h: ((size.y * ppp).round() as i32 - top).max(0) }
}

/// Starting up and loading a page are over by then.
const TIDY_AFTER: Duration = Duration::from_secs(5);

const SIDE_SECS: f32 = 0.2;

/// The row above the panel taking on its colour.
const GLOW_SECS: f32 = 0.35;

const SAVE_EVERY: Duration = Duration::from_secs(3);

/// Where on a window the mouse holds it after tearing a tab off: on that tab.
fn grip(page: bool) -> Vec2 {
    if page { Vec2::new(130.0, theme::ROW_H / 2.0) } else { Vec2::new(theme::PAD + 60.0, theme::PAD + theme::BAR_H + theme::STRIP_H / 2.0) }
}

fn icon() -> egui::IconData {
    egui::IconData { rgba: include_bytes!("../assets/aero-64.rgba").to_vec(), width: 64, height: 64 }
}

impl eframe::App for Aero {
    /// Also runs while everything is minimized, when `ui` doesn't. A minimized window's page is
    /// hidden, so the engine lets go of the memory it only needs for showing it.
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let windows: Vec<&Win> = std::iter::once(&self.win).chain(&self.others).collect();
        for w in windows.iter().filter(|w| platform::is_minimized(w.hwnd)) {
            let mine = |id| w.owns(&self.sides, id) || (w.number == 0 && !windows.iter().any(|o| o.owns(&self.sides, id)));
            let active = w.tabs.active().map(|t| (t.id, t.url.as_str()));
            self.web.layout(w.hwnd, &mine, active, PxRect { x: 0, y: 0, w: 0, h: 0 }, None, false);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Some(id) = self.win.split_pick.take() {
            self.apply(&ctx, Action::ActivateTab(id));
            platform::to_front(self.win.hwnd);
        }
        // Links Windows handed to Aero (it's the default browser), at start or via a second Aero.
        if platform::OPEN_ASKED.swap(false, std::sync::atomic::Ordering::Relaxed) {
            let file = web::data_dir().join("open.txt");
            let links = std::fs::read_to_string(&file).unwrap_or_default();
            let _ = std::fs::remove_file(&file);
            for url in links.lines().filter(|l| !l.is_empty()) {
                let id = self.win.tabs.open(NEW_TAB_TITLE, "");
                self.open(id, url);
            }
        }
        self.inbox = self.web.events();
        let front = self.windows().find(|w| platform::is_foreground(w.hwnd)).or(self.windows().find(|w| w.number == self.front)).map_or(0, |w| w.number);
        self.front = front;
        self.extension_arrived();
        for (title, text) in platform::NOTICES.lock().unwrap().iter_mut().flat_map(|n| std::mem::take(&mut n.1)) {
            self.asks.push_back(Ask { title, text, yes: "OK".into(), then: None, since: None, used: false });
        }
        if std::mem::take(&mut self.side_changed) {
            self.find_side(&ctx);
        }
        while let Ok(bytes) = self.avatar_got.1.try_recv() {
            self.avatar = avatar_texture(&ctx, &bytes);
        }

        self.window(ui, Some(frame));
        chrome::reveal(&ctx);
        for i in 0..self.others.len() {
            std::mem::swap(&mut self.win, &mut self.others[i]);
            let n = self.win.number;
            // Its own title until Aero has found the window by it.
            let title = match (self.win.hwnd, self.win.private) {
                (0, _) => format!("Aero window {n}"),
                (_, true) => "Aero (private)".to_owned(),
                _ => "Aero".to_owned(),
            };
            let builder = egui::ViewportBuilder::default()
                .with_title(&title)
                .with_position(self.win.place.min)
                .with_inner_size(self.win.place.size())
                .with_decorations(false)
                .with_transparent(true)
                .with_icon(self.icon.clone());
            ctx.show_viewport_immediate(egui::ViewportId::from_hash_of(("window", n)), builder, |ui, _| {
                if self.win.hwnd == 0 {
                    self.win.hwnd = platform::window_titled(&title);
                }
                self.window(ui, None);
                chrome::reveal(ui.ctx());
            });
            chrome::WINDOW.set(0);
            std::mem::swap(&mut self.win, &mut self.others[i]);
        }
        self.inbox.clear(); // for tabs closed meanwhile
        self.change_windows(&ctx, frame);
        // Looks again after the wait, as Aero may not draw anything else while you read.
        let wait = SAVE_EVERY.saturating_sub(self.saved_at.elapsed());
        if wait.is_zero() {
            self.save_session();
        } else {
            ctx.request_repaint_after(wait);
        }
        if let Some(wait) = self.tidy_at.map(|t| t.saturating_duration_since(Instant::now())) {
            if wait.is_zero() {
                self.tidy_at = None;
                self.web.helpers().into_iter().chain([std::process::id()]).for_each(platform::hand_back_memory);
            } else {
                ctx.request_repaint_after(wait);
            }
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        *platform::NOTICES.lock().unwrap() = None;
        self.close_settings();
        self.save_session();
        let_go();
        #[cfg(windows)]
        update::install_on_exit();
    }

    /// Fully transparent: only the floating block (or the page window) is visible.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }
}

impl Aero {
    /// One window's turn: `self.win`. `frame` comes with the first window only.
    fn window(&mut self, ui: &mut egui::Ui, frame: Option<&eframe::Frame>) {
        chrome::WINDOW.set(self.win.number);
        let ctx = ui.ctx().clone();
        if !self.win.window_styled {
            self.win.window_styled = true;
            if let Some(frame) = frame {
                self.win.hwnd = platform::hwnd(frame);
                #[cfg(windows)]
                platform::MAIN_WINDOW.store(self.win.hwnd, std::sync::atomic::Ordering::Relaxed);
            }
            if self.win.number == 0 && self.win.place.is_positive() {
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(self.win.place.min));
            }
            platform::style_window(frame, self.win.hwnd, self.win.layout_page);
            if self.win.layout_page {
                ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(theme::PAGE_MIN.into()));
            }
        }
        // Closed from the taskbar or with Alt+F4. With other windows open, that's not the end of Aero.
        if ctx.input(|i| i.viewport().close_requested()) && !self.others.is_empty() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.win.closing = true;
        }
        self.follow_drag(&ctx);
        if std::mem::take(&mut self.win.import) {
            self.import_logins();
        }
        if self.win.dragging && !ctx.input(|i| i.pointer.any_down()) {
            self.win.dragging = false;
            if let (true, Some(tab)) = (self.win.layout_page, self.win.tabs.active()) {
                self.web.focus(tab.id);
            }
        }
        if let Some(answer) = self.win.asking.as_ref().and_then(|a| a.try_recv().ok()) {
            self.win.asking = None;
            if answer {
                self.unlocked = Some(Instant::now());
                self.open_passwords(&ctx);
            }
        }
        if std::mem::take(&mut self.win.choose_banner) {
            self.pick_banner(&ctx);
        }
        let front = self.front == self.win.number;
        let (mine, rest) = std::mem::take(&mut self.inbox).into_iter().partition(|e| e.tab().map_or(front, |t| self.win.tabs.has(t)));
        self.inbox = rest;
        for event in Vec::<WebEvent>::into_iter(mine) {
            self.on_web_event(&ctx, event);
        }
        self.update_layout(&ctx, frame);

        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true)) || platform::is_foreground(self.win.hwnd) || self.win.offer.is_some() || self.win.settings_open.is_some();
        let inset = self.win.inset_tab.is_some();
        // The bookmarks row slides open under the page's row once there's a bookmark.
        let bar_wanted = !self.bookmarks.list.is_empty() && self.win.fullscreen.is_none() && !inset;
        let show_bar = bar_wanted && self.win.layout_page && self.win.grow.is_none();
        let slide = if self.motion && self.settings.animations { 0.18 } else { 0.0 };
        // While the window grows or shrinks, the row opens and closes with it, so it's in
        // place when the page shows instead of sliding in afterwards.
        let (target, slide) = match &self.win.grow {
            Some(_) if bar_wanted => (theme::BOOKMARKS_H * self.page_amount(), 0.0),
            _ => (if show_bar { theme::BOOKMARKS_H } else { 0.0 }, slide),
        };
        self.win.bookmarks_h = ctx.animate_value_with_time(chrome::uid("bookmarks-h"), target, slide);
        let urls: Vec<String> = if self.win.bookmarks_h >= 1.0 { self.bookmarks.list.iter().map(|b| b.url.clone()).collect() } else { Vec::new() };
        let bookmark_icons = urls.iter().map(|u| self.site_icon(&ctx, u)).collect();
        if self.win.private {
            // Every page of this window is private, however its tab came (reopened, duplicated, moved).
            for tab in self.win.tabs.tabs() {
                self.web.set_private(tab.id);
            }
        }
        let mut actions = Vec::new();
        let typing = ctx.memory(|m| m.has_focus(chrome::uid("address-input")));
        self.suggest_keys(&ctx, typing, &mut actions);
        let active = self.win.tabs.active().map(|t| (t.id, t.url.clone()));
        let (gpt_icon, claude_icon) = (self.panel_icon(&ctx, false), self.panel_icon(&ctx, true));
        let panel_open = active.as_ref().is_some_and(|a| self.sides.contains_key(&a.0));
        let page = active.as_ref().and_then(|(id, _)| self.pages.get(id));
        let blocked = match (&active, page) {
            _ if !self.settings.block_ads => None,
            (Some((_, url)), _) if self.web.blocking_off(url) => Some("Blocking off".to_owned()),
            (_, Some(p)) if p.blocked > 0 => Some(format!("{} blocked", p.blocked)),
            _ => None,
        };
        let palette = self.row_palette(&ctx);
        let mut badges = HashMap::new();
        let mut sharing = Vec::new();
        for tab in self.win.tabs.tabs() {
            let (bits, audio, _) = self.web.status(tab.id);
            let mut label = String::new();
            if bits & 1 != 0 { label.push_str("Mic "); }
            if bits & 2 != 0 { label.push_str("Cam "); }
            if bits & 4 != 0 { label.push_str("Screen "); }
            if bits != 0 {
                let on: Vec<&str> = [(1, "Microphone"), (2, "Camera"), (4, "Screen")].into_iter().filter(|(bit, _)| bits & bit != 0).map(|(_, name)| name).collect();
                sharing.push((tab.id, format!("{} · {}", on.join(", "), address::display_parts(&tab.url).0)));
            }
            if audio { label.push_str("Audio "); }
            if let Some((panel, _)) = self.sides.get(&tab.id) {
                if !self.web.ready(*panel) { label.push_str("Loading panel… "); }
                let (bits, sound, _) = self.web.status(*panel);
                if bits != 0 { sharing.push((*panel, "Panel using media".to_owned())); }
                if sound { label.push_str("Panel audio "); }
            }
            if !label.is_empty() { badges.insert(tab.id, label); }
        }
        let zoom_fresh = page.and_then(|p| p.zoom_at).map_or(0.0, |t| (1.0 - t.elapsed().as_secs_f32() / 1.4).max(0.0));
        if zoom_fresh > 0.0 {
            ctx.request_repaint();
        }
        platform::glass_tone(self.win.hwnd, theme::luminance(palette.row) < 0.4);
        let state = ChromeState {
            badges,
            tabs: &self.win.tabs,
            sites: &self.sites,
            search: SEARCH[self.settings.search].0,
            banner: self.banner.as_ref().map(|(t, least)| Banner { texture: t.id(), size: t.resolution_vec2(), dim: self.settings.dim.max(*least), at: self.settings.at }),
            download: self.ring(),
            window_focused: focused,
            secure: active.as_ref().and_then(|(id, url)| self.web.secure(*id, url)),
            page: if inset { 0.0 } else { self.page_amount() },
            growing: self.win.grow.as_ref().is_some_and(|g| g.to_page),
            focus_input: self.win.focus_input,
            find: self.win.find.filter(|f| active.as_ref().is_some_and(|a| a.0 == f.0)).map(|f| (f.1, f.2)),
            can_go_back: page.is_some_and(|p| p.can_go_back),
            palette,
            side_palette: self.side_palette(&ctx, palette),
            blocked,
            loading: self.loading_line(&ctx),
            avatar: self.avatar.as_ref().map(|t| t.id()),
            icons: self.pages.iter().filter_map(|(id, p)| p.icon.as_ref().map(|(t, lum)| (*id, (t.id(), *lum)))).collect(),
            side: Some(match &self.side {
                Some((ext, icon)) if self.settings.claude => (ext.name.as_str(), icon.as_ref().map(|i| i.id()).or(Some(claude_icon)), panel_open),
                _ if self.settings.claude => ("Claude", Some(claude_icon), panel_open),
                _ => ("ChatGPT", Some(gpt_icon), panel_open),
            }),
            zoom: (page.map_or(100, PageInfo::zoom), zoom_fresh),
            reader: active.as_ref().and_then(|(id, _)| self.pages.get(id)).filter(|p| p.article || p.reading).map(|p| p.reading),
            bookmarked: active.as_ref().filter(|(_, url)| url.starts_with("http")).map(|(_, url)| self.bookmarks.has(url)),
            bookmarks: &self.bookmarks.list,
            bookmarks_h: self.win.bookmarks_h,
            bookmark_icons,
            private: self.win.private,
        };
        chrome::shortcuts(&ctx, &self.win.tabs, &mut actions);
        let area = ui.max_rect();
        if self.win.fullscreen.is_some() && !inset && !actions.contains(&Action::Fullscreen) && actions.iter().any(|a| matches!(a, Action::FocusAddress | Action::Find | Action::Side | Action::Chat)) {
            actions.insert(0, Action::Fullscreen);
        }
        if self.win.fullscreen.is_some() || inset {
            ui.painter().rect_filled(area, 0, theme::Palette::for_theme(ctx.theme()).row);
        }
        if inset {
            let size = Vec2::new(theme::WINDOW_W, theme::WINDOW_H);
            let block = Rect::from_center_size(area.center(), size);
            chrome::show(ui, block, &state, &mut self.win.input, &mut actions);
            if self.win.fullscreen.is_some() { actions.retain(|a| !matches!(a, Action::StartDrag | Action::DragLastTab)); }
        } else if self.win.fullscreen.is_none() {
            chrome::show(ui, area, &state, &mut self.win.input, &mut actions);
        }
        if !sharing.is_empty() && self.win.layout_page {
            let y = area.top() + if self.win.fullscreen.is_some() || inset { 0.0 } else { theme::ROW_H + self.win.bookmarks_h };
            let bar = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 26.0));
            // The row's colours the other way round: hard to miss, without a colour of its own.
            ui.painter().rect_filled(bar, 0, palette.text);
            let label = format!("{}    ·    Stop sharing", sharing.iter().map(|s| s.1.as_str()).collect::<Vec<_>>().join("  |  "));
            ui.painter().text(bar.center(), egui::Align2::CENTER_CENTER, label, theme::semibold(12.5), palette.row);
            if ui.interact(bar, chrome::uid("stop-media"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                if let [(id, _)] = sharing[..] {
                    self.web.stop_sharing(id);
                } else {
                    self.open_menu(&ctx, MenuKind::Sharing(sharing.clone()));
                }
            }
        }
        if self.win.focus_input {
            platform::take_keyboard(self.win.hwnd);
        }
        // Kept while shrinking, so the search bar takes the cursor once it is back.
        if self.win.grow.is_none() {
            self.win.focus_input = false;
        }
        for a in actions {
            self.apply(&ctx, a);
        }
        self.show_suggestions(&ctx, typing);
        if active.as_ref().map(|a| a.0) != self.win.tabs.active().map(|t| t.id) {
            ctx.request_repaint();
        }
        // Start the engine while the first address is being typed, so the page opens sooner.
        if !self.win.input.is_empty() {
            self.web.warm_up();
        }

        // The page appears once the window has finished growing.
        let active = self.win.tabs.active().map(|t| (t.id, t.url.as_str()));
        let page_open = self.win.layout_page && self.win.grow.is_none() && !inset;
        // The first window also looks after pages without a tab, which are finishing a download.
        let first = self.win.number == 0;
        if self.win.hwnd != 0 {
            let minimized = platform::is_minimized(self.win.hwnd); // see `logic`
            // The page moves to its place at once while the bookmarks row slides; resizing it on
            // every frame of the slide would make the slide stutter.
            let bar = if self.win.bookmarks_h > 0.0 && show_bar { theme::BOOKMARKS_H } else { 0.0 };
            let mut page = page_rect_px(&ctx, bar);
            if self.win.fullscreen.is_some() { page.h += page.y; page.y = 0; }
            // While the window grows, the page is already laid out at its final size, just below
            // the window where it can't be seen. Making it and sizing it on the last frame froze
            // the end of the grow for 60–80 ms.
            let preparing = self.win.grow.as_ref().filter(|g| g.to_page && !inset).map(|g| {
                let ppp = ctx.pixels_per_point();
                let top = ((theme::ROW_H + if bar_wanted { theme::BOOKMARKS_H } else { 0.0 }) * ppp).round() as i32;
                let (w, h) = ((g.to.width() * ppp).round() as i32, (g.to.height() * ppp).round() as i32);
                PxRect { x: 0, y: h.max(top) + top, w, h: (h - top).max(0) }
            });
            if let Some(p) = preparing { page = p; }
            if !sharing.is_empty() {
                let inset = (26.0 * ctx.pixels_per_point()).round() as i32;
                page.y += inset;
                page.h = (page.h - inset).max(0);
            }
            let mut closing = false;
            let mut edge_let_go = false;
            let side = active.filter(|_| page_open && !minimized && self.win.fullscreen.is_none()).and_then(|(id, _)| {
                let (side, since) = self.sides.get_mut(&id)?;
                if !self.web.ready(*side) {
                    *since = Instant::now();
                    ctx.request_repaint_after(Duration::from_millis(100));
                    return None;
                }
                let wanted = (self.settings.side_w * ctx.pixels_per_point()).round() as i32;
                let end = self.win.panel_exit.filter(|e| e.0 == id);
                let elapsed = end.map_or(*since, |e| e.1).elapsed().as_secs_f32();
                let t = if self.motion && self.settings.animations { (elapsed / SIDE_SECS).min(1.0) } else { 1.0 };
                if t < 1.0 { ctx.request_repaint(); }
                if end.is_some() && t >= 1.0 { closing = true; return None; }
                let slide = if end.is_some() { t.powi(3) } else { (1.0 - t).powi(3) };
                let scale = ctx.pixels_per_point();
                let gap = (theme::SIDE_EDGE * scale).round() as i32;
                let (content, panel) = split_page(page, wanted, gap)?;
                page = content;
                // The edge between them drags to change the panel's width.
                let edge = Rect::from_min_size(
                    area.min + Vec2::new((page.x + page.w) as f32 / scale, page.y as f32 / scale),
                    Vec2::new(gap as f32 / scale, page.h as f32 / scale),
                );
                let resp = ui.interact(edge, chrome::uid("side-edge"), egui::Sense::drag()).on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal);
                let held = resp.hovered() || resp.dragged();
                ui.painter().rect_filled(edge, 0, palette.row);
                let line = Rect::from_center_size(edge.center(), Vec2::new(if held { 2.0 } else { 1.0 }, edge.height()));
                ui.painter().rect_filled(line, 0, if held { palette.glyph } else { palette.glyph.gamma_multiply(0.32) });
                if resp.drag_delta().x != 0.0 {
                    self.settings.side_w = (self.settings.side_w - resp.drag_delta().x).clamp(*SIDE_W.start(), *SIDE_W.end());
                    ctx.request_repaint();
                }
                edge_let_go |= resp.drag_stopped();
                if self.settings.page_colors && t >= 1.0 && self.side_seen.elapsed() >= Duration::from_secs(2) {
                    self.side_seen = Instant::now();
                    if let Some(color) = platform::shown_color(self.win.hwnd, panel.x, panel.y, panel.w) {
                        self.side_color.insert(id, color);
                    }
                }
                Some((*side, PxRect { x: panel.x + (panel.w as f32 * slide).round() as i32, ..panel }))
            });
            if edge_let_go { self.save_settings(); }
            // Split view: the active tab on its side, its partner beside it, a bar between to drag.
            let shown_split = self.win.split.filter(|_| side.is_none() && page_open && !minimized && self.win.fullscreen.is_none())
                .filter(|(a, b, _)| self.win.tabs.tabs().iter().any(|t| t.id == *a) && self.win.tabs.tabs().iter().any(|t| t.id == *b))
                .and_then(|(a, b, share)| active.filter(|(id, _)| *id == a || *id == b).map(|(id, _)| (a, b, share, id)));
            let mut side = side;
            let mut pill_pick = None;
            if let Some((a, b, share, here)) = shown_split {
                let scale = ctx.pixels_per_point();
                let gap = (theme::SIDE_EDGE * scale).round() as i32;
                let left_w = ((page.w - gap) as f32 * share).round() as i32;
                let left = PxRect { w: left_w, ..page };
                let right = PxRect { x: page.x + left_w + gap, w: page.w - left_w - gap, ..page };
                let edge = Rect::from_min_size(area.min + Vec2::new((page.x + left_w) as f32 / scale, page.y as f32 / scale), Vec2::new(gap as f32 / scale, page.h as f32 / scale));
                let resp = ui.interact(edge, chrome::uid("split-edge"), egui::Sense::drag()).on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal);
                let held = resp.hovered() || resp.dragged();
                ui.painter().rect_filled(edge, 0, palette.row);
                let line = Rect::from_center_size(edge.center(), Vec2::new(if held { 2.0 } else { 1.0 }, edge.height()));
                ui.painter().rect_filled(line, 0, if held { palette.glyph } else { palette.glyph.gamma_multiply(0.32) });
                if resp.drag_delta().x != 0.0 {
                    let share = (share + resp.drag_delta().x * scale / page.w.max(1) as f32).clamp(0.2, 0.8);
                    self.win.split = Some((a, b, share));
                }
                let other = if here == a { b } else { a };
                if !self.web.has(other) {
                    if let Some(url) = self.win.tabs.tabs().iter().find(|t| t.id == other).map(|t| t.url.clone()).filter(|u| !u.is_empty()) {
                        self.web.navigate(self.win.hwnd, other, &url);
                    }
                }
                let (mine_r, other_r) = if here == a { (left, right) } else { (right, left) };
                page = mine_r;
                side = Some((other, other_r));
                // Each half's address, floating at its top.
                if let Some(inner) = ctx.input(|i| i.viewport().inner_rect) {
                    for (n, (id, r)) in [(a, left), (b, right)].into_iter().enumerate() {
                        let host = self.win.tabs.tabs().iter().find(|t| t.id == id).map(|t| address::display_parts(&t.url).0).unwrap_or_default();
                        let top = inner.min + Vec2::new((r.x as f32 + r.w as f32 / 2.0) / scale, r.y as f32 / scale + 10.0);
                        if chrome::split_pill(&ctx, n, top, &host, id == here, self.win.hwnd) && id != here {
                            pill_pick = Some(id);
                        }
                    }
                }
            }
            if self.win.panel_exit.is_some_and(|e| closing || active.is_none_or(|a| a.0 != e.0) || self.win.fullscreen.is_some()) {
                let (id, _) = self.win.panel_exit.take().unwrap();
                if let Some((panel, _)) = self.sides.remove(&id) { self.web.close(panel); }
                self.side_color.remove(&id);
                ctx.request_repaint();
            }
            let mine = |id| self.win.owns(&self.sides, id) || (first && !self.others.iter().any(|w| w.owns(&self.sides, id)));
            self.web.layout(self.win.hwnd, &mine, active, page, side, (page_open || preparing.is_some()) && !minimized);
            if pill_pick.is_some() {
                self.win.split_pick = pill_pick; // acted on next frame, with the tabs free to change
                ctx.request_repaint();
            }
            // That first layout is the slow part (about 25 ms), so the motion starts after it
            // instead of stuttering just as it gets going.
            if let Some(g) = self.win.grow.as_mut().filter(|g| !g.prepared) {
                g.prepared = true;
                g.start = Instant::now();
            }
        }
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        platform::resize_edges(self.win.hwnd, (page_open && !maximized && self.win.fullscreen.is_none()).then(|| (theme::EDGE * ctx.pixels_per_point()).round() as i32));
        if !page_open || active.map(|a| a.0) != self.win.offer.as_ref().map(|o| o.tab) {
            self.win.offer = None;
        }
        self.show_offer(&ctx);
        if self.win.grow.is_some() {
            self.close_settings(); // the place they hang from is moving
        }
        self.show_settings(&ctx);
        self.show_save_offer(&ctx);
        self.show_menu(&ctx);
        self.show_ask(&ctx);
    }
}

/// A web address or a page file Aero was started with; anything else is ignored.
fn link_from_arg(arg: &str) -> Option<String> {
    let lower = arg.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        Some(arg.to_owned())
    } else if !arg.starts_with("--") && (lower.ends_with(".html") || lower.ends_with(".htm")) && std::path::Path::new(arg).is_file() {
        std::fs::canonicalize(arg).ok().map(|p| format!("file:///{}", p.display().to_string().trim_start_matches(r"\\?\").replace('\\', "/").replace('%', "%25").replace('#', "%23")))
    } else {
        None
    }
}

#[cfg(windows)]
static ONLY: std::sync::OnceLock<platform::OnlyAero> = std::sync::OnceLock::new();

/// From here on another Aero may start.
fn let_go() {
    #[cfg(windows)]
    if let Some(only) = ONLY.get() {
        only.let_go();
    }
}

/// If Aero crashes, say so and keep the details in crash.log, instead of vanishing silently.
fn install_crash_log() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let log = web::data_dir().join("crash.log");
        let when = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let entry = format!("Aero {} crashed (unix time {when}): {info}\n", env!("CARGO_PKG_VERSION"));
        let _ = std::fs::create_dir_all(web::data_dir());
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(&log).and_then(|mut f| {
            use std::io::Write;
            f.write_all(entry.as_bytes())
        });
        default(info);
        let_go(); // Aero can be opened again while the message is still up
        platform::plain_message(
            "Aero closed because of a problem",
            &format!("Sorry. Your tabs are saved and will come back when you open Aero again.\n\nDetails: {}", log.display()),
        );
    }));
}

fn main() -> eframe::Result {
    install_crash_log();
    #[cfg(windows)]
    if let Some(code) = install::run_if_asked() {
        std::process::exit(code);
    }
    let demo = std::env::args().any(|a| a == "--demo");
    // Links and pages Windows asks Aero to open, kept for whichever Aero is running to open.
    let links: String = std::env::args().skip(1).filter_map(|a| link_from_arg(&a)).map(|l| l + "\n").collect();
    if !links.is_empty() {
        use std::io::Write;
        let _ = std::fs::create_dir_all(web::data_dir());
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(web::data_dir().join("open.txt")).and_then(|mut f| f.write_all(links.as_bytes()));
    }
    #[cfg(windows)]
    if !demo {
        let Some(only) = platform::OnlyAero::claim(&web::data_dir()) else { return Ok(()) };
        let _ = ONLY.set(only);
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Aero")
            .with_app_id("aero")
            .with_inner_size([theme::WINDOW_W, theme::WINDOW_H])
            .with_decorations(false)
            .with_transparent(true)
            .with_icon(icon()),
        ..Default::default()
    };
    eframe::run_native("Aero", options, Box::new(move |cc| Ok(Box::new(Aero::new(cc, demo)))))
}

#[test]
fn address_commands_narrow_and_each_one_runs() {
    assert_eq!(find_commands("sp", true).first().map(|c| c.0), Some("Split view"));
    assert!(find_commands("", false).iter().all(|c| !COMMANDS.iter().any(|k| k.0 == c.0 && k.2)), "no page commands without a page");
    assert!(find_commands("zoom out", true).iter().map(|c| c.0).eq(["Zoom out"]));
    assert!(COMMANDS.iter().all(|c| command_action(c.0).is_some()));
}
