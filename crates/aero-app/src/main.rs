// Hide the console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod blocker;
mod chrome;
#[cfg(windows)]
mod install;
mod pages;
mod platform;
mod theme;
mod web;

use aero_core::address;
use aero_core::session;
use aero_core::tabs::{CloseOutcome, TabId, TabStrip, NEW_TAB_TITLE};
use chrome::{Action, ChromeState};
use eframe::egui::{self, Pos2, Rect, Vec2, ViewportCommand};
use std::collections::HashMap;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use web::{PxRect, Web, WebEvent};

struct Aero {
    tabs: TabStrip,
    /// OS window tweaks are applied once, on the first frame.
    window_styled: bool,
    /// Text typed in the search bar or address pill.
    input: String,
    focus_input: bool,
    /// Finding in this tab's page: the selected match and how many. `input` holds the text.
    find: Option<(TabId, i32, i32)>,
    web: Web,
    /// Aero's own window, which the pages are placed inside (Windows HWND; 0 elsewhere).
    hwnd: isize,
    /// Which layout is drawn: the one-row page layout, or the floating block.
    layout_page: bool,
    grow: Option<Grow>,
    /// What each tab's page last reported.
    pages: HashMap<TabId, PageInfo>,
    /// Where the page window was before it last shrank to the block, and whether it was maximized.
    page_window: Option<(Rect, bool)>,
    /// Tabs are remembered between runs (not with --demo).
    remember: bool,
    saved: String,
    saved_at: Instant,
    /// Your Google picture (see [`WebEvent::Account`]), its address, and downloads arriving.
    avatar: Option<egui::TextureHandle>,
    avatar_url: String,
    avatar_got: (mpsc::Sender<Vec<u8>>, mpsc::Receiver<Vec<u8>>),
}

#[derive(Default)]
struct PageInfo {
    can_go_back: bool,
    /// When the current load started, while it is loading.
    loading: Option<Instant>,
    /// The colour along the page's top edge, which the row takes on.
    color: Option<[u8; 3]>,
    blocked: u32,
    /// The site's icon for the tab, and how light it is (0–1).
    icon: Option<(egui::TextureHandle, f32)>,
}

/// The window growing into the page layout, or shrinking back to the block.
struct Grow {
    start: Instant,
    from: Rect,
    to: Rect,
    to_page: bool,
    maximize: bool,
}

