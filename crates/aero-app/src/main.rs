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
mod web;

use aero_core::address;
use aero_core::extensions::{self as ext, Extension};
use aero_core::logins::{self, Login};
use aero_core::session;
use aero_core::settings::{Settings, SEARCH};
use aero_core::sites::Sites;
use aero_core::tabs::{CloseOutcome, TabId, TabStrip, NEW_TAB_TITLE};
use chrome::{Action, Banner, ChromeState, ExtensionClick, Pick, Ring, Setting, Store};
use eframe::egui::{self, Pos2, Rect, Vec2, ViewportCommand};
use std::collections::HashMap;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use web::{Download, PxRect, Web, WebEvent};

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
    sites: Sites,
    /// This round's downloads, kept until the ring is clicked after they end.
    downloads: Vec<Download>,
    offer: Option<Offer>,
    /// "Import from Firefox…" was picked; done next frame, once the list is gone.
    import: bool,
    settings: Settings,
    /// When the settings were opened, while they are.
    settings_open: Option<Instant>,
    /// The settings have had the keyboard since they were opened.
    settings_used: bool,
    /// What's open is the list of extensions, not the settings.
    show_extensions: bool,
    extensions: Vec<Extension>,
    /// The extension being downloaded, its name, and where the result arrives.
    adding: Option<(String, String, mpsc::Receiver<Result<extensions::Ready, &'static str>>)>,
    /// "Choose picture…" was clicked; done next frame, like `import`.
    choose_banner: bool,
    /// The window is being dragged; the page gets the keyboard back afterwards.
    dragging: bool,
    /// Your own picture behind the block, and the least darkening it needs.
    banner: Option<(egui::TextureHandle, f32)>,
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
        let settings = Settings::from_text(&std::fs::read_to_string(settings_file()).unwrap_or_default());
        let saved = if demo { String::new() } else { std::fs::read_to_string(session_file()).unwrap_or_default() };
        let mut tabs = TabStrip::new();
        if demo {
            // Same tabs as the design mockup; used for screenshots.
            let first = tabs.active().unwrap().id;
            tabs.set_title(first, "Rust async book");
            tabs.open("Weather — 7 day forecast", "");
            tabs.open("Recipe: miso ramen", "");
            tabs.open("Hacker News", "");
            tabs.activate(first);
        } else if settings.restore {
            // Last time's tabs come back, with the new tab last and active, so Aero starts as the
            // small block. Their pages load when you open them.
            let blank = tabs.active().unwrap().id;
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
        let mut web = Web::new(&cc.egui_ctx, settings.low_memory);
        web.set_blocking(settings.block_ads);
        let extensions = std::fs::read_to_string(extensions_file()).map(|t| ext::from_text(&t));
        if let Ok(list) = &extensions {
            web.set_extensions(list.iter().map(|e| (e.id.clone(), e.on)).collect());
        }
        Self {
            tabs,
            window_styled: false,
            input: String::new(),
            focus_input: true,
            find: None,
            sites: if demo { Sites::default() } else { Sites::from_text(&std::fs::read_to_string(sites_file()).unwrap_or_default()) },
            downloads: Vec::new(),
            offer: None,
            import: false,
            web,
            settings,
            settings_open: None,
            settings_used: false,
            show_extensions: false,
            extensions: extensions.unwrap_or_default(),
            adding: None,
            choose_banner: false,
            dragging: false,
            banner: std::fs::read(banner_file()).ok().and_then(|b| banner_texture(&cc.egui_ctx, &b)),
            hwnd: 0,
            layout_page: false,
            grow: None,
            pages,
            page_window: None,
            remember: !demo,
            saved,
            saved_at: Instant::now(),
            avatar: std::fs::read(avatar_file()).ok().and_then(|b| avatar_texture(&cc.egui_ctx, &b)),
            avatar_url: String::new(),
            avatar_got: mpsc::channel(),
        }
    }

    fn apply(&mut self, ctx: &egui::Context, action: Action) {
        let active = self.tabs.active().map(|t| t.id);
        self.offer = None;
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
            Action::Close => {
                if self.may_quit() {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            Action::Settings | Action::Extensions => {
                let other = self.show_extensions != (action == Action::Extensions);
                let was_open = self.settings_open.is_some();
                self.close_settings();
                if !was_open || other {
                    self.show_extensions = action == Action::Extensions;
                    self.settings_open = Some(Instant::now());
                    self.settings_used = false;
                }
            }
            Action::Downloads => {
                if let Some(bad) = self.downloads.iter().find(|d| d.done == Some(false)) {
                    let name = bad.file.file_name().unwrap_or_default().to_string_lossy();
                    platform::message("Download stopped", &format!("{name} didn't finish downloading. Go back to the page and try again."));
                } else if let Some(d) = self.downloads.last() {
                    platform::show_in_folder(&d.file);
                }
                self.downloads.retain(|d| d.done.is_none());
            }
            Action::StartDrag => {
                // Ignored unless Aero's own window has the keyboard, which a page usually has.
                platform::take_keyboard(self.hwnd);
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                self.dragging = true;
            }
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
                if let (Some(url), Some(id)) = (address::resolve(&text, SEARCH[self.settings.search].1), active) {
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
        if let Some((tab, ..)) = self.find.take() {
            self.web.find(tab, "");
            self.input.clear();
        }
    }

    /// Closing Aero stops running downloads, so ask first.
    fn may_quit(&self) -> bool {
        let busy = self.downloads.iter().any(|d| d.done.is_none());
        !busy || platform::ask("Still downloading", "A file is still downloading. Close Aero and stop it?")
    }

    /// The list of saved names under a login box, while it's open.
    fn show_offer(&mut self, ctx: &egui::Context) {
        let Some(o) = &mut self.offer else { return };
        let import = o.users.is_empty();
        let rows = if import { vec!["Import from Firefox…".to_owned()] } else { o.users.clone() };
        // Not at once, so a page can't slip the list under a click already on its way.
        let armed = o.since.elapsed() > Duration::from_millis(300);
        let pick = chrome::login_list(ctx, o.at, o.width, &rows, &mut o.selected, std::mem::take(&mut o.focus), armed);
        let row = match pick {
            Pick::Row(row) => row,
            Pick::Wait(focused) => {
                let moved = ctx.input(|i| i.viewport().outer_rect) != o.window;
                if moved || (armed && !focused && !platform::is_foreground(self.hwnd)) {
                    self.offer = None;
                }
                return;
            }
            Pick::Close => {
                self.offer = None;
                platform::to_front(self.hwnd);
                return;
            }
        };
        let Some(o) = self.offer.take() else { return };
        platform::to_front(self.hwnd);
        if import {
            self.import = true;
            return ctx.request_repaint();
        }
        self.web.focus(o.tab);
        let saved = load_logins().unwrap_or_default();
        if let Some(l) = logins::for_origin(&saved, &o.origin).into_iter().find(|l| l.user == o.users[row]) {
            self.web.fill_login(o.tab, &o.origin, &l.user, &l.password);
        }
    }

    fn close_settings(&mut self) {
        if self.settings_open.take().is_some() {
            self.save_settings();
        }
    }

    fn save_settings(&self) {
        if let Err(e) = blocker::write_atomic(&settings_file(), self.settings.to_text().as_bytes()) {
            eprintln!("aero: couldn't save settings: {e}");
        }
    }

    /// The settings (or the extensions), under the right end of the block or the page row while they're open.
    fn show_settings(&mut self, ctx: &egui::Context) {
        let (Some(since), Some(window)) = (self.settings_open, ctx.input(|i| i.viewport().outer_rect)) else { return };
        let toolbar = if self.layout_page {
            Rect::from_min_max(window.min, Pos2::new(window.right() - 8.0, window.top() + theme::ROW_H))
        } else {
            Rect::from_min_size(
                Pos2::new(window.center().x - theme::BLOCK_W / 2.0, window.top() + theme::PAD),
                Vec2::new(theme::BLOCK_W, theme::BAR_H + theme::STRIP_H),
            )
        };
        let work_area = platform::work_area(self.hwnd, ctx.pixels_per_point())
            .or_else(|| ctx.input(|i| i.viewport().monitor_size.map(|size| Rect::from_min_size(Pos2::ZERO, size))));
        if since.elapsed() < Duration::from_millis(600) {
            ctx.request_repaint(); // its window isn't ready for the first frames
        }
        if self.show_extensions {
            let store = self.store();
            let (click, focused) = chrome::extensions_panel(ctx, toolbar, work_area, &self.extensions, &store);
            let closes = self.panel_left(ctx, since, focused);
            return match click {
                Some(click) => self.on_extension(ctx, click),
                None if closes => self.close_settings(),
                None => {}
            };
        }
        let before = self.settings.clone();
        let (click, focused) = chrome::settings_panel(ctx, toolbar, work_area, &mut self.settings, self.banner.as_ref().map(|b| b.1));
        if self.settings != before {
            ctx.request_repaint(); // the block shows the change at once
        }
        if self.settings.block_ads != before.block_ads {
            self.web.set_blocking(self.settings.block_ads);
        }
        let closes = self.panel_left(ctx, since, focused);
        match click {
            Some(Setting::Choose) => {
                self.choose_banner = true;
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
            Some(Setting::Import) => {
                self.import = true;
                self.close_settings();
                ctx.request_repaint();
            }
            Some(Setting::Close) => {
                self.close_settings();
                platform::to_front(self.hwnd);
            }
            None if closes => self.close_settings(),
            None => {}
        }
    }

    /// Whether you went on to the page or another program, so the open panel should close.
    fn panel_left(&mut self, ctx: &egui::Context, since: Instant, focused: bool) -> bool {
        self.settings_used |= focused;
        // Clicked on the page: it has the keyboard now, and the mouse isn't over Aero's row.
        let on_page = self.layout_page && self.settings_used && !focused && ctx.input(|i| i.pointer.latest_pos()).is_none();
        since.elapsed() > Duration::from_millis(500) && !focused && (on_page || !platform::is_foreground(self.hwnd))
    }

    /// The extension on the open store page, if you don't have it.
    fn store(&self) -> Store {
        if self.adding.is_some() {
            return Store::Busy;
        }
        let Some(tab) = self.tabs.active() else { return Store::None };
        match ext::store_id(&tab.url) {
            Some(id) if self.extensions.iter().all(|e| e.id != id) => Store::Offer(store_name(&tab.title)),
            _ => Store::None,
        }
    }

    fn on_extension(&mut self, ctx: &egui::Context, click: ExtensionClick) {
        ctx.request_repaint();
        match click {
            ExtensionClick::Add => {
                let Some((id, name)) = self.tabs.active().and_then(|t| Some((ext::store_id(&t.url)?.to_owned(), store_name(&t.title)))) else { return };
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
                let id = self.tabs.open(NEW_TAB_TITLE, "");
                self.open(id, "https://chromewebstore.google.com/");
            }
            ExtensionClick::Open(i) => {
                let e = self.extensions[i].clone();
                self.close_settings();
                let id = self.tabs.open(&e.name, "");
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
                platform::to_front(self.hwnd);
            }
        }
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
        if platform::ask(&format!("Add {name}?"), &format!("{may}\n\nOnly add extensions from makers you trust.")) {
            self.extensions.push(Extension { id, on: true, page: ready.page, name });
            self.save_extensions();
        } else {
            let _ = std::fs::remove_dir_all(extensions::folder(&id));
        }
    }

    fn save_extensions(&mut self) {
        if let Err(e) = blocker::write_atomic(&extensions_file(), ext::to_text(&self.extensions).as_bytes()) {
            eprintln!("aero: couldn't save the extensions: {e}");
        }
        self.web.set_extensions(self.extensions.iter().map(|e| (e.id.clone(), e.on)).collect());
    }

    /// Lets you pick a picture for behind the block. Aero keeps its own copy.
    fn pick_banner(&mut self, ctx: &egui::Context) {
        const TITLE: &str = "Background picture";
        let Some(file) = platform::pick_file(self.hwnd, TITLE, "Pictures", "*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.gif") else { return };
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
        self.settings_open = Some(Instant::now()); // back to adjust it
        self.settings_used = false;
        self.show_extensions = false;
    }

    fn close_tab(&mut self, ctx: &egui::Context, id: TabId) {
        if self.tabs.len() == 1 && !self.may_quit() {
            return;
        }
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
                self.offer.take_if(|o| o.tab == tab);
                self.tabs.set_url(tab, &url);
            }
            WebEvent::History { tab, back } => self.pages.entry(tab).or_default().can_go_back = back,
            WebEvent::Visited(tab, url) => {
                let host = address::display_parts(&url).0;
                let page = self.pages.entry(tab).or_default();
                if self.remember && page.visited != host && self.sites.visit(&url) {
                    if let Err(e) = blocker::write_atomic(&sites_file(), self.sites.to_text().as_bytes()) {
                        eprintln!("aero: couldn't save visited sites: {e}");
                    }
                }
                page.visited = host;
            }
            WebEvent::Download(d) => match self.downloads.iter_mut().find(|o| o.id == d.id) {
                Some(old) => *old = d,
                None => {
                    if self.downloads.iter().all(|o| o.done == Some(true)) {
                        self.downloads.clear();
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
                let page = page_rect_px(ctx);
                self.offer = None;
                if let (true, Some(inner)) = (!users.is_empty() || (none && ask.password), inner) {
                    let ppp = ctx.pixels_per_point();
                    let [x, y, w] = ask.place;
                    // Inside Aero's own window, wherever the page says the box is.
                    let (x, y) = (x.clamp(0.0, page.w as f32), y.clamp(0.0, page.h as f32));
                    self.offer = Some(Offer {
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
                self.offer.take_if(|o| o.tab == tab);
            }
            WebEvent::ExtensionFailed(id) => {
                if let Some(i) = self.extensions.iter().position(|e| e.id == id) {
                    let e = self.extensions.remove(i);
                    self.save_extensions();
                    let _ = std::fs::remove_dir_all(extensions::folder(&id));
                    platform::message(&format!("Add {}", e.name), "Aero's engine can't run this extension, so it wasn't added.");
                }
            }
            WebEvent::DownloadsLost => {
                self.downloads.iter_mut().filter(|d| d.done.is_none()).for_each(|d| d.done = Some(false));
            }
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
                // Its address shows once the site answers: until then the page that opened it can write
                // whatever it likes there, and that mustn't pass for the site.
                let id = self.tabs.open(&address::display_parts(&url).0, "about:blank");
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
            WebEvent::Leave(tab) => {
                self.tabs.set_url(tab, ""); // nothing worth bringing back
                if self.tabs.len() == 1 {
                    self.tabs.open_new_tab();
                }
                self.close_tab(ctx, tab);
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
                ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::ZERO)); // the block is smaller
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
                ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(theme::PAGE_MIN.into()));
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
        if let Err(e) = save_tabs(&session_file(), &self.tabs, &mut self.saved) {
            eprintln!("aero: couldn't save tabs: {e}");
        }
    }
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

fn save_tabs(path: &std::path::Path, tabs: &TabStrip, saved: &mut String) -> std::io::Result<()> {
    let text = session::to_text(tabs);
    if text != *saved {
        blocker::write_atomic(path, text.as_bytes())?;
        *saved = text;
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn empty_session_replaces_previous_tabs() -> std::io::Result<()> {
    let path = std::env::temp_dir().join(format!("aero-session-test-{}.txt", std::process::id()));
    let mut saved = String::from("https://example.com/\tExample\n");
    std::fs::write(&path, &saved)?;
    let result = save_tabs(&path, &TabStrip::new(), &mut saved)
        .and_then(|()| std::fs::read_to_string(&path));
    std::fs::remove_file(&path)?;
    assert_eq!(result?, "");
    assert!(saved.is_empty());
    Ok(())
}

fn banner_file() -> std::path::PathBuf {
    web::data_dir().join("banner.img")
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

/// Copies the passwords from a file exported by Firefox into Aero, locked to this Windows account.
fn import_logins(hwnd: isize) {
    const TITLE: &str = "Import passwords from Firefox";
    platform::info(
        TITLE,
        "First, in Firefox:\n\n1. Type about:logins in the address bar and press Enter.\n\
         2. Click the three dots at the top right, then \"Export passwords\".\n3. Save the file.\n\n\
         Then click OK here and pick that file.",
    );
    let Some(file) = platform::pick_file(hwnd, TITLE, "Exported passwords", "*.csv") else { return };
    let new = std::fs::read_to_string(&file).ok().and_then(|t| logins::from_csv(&t));
    let Some(new) = new.filter(|n| !n.is_empty()) else {
        return platform::message(TITLE, "There are no passwords in that file that Aero can use. Nothing was changed.");
    };
    // Never overwrite saved passwords that couldn't be read.
    let Ok(mut all) = load_logins() else {
        return platform::message(TITLE, "Aero couldn't open the passwords it already has, so nothing was changed.");
    };
    let count = new.len();
    logins::merge(&mut all, new);
    let saved = platform::lock(logins::to_csv(&all).as_bytes()).is_some_and(|b| blocker::write_atomic(&logins_file(), &b).is_ok());
    if !saved {
        return platform::message(TITLE, "Aero couldn't save the passwords. Nothing was changed.");
    }
    let delete = platform::ask(
        TITLE,
        &format!(
            "{count} passwords are now in Aero, locked to your Windows account.\n\n\
             The exported file can be read by anyone who opens it. Delete it now?\n\n{}",
            file.display()
        ),
    );
    if delete && std::fs::remove_file(&file).is_err() {
        platform::message(TITLE, "The exported file couldn't be deleted. Please delete it yourself.");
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
            #[cfg(windows)]
            platform::MAIN_WINDOW.store(self.hwnd, std::sync::atomic::Ordering::Relaxed);
        }
        let ctx = ui.ctx().clone();
        if std::mem::take(&mut self.import) {
            import_logins(self.hwnd);
        }
        if self.dragging && !ctx.input(|i| i.pointer.any_down()) {
            self.dragging = false;
            if let (true, Some(tab)) = (self.layout_page, self.tabs.active()) {
                self.web.focus(tab.id);
            }
        }
        if std::mem::take(&mut self.choose_banner) {
            self.pick_banner(&ctx);
        }
        for event in self.web.events() {
            self.on_web_event(&ctx, event);
        }
        self.extension_arrived();
        while let Ok(bytes) = self.avatar_got.1.try_recv() {
            self.avatar = avatar_texture(&ctx, &bytes);
        }
        self.update_layout(&ctx, frame);

        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true)) || platform::is_foreground(self.hwnd) || self.offer.is_some() || self.settings_open.is_some();
        let active = self.tabs.active().map(|t| (t.id, t.url.clone()));
        let page = active.as_ref().and_then(|(id, _)| self.pages.get(id));
        let blocked = match (&active, page) {
            _ if !self.settings.block_ads => None,
            (Some((_, url)), _) if self.web.blocking_off(url) => Some("Blocking off".to_owned()),
            (_, Some(p)) if p.blocked > 0 => Some(format!("{} blocked", p.blocked)),
            _ => None,
        };
        let state = ChromeState {
            tabs: &self.tabs,
            sites: &self.sites,
            search: SEARCH[self.settings.search].0,
            banner: self.banner.as_ref().map(|(t, least)| Banner { texture: t.id(), size: t.resolution_vec2(), dim: self.settings.dim.max(*least), at: self.settings.at }),
            download: self.ring(),
            window_focused: focused,
            secure: active.as_ref().and_then(|(id, url)| self.web.secure(*id, url)),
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
        let page_open = self.layout_page && self.grow.is_none();
        self.web.layout(self.hwnd, active, page_rect_px(&ctx), page_open);
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        platform::resize_edges(self.hwnd, (page_open && !maximized).then(|| (theme::EDGE * ctx.pixels_per_point()).round() as i32));
        if !page_open || active.map(|a| a.0) != self.offer.as_ref().map(|o| o.tab) {
            self.offer = None;
        }
        self.show_offer(&ctx);
        if self.grow.is_some() {
            self.close_settings(); // the place they hang from is moving
        }
        self.show_settings(&ctx);
        self.save_session(false);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.close_settings();
        self.save_session(true);
        let_go();
    }

    /// Fully transparent: only the floating block (or the page window) is visible.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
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
            .with_icon(egui::IconData { rgba: include_bytes!("../assets/aero-64.rgba").to_vec(), width: 64, height: 64 }),
        ..Default::default()
    };
    eframe::run_native("Aero", options, Box::new(move |cc| Ok(Box::new(Aero::new(cc, demo)))))
}
