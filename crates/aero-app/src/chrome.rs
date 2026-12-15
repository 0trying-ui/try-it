//! Draws Aero's chrome. With no page open: the floating block (search bar with the window
//! buttons at its right end, tab strip attached under it). With a page open: one 40px row
//! (log in, tabs, address, window buttons) above the page. While the window grows or shrinks,
//! one turns into the other (`morph`). Returns what the user did.

use crate::theme::{self as t, rgb};
use aero_core::address::display_parts;
use aero_core::tabs::{TabId, TabStrip};
use std::collections::HashMap;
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
    ReopenTab,
    /// Ctrl+F: the find box takes the address pill's place.
    Find,
    /// The text in the find box changed.
    FindText(String),
    /// To the next match, or (false) the one before.
    FindNext(bool),
    FindClose,
    /// Turn the ad blocker off for this site, or back on.
    ToggleBlocking,
}

#[derive(Clone)]
pub struct ChromeState<'a> {
    pub tabs: &'a TabStrip,
    pub window_focused: bool,
    /// How far towards the page layout: 0 = the block, 1 = the one row above a page (maximize
    /// offered), in between while the window grows or shrinks.
    pub page: f32,
    /// Growing towards the page (the search bar leaves fast) rather than shrinking back to the
    /// block (it returns slowly, over most of the move).
    pub growing: bool,
    /// Put the text cursor in the search bar / address pill this frame (Ctrl+L, new tab).
    pub focus_input: bool,
    /// Finding in the page: the selected match (from 1) and how many there are.
    pub find: Option<(i32, i32)>,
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
    /// Each tab's site icon, where there is one; the others get a letter tile.
    /// With how light each icon is (0–1).
    pub icons: HashMap<TabId, (egui::TextureId, f32)>,
}

/// Lays out and paints everything inside `area` (the window's content rect).
/// `input` is the text being typed in the search bar or address pill.
pub fn show(ui: &mut Ui, area: Rect, st: &ChromeState<'_>, input: &mut String, out: &mut Vec<Action>) {
    if st.page >= 1.0 {
        page_row(ui, area, st, input, out);
    } else if st.page <= 0.0 {
        block(ui, area, st, input, out);
    } else {
        morph(ui, area, st, input, out);
    }
}

const BAR_CORNERS: CornerRadius = CornerRadius { nw: t::RADIUS, ne: t::RADIUS, sw: 0, se: 0 };

/// Where the block's parts go in `area`: centred, `PAD` from the top when there's room for its
/// shadow, flush in a window the block's own size (the first frame of growing).
struct BlockGeo {
    bar: Rect,
    strip: Rect,
    login: Rect,
    marks: [Pos2; 2],
    text: Rect,
    tabs: Rect,
}

fn block_geo(ui: &Ui, area: Rect, st: &ChromeState<'_>) -> BlockGeo {
    let top = area.top() + ((area.height() - t::BAR_H - t::STRIP_H) / 2.0).clamp(0.0, t::PAD);
    let bar = Rect::from_min_size(Pos2::new(area.center().x - t::BLOCK_W / 2.0, top), Vec2::new(t::BLOCK_W, t::BAR_H));
    let strip = Rect::from_min_size(bar.left_bottom(), Vec2::new(t::BLOCK_W, t::STRIP_H));
    let login = Rect::from_min_size(Pos2::new(bar.left() + 16.0, bar.center().y - 13.0), login_size(ui, st));
    let marks: [Pos2; 2] = mark_centres(bar, 20.0);
    let text = Rect::from_min_max(Pos2::new(login.right() + 12.0, bar.top()), Pos2::new(marks[0].x - t::BTN_D / 2.0 - 16.0, bar.bottom()));
    let tabs = Rect::from_min_max(strip.min + Vec2::new(8.0, 6.0), strip.max - Vec2::new(8.0, 8.0));
    BlockGeo { bar, strip, login, marks, text, tabs }
}

/// Where the page row's parts go in `area`: log in · tabs · ‹ · address · N blocked · − □ ×.
struct RowGeo {
    row: Rect,
    login: Rect,
    marks: [Pos2; 3],
    blocked: Option<Rect>,
    pill: Rect,
    back: Rect,
    tabs: Rect,
}

