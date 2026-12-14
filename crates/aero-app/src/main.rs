// Hide the console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod chrome;
mod platform;
mod theme;
mod web;

use aero_core::address;
use aero_core::tabs::{CloseOutcome, TabStrip, NEW_TAB_TITLE};
use chrome::{Action, ChromeState};
use eframe::egui::{self, Pos2, Rect, Vec2, ViewportCommand};
use std::time::Instant;
use web::{PxRect, Web, WebEvent};

struct Aero {
    tabs: TabStrip,
    /// OS window tweaks are applied once, on the first frame.
    window_styled: bool,
    /// Text typed in the search bar or address pill.
    input: String,
    focus_input: bool,
    web: Web,
    /// Aero's own window, which the pages are placed inside (Windows HWND; 0 elsewhere).
    hwnd: isize,
    /// Which layout is drawn: the one-row page layout, or the floating block.
    layout_page: bool,
    grow: Option<Grow>,
    /// Tabs whose page can go back.
    can_go_back: std::collections::HashSet<aero_core::tabs::TabId>,
    /// The page's top-edge colour, which the row takes on; and when it was last read.
    page_color: Option<[u8; 3]>,
    color_read: Instant,
}

/// The window growing into the page layout, or shrinking back to the block.
struct Grow {
    start: Instant,
    from: Rect,
    to: Rect,
    to_page: bool,
}

impl Aero {
    fn new(cc: &eframe::CreationContext<'_>, demo: bool) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        cc.egui_ctx.all_styles_mut(|s| {
            s.visuals.text_cursor.stroke.color = theme::rgb(theme::ACCENT);
            s.visuals.selection.bg_fill = theme::rgb(theme::ACCENT).gamma_multiply(0.45);
        });
        let mut tabs = TabStrip::new();
        if demo {
            // Same tabs as the design mockup; used for screenshots.
            let first = tabs.active().unwrap().id;
            tabs.set_title(first, "Rust async book");
            tabs.open("Weather — 7 day forecast", "");
            tabs.open("Recipe: miso ramen", "");
            tabs.open("Hacker News", "");
            tabs.activate(first);
        }
        Self {
            tabs,
            window_styled: false,
            input: String::new(),
            focus_input: true,
            web: Web::new(&cc.egui_ctx),
            hwnd: 0,
            layout_page: false,
            grow: None,
            can_go_back: Default::default(),
            page_color: None,
            color_read: Instant::now(),
        }
    }

    fn apply(&mut self, ctx: &egui::Context, action: Action) {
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
            Action::CloseTab(id) => {
                self.web.close(id);
                if self.tabs.close(id) == CloseOutcome::LastTabClosed {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            Action::NewTab => {
                self.tabs.open_new_tab();
                self.input.clear();
                self.focus_input = true;
            }
            Action::FocusAddress => self.focus_input = true,
            Action::Back => {
                if let Some(tab) = self.tabs.active() {
                    self.web.back(tab.id);
                }
            }
            Action::Go(text) => {
                if let Some(url) = address::resolve(&text) {
                    let id = self.tabs.active().unwrap().id;
                    self.open(ctx, id, &url);
                }
            }
            // Signs you in to Google inside Aero, so Google sites know you.
            // shortcut: no Aero account yet; the profile picture comes with Aero's own sync accounts.
            Action::Login => {
                let id = self.tabs.open(NEW_TAB_TITLE, "");
                self.open(ctx, id, "https://accounts.google.com/");
            }
        }
    }

    fn open(&mut self, ctx: &egui::Context, tab: aero_core::tabs::TabId, url: &str) {
        self.tabs.set_url(tab, url);
        self.tabs.set_title(tab, &address::display_parts(url).0); // until the page sends its title
        self.input.clear();
        self.web.navigate(self.hwnd, tab, url, page_rect_px(ctx));
    }

    /// Starts growing into the page layout or shrinking back when pages open or all close.
    fn update_layout(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let want_page = self.tabs.tabs().iter().any(|t| !t.url.is_empty());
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
                // shortcut: assumes the window is on the main monitor at (0, 0); multi-monitor later.
                let to = Rect::from_center_size((monitor / 2.0).to_pos2(), monitor * theme::PAGE_SCREEN_SHARE);
                self.layout_page = true;
                platform::style_window(frame, true);
                Grow { start: Instant::now(), from, to, to_page: true }
            } else {
                let to = Rect::from_min_size(
                    Pos2::new(outer.center().x - theme::WINDOW_W / 2.0, outer.top() - theme::PAD),
                    Vec2::new(theme::WINDOW_W, theme::WINDOW_H),
                );
                Grow { start: Instant::now(), from: outer, to, to_page: false }
            };
            self.focus_input = !want_page;
            self.grow = Some(grow);
        }

        let Some(g) = &self.grow else { return };
        let t = (g.start.elapsed().as_secs_f32() / theme::GROW_SECS).min(1.0);
        let k = 1.0 - (1.0 - t).powi(3); // ease-out: fast start, gentle stop
        let r = Rect::from_min_max(g.from.min.lerp(g.to.min, k), g.from.max.lerp(g.to.max, k));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(r.min));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(r.size()));
        if t < 1.0 {
            ctx.request_repaint();
        } else {
            if !g.to_page {
                self.layout_page = false;
                platform::style_window(frame, false);
            }
            self.grow = None;
        }
    }
}

