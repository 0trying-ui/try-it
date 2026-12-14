//! Draws Aero's floating block: window buttons on top, the search bar, and the
//! tab strip attached under it. Returns what the user did; the caller applies it.

use crate::theme::{self as t, rgb};
use eframe::egui::{
    self, text::LayoutJob, Align2, Color32, CornerRadius, CursorIcon, Id, Pos2, Rect, Sense,
    Shadow, Stroke, StrokeKind, TextFormat, Ui, Vec2,
};
use aero_core::tabs::{TabId, TabStrip};

#[derive(Debug, PartialEq)]
pub enum Action {
    Minimize,
    ToggleMaximize,
    Close,
    StartDrag,
    ActivateTab(TabId),
    CloseTab(TabId),
    NewTab,
}

pub struct ChromeState<'a> {
    pub tabs: &'a TabStrip,
    pub window_focused: bool,
    pub maximized: bool,
    /// True once a web page is showing. Until then Aero is just the floating
    /// search bar, so there is nothing to maximize and that button is hidden.
    pub page_open: bool,
}

/// Lays out and paints everything inside `area` (the window's content rect).
pub fn show(ui: &mut Ui, area: Rect, st: &ChromeState<'_>, out: &mut Vec<Action>) {
    // The block keeps its designed width and sits centred at the top.
    let left = area.center().x - t::BLOCK_W / 2.0;
    let top = area.top() + t::PAD;
    let n_buttons = if st.page_open { 3.0 } else { 2.0 };
    let row_w = n_buttons * t::BTN_D + (n_buttons - 1.0) * t::BTN_GAP;
    let buttons = Rect::from_min_size(
        Pos2::new(left + t::BLOCK_W - 6.0 - row_w, top),
        Vec2::new(row_w, t::BTN_D),
    );
    let bar = Rect::from_min_size(
        Pos2::new(left, buttons.bottom() + t::BTN_ROW_GAP),
        Vec2::new(t::BLOCK_W, t::BAR_H),
    );
    let strip = Rect::from_min_size(bar.left_bottom(), Vec2::new(t::BLOCK_W, t::STRIP_H));
    let block = bar.union(strip);

    // One soft shadow under the whole block.
    ui.painter().add(
        Shadow { offset: [0, 10], blur: 30, spread: 0, color: Color32::from_black_alpha(90) }
            .as_shape(block, t::RADIUS),
    );

    window_buttons(ui, buttons, st, out);
    search_bar(ui, bar, st.page_open, out);
    tab_strip(ui, strip, st.tabs, out);
}

fn window_buttons(ui: &mut Ui, row: Rect, st: &ChromeState<'_>, out: &mut Vec<Action>) {
    // Each button gets a hit area bigger than its 14px circle, so it is easy to click.
    let group_hovered = ui.rect_contains_pointer(row.expand(6.0));
    let mut specs = vec![(t::BTN_MIN, Action::Minimize, Glyph::Minimize)];
    if st.page_open {
        let glyph = if st.maximized { Glyph::Restore } else { Glyph::Maximize };
        specs.push((t::BTN_MAX, Action::ToggleMaximize, glyph));
    }
    specs.push((t::BTN_CLOSE, Action::Close, Glyph::Close));
    for (i, (color, action, glyph)) in specs.into_iter().enumerate() {
        let c = Pos2::new(row.left() + t::BTN_D / 2.0 + i as f32 * (t::BTN_D + t::BTN_GAP), row.center().y);
        let hit = Rect::from_center_size(c, Vec2::splat(t::BTN_D + t::BTN_GAP));
        let resp = ui
            .interact(hit, Id::unique(("window-button", i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let fill = if st.window_focused || group_hovered { rgb(color) } else { rgb(t::BTN_INACTIVE) };
        let p = ui.painter();
        p.circle_filled(c, t::BTN_D / 2.0, fill);
        p.circle_stroke(c, t::BTN_D / 2.0 - 0.25, Stroke::new(0.5, Color32::from_black_alpha(46)));
        if group_hovered {
            let alpha = if resp.is_pointer_button_down_on() { 200 } else { 140 };
            draw_glyph(ui, c, glyph, Color32::from_black_alpha(alpha));
        }
        if resp.clicked() {
            out.push(action);
        }
    }
}

#[derive(Clone, Copy)]
enum Glyph {
    Minimize,
    Maximize,
    Restore,
    Close,
}

fn draw_glyph(ui: &Ui, c: Pos2, g: Glyph, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.3, color);
    let r = 2.6; // half-size of the glyph
    match g {
        Glyph::Minimize => {
            p.line_segment([c + Vec2::new(-r, 0.0), c + Vec2::new(r, 0.0)], s);
        }
        Glyph::Maximize => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::splat(2.0 * r)), 0.6, s, StrokeKind::Middle);
        }
        Glyph::Restore => {
            let back = Rect::from_center_size(c + Vec2::new(0.9, -0.9), Vec2::splat(1.7 * r));
            let front = Rect::from_center_size(c + Vec2::new(-0.9, 0.9), Vec2::splat(1.7 * r));
            p.line_segment([back.left_top(), back.right_top()], s);
            p.line_segment([back.right_top(), back.right_bottom()], s);
            p.rect_stroke(front, 0.6, s, StrokeKind::Middle);
        }
        Glyph::Close => {
            p.line_segment([c + Vec2::new(-r, -r), c + Vec2::new(r, r)], s);
            p.line_segment([c + Vec2::new(r, -r), c + Vec2::new(-r, r)], s);
        }
    }
}