fn row_geo(ui: &Ui, area: Rect, st: &ChromeState<'_>) -> RowGeo {
    let row = Rect::from_min_size(area.min, Vec2::new(area.width(), t::ROW_H));
    let cy = row.center().y;
    let login = Rect::from_min_size(Pos2::new(row.left() + 10.0, cy - 13.0), login_size(ui, st));
    let marks: [Pos2; 3] = mark_centres(row, 18.0);
    let buttons_left = marks[0].x - t::BTN_D / 2.0;
    let blocked = st.blocked.as_ref().map(|label| {
        let w = ui.painter().layout_no_wrap(label.clone(), t::regular(12.0), st.palette.dim).size().x + 16.0;
        Rect::from_min_size(Pos2::new(buttons_left - 16.0 - w, cy - 13.0), Vec2::new(w, 26.0))
    });
    let pill_right = blocked.map_or(buttons_left - 22.0, |b| b.left() - 8.0);
    let pill = Rect::from_min_size(Pos2::new(pill_right - t::PILL_W, cy - 15.0), Vec2::new(t::PILL_W, 30.0));
    let back = Rect::from_center_size(Pos2::new(pill.left() - 20.0, cy), Vec2::splat(28.0));
    let tabs_left = login.right() + 8.0;
    let tabs = Rect::from_min_max(Pos2::new(tabs_left, cy - 14.0), Pos2::new((back.left() - 10.0).max(tabs_left), cy + 14.0));
    RowGeo { row, login, marks, blocked, pill, back, tabs }
}

fn block(ui: &mut Ui, area: Rect, st: &ChromeState<'_>, input: &mut String, out: &mut Vec<Action>) {
    let pal = &st.palette;
    let g = block_geo(ui, area, st);
    shadow(ui, g.bar.union(g.strip), t::RADIUS, 1.0);

    // Bar first, so everything on it paints over it and wins clicks over its drag area.
    let resp = ui.interact(g.bar, Id::unique("search-bar"), Sense::click_and_drag());
    if resp.drag_started() {
        out.push(Action::StartDrag);
    }
    ui.painter().rect_filled(g.bar, BAR_CORNERS, rgb(t::BAR_FILL));
    ui.painter().line_segment([g.bar.left_bottom(), g.bar.right_bottom()], Stroke::new(1.0, pal.line));

    login_button(ui, g.login, st, out);
    if text_input(ui, g.text, input, st.focus_input, 16.0, pal, out) {
        ui.painter().rect_stroke(g.bar, BAR_CORNERS, Stroke::new(1.5, pal.glyph), StrokeKind::Inside);
    }
    window_buttons(ui, vec![(Action::Minimize, g.marks[0], 1.0), (Action::Close, g.marks[1], 1.0)], st, out);
    tab_strip(ui, g.strip, g.tabs, st, out);
}

/// One row with a page open: log in · tabs · address · − □ ×.
fn page_row(ui: &mut Ui, area: Rect, st: &ChromeState<'_>, input: &mut String, out: &mut Vec<Action>) {
    let pal = &st.palette;
    let g = row_geo(ui, area, st);
    let bg = ui.interact(g.row, Id::unique("page-row"), Sense::click_and_drag());
    if bg.drag_started() {
        out.push(Action::StartDrag);
    }
    if bg.double_clicked() {
        out.push(Action::ToggleMaximize);
    }
    let p = ui.painter();
    p.rect_filled(area, 0, pal.row); // also the page backdrop while it loads
    p.line_segment([g.row.left_bottom(), g.row.right_bottom()], Stroke::new(1.0, pal.line));

    login_button(ui, g.login, st, out);
    if let (Some(r), Some(label)) = (g.blocked, &st.blocked) {
        blocked_label(ui, label, r, pal, out);
    }
    match st.find {
        Some(found) => find_box(ui, g.pill, st, found, input, out),
        None => address_pill(ui, g.pill, st, input, out),
    }
    let marks = vec![(Action::Minimize, g.marks[0], 1.0), (Action::ToggleMaximize, g.marks[1], 1.0), (Action::Close, g.marks[2], 1.0)];
    window_buttons(ui, marks, st, out);
    back_button(ui, g.back, st.can_go_back, pal, out);
    tabs_row(ui, g.tabs, g.row, st, out);
    loading_line(ui, g.row, st, 1.0);
}

