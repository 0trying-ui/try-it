//! Draws Aero's chrome. With no page open: the floating block (search bar with the window
//! buttons at its right end, tab strip attached under it). With a page open: one 40px row
//! (log in, tabs, address, window buttons) above the page. Returns what the user did.

use crate::theme::{self as t, rgb};
use aero_core::address::display_parts;
use aero_core::tabs::{TabId, TabStrip};
use eframe::egui::{
    self, text::LayoutJob, Align2, Color32, CornerRadius, CursorIcon, Id, Key, Pos2, Rect, Sense,
    Shadow, Stroke, StrokeKind, TextEdit, TextFormat, Ui, Vec2,
};

#[derive(Debug, PartialEq)]
pub enum Action {
    Minimize,
    ToggleMaximize,
    Close,
    StartDrag,
    ActivateTab(TabId),
    CloseTab(TabId),
    NewTab,
    /// Enter pressed in the search bar or address pill, with what was typed.
    Go(String),
    Login,
    FocusAddress,
    Back,
    Forward,
    Reload,
    /// Turn the ad blocker off for this site, or back on.
    ToggleBlocking,
}

pub struct ChromeState<'a> {
    pub tabs: &'a TabStrip,
    pub window_focused: bool,
    /// True once a web page is showing: the one-row layout is used and maximize is offered.
    pub page_open: bool,
    /// Put the text cursor in the search bar / address pill this frame (Ctrl+L, new tab).
    pub focus_input: bool,
    /// The active tab's page has somewhere to go back to.
    pub can_go_back: bool,
    /// Colours for the row: the page's own colour with a page open, dark otherwise.
    pub palette: t::Palette,
    /// The ad blocker's label for this page ("12 blocked", "Blocking off"), if any.
    pub blocked: Option<String>,
    /// The loading line under the row: how far along (0–1) and how visible (0–1).
    pub loading: Option<(f32, f32)>,
    /// Your Google picture, once signed in; it takes the "Log in" button's place.
    pub avatar: Option<egui::TextureId>,
}

/// Lays out and paints everything inside `area` (the window's content rect).
/// `input` is the text being typed in the search bar or address pill.
pub fn show(ui: &mut Ui, area: Rect, st: &ChromeState<'_>, input: &mut String, out: &mut Vec<Action>) {
    if st.page_open {
        page_row(ui, area, st, input, out);
    } else {
        block(ui, area, st, input, out);
    }
}

fn block(ui: &mut Ui, area: Rect, st: &ChromeState<'_>, input: &mut String, out: &mut Vec<Action>) {
    // The block keeps its designed width and sits centred at the top.
    let left = area.center().x - t::BLOCK_W / 2.0;
    let top = area.top() + t::PAD;
    let pal = &st.palette;
    let bar = Rect::from_min_size(Pos2::new(left, top), Vec2::new(t::BLOCK_W, t::BAR_H));
    let buttons = button_row(bar, 20.0, 2);
    let strip = Rect::from_min_size(bar.left_bottom(), Vec2::new(t::BLOCK_W, t::STRIP_H));

    // One soft shadow under the whole block.
    ui.painter().add(
        Shadow { offset: [0, 10], blur: 30, spread: 0, color: Color32::from_black_alpha(90) }
            .as_shape(bar.union(strip), t::RADIUS),
    );

    // Bar first, so everything on it paints over it and wins clicks over its drag area.
    let resp = ui.interact(bar, Id::unique("search-bar"), Sense::click_and_drag());
    if resp.drag_started() {
        out.push(Action::StartDrag);
    }
    let corner = CornerRadius { nw: t::RADIUS, ne: t::RADIUS, sw: 0, se: 0 };
    ui.painter().rect_filled(bar, corner, rgb(t::BAR_FILL));
    ui.painter().line_segment([bar.left_bottom(), bar.right_bottom()], Stroke::new(1.0, pal.line));

    let login = login_button(ui, Pos2::new(bar.left() + 16.0, bar.center().y), st, out);
    let text = Rect::from_min_max(Pos2::new(login.right() + 12.0, bar.top()), Pos2::new(buttons.left() - 16.0, bar.bottom()));
    if text_input(ui, text, input, st.focus_input, 16.0, &st.palette, out) {
        ui.painter().rect_stroke(bar, corner, Stroke::new(1.5, pal.glyph), StrokeKind::Inside);
    }
    window_buttons(ui, buttons, st, out);
    tab_strip(ui, strip, st.tabs, &st.palette, out);
}