fn search_bar(ui: &mut Ui, bar: Rect, page_open: bool, out: &mut Vec<Action>) {
    // Searching comes later; for now the bar is where you grab and move the window.
    let resp = ui.interact(bar, Id::unique("search-bar"), Sense::click_and_drag());
    if resp.drag_started() {
        out.push(Action::StartDrag);
    }
    if resp.double_clicked() && page_open {
        out.push(Action::ToggleMaximize);
    }

    let corner = CornerRadius { nw: t::RADIUS, ne: t::RADIUS, sw: 0, se: 0 };
    let p = ui.painter();
    p.rect_filled(bar, corner, rgb(t::BAR_FILL));

    let text = rgb(t::BAR_TEXT);
    // Magnifier icon
    let ic = Pos2::new(bar.left() + 30.0, bar.center().y);
    p.circle_stroke(ic + Vec2::new(-1.2, -1.2), 6.0, Stroke::new(1.6, text));
    p.line_segment([ic + Vec2::new(3.4, 3.4), ic + Vec2::new(7.0, 7.0)], Stroke::new(1.6, text));

    p.text(
        Pos2::new(bar.left() + 54.0, bar.center().y),
        Align2::LEFT_CENTER,
        "Search Google or type a URL",
        t::regular(16.0),
        text,
    );

    // "Ctrl L" key hint
    let galley = p.layout_no_wrap("Ctrl L".into(), t::medium(11.0), text.gamma_multiply(0.7));
    let kbd = Rect::from_min_size(
        Pos2::new(bar.right() - 20.0 - galley.size().x - 12.0, bar.center().y - 10.0),
        Vec2::new(galley.size().x + 12.0, 20.0),
    );
    p.rect_stroke(kbd, 5, Stroke::new(1.0, text.gamma_multiply(0.6)), StrokeKind::Inside);
    p.galley(kbd.center() - galley.size() / 2.0, galley, text);

    // Hairline between the bar and the tabs, plus the outer border of the whole block.
    p.line_segment([bar.left_bottom(), bar.right_bottom()], Stroke::new(1.0, rgb(t::BAR_BORDER)));
}