/// Between the block (`st.page` 0) and the page row (1), while the window grows or shrinks.
/// Growing: the tab strip rises to become the row, the search bar slips down under it and is
/// gone fast, then the row's own parts (address, back, □) fade in. Shrinking plays it backwards.
fn morph(ui: &mut Ui, area: Rect, st: &ChromeState<'_>, input: &mut String, out: &mut Vec<Action>) {
    let (p, pal) = (st.page, &st.palette);
    let (b, r) = (block_geo(ui, area, st), row_geo(ui, area, st));
    let mix = |from: Rect, to: Rect| Rect::from_min_max(from.min.lerp(to.min, p), from.max.lerp(to.max, p));
    let gone = (p / if st.growing { 0.4 } else { 0.7 }).min(1.0); // 0 = bar in place, 1 = under the tabs
    let bar_alpha = 1.0 - gone * gone * (3.0 - 2.0 * gone); // smoothstep: no sudden start or stop
    let row_alpha = ((p - 0.5) / 0.5).clamp(0.0, 1.0);
    let radius = (t::RADIUS as f32 * (1.0 - p)).round() as u8;
    let painter = ui.painter().clone();

    let shape = mix(b.bar.union(b.strip), area);
    shadow(ui, shape, radius, 1.0 - p);
    painter.rect_filled(shape, radius, pal.row);

    // The search bar slides into the tab strip's place, behind it, as it fades; the strip
    // rises to become the row and covers it.
    let band = mix(b.strip, r.row);
    let bar = Rect::from_min_max(b.bar.min.lerp(band.min, gone), b.bar.max.lerp(band.max, gone));
    painter.rect_filled(bar, BAR_CORNERS, rgb(t::BAR_FILL).gamma_multiply(bar_alpha));
    if bar_alpha > 0.0 {
        // The real text box, faded, so nothing jumps when the block takes over. Text and
        // outline come in later than the bar itself.
        let text = b.text.translate(Vec2::new(0.0, bar.center().y - b.bar.center().y));
        text_input(ui, text, input, st.focus_input, 16.0, &pal.faded(bar_alpha.powi(2)), out);
    }
    if st.focus_input {
        painter.rect_stroke(bar, BAR_CORNERS, Stroke::new(1.5, pal.glyph.gamma_multiply(bar_alpha.powi(3))), StrokeKind::Inside);
    }
    painter.rect_filled(band, CornerRadius { nw: 0, ne: 0, sw: radius, se: radius }, pal.row);
    painter.line_segment([band.left_top(), band.right_top()], Stroke::new(1.0, pal.line.gamma_multiply(1.0 - p)));
    painter.line_segment([band.left_bottom(), band.right_bottom()], Stroke::new(1.0, pal.line.gamma_multiply(p)));
    painter.rect_stroke(shape, radius, Stroke::new(1.0, pal.line.gamma_multiply(1.0 - p)), StrokeKind::Inside);

    login_button(ui, mix(b.login, r.login), st, out);
    let marks = vec![
        (Action::Minimize, b.marks[0].lerp(r.marks[0], p), 1.0),
        (Action::ToggleMaximize, b.marks[1].lerp(r.marks[1], p), row_alpha),
        (Action::Close, b.marks[1].lerp(r.marks[2], p), 1.0),
    ];
    window_buttons(ui, marks, st, out);

    let faded = ChromeState { palette: pal.faded(row_alpha), focus_input: false, ..st.clone() };
    ui.data_mut(|d| d.insert_temp(Id::unique("address-editing"), false)); // the search bar has the text box
    if let (Some(rect), Some(label)) = (r.blocked, &st.blocked) {
        blocked_label(ui, label, rect, &faded.palette, out);
    }
    address_pill(ui, r.pill, &faded, &mut String::new(), out);
    back_button(ui, r.back, st.can_go_back, &faded.palette, out);
    tabs_row(ui, mix(b.tabs, r.tabs), band, st, out);
    loading_line(ui, band, st, row_alpha);
}

/// One soft shadow under the block.
fn shadow(ui: &Ui, r: Rect, radius: u8, alpha: f32) {
    let color = Color32::from_black_alpha((90.0 * alpha).round() as u8);
    ui.painter().add(Shadow { offset: [0, 10], blur: 30, spread: 0, color }.as_shape(r, radius));
}

