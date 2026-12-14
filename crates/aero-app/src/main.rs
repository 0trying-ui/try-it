// Hide the console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod chrome;
mod platform;
mod theme;

use chrome::{Action, ChromeState};
use eframe::egui::{self, ViewportCommand};
use aero_core::tabs::{CloseOutcome, TabStrip};

struct Aero {
    tabs: TabStrip,
    /// OS window tweaks are applied once, on the first frame.
    window_styled: bool,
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
        }
        Self { tabs, window_styled: false }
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
            }
            Action::CloseTab(id) => {
                if self.tabs.close(id) == CloseOutcome::LastTabClosed {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            Action::NewTab => {
                self.tabs.open_new_tab();
            }
        }
    }
}

impl eframe::App for Aero {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if !self.window_styled {
            self.window_styled = true;
            #[cfg(windows)]
            if let Some(window) = frame.winit_window() {
                platform::make_window_invisible_around_content(window);
            }
            #[cfg(not(windows))]
            let _ = frame;
        }
        let ctx = ui.ctx().clone();
        let (focused, maximized) =
            ctx.input(|i| (i.viewport().focused.unwrap_or(true), i.viewport().maximized.unwrap_or(false)));
        // Pages can't open yet; when they can, this becomes "the active tab shows a page".
        let page_open = self.tabs.active().is_some_and(|t| !t.url.is_empty());
        let state = ChromeState { tabs: &self.tabs, window_focused: focused, maximized, page_open };

        let mut actions = Vec::new();
        chrome::shortcuts(&ctx, &self.tabs, &mut actions);
        let area = ui.max_rect();
        chrome::show(ui, area, &state, &mut actions);
        for a in actions {
            self.apply(&ctx, a);
        }
    }

    /// Fully transparent: only the floating block is visible.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }
}

fn main() -> eframe::Result {
    let demo = std::env::args().any(|a| a == "--demo");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Aero")
            .with_app_id("aero")
            .with_inner_size([theme::WINDOW_W, theme::WINDOW_H])
            .with_min_inner_size([theme::WINDOW_W, theme::WINDOW_H])
            .with_decorations(false)
            .with_transparent(true),
        ..Default::default()
    };
    eframe::run_native("Aero", options, Box::new(move |cc| Ok(Box::new(Aero::new(cc, demo)))))
}