fn tab_strip(ui: &mut Ui, strip: Rect, tabs: &TabStrip, out: &mut Vec<Action>) {
    let corner = CornerRadius { nw: 0, ne: 0, sw: t::RADIUS, se: t::RADIUS };
    // Empty parts of the strip also move the window.
    let bg = ui.interact(strip, Id::unique("tab-strip"), Sense::click_and_drag());
    if bg.drag_started() {
        out.push(Action::StartDrag);
    }
    if bg.double_clicked() {
        out.push(Action::NewTab);
    }
    ui.painter().rect_filled(strip, corner, rgb(t::STRIP_FILL));

    // Outline around bar + strip as one shape.
    let block = Rect::from_min_max(strip.min - Vec2::new(0.0, t::BAR_H), strip.max);
    ui.painter().rect_stroke(block, t::RADIUS, Stroke::new(1.0, rgb(t::BAR_BORDER)), StrokeKind::Inside);

    let inner = Rect::from_min_max(strip.min + Vec2::new(8.0, 6.0), strip.max - Vec2::new(8.0, 8.0));
    let plus_w = 32.0;
    let gap = 2.0;
    let n = tabs.len().max(1) as f32;
    let tab_w = ((inner.width() - plus_w - gap * n) / n).clamp(36.0, 200.0);

    for (i, tab) in tabs.tabs().iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(inner.left() + i as f32 * (tab_w + gap), inner.top()),
            Vec2::new(tab_w, inner.height()),
        );
        let active = tabs.is_active(tab.id);
        let resp = ui.interact(r, Id::unique(("tab", tab.id)), Sense::click());
        let hovered = resp.hovered();

        let p = ui.painter();
        if active {
            p.rect_filled(r, 9, rgb(t::TAB_ACTIVE_FILL));
        } else if hovered {
            p.rect_filled(r, 9, rgb(t::TAB_HOVER_FILL));
        }

        // Letter tile until real favicons arrive with the engine.
        let tile = Rect::from_min_size(Pos2::new(r.left() + 10.0, r.center().y - 8.0), Vec2::splat(16.0));
        p.rect_filled(tile, 4, t::tile_color(&tab.title));
        let letter: String = tab.title.chars().next().unwrap_or('F').to_uppercase().collect();
        p.text(tile.center(), Align2::CENTER_CENTER, letter, t::semibold(9.5), Color32::WHITE);

        // Close button on the active and hovered tabs.
        let show_x = (active || hovered) && tab_w > 70.0;
        let x_rect = Rect::from_center_size(Pos2::new(r.right() - 16.0, r.center().y), Vec2::splat(20.0));
        let mut x_clicked = false;
        if show_x {
            let xr = ui
                .interact(x_rect, Id::unique(("tab-close", tab.id)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let p = ui.painter();
            if xr.hovered() {
                p.rect_filled(x_rect, 5, Color32::from_white_alpha(14));
            }
            let c = x_rect.center();
            let s = Stroke::new(1.4, rgb(t::TAB_TEXT));
            p.line_segment([c + Vec2::new(-3.5, -3.5), c + Vec2::new(3.5, 3.5)], s);
            p.line_segment([c + Vec2::new(3.5, -3.5), c + Vec2::new(-3.5, 3.5)], s);
            x_clicked = xr.clicked();
        }

        // Title, cut off with "…" when it doesn't fit.
        let text_left = tile.right() + 8.0;
        let text_right = if show_x { x_rect.left() - 4.0 } else { r.right() - 10.0 };
        if text_right - text_left > 12.0 {
            let color = if active { rgb(t::TAB_ACTIVE_TEXT) } else { rgb(t::TAB_TEXT) };
            let mut job = LayoutJob::single_section(
                tab.title.clone(),
                TextFormat { font_id: t::regular(12.5), color, ..Default::default() },
            );
            job.wrap.max_width = text_right - text_left;
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            job.wrap.overflow_character = Some('…');
            let galley = ui.painter().layout_job(job);
            let pos = Pos2::new(text_left, r.center().y - galley.size().y / 2.0);
            ui.painter().galley(pos, galley, color);
        }

        if x_clicked || resp.middle_clicked() {
            out.push(Action::CloseTab(tab.id));
        } else if resp.clicked() {
            out.push(Action::ActivateTab(tab.id));
        }
    }

    // "+" new tab button after the last tab.
    let last_right = inner.left() + n * (tab_w + gap);
    let plus = Rect::from_min_size(Pos2::new(last_right, inner.top()), Vec2::new(plus_w, inner.height()));
    let pr = ui
        .interact(plus, Id::unique("new-tab"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let p = ui.painter();
    if pr.hovered() {
        p.rect_filled(plus, 9, rgb(t::TAB_HOVER_FILL));
    }
    let c = plus.center();
    let s = Stroke::new(1.6, rgb(t::TAB_TEXT));
    p.line_segment([c + Vec2::new(-5.0, 0.0), c + Vec2::new(5.0, 0.0)], s);
    p.line_segment([c + Vec2::new(0.0, -5.0), c + Vec2::new(0.0, 5.0)], s);
    if pr.clicked() {
        out.push(Action::NewTab);
    }
}

/// Keyboard shortcuts for tabs.
pub fn shortcuts(ctx: &egui::Context, tabs: &TabStrip, out: &mut Vec<Action>) {
    use egui::{Key, Modifiers};
    ctx.input_mut(|i| {
        if i.consume_key(Modifiers::COMMAND, Key::T) {
            out.push(Action::NewTab);
        }
        if i.consume_key(Modifiers::COMMAND, Key::W) {
            if let Some(tab) = tabs.active() {
                out.push(Action::CloseTab(tab.id));
            }
        }
        let shift_tab = Modifiers::COMMAND | Modifiers::SHIFT;
        if i.consume_key(shift_tab, Key::Tab) {
            let n = tabs.len();
            if n > 0 {
                out.push(Action::ActivateTab(tabs.tabs()[(tabs.active_index() + n - 1) % n].id));
            }
        } else if i.consume_key(Modifiers::COMMAND, Key::Tab) {
            let n = tabs.len();
            if n > 0 {
                out.push(Action::ActivateTab(tabs.tabs()[(tabs.active_index() + 1) % n].id));
            }
        }
        // Ctrl+1..8 jump to a tab, Ctrl+9 to the last one.
        let digits = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8];
        for (n, key) in digits.into_iter().enumerate() {
            if i.consume_key(Modifiers::COMMAND, key) {
                if let Some(tab) = tabs.tabs().get(n) {
                    out.push(Action::ActivateTab(tab.id));
                }
            }
        }
        if i.consume_key(Modifiers::COMMAND, Key::Num9) {
            if let Some(tab) = tabs.tabs().last() {
                out.push(Action::ActivateTab(tab.id));
            }
        }
    });
}