/// A thin line along the bottom of the row while the page loads; it fills and fades when done.
fn loading_line(ui: &Ui, row: Rect, st: &ChromeState<'_>, alpha: f32) {
    if let Some((done, a)) = st.loading {
        let line = Rect::from_min_size(row.left_bottom() - Vec2::new(0.0, 2.0), Vec2::new(row.width() * done, 2.0));
        ui.painter().rect_filled(line, 0, st.palette.text.gamma_multiply(a * alpha));
    }
}

/// Quiet text with how many ads and trackers were blocked; click to turn blocking off for
/// the site (or on again).
fn blocked_label(ui: &mut Ui, label: &str, r: Rect, pal: &t::Palette, out: &mut Vec<Action>) {
    let resp = ui
        .interact(r, Id::unique("blocked"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Ads and trackers blocked on this page. Click to turn blocking off or on for this site.");
    if resp.hovered() {
        ui.painter().rect_filled(r, 8, pal.hover);
    }
    let color = if resp.hovered() { pal.text } else { pal.dim };
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, t::regular(12.0), color);
    if resp.clicked() {
        out.push(Action::ToggleBlocking);
    }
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

/// Centres of `N` window-button marks, right-aligned `margin` in from `bar`'s right edge.
fn mark_centres<const N: usize>(bar: Rect, margin: f32) -> [Pos2; N] {
    let w = N as f32 * t::BTN_D + (N as f32 - 1.0) * t::BTN_GAP;
    let left = bar.right() - margin - w + t::BTN_D / 2.0;
    std::array::from_fn(|i| Pos2::new(left + i as f32 * (t::BTN_D + t::BTN_GAP), bar.center().y))
}

fn login_size(ui: &Ui, st: &ChromeState<'_>) -> Vec2 {
    if st.avatar.is_some() {
        return Vec2::splat(26.0);
    }
    let galley = ui.painter().layout_no_wrap("Log in".into(), t::semibold(12.5), st.palette.row);
    Vec2::new(galley.size().x + 24.0, 26.0)
}

/// Your round Google picture, or a small white "Log in" pill before you sign in.
fn login_button(ui: &mut Ui, r: Rect, st: &ChromeState<'_>, out: &mut Vec<Action>) {
    let pal = &st.palette;
    let resp = ui.interact(r, Id::unique("login"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let resp = if let Some(pic) = st.avatar {
        egui::Image::new((pic, r.size())).corner_radius(13).paint_at(ui, r);
        resp.on_hover_text("Google account")
    } else {
        let fill = if resp.hovered() { pal.text.gamma_multiply(0.85) } else { pal.text };
        ui.painter().rect_filled(r, 13, fill);
        ui.painter().text(r.center(), Align2::CENTER_CENTER, "Log in", t::semibold(12.5), pal.row);
        resp
    };
    if resp.clicked() {
        out.push(Action::Login);
    }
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
    ui.visuals_mut().selection.stroke.color = pal.text;
    let resp = ui.put(r, edit);
    // Select it all, so typing replaces the old address. egui drops a selection made before the
    // box has the keyboard, so this waits until it does.
    let select = Id::unique("address-select-all");
    if focus {
        resp.request_focus();
        ui.data_mut(|d| d.insert_temp(select, true));
    }
    if ui.data(|d| d.get_temp(select)).unwrap_or(false) && ui.memory(|m| m.owns_ime_events(resp.id)) {
        use egui::text::{CCursor, CCursorRange};
        let mut edit = egui::text_edit::TextEditState::load(ui.ctx(), resp.id).unwrap_or_default();
        edit.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(input.chars().count()))));
        edit.store(ui.ctx(), resp.id);
        ui.data_mut(|d| d.insert_temp(select, false));
        ui.ctx().request_repaint();
    }
    if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
        out.push(Action::Go(input.clone()));
    }
    resp.has_focus()
}