/// One row with a page open: log in · tabs · address · − □ ×.
fn page_row(ui: &mut Ui, area: Rect, st: &ChromeState<'_>, input: &mut String, out: &mut Vec<Action>) {
    let pal = &st.palette;
    let row = Rect::from_min_size(area.min, Vec2::new(area.width(), t::ROW_H));
    let bg = ui.interact(row, Id::unique("page-row"), Sense::click_and_drag());
    if bg.drag_started() {
        out.push(Action::StartDrag);
    }
    if bg.double_clicked() {
        out.push(Action::ToggleMaximize);
    }
    let p = ui.painter();
    p.rect_filled(area, 0, pal.row); // also the page backdrop while it loads
    p.line_segment([row.left_bottom(), row.right_bottom()], Stroke::new(1.0, pal.line));

    let login = login_button(ui, Pos2::new(row.left() + 10.0, row.center().y), st, out);
    let buttons = button_row(row, 18.0, 3);
    let pill_right = match &st.blocked {
        Some(label) => blocked_label(ui, label, Pos2::new(buttons.left() - 16.0, row.center().y), pal, out) - 8.0,
        None => buttons.left() - 22.0,
    };
    let pill = Rect::from_min_size(Pos2::new(pill_right - t::PILL_W, row.center().y - 15.0), Vec2::new(t::PILL_W, 30.0));
    address_pill(ui, pill, st, input, out);
    window_buttons(ui, buttons, st, out);
    let back = Rect::from_center_size(Pos2::new(pill.left() - 20.0, row.center().y), Vec2::splat(28.0));
    back_button(ui, back, st.can_go_back, pal, out);

    let tabs = Rect::from_min_max(Pos2::new(login.right() + 8.0, row.center().y - 14.0), Pos2::new(back.left() - 10.0, row.center().y + 14.0));
    tabs_row(ui, tabs, row, st.tabs, pal, out);

    // A thin line along the bottom of the row while the page loads; it fills and fades when done.
    if let Some((done, alpha)) = st.loading {
        let line = Rect::from_min_size(row.left_bottom() - Vec2::new(0.0, 2.0), Vec2::new(row.width() * done, 2.0));
        ui.painter().rect_filled(line, 0, pal.text.gamma_multiply(alpha));
    }
}