impl Aero {
    /// Row colours: the page's top-edge colour (read a few times a second, eased in), or dark.
    fn row_palette(&mut self, ctx: &egui::Context, focused: bool) -> theme::Palette {
        let showing = self.layout_page && self.grow.is_none();
        if !showing {
            self.page_color = None;
        } else if self.color_read.elapsed().as_millis() >= 250 {
            self.color_read = Instant::now();
            // Only while Aero is in front: otherwise the screen shows other windows there.
            if focused {
                let r = page_rect_px(ctx);
                if let Some(c) = platform::page_top_color(self.hwnd, r.x, r.y, r.w) {
                    self.page_color = Some(c);
                }
            }
        }
        if showing {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        let dark = theme::rgb(theme::STRIP_FILL);
        let target = self.page_color.unwrap_or([dark.r(), dark.g(), dark.b()]);
        let c: Vec<u8> = (0..3)
            .map(|i| ctx.animate_value_with_time(egui::Id::unique(("row-color", i)), target[i] as f32, 0.25).round() as u8)
            .collect();
        theme::Palette::on(egui::Color32::from_rgb(c[0], c[1], c[2]))
    }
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
            match event {
                WebEvent::Title(tab, title) if !title.is_empty() => {
                    self.tabs.set_title(tab, &title);
                }
                WebEvent::Address(tab, url) => {
                    self.tabs.set_url(tab, &url);
                }
                WebEvent::CanGoBack(tab, yes) => {
                    if yes {
                        self.can_go_back.insert(tab);
                    } else {
                        self.can_go_back.remove(&tab);
                    }
                }
                // Hand the key to egui, where `chrome::shortcuts` picks it up this frame.
                WebEvent::Key(modifiers, key) => ctx.input_mut(|i| {
                    i.events.push(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers })
                }),
                _ => {}
            }
        }
        self.update_layout(&ctx, frame);

        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true)) || platform::is_foreground(self.hwnd);
        let palette = self.row_palette(&ctx, focused);
        let state = ChromeState { tabs: &self.tabs, window_focused: focused, page_open: self.layout_page, focus_input: self.focus_input,
            can_go_back: self.tabs.active().is_some_and(|t| self.can_go_back.contains(&t.id)), palette };
        let mut actions = Vec::new();
        chrome::shortcuts(&ctx, &self.tabs, &mut actions);
        let area = ui.max_rect();
        chrome::show(ui, area, &state, &mut self.input, &mut actions);
        if self.focus_input {
            platform::take_keyboard(self.hwnd);
        }
        self.focus_input = false;
        for a in actions {
            self.apply(&ctx, a);
        }

        // The page appears once the window has finished growing.
        let active = self.tabs.active().map(|t| t.id);
        self.web.layout(active, page_rect_px(&ctx), self.layout_page && self.grow.is_none());
    }

    /// Fully transparent: only the floating block (or the page window) is visible.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }
}

fn main() -> eframe::Result {
    // Chromium starts this same exe for its helper processes; those stop here.
    if let Some(code) = web::init() {
        std::process::exit(code);
    }
    let demo = std::env::args().any(|a| a == "--demo");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Aero")
            .with_app_id("aero")
            .with_inner_size([theme::WINDOW_W, theme::WINDOW_H])
            .with_decorations(false)
            .with_transparent(true),
        ..Default::default()
    };
    let result = eframe::run_native("Aero", options, Box::new(move |cc| Ok(Box::new(Aero::new(cc, demo)))));
    web::shutdown();
    result
}