/// Find in page, in the address pill's place: the text, "3/12", and × to close. Enter goes to
/// the next match, Shift+Enter to the one before, Esc closes.
fn find_box(ui: &mut Ui, r: Rect, st: &ChromeState<'_>, (at, of): (i32, i32), input: &mut String, out: &mut Vec<Action>) {
    let pal = &st.palette;
    ui.data_mut(|d| d.insert_temp(Id::unique("address-editing"), false));
    ui.painter().rect_filled(r, 10, pal.pill);

    let close = Rect::from_center_size(Pos2::new(r.right() - 17.0, r.center().y), Vec2::splat(24.0));
    let x = ui.interact(close, Id::unique("find-close"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let (c, ink) = (close.center(), Stroke::new(1.2, if x.hovered() { pal.text } else { pal.dim }));
    ui.painter().line_segment([c + Vec2::new(-3.5, -3.5), c + Vec2::new(3.5, 3.5)], ink);
    ui.painter().line_segment([c + Vec2::new(3.5, -3.5), c + Vec2::new(-3.5, 3.5)], ink);

    let mut text_right = close.left() - 4.0;
    if !input.is_empty() {
        let count = ui.painter().text(Pos2::new(text_right, r.center().y), Align2::RIGHT_CENTER, format!("{at}/{of}"), t::regular(12.0), pal.dim);
        text_right = count.left() - 8.0;
    }
    ui.visuals_mut().text_cursor.stroke.color = pal.text;
    ui.visuals_mut().selection.bg_fill = pal.text.gamma_multiply(0.25);
    ui.visuals_mut().selection.stroke.color = pal.text;
    let text_r = Rect::from_min_max(r.min + Vec2::new(14.0, 0.0), Pos2::new(text_right, r.bottom()));
    let edit = TextEdit::singleline(input)
        .id(Id::unique("find-input"))
        .frame(egui::Frame::NONE)
        .font(t::regular(13.5))
        .text_color(pal.text)
        .hint_text(egui::RichText::new("Find in page").color(pal.dim))
        .align(Align2::LEFT_CENTER)
        .desired_width(text_r.width());
    let resp = ui.put(text_r, edit);
    if resp.changed() {
        out.push(Action::FindText(input.clone()));
    }
    let (enter, shift, esc) = ui.input(|i| (i.key_pressed(Key::Enter), i.modifiers.shift, i.key_pressed(Key::Escape)));
    if resp.lost_focus() && enter {
        out.push(Action::FindNext(!shift));
        resp.request_focus();
    } else if x.clicked() || esc {
        out.push(Action::FindClose);
    }
    if st.focus_input {
        resp.request_focus();
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(r, 10, Stroke::new(1.5, pal.glyph), StrokeKind::Inside);
    }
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

/// Plain Windows-style marks: no circles, no hover highlight. Each comes with how visible it is.
fn window_buttons(ui: &mut Ui, marks: Vec<(Action, Pos2, f32)>, st: &ChromeState<'_>, out: &mut Vec<Action>) {
    let pal = &st.palette;
    let color = if st.window_focused { pal.glyph } else { pal.dim };
    let r = t::BTN_D / 2.0;
    for (i, (action, c, alpha)) in marks.into_iter().enumerate() {
        if alpha <= 0.0 {
            continue;
        }
        let s = Stroke::new(1.0, color.gamma_multiply(alpha));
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

fn tab_strip(ui: &mut Ui, strip: Rect, inner: Rect, st: &ChromeState<'_>, out: &mut Vec<Action>) {
    let pal = &st.palette;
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
    tabs_row(ui, inner, strip, st, out);
}

/// The tabs and "+" inside `inner`. The mouse wheel over `wheel_area` scrolls them.
fn tabs_row(ui: &mut Ui, inner: Rect, wheel_area: Rect, st: &ChromeState<'_>, out: &mut Vec<Action>) {
    let (tabs, pal) = (st.tabs, &st.palette);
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

        // The site's own icon, or a letter tile until it has one.
        let tile = Rect::from_min_size(Pos2::new(r.left() + 10.0, r.center().y - 8.0), Vec2::splat(16.0));
        if let Some(&(icon, lum)) = st.icons.get(&tab.id) {
            // An icon that blends into the row (white on a light page) sits on a plate of the row's ink.
            if t::contrast(lum, t::luminance(pal.row)) < t::ICON_PLATE_BELOW {
                p.rect_filled(tile.expand(2.0), 5, pal.text);
            }
            p.image(icon, tile, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        } else {
            let (fill, ink) = if active { (pal.tile_active, pal.text) } else { (pal.tile, pal.dim) };
            p.rect_filled(tile, 4, fill);
            let letter: String = tab.title.chars().next().unwrap_or('F').to_uppercase().collect();
            p.text(tile.center(), Align2::CENTER_CENTER, letter, t::semibold(9.5), ink);
        }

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
        if i.consume_key(Modifiers::COMMAND, Key::F) {
            out.push(Action::Find);
        }
        // Before Ctrl+T, which would match with Shift held too.
        if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::T) {
            out.push(Action::ReopenTab);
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