/// Quiet text with how many ads and trackers were blocked; click to turn blocking off for
/// the site (or on again). Its right edge is at `right_mid`; returns its left edge.
fn blocked_label(ui: &mut Ui, label: &str, right_mid: Pos2, pal: &t::Palette, out: &mut Vec<Action>) -> f32 {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), t::regular(12.0), pal.dim);
    let r = Rect::from_min_size(Pos2::new(right_mid.x - galley.size().x - 16.0, right_mid.y - 13.0), Vec2::new(galley.size().x + 16.0, 26.0));
    let resp = ui
        .interact(r, Id::unique("blocked"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Ads and trackers blocked on this page. Click to turn blocking off or on for this site.");
    if resp.hovered() {
        ui.painter().rect_filled(r, 8, pal.hover);
    }
    let color = if resp.hovered() { pal.text } else { pal.dim };
    ui.painter().galley(r.center() - galley.size() / 2.0, galley, color);
    if resp.clicked() {
        out.push(Action::ToggleBlocking);
    }
    r.left()
}

/// Quiet "‹": dim when there is nowhere to go back to, brighter when there is.
fn back_button(ui: &mut Ui, r: Rect, enabled: bool, pal: &t::Palette, out: &mut Vec<Action>) {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let resp = ui.interact(r, Id::unique("back"), sense);
    let color = if !enabled {
        pal.line
    } else if resp.hovered() {
        pal.text
    } else {
        pal.glyph
    };
    if enabled && resp.hovered() {
        ui.painter().rect_filled(r, 8, pal.hover);
    }
    let c = r.center();
    let s = Stroke::new(1.6, color);
    ui.painter().line_segment([c + Vec2::new(2.5, -5.5), c + Vec2::new(-3.0, 0.0)], s);
    ui.painter().line_segment([c + Vec2::new(-3.0, 0.0), c + Vec2::new(2.5, 5.5)], s);
    if resp.clicked() {
        out.push(Action::Back);
    }
}

/// Where the window buttons go: `n` marks, right-aligned `margin` in from `bar`'s right edge.
fn button_row(bar: Rect, margin: f32, n: usize) -> Rect {
    let n = n as f32;
    let w = n * t::BTN_D + (n - 1.0) * t::BTN_GAP;
    Rect::from_min_size(Pos2::new(bar.right() - margin - w, bar.center().y - t::BTN_D / 2.0), Vec2::new(w, t::BTN_D))
}

/// Your round Google picture, or a small white "Log in" pill before you sign in.
/// Its left edge is at `left_mid`. Returns its rect.
fn login_button(ui: &mut Ui, left_mid: Pos2, st: &ChromeState<'_>, out: &mut Vec<Action>) -> Rect {
    let pal = &st.palette;
    let resp = if let Some(pic) = st.avatar {
        let r = Rect::from_min_size(Pos2::new(left_mid.x, left_mid.y - 13.0), Vec2::splat(26.0));
        egui::Image::new((pic, r.size())).corner_radius(13).paint_at(ui, r);
        ui.interact(r, Id::unique("login"), Sense::click()).on_hover_text("Google account")
    } else {
        let galley = ui.painter().layout_no_wrap("Log in".into(), t::semibold(12.5), pal.row);
        let r = Rect::from_min_size(Pos2::new(left_mid.x, left_mid.y - 13.0), Vec2::new(galley.size().x + 24.0, 26.0));
        let resp = ui.interact(r, Id::unique("login"), Sense::click());
        let fill = if resp.hovered() { pal.text.gamma_multiply(0.85) } else { pal.text };
        ui.painter().rect_filled(r, 13, fill);
        ui.painter().galley(r.center() - galley.size() / 2.0, galley, pal.row);
        resp
    };
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let r = resp.rect;
    if resp.clicked() {
        out.push(Action::Login);
    }
    r
}

/// A frameless one-line text box. Enter sends `Action::Go`. Returns whether it has focus.
fn text_input(ui: &mut Ui, r: Rect, input: &mut String, focus: bool, size: f32, pal: &t::Palette, out: &mut Vec<Action>) -> bool {
    let edit = TextEdit::singleline(input)
        .id(Id::unique("address-input"))
        .frame(egui::Frame::NONE)
        .font(t::regular(size))
        .text_color(pal.text)
        .hint_text(egui::RichText::new("Search Google or type a URL").color(pal.dim))
        .align(Align2::LEFT_CENTER)
        .desired_width(r.width());
    // Cursor and selection in the row's own ink: white on dark rows, black on light ones.
    ui.visuals_mut().text_cursor.stroke.color = pal.text;
    ui.visuals_mut().selection.bg_fill = pal.text.gamma_multiply(0.25);
    let resp = ui.put(r, edit);
    if focus {
        resp.request_focus();
    }
    if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
        out.push(Action::Go(input.clone()));
    }
    resp.has_focus()
}

/// The address of the open page: lock, host bright, the rest dim. Click it to type.
fn address_pill(ui: &mut Ui, r: Rect, st: &ChromeState<'_>, input: &mut String, out: &mut Vec<Action>) {
    let pal = &st.palette;
    let editing_id = Id::unique("address-editing");
    let mut editing = ui.data(|d| d.get_temp::<bool>(editing_id)).unwrap_or(false);
    let url = st.tabs.active().map(|t| t.url.as_str()).unwrap_or("");
    let resp = ui.interact(r, Id::unique("address-pill"), Sense::click()).on_hover_cursor(CursorIcon::Text);
    if (resp.clicked() || st.focus_input) && !editing {
        editing = true;
        *input = url.to_owned();
    }
    ui.painter().rect_filled(r, 10, pal.pill);

    let text_r = Rect::from_min_max(r.min + Vec2::new(14.0, 0.0), r.max - Vec2::new(12.0, 0.0));
    if editing {
        let focused = text_input(ui, text_r, input, resp.clicked() || st.focus_input, 13.5, pal, out);
        if focused {
            ui.painter().rect_stroke(r, 10, Stroke::new(1.5, pal.glyph), StrokeKind::Inside);
        } else if !resp.clicked() && !st.focus_input {
            editing = false; // clicked elsewhere or pressed Enter
        }
    } else {
        let dim = pal.dim;
        let p = ui.painter_at(r);
        // Only the site name, centred with its lock (like Search and Helium); the full address shows when you click.
        let (host, _) = display_parts(url);
        let mut job = LayoutJob::single_section(host, TextFormat { font_id: t::regular(13.0), color: pal.text, ..Default::default() });
        job.wrap.max_width = text_r.width() - 18.0;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        job.wrap.overflow_character = Some('…');
        let galley = p.layout_job(job);
        let left = r.center().x - (galley.size().x + 18.0) / 2.0;
        let c = Pos2::new(left + 5.0, r.center().y + 1.5);
        p.rect_stroke(Rect::from_center_size(c, Vec2::new(9.0, 7.0)), 1.5, Stroke::new(1.3, dim), StrokeKind::Middle);
        p.circle_stroke(c - Vec2::new(0.0, 4.5), 2.6, Stroke::new(1.3, dim));
        p.rect_filled(Rect::from_center_size(c - Vec2::new(0.0, 2.6), Vec2::new(4.0, 1.6)), 0, pal.pill);
        p.galley(Pos2::new(left + 18.0, r.center().y - galley.size().y / 2.0), galley, dim);
    }
    ui.data_mut(|d| d.insert_temp(editing_id, editing));
}