impl Grow {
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
        let mut tabs = TabStrip::new();
        if demo {
            // Same tabs as the design mockup; used for screenshots.
            let first = tabs.active().unwrap().id;
            tabs.set_title(first, "Rust async book");
            tabs.open("Weather — 7 day forecast", "");
            tabs.open("Recipe: miso ramen", "");
            tabs.open("Hacker News", "");
            tabs.activate(first);
        } else {
            // Last time's tabs come back, with the new tab last and active, so Aero starts as the
            // small block. Their pages load when you open them.
            let blank = tabs.active().unwrap().id;
            let saved = std::fs::read_to_string(session_file()).unwrap_or_default();
            for (url, title) in session::from_text(&saved) {
                let title = if title.trim().is_empty() { address::display_parts(&url).0 } else { title };
                tabs.open(&title, &url);
            }
            tabs.move_tab(blank, tabs.len());
            tabs.activate(blank);
        }
        // Restored tabs show their site's icon from last time until they load.
        let mut pages: HashMap<TabId, PageInfo> = HashMap::new();
        for tab in tabs.tabs() {
            if let Some(png) = icon_file(&tab.url).and_then(|f| std::fs::read(f).ok()) {
                pages.entry(tab.id).or_default().icon = icon_texture(&cc.egui_ctx, &png);
            }
        }
        Self {
            tabs,
            window_styled: false,
            input: String::new(),
            focus_input: true,
            find: None,
            web: Web::new(&cc.egui_ctx),
            hwnd: 0,
            layout_page: false,
            grow: None,
            pages,
            page_window: None,
            remember: !demo,
            saved: String::new(),
            saved_at: Instant::now(),
            avatar: std::fs::read(avatar_file()).ok().and_then(|b| avatar_texture(&cc.egui_ctx, &b)),
            avatar_url: String::new(),
            avatar_got: mpsc::channel(),
        }
    }

    fn apply(&mut self, ctx: &egui::Context, action: Action) {
        let active = self.tabs.active().map(|t| t.id);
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
            Action::Close => ctx.send_viewport_cmd(ViewportCommand::Close),
            Action::StartDrag => ctx.send_viewport_cmd(ViewportCommand::StartDrag),
            Action::ActivateTab(id) => {
                self.tabs.activate(id);
                self.input.clear();
            }
            Action::CloseTab(id) => self.close_tab(ctx, id),
            Action::NewTab => {
                self.tabs.open_new_tab();
                self.input.clear();
                self.focus_input = true;
            }
            Action::ReopenTab => {
                if let Some(id) = self.tabs.reopen() {
                    self.input.clear();
                    // Its page loads once the tab is shown, like a tab from last time.
                    let png = self.tabs.active().and_then(|t| icon_file(&t.url)).and_then(|f| std::fs::read(f).ok());
                    self.pages.entry(id).or_default().icon = png.and_then(|p| icon_texture(ctx, &p));
                }
            }
            Action::Find => {
                if let (Some(tab), true) = (active, self.layout_page && self.grow.is_none()) {
                    if self.find.is_none() {
                        self.input.clear();
                        self.find = Some((tab, 0, 0));
                    }
                    self.focus_input = true;
                }
            }
            Action::FindText(text) => active.into_iter().for_each(|t| {
                self.find = Some((t, 0, 0));
                self.web.find(t, &text);
            }),
            Action::FindNext(forward) => active.into_iter().for_each(|t| self.web.find_next(t, forward)),
            Action::FindClose => {
                self.stop_finding();
                active.into_iter().for_each(|t| self.web.focus(t));
            }
            Action::FocusAddress => self.focus_input = true,
            Action::Back => active.into_iter().for_each(|t| self.web.back(t)),
            Action::Forward => active.into_iter().for_each(|t| self.web.forward(t)),
            Action::Reload => active.into_iter().for_each(|t| self.web.reload(t)),
            Action::ToggleBlocking => {
                if let Some(tab) = self.tabs.active() {
                    let (id, url) = (tab.id, tab.url.clone());
                    self.web.toggle_blocking(id, &url);
                }
            }
            Action::Go(text) => {
                if let (Some(url), Some(id)) = (address::resolve(&text), active) {
                    self.open(id, &url);
                }
            }
            // Signs you in to Google inside Aero, so Google sites know you.
            // shortcut: no Aero account yet; the profile picture comes with Aero's own sync accounts.
            Action::Login => {
                let id = self.tabs.open(NEW_TAB_TITLE, "");
                self.open(id, "https://accounts.google.com/");
            }
        }
    }

    fn open(&mut self, tab: TabId, url: &str) {
        self.tabs.set_url(tab, url);
        self.tabs.set_title(tab, &address::display_parts(url).0); // until the page sends its title
        self.input.clear();
        self.web.navigate(self.hwnd, tab, url);
    }

    fn stop_finding(&mut self) {
        if let Some((tab, ..)) = self.find.take() {
            self.web.find(tab, "");
            self.input.clear();
        }
    }

    fn close_tab(&mut self, ctx: &egui::Context, id: TabId) {
        self.web.close(id);
        self.pages.remove(&id);
        if self.tabs.close(id) == CloseOutcome::LastTabClosed {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn on_web_event(&mut self, ctx: &egui::Context, event: WebEvent) {
        match event {
            WebEvent::Title(tab, title) if !title.trim().is_empty() => {
                self.tabs.set_title(tab, &title);
            }
            WebEvent::Title(..) => {}
            WebEvent::Address(tab, url) => {
                self.tabs.set_url(tab, &url);
            }
            WebEvent::History { tab, back } => self.pages.entry(tab).or_default().can_go_back = back,
            WebEvent::Found(tab, at, of) => {
                if let Some(f) = self.find.as_mut().filter(|f| f.0 == tab) {
                    *f = (tab, at, of);
                }
            }
            WebEvent::Loading(tab, on) => {
                if on && self.find.is_some_and(|f| f.0 == tab) {
                    self.stop_finding();
                }
                let page = self.pages.entry(tab).or_default();
                page.loading = on.then(|| page.loading.unwrap_or_else(Instant::now));
            }
            WebEvent::Color(tab, c) => self.pages.entry(tab).or_default().color = Some(c),
            WebEvent::Blocked(tab, n) => self.pages.entry(tab).or_default().blocked = n,
            WebEvent::Icon(tab, png) => {
                let icon = icon_texture(ctx, &png);
                // Kept per site, so tabs brought back next time show it before they load.
                if let (Some(_), Some(file)) = (&icon, self.tabs.tabs().iter().find(|t| t.id == tab).and_then(|t| icon_file(&t.url))) {
                    let _ = blocker::write_atomic(&file, &png);
                }
                self.pages.entry(tab).or_default().icon = icon;
            }
            WebEvent::Popup(popup, url) => {
                self.stop_finding();
                let id = self.tabs.open(&address::display_parts(&url).0, &url);
                self.web.adopt(popup, id);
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
            WebEvent::Leave(tab) => self.close_tab(ctx, tab),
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
    /// search block for a new tab (or when no page is left).
    fn update_layout(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let want_page = self.tabs.active().is_some_and(|t| !t.url.is_empty());
        let heading_to = self.grow.as_ref().map_or(self.layout_page, |g| g.to_page);
        if want_page != heading_to {
            let (outer, monitor, maximized) = ctx.input(|i| {
                let v = i.viewport();
                (v.outer_rect.unwrap_or(Rect::ZERO), v.monitor_size.unwrap_or(Vec2::new(1920.0, 1080.0)), v.maximized.unwrap_or(false))
            });
            if maximized {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
            }
            let grow = if want_page {
                // From exactly where the visible block is, so the switch of layout doesn't jump.
                let from = Rect::from_min_size(outer.min + Vec2::splat(theme::PAD), Vec2::new(theme::BLOCK_W, theme::BAR_H + theme::STRIP_H));
                // Back to where the page window was, or 80% of the screen the first time.
                // shortcut: assumes the window is on the main monitor at (0, 0); multi-monitor later.
                let (to, maximize) = self.page_window.unwrap_or_else(|| {
                    (Rect::from_center_size((monitor / 2.0).to_pos2(), monitor * theme::PAGE_SCREEN_SHARE), false)
                });
                let to = if maximize { Rect::from_min_size(Pos2::ZERO, monitor) } else { to };
                self.layout_page = true;
                Grow { start: Instant::now(), from, to, to_page: true, maximize }
            } else {
                if self.grow.is_none() {
                    self.page_window = Some((outer, maximized));
                }
                // See-through from the start, so the corners show the desktop as the row turns
                // into the block (the page style's shadow would outline the whole window).
                platform::style_window(frame, false);
                let to = Rect::from_min_size(
                    Pos2::new(outer.center().x - theme::WINDOW_W / 2.0, outer.top().max(0.0) + 40.0),
                    Vec2::new(theme::WINDOW_W, theme::WINDOW_H),
                );
                Grow { start: Instant::now(), from: outer, to, to_page: false, maximize: false }
            };
            self.focus_input = !want_page;
            self.grow = Some(grow);
        }

        let Some(g) = &self.grow else { return };
        let k = g.progress();
        let r = Rect::from_min_max(g.from.min.lerp(g.to.min, k), g.from.max.lerp(g.to.max, k));
        let ppp = ctx.pixels_per_point();
        let px = |v: f32| (v * ppp).round() as i32;
        platform::set_window_rect(self.hwnd, px(r.min.x), px(r.min.y), px(r.width()), px(r.height()));
        if k < 1.0 {
            ctx.request_repaint();
        } else {
            if g.to_page {
                platform::style_window(frame, true);
            } else {
                self.layout_page = false;
            }
            if g.maximize {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
            }
            self.grow = None;
        }
    }

    /// How far towards the page layout the chrome is drawn: 0 = the block, 1 = the page row.
    fn page_amount(&self) -> f32 {
        match &self.grow {
            // Never quite 0 or 1 while moving, so every frame of it is drawn as the in-between.
            Some(g) if g.to_page => g.progress().clamp(0.001, 0.999),
            Some(g) => (1.0 - g.progress()).clamp(0.001, 0.999),
            None => self.layout_page as u8 as f32,
        }
    }

    /// Row colours: the active page's top-edge colour, eased in, or dark.
    fn row_palette(&self, ctx: &egui::Context) -> theme::Palette {
        let showing = self.layout_page && self.grow.is_none();
        let page = self.tabs.active().and_then(|t| self.pages.get(&t.id)).and_then(|p| p.color);
        let dark = theme::rgb(theme::STRIP_FILL);
        let target = page.filter(|_| showing).unwrap_or([dark.r(), dark.g(), dark.b()]);
        let c: Vec<u8> = (0..3)
            .map(|i| ctx.animate_value_with_time(egui::Id::unique(("row-color", i)), target[i] as f32, 0.25).round() as u8)
            .collect();
        theme::Palette::on(egui::Color32::from_rgb(c[0], c[1], c[2]))
    }

    /// The loading line: creeps towards the end while loading, then fills and fades out.
    fn loading_line(&self, ctx: &egui::Context) -> Option<(f32, f32)> {
        let tab = self.tabs.active()?.id;
        let since = self.pages.get(&tab).and_then(|p| p.loading);
        let alpha = ctx.animate_bool_with_time(egui::Id::unique(("loading", tab)), since.is_some(), 0.3);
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

    /// Saves the open tabs when they changed (checked every few seconds, and on exit).
    fn save_session(&mut self, force: bool) {
        if !self.remember || (!force && self.saved_at.elapsed() < Duration::from_secs(3)) {
            return;
        }
        self.saved_at = Instant::now();
        let text = session::to_text(&self.tabs);
        if text != self.saved {
            if let Err(e) = blocker::write_atomic(&session_file(), text.as_bytes()) {
                eprintln!("aero: couldn't save tabs: {e}");
            }
            self.saved = text;
        }
    }
}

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
fn page_rect_px(ctx: &egui::Context) -> PxRect {
    let ppp = ctx.pixels_per_point();
    let size = ctx.content_rect().size();
    let top = (theme::ROW_H * ppp).round() as i32;
    PxRect { x: 0, y: top, w: (size.x * ppp).round() as i32, h: ((size.y * ppp).round() as i32 - top).max(0) }
}

impl eframe::App for Aero {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if !self.window_styled {
            self.window_styled = true;
            platform::style_window(frame, false);
            self.hwnd = platform::hwnd(frame);
        }
        let ctx = ui.ctx().clone();
        for event in self.web.events() {
            self.on_web_event(&ctx, event);
        }
        while let Ok(bytes) = self.avatar_got.1.try_recv() {
            self.avatar = avatar_texture(&ctx, &bytes);
        }
        self.update_layout(&ctx, frame);

        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true)) || platform::is_foreground(self.hwnd);
        let active = self.tabs.active().map(|t| (t.id, t.url.clone()));
        let page = active.as_ref().and_then(|(id, _)| self.pages.get(id));
        let blocked = match (&active, page) {
            (Some((_, url)), _) if self.web.blocking_off(url) => Some("Blocking off".to_owned()),
            (_, Some(p)) if p.blocked > 0 => Some(format!("{} blocked", p.blocked)),
            _ => None,
        };
        let state = ChromeState {
            tabs: &self.tabs,
            window_focused: focused,
            page: self.page_amount(),
            growing: self.grow.as_ref().is_some_and(|g| g.to_page),
            focus_input: self.focus_input,
            find: self.find.filter(|f| active.as_ref().is_some_and(|a| a.0 == f.0)).map(|f| (f.1, f.2)),
            can_go_back: page.is_some_and(|p| p.can_go_back),
            palette: self.row_palette(&ctx),
            blocked,
            loading: self.loading_line(&ctx),
            avatar: self.avatar.as_ref().map(|t| t.id()),
            icons: self.pages.iter().filter_map(|(id, p)| p.icon.as_ref().map(|(t, lum)| (*id, (t.id(), *lum)))).collect(),
        };
        let mut actions = Vec::new();
        chrome::shortcuts(&ctx, &self.tabs, &mut actions);
        let area = ui.max_rect();
        chrome::show(ui, area, &state, &mut self.input, &mut actions);
        if self.focus_input {
            platform::take_keyboard(self.hwnd);
        }
        // Kept while shrinking, so the search bar takes the cursor once it is back.
        if self.grow.is_none() {
            self.focus_input = false;
        }
        for a in actions {
            self.apply(&ctx, a);
        }
        // Start the engine while the first address is being typed, so the page opens sooner.
        if !self.input.is_empty() {
            self.web.warm_up();
        }

        // The page appears once the window has finished growing.
        let active = self.tabs.active().map(|t| (t.id, t.url.as_str()));
        self.web.layout(self.hwnd, active, page_rect_px(&ctx), self.layout_page && self.grow.is_none());
        self.save_session(false);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_session(true);
    }

    /// Fully transparent: only the floating block (or the page window) is visible.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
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
        platform::message(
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
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Aero")
            .with_app_id("aero")
            .with_inner_size([theme::WINDOW_W, theme::WINDOW_H])
            .with_decorations(false)
            .with_transparent(true)
            .with_icon(egui::IconData { rgba: include_bytes!("../assets/aero-64.rgba").to_vec(), width: 64, height: 64 }),
        ..Default::default()
    };
    eframe::run_native("Aero", options, Box::new(move |cc| Ok(Box::new(Aero::new(cc, demo)))))
}