fn window_buttons(ui: &mut Ui, row: Rect, st: &ChromeState<'_>, out: &mut Vec<Action>) {
    let pal = &st.palette;
    // Plain Windows-style marks: no circles, no hover highlight. Maximize only with a page open.
    let color = if st.window_focused { pal.glyph } else { pal.dim };
    let s = Stroke::new(1.0, color);
    let r = t::BTN_D / 2.0;
    let mut actions = vec![Action::Minimize];
    if st.page_open {
        actions.push(Action::ToggleMaximize);
    }
    actions.push(Action::Close);
    for (i, action) in actions.into_iter().enumerate() {
        let c = Pos2::new(row.left() + r + i as f32 * (t::BTN_D + t::BTN_GAP), row.center().y);
        // Hit area bigger than the mark, so it is easy to click.
        let hit = Rect::from_center_size(c, Vec2::splat(t::BTN_D + t::BTN_GAP));
        let resp = ui
            .interact(hit, Id::unique(("window-button", i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let p = ui.painter();
        match action {
            Action::Minimize => {
                p.line_segment([c - Vec2::new(r, 0.0), c + Vec2::new(r, 0.0)], s);
            }
            Action::ToggleMaximize => {
                p.rect_stroke(Rect::from_center_size(c, Vec2::splat(2.0 * r)), 0, s, StrokeKind::Middle);
            }
            _ => {
                p.line_segment([c + Vec2::new(-r, -r), c + Vec2::new(r, r)], s);
                p.line_segment([c + Vec2::new(r, -r), c + Vec2::new(-r, r)], s);
            }
        }
        if resp.clicked() {
            out.push(action);
        }
    }
}

fn tab_strip(ui: &mut Ui, strip: Rect, tabs: &TabStrip, pal: &t::Palette, out: &mut Vec<Action>) {
    let corner = CornerRadius { nw: 0, ne: 0, sw: t::RADIUS, se: t::RADIUS };
    // Empty parts of the strip also move the window.
    let bg = ui.interact(strip, Id::unique("tab-strip"), Sense::click_and_drag());
    if bg.drag_started() {
        out.push(Action::StartDrag);
    }
    if bg.double_clicked() {
        out.push(Action::NewTab);
    }
    ui.painter().rect_filled(strip, corner, pal.row);

    // Outline around bar + strip as one shape.
    let block = Rect::from_min_max(strip.min - Vec2::new(0.0, t::BAR_H), strip.max);
    ui.painter().rect_stroke(block, t::RADIUS, Stroke::new(1.0, pal.line), StrokeKind::Inside);

    let inner = Rect::from_min_max(strip.min + Vec2::new(8.0, 6.0), strip.max - Vec2::new(8.0, 8.0));
    tabs_row(ui, inner, strip, tabs, pal, out);
}

/// The tabs and "+" inside `inner`. The mouse wheel over `wheel_area` scrolls them.
fn tabs_row(ui: &mut Ui, inner: Rect, wheel_area: Rect, tabs: &TabStrip, pal: &t::Palette, out: &mut Vec<Action>) {
    let plus_w = 32.0;
    let gap = 2.0;
    // Tabs live in `view`; past MIN_TAB_W they stop shrinking and scroll sideways instead.
    let view = Rect::from_min_max(inner.min, Pos2::new(inner.right() - plus_w - gap, inner.bottom()));
    let n = tabs.len().max(1) as f32;
    let tab_w = ((view.width() + gap) / n - gap).clamp(t::MIN_TAB_W, 200.0);
    let content_w = n * (tab_w + gap) - gap;
    let max_scroll = (content_w - view.width()).max(0.0);

    let scroll_id = Id::unique("tab-scroll");
    let (mut scroll, last_active) =
        ui.data(|d| d.get_temp::<(f32, Option<TabId>)>(scroll_id)).unwrap_or_default();
    if ui.rect_contains_pointer(wheel_area) {
        // Mouse wheel (up/down) and touchpad (sideways) both scroll the tabs.
        let d = ui.input(|i| i.smooth_scroll_delta);
        scroll -= d.x + d.y;
    }
    // When the active tab changes (click, new tab, Ctrl+Tab...), bring it into view.
    let active_id = tabs.active().map(|t| t.id);
    if active_id != last_active {
        let left = tabs.active_index() as f32 * (tab_w + gap);
        if left < scroll {
            scroll = left;
        } else if left + tab_w > scroll + view.width() {
            scroll = left + tab_w - view.width();
        }
    }
    let scroll = scroll.clamp(0.0, max_scroll);
    ui.data_mut(|d| d.insert_temp(scroll_id, (scroll, active_id)));

    // Clipped painter, so tabs scrolled half out of view are cut at the edge.
    let p = ui.painter_at(view);
    let ctx = ui.ctx().clone();
    // Tabs slide to their places, and a new tab grows in from nothing.
    let seen_id = Id::unique("tabs-seen");
    let mut seen: Vec<TabId> = ui.data(|d| d.get_temp(seen_id)).unwrap_or_default();
    let slots: Vec<(f32, f32)> = tabs
        .tabs()
        .iter()
        .enumerate()
        .map(|(i, tab)| {
            let grow_id = Id::unique(("tab-grow", tab.id));
            if !seen.contains(&tab.id) {
                ctx.animate_value_with_time(grow_id, 0.0, t::TAB_SECS); // start from nothing
            }
            let grow = ctx.animate_value_with_time(grow_id, 1.0, t::TAB_SECS);
            let x = ctx.animate_value_with_time(Id::unique(("tab-x", tab.id)), i as f32 * (tab_w + gap), t::TAB_SECS);
            (x, tab_w * grow)
        })
        .collect();
    seen = tabs.tabs().iter().map(|t| t.id).collect();
    ui.data_mut(|d| d.insert_temp(seen_id, seen));
    // The active tab's highlight slides from the old tab to the new one.
    let (ax, aw) = slots.get(tabs.active_index()).copied().unwrap_or_default();
    let hx = ctx.animate_value_with_time(Id::unique("tab-highlight"), ax, t::TAB_SECS);
    p.rect_filled(Rect::from_min_size(Pos2::new(view.left() - scroll + hx, inner.top()), Vec2::new(aw, inner.height())), 9, pal.active);

    for (tab, &(x, w)) in tabs.tabs().iter().zip(&slots) {
        let r = Rect::from_min_size(Pos2::new(view.left() - scroll + x, inner.top()), Vec2::new(w, inner.height()));
        let hit = r.intersect(view);
        if hit.width() <= 0.0 {
            continue; // scrolled out of view
        }
        let active = tabs.is_active(tab.id);
        let resp = ui.interact(hit, Id::unique(("tab", tab.id)), Sense::click());
        let hovered = resp.hovered();

        if hovered && !active {
            p.rect_filled(r, 9, pal.hover);
        }

        // Letter tile until real favicons arrive with the engine.
        let tile = Rect::from_min_size(Pos2::new(r.left() + 10.0, r.center().y - 8.0), Vec2::splat(16.0));
        let (fill, ink) = if active { (pal.tile_active, pal.text) } else { (pal.tile, pal.dim) };
        p.rect_filled(tile, 4, fill);
        let letter: String = tab.title.chars().next().unwrap_or('F').to_uppercase().collect();
        p.text(tile.center(), Align2::CENTER_CENTER, letter, t::semibold(9.5), ink);

        // Close button on the active and hovered tabs.
        let show_x = (active || hovered) && w > 70.0;
        let x_rect = Rect::from_center_size(Pos2::new(r.right() - 16.0, r.center().y), Vec2::splat(20.0));
        let mut x_clicked = false;
        if show_x {
            let xr = ui
                .interact(x_rect.intersect(view), Id::unique(("tab-close", tab.id)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if xr.hovered() {
                p.rect_filled(x_rect, 5, pal.hover);
            }
            let c = x_rect.center();
            let s = Stroke::new(1.4, pal.dim);
            p.line_segment([c + Vec2::new(-3.5, -3.5), c + Vec2::new(3.5, 3.5)], s);
            p.line_segment([c + Vec2::new(3.5, -3.5), c + Vec2::new(-3.5, 3.5)], s);
            x_clicked = xr.clicked();
        }

        // Title, cut off with "…" when it doesn't fit.
        let text_left = tile.right() + 8.0;
        let text_right = if show_x { x_rect.left() - 4.0 } else { r.right() - 10.0 };
        if text_right - text_left > 12.0 {
            let color = if active { pal.text } else { pal.dim };
            let mut job = LayoutJob::single_section(
                tab.title.clone(),
                TextFormat { font_id: t::regular(12.5), color, ..Default::default() },
            );
            job.wrap.max_width = text_right - text_left;
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            job.wrap.overflow_character = Some('…');
            let galley = p.layout_job(job);
            let pos = Pos2::new(text_left, r.center().y - galley.size().y / 2.0);
            p.galley(pos, galley, color);
        }

        if x_clicked || resp.middle_clicked() {
            out.push(Action::CloseTab(tab.id));
        } else if resp.clicked() {
            out.push(Action::ActivateTab(tab.id));
        }
    }

    // Fades at the edges where tabs are hidden; they grow in over the first few pixels of scroll.
    let fade_w = 36.0;
    let strip_fill = pal.row;
    // Each fade reaches 1px past the clip edge, so no unfaded sliver of a tab shows at the cut.
    let left = Rect::from_min_max(Pos2::new(view.left() - 1.0, view.top()), Pos2::new(view.left() + fade_w, view.bottom()));
    let right = Rect::from_min_max(Pos2::new(view.right() - fade_w, view.top()), Pos2::new(view.right() + 1.0, view.bottom()));
    fade(&p, left, strip_fill.linear_multiply((scroll / fade_w).min(1.0)), true);
    fade(&p, right, strip_fill.linear_multiply(((max_scroll - scroll) / fade_w).min(1.0)), false);

    // "+" new tab button after the last tab; stays at the right end once tabs scroll.
    let plus_left = (view.left() + content_w).min(view.right()) + gap;
    let plus = Rect::from_min_size(Pos2::new(plus_left, inner.top()), Vec2::new(plus_w, inner.height()));
    let pr = ui
        .interact(plus, Id::unique("new-tab"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let p = ui.painter();
    if pr.hovered() {
        p.rect_filled(plus, 9, pal.hover);
    }
    let c = plus.center();
    let s = Stroke::new(1.6, pal.dim);
    p.line_segment([c + Vec2::new(-5.0, 0.0), c + Vec2::new(5.0, 0.0)], s);
    p.line_segment([c + Vec2::new(0.0, -5.0), c + Vec2::new(0.0, 5.0)], s);
    if pr.clicked() {
        out.push(Action::NewTab);
    }
}

/// A horizontal gradient from `color` on one side to see-through on the other.
fn fade(p: &egui::Painter, r: Rect, color: Color32, solid_left: bool) {
    let (l, rt) = if solid_left { (color, Color32::TRANSPARENT) } else { (Color32::TRANSPARENT, color) };
    let mut m = egui::Mesh::default();
    m.colored_vertex(r.left_top(), l);
    m.colored_vertex(r.right_top(), rt);
    m.colored_vertex(r.right_bottom(), rt);
    m.colored_vertex(r.left_bottom(), l);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}

/// Keyboard shortcuts.
pub fn shortcuts(ctx: &egui::Context, tabs: &TabStrip, out: &mut Vec<Action>) {
    use egui::Modifiers;
    ctx.input_mut(|i| {
        if i.consume_key(Modifiers::ALT, Key::ArrowLeft) {
            out.push(Action::Back);
        }
        if i.consume_key(Modifiers::ALT, Key::ArrowRight) {
            out.push(Action::Forward);
        }
        if i.consume_key(Modifiers::NONE, Key::F5) || i.consume_key(Modifiers::COMMAND, Key::R) {
            out.push(Action::Reload);
        }
        if i.consume_key(Modifiers::COMMAND, Key::L) {
            out.push(Action::FocusAddress);
        }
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
