//! Draws Aero's chrome. With no page open: the floating block (search bar with the window
//! buttons at its right end, tab strip attached under it). With a page open: one 40px row
//! (log in, tabs, address, window buttons) above the page. While the window grows or shrinks,
//! one turns into the other (`morph`). Returns what the user did.

use crate::theme as t;
use aero_core::address::{display_parts, keep_end};
use aero_core::extensions::Extension;
use aero_core::logins::Login;
use aero_core::settings::{Appearance, Settings, MAX_DIM, SEARCH, SIDE_W};
use aero_core::sites::Sites;
use aero_core::tabs::{TabId, TabStrip};
use std::collections::HashMap;
use eframe::egui::{
    self, text::LayoutJob, Align2, Color32, CornerRadius, CursorIcon, Id, Key, Pos2, Rect, Sense,
    Shadow, Stroke, StrokeKind, TextEdit, TextFormat, Ui, Vec2,
};

thread_local! {
    /// Which of Aero's windows is being drawn. egui keeps one memory for all of them.
    pub static WINDOW: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// An id for this part of this window.
pub fn uid(part: impl std::hash::Hash + std::fmt::Debug) -> Id {
    Id::unique((WINDOW.get(), part))
}

#[derive(Debug, PartialEq)]
pub enum Action {
    Minimize,
    ToggleMaximize,
    Close,
    /// Open Aero's settings, or close them.
    Settings,
    /// Open the list of extensions, or close it.
    Extensions,
    /// Open the saved passwords, or close them.
    Passwords,
    /// Open an extension's panel beside the page, or close it.
    Side,
    StartDrag,
    ActivateTab(TabId),
    /// The tab was dragged out of the row: it gets a window of its own.
    TearTab(TabId),
    /// The tab was dragged along the row, to this place.
    MoveTab(TabId, usize),
    /// The only tab is being dragged, and the window with it.
    DragLastTab,
    NewWindow,
    CloseTab(TabId),
    NewTab,
    /// Enter pressed in the search bar or address pill, with what was typed.
    Go(String),
    Login,
    FocusAddress,
    AddressMenu,
    Chat,
    Bookmark,
    Bookmarks,
    History,
    Print,
    TabMenu(TabId),
    PageFocus,
    Fullscreen,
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
    /// The download ring was clicked.
    Downloads,
    /// Turn the ad blocker off for this site, or back on.
    ToggleBlocking,
}

/// What the download ring shows.
#[derive(Clone, Copy)]
pub enum Ring {
    /// How much has arrived, 0–1.
    Part(f32),
    /// Downloading, but the site didn't say how big the file is.
    Busy,
    Done,
    Failed,
}

#[derive(Clone)]
pub struct ChromeState<'a> {
    pub tabs: &'a TabStrip,
    /// Visited sites, to finish their names while typing.
    pub badges: HashMap<TabId, String>,
    pub sites: &'a Sites,
    /// The search engine's name, for the empty search bar.
    pub search: &'a str,
    /// Your own picture behind the block.
    pub banner: Option<Banner>,
    pub download: Option<Ring>,
    /// The page's connection: `Some(true)` = https with a good certificate, `Some(false)` = others
    /// can read or change it, `None` = nothing to say (no page, or one on this PC).
    pub secure: Option<bool>,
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
    /// The same for the row's right end: an open side panel's colour, or `palette` again.
    pub side_palette: t::Palette,
    /// The ad blocker's label for this page ("12 blocked", "Blocking off"), if any.
    pub blocked: Option<String>,
    /// The loading line under the row: how far along (0–1) and how visible (0–1).
    pub loading: Option<(f32, f32)>,
    /// Your Google picture, once signed in; it takes the "Log in" button's place.
    pub avatar: Option<egui::TextureId>,
    /// Each tab's site icon, where there is one; the others get a letter tile.
    /// With how light each icon is (0–1).
    pub icons: HashMap<TabId, (egui::TextureId, f32)>,
    /// An extension with a side panel: its name and picture, and whether the panel is open here.
    pub side: Option<(&'a str, Option<egui::TextureId>, bool)>,
}

/// Your own picture behind the block, and how to show it (see [`Settings`]).
#[derive(Clone, Copy)]
pub struct Banner {
    pub texture: egui::TextureId,
    pub size: Vec2,
    pub dim: f32,
    pub at: f32,
}

/// The part of a picture (as 0–1 texture coordinates) that fills `area` without stretching it.
fn cover(picture: Vec2, area: Vec2, at: f32) -> Rect {
    let k = (picture.x / picture.y) / (area.x / area.y);
    let size = if k > 1.0 { Vec2::new(1.0 / k, 1.0) } else { Vec2::new(1.0, k) };
    Rect::from_min_size(((Vec2::splat(1.0) - size) * at).to_pos2(), size)
}

/// Paints your picture, if there is one.
fn banner(ui: &Ui, r: Rect, radius: u8, alpha: f32, st: &ChromeState<'_>) {
    let Some(b) = st.banner else { return };
    let uv = cover(b.size, r.size(), b.at);
    ui.painter().add(egui::epaint::RectShape::filled(r, radius, Color32::WHITE.gamma_multiply(alpha)).with_texture(b.texture, uv));
    ui.painter().rect_filled(r, radius, Color32::BLACK.gamma_multiply(b.dim * alpha));
}

/// Lays out and paints everything inside `area` (the window's content rect).
/// `input` is the text being typed in the search bar or address pill.
pub fn show(ui: &mut Ui, area: Rect, st: &ChromeState<'_>, input: &mut String, out: &mut Vec<Action>) {
    if st.page >= 1.0 {
        page_row(ui, area, st, input, out);
    } else {
        // Over a picture everything is white and see-through, until the row has taken over.
        let palette = if st.banner.is_some() { t::Palette::over_picture().toward(st.palette, st.page) } else { st.palette };
        let st = &ChromeState { palette, ..st.clone() };
        if st.page <= 0.0 {
            block(ui, area, st, input, out);
        } else {
            morph(ui, area, st, input, out);
        }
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
    settings: Pos2,
    extensions: Pos2,
    passwords: Pos2,
    text: Rect,
    tabs: Rect,
}

fn block_geo(ui: &Ui, area: Rect, st: &ChromeState<'_>) -> BlockGeo {
    let top = area.top() + ((area.height() - t::BAR_H - t::STRIP_H) / 2.0).clamp(0.0, t::PAD);
    let bar = Rect::from_min_size(Pos2::new(area.center().x - t::BLOCK_W / 2.0, top), Vec2::new(t::BLOCK_W, t::BAR_H));
    let strip = Rect::from_min_size(bar.left_bottom(), Vec2::new(t::BLOCK_W, t::STRIP_H));
    let login = Rect::from_min_size(Pos2::new(bar.left() + 16.0, bar.center().y - 13.0), login_size(ui, st));
    let marks: [Pos2; 2] = mark_centres(bar, 20.0);
    let settings = marks[0] - Vec2::new(t::BTN_D + t::BTN_GAP, 0.0);
    let extensions = settings - Vec2::new(t::BTN_D + t::BTN_GAP, 0.0);
    let passwords = extensions - Vec2::new(t::BTN_D + t::BTN_GAP, 0.0);
    let text = Rect::from_min_max(Pos2::new(login.right() + 12.0, bar.top()), Pos2::new(passwords.x - 20.0, bar.bottom()));
    let tabs = Rect::from_min_max(strip.min + Vec2::new(8.0, 6.0), strip.max - Vec2::new(8.0, 8.0));
    BlockGeo { bar, strip, login, marks, settings, extensions, passwords, text, tabs }
}

/// How wide the address pill is in `room`, the space between the log in button and the window
/// buttons, and whether the "N blocked" label (this wide) still fits. In a narrow window the
/// pill shrinks first, then the label goes, so one tab, its +, back and reload always fit.
fn fit_row(room: f32, label: Option<f32>) -> (f32, Option<f32>) {
    const TABS_AND_BACK: f32 = t::MIN_TAB_W + 34.0 + 44.0 + 30.0;
    let left = |label_w: f32| room - label_w - TABS_AND_BACK;
    let label = label.filter(|w| left(*w) >= 170.0);
    (left(label.unwrap_or(0.0)).clamp(90.0, t::PILL_W), label)
}

/// Where the page row's parts go in `area`: log in · tabs · ‹ ⟳ · address · download · N blocked · passwords · extensions · settings · − □ ×.
struct RowGeo {
    row: Rect,
    login: Rect,
    marks: [Pos2; 3],
    settings: Pos2,
    extensions: Pos2,
    passwords: Pos2,
    side: Option<Rect>,
    blocked: Option<Rect>,
    ring: Option<Rect>,
    pill: Rect,
    back: Rect,
    reload: Rect,
    tabs: Rect,
}

fn row_geo(ui: &Ui, area: Rect, st: &ChromeState<'_>) -> RowGeo {
    let row = Rect::from_min_size(area.min, Vec2::new(area.width(), t::ROW_H));
    let cy = row.center().y;
    let login = Rect::from_min_size(Pos2::new(row.left() + 10.0, cy - 13.0), login_size(ui, st));
    let marks: [Pos2; 3] = mark_centres(row, 18.0);
    let settings = marks[0] - Vec2::new(t::BTN_D + t::BTN_GAP, 0.0);
    let extensions = settings - Vec2::new(t::BTN_D + t::BTN_GAP, 0.0);
    let passwords = extensions - Vec2::new(t::BTN_D + t::BTN_GAP, 0.0);
    let side = st.side.map(|_| Rect::from_center_size(passwords - Vec2::new(t::BTN_D + t::BTN_GAP, 0.0), Vec2::splat(28.0)));
    let buttons_left = side.map_or(passwords.x - 8.0, |s| s.left() + 4.0);
    let ring_w = if st.download.is_some() { 34.0 } else { 0.0 };
    let room = buttons_left - 22.0 - ring_w - (login.right() + 8.0);
    let label_w = st.blocked.as_ref().map(|label| ui.painter().layout_no_wrap(label.clone(), t::regular(12.0), st.palette.dim).size().x + 16.0);
    let (pill_w, label_w) = fit_row(room, label_w);
    let blocked = label_w.map(|w| Rect::from_min_size(Pos2::new(buttons_left - 16.0 - w, cy - 13.0), Vec2::new(w, 26.0)));
    let mut pill_right = blocked.map_or(buttons_left - 22.0, |b| b.left() - 8.0);
    let ring = st.download.map(|_| Rect::from_center_size(Pos2::new(pill_right - 11.0, cy), Vec2::splat(28.0)));
    pill_right -= ring_w;
    let pill = Rect::from_min_size(Pos2::new(pill_right - pill_w, cy - 15.0), Vec2::new(pill_w, 30.0));
    let reload = Rect::from_center_size(Pos2::new(pill.left() - 20.0, cy), Vec2::splat(28.0));
    let back = reload.translate(Vec2::new(-30.0, 0.0));
    let tabs_left = login.right() + 8.0;
    // However many tabs there are, some empty row stays to drag the window by (not in a tiny window).
    let spare = (back.left() - tabs_left - 2.0 * t::MIN_TAB_W - 44.0).clamp(0.0, 48.0);
    let tabs = Rect::from_min_max(Pos2::new(tabs_left, cy - 14.0), Pos2::new((back.left() - 10.0 - spare).max(tabs_left), cy + 14.0));
    RowGeo { row, login, marks, settings, extensions, passwords, side, blocked, ring, pill, back, reload, tabs }
}

fn block(ui: &mut Ui, area: Rect, st: &ChromeState<'_>, input: &mut String, out: &mut Vec<Action>) {
    let pal = &st.palette;
    let g = block_geo(ui, area, st);
    shadow(ui, g.bar.union(g.strip), t::RADIUS, 1.0);

    // Bar first, so everything on it paints over it and wins clicks over its drag area.
    let resp = ui.interact(g.bar, uid("search-bar"), Sense::click_and_drag());
    if resp.drag_started() {
        out.push(Action::StartDrag);
    }
    if st.banner.is_none() {
        ui.painter().rect_filled(g.bar, BAR_CORNERS, pal.pill);
    }
    banner(ui, g.bar.union(g.strip), t::RADIUS, 1.0, st);
    ui.painter().line_segment([g.bar.left_bottom(), g.bar.right_bottom()], Stroke::new(1.0, pal.line));

    login_button(ui, g.login, st, out);
    if text_input(ui, g.text, input, st.focus_input, 16.0, pal, st.sites, st.search, out) {
        ui.painter().rect_stroke(g.bar, BAR_CORNERS, Stroke::new(1.5, pal.glyph), StrokeKind::Inside);
    }
    passwords_button(ui, g.passwords, pal, out);
    extensions_button(ui, g.extensions, pal, out);
    settings_button(ui, g.settings, pal, out);
    window_buttons(ui, vec![(Action::Minimize, g.marks[0], 1.0), (Action::Close, g.marks[1], 1.0)], st, out);
    tab_strip(ui, g.strip, g.tabs, st, out);
}

/// One row with a page open: log in · tabs · address · − □ ×.
fn page_row(ui: &mut Ui, area: Rect, st: &ChromeState<'_>, input: &mut String, out: &mut Vec<Action>) {
    let pal = &st.palette;
    let g = row_geo(ui, area, st);
    let bg = ui.interact(g.row, uid("page-row"), Sense::click_and_drag());
    if bg.drag_started() {
        out.push(Action::StartDrag);
    }
    if bg.double_clicked() {
        out.push(Action::ToggleMaximize);
    }
    let p = ui.painter();
    p.rect_filled(area, 0, pal.row); // also the page backdrop while it loads
    p.line_segment([g.row.left_bottom(), g.row.right_bottom()], Stroke::new(1.0, pal.line));
    side_glow(p, g.row, g.pill, st);
    let right = &st.side_palette; // for everything right of the address

    login_button(ui, g.login, st, out);
    if let (Some(r), Some(label)) = (g.blocked, &st.blocked) {
        blocked_label(ui, label, r, right, out);
    }
    if let (Some(r), Some(ring)) = (g.ring, st.download) {
        download_ring(ui, r, ring, right, out);
    }
    match st.find {
        Some(found) => find_box(ui, g.pill, st, found, input, out),
        None => address_pill(ui, g.pill, st, input, out),
    }
    let marks = vec![(Action::Minimize, g.marks[0], 1.0), (Action::ToggleMaximize, g.marks[1], 1.0), (Action::Close, g.marks[2], 1.0)];
    window_buttons(ui, marks, st, out);
    back_button(ui, g.back, st.can_go_back, pal, out);
    reload_button(ui, g.reload, pal, out);
    if let (Some(r), Some((name, icon, open))) = (g.side, st.side) {
        side_button(ui, r, name, icon, open, right, out);
    }
    passwords_button(ui, g.passwords, right, out);
    extensions_button(ui, g.extensions, right, out);
    settings_button(ui, g.settings, right, out);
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
    banner(ui, shape, radius, bar_alpha, st);
    // With a picture, the bar and strip are see-through at first, like in the block.
    let solid = if st.banner.is_some() { gone } else { 1.0 };

    // The search bar slides into the tab strip's place, behind it, as it fades; the strip
    // rises to become the row and covers it.
    let band = mix(b.strip, r.row);
    let bar = Rect::from_min_max(b.bar.min.lerp(band.min, gone), b.bar.max.lerp(band.max, gone));
    painter.rect_filled(bar, BAR_CORNERS, st.palette.pill.gamma_multiply(bar_alpha * solid));
    if bar_alpha > 0.0 {
        // The real text box, faded, so nothing jumps when the block takes over. Text and
        // outline come in later than the bar itself.
        let text = b.text.translate(Vec2::new(0.0, bar.center().y - b.bar.center().y));
        let faded = pal.faded(bar_alpha.powi(2));
        text_input(ui, text, input, st.focus_input, 16.0, &faded, st.sites, st.search, out);
    }
    if st.focus_input {
        painter.rect_stroke(bar, BAR_CORNERS, Stroke::new(1.5, pal.glyph.gamma_multiply(bar_alpha.powi(3))), StrokeKind::Inside);
    }
    painter.rect_filled(band, CornerRadius { nw: 0, ne: 0, sw: radius, se: radius }, pal.row.gamma_multiply(solid));
    painter.line_segment([band.left_top(), band.right_top()], Stroke::new(1.0, pal.line.gamma_multiply(1.0 - p)));
    painter.line_segment([band.left_bottom(), band.right_bottom()], Stroke::new(1.0, pal.line.gamma_multiply(p)));
    painter.rect_stroke(shape, radius, Stroke::new(1.0, pal.line.gamma_multiply(1.0 - p)), StrokeKind::Inside);
    side_glow(&painter, band, r.pill, st);
    let right = &st.side_palette;

    login_button(ui, mix(b.login, r.login), st, out);
    let marks = vec![
        (Action::Minimize, b.marks[0].lerp(r.marks[0], p), 1.0),
        (Action::ToggleMaximize, b.marks[1].lerp(r.marks[1], p), row_alpha),
        (Action::Close, b.marks[1].lerp(r.marks[2], p), 1.0),
    ];
    window_buttons(ui, marks, st, out);

    passwords_button(ui, b.passwords.lerp(r.passwords, p), right, out);
    extensions_button(ui, b.extensions.lerp(r.extensions, p), right, out);
    settings_button(ui, b.settings.lerp(r.settings, p), right, out);

    let faded = ChromeState { palette: pal.faded(row_alpha), focus_input: false, ..st.clone() };
    ui.data_mut(|d| d.insert_temp(uid("address-editing"), false)); // the search bar has the text box
    if let (Some(rect), Some(label)) = (r.blocked, &st.blocked) {
        blocked_label(ui, label, rect, &right.faded(row_alpha), out);
    }
    address_pill(ui, r.pill, &faded, &mut String::new(), out);
    back_button(ui, r.back, st.can_go_back, &faded.palette, out);
    reload_button(ui, r.reload, &faded.palette, out);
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
        .interact(r, uid("blocked"), Sense::click())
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
/// A ring that fills while files download, around an arrow; "!" if one failed. Click to see the file.
fn download_ring(ui: &mut Ui, r: Rect, ring: Ring, pal: &t::Palette, out: &mut Vec<Action>) {
    let resp = ui.interact(r, uid("download-ring"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().rect_filled(r, 8, pal.hover);
    }
    if resp.clicked() {
        out.push(Action::Downloads);
    }
    let (p, c, radius) = (ui.painter(), r.center(), 10.0);
    p.circle_stroke(c, radius, Stroke::new(1.5, pal.line));
    let (from, part) = match ring {
        Ring::Part(part) => (0.0, part.clamp(0.0, 1.0)),
        Ring::Busy => {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
            ((ui.input(|i| i.time) % 1.4 / 1.4) as f32, 0.25)
        }
        Ring::Done | Ring::Failed => (0.0, 1.0),
    };
    let arc = (0..=40).map(|i| c + radius * Vec2::angled((from + part * i as f32 / 40.0 - 0.25) * std::f32::consts::TAU)).collect();
    p.add(egui::Shape::line(arc, Stroke::new(1.5, pal.text)));
    if matches!(ring, Ring::Failed) {
        p.text(c, Align2::CENTER_CENTER, "!", t::semibold(13.0), pal.text);
        return;
    }
    let s = Stroke::new(1.5, pal.text);
    p.line_segment([c + Vec2::new(0.0, -4.5), c + Vec2::new(0.0, 4.0)], s);
    p.line_segment([c + Vec2::new(-3.2, 0.8), c + Vec2::new(0.0, 4.0)], s);
    p.line_segment([c + Vec2::new(3.2, 0.8), c + Vec2::new(0.0, 4.0)], s);
}

/// Two sliders, the mark for settings, in the same thin line as − and ×.
fn settings_button(ui: &mut Ui, c: Pos2, pal: &t::Palette, out: &mut Vec<Action>) {
    let resp = ui.interact(Rect::from_center_size(c, Vec2::splat(28.0)), uid("settings"), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Settings");
    let s = Stroke::new(1.2, if resp.hovered() { pal.text } else { pal.glyph });
    for (dy, knob) in [(-3.5, 2.5), (3.5, -2.5)] {
        let k = c + Vec2::new(knob, dy);
        ui.painter().line_segment([c + Vec2::new(-7.0, dy), k - Vec2::new(2.2, 0.0)], s);
        ui.painter().line_segment([k + Vec2::new(2.2, 0.0), c + Vec2::new(7.0, dy)], s);
        ui.painter().circle_stroke(k, 2.2, s);
    }
    if resp.clicked() {
        out.push(Action::Settings);
    }
}

/// Opens an extension's side panel: its own picture, lit while the panel is open.
fn side_button(ui: &mut Ui, r: Rect, name: &str, icon: Option<egui::TextureId>, open: bool, pal: &t::Palette, out: &mut Vec<Action>) {
    let resp = ui.interact(r, uid("side"), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(format!("{name} (Ctrl+E)"));
    if open || resp.hovered() {
        ui.painter().rect_filled(r, 8, pal.hover);
    }
    match icon {
        Some(icon) => {
            ui.painter().image(icon, r.shrink(5.0), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        }
        None => {
            ui.painter().text(r.center(), Align2::CENTER_CENTER, name.chars().next().unwrap_or('E'), t::semibold(13.0), pal.text);
        }
    }
    if resp.clicked() {
        out.push(Action::Side);
    }
    if resp.secondary_clicked() { out.push(Action::AddressMenu); }
}

/// A key, for the saved passwords, in the same thin line.
fn passwords_button(ui: &mut Ui, c: Pos2, pal: &t::Palette, out: &mut Vec<Action>) {
    let resp = ui.interact(Rect::from_center_size(c, Vec2::splat(28.0)), uid("passwords"), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Passwords");
    let s = Stroke::new(1.2, if resp.hovered() { pal.text } else { pal.glyph });
    ui.painter().circle_stroke(c - Vec2::new(4.0, 0.0), 3.4, s);
    ui.painter().line_segment([c - Vec2::new(0.6, 0.0), c + Vec2::new(7.5, 0.0)], s);
    for x in [4.0, 7.0] {
        ui.painter().line_segment([c + Vec2::new(x, 0.0), c + Vec2::new(x, 3.4)], s);
    }
    if resp.clicked() {
        out.push(Action::Passwords);
    }
}

/// A puzzle piece, the usual mark for extensions, in the same thin line.
fn extensions_button(ui: &mut Ui, c: Pos2, pal: &t::Palette, out: &mut Vec<Action>) {
    let resp = ui.interact(Rect::from_center_size(c, Vec2::splat(28.0)), uid("extensions"), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Extensions");
    let s = Stroke::new(1.2, if resp.hovered() { pal.text } else { pal.glyph });
    // A square with a round knob on its top and right sides.
    let knob = |middle: Vec2, from: f32| (0..=8).map(move |i| middle + Vec2::angled((from + i as f32 * 22.5).to_radians()) * 2.3);
    let mut line = vec![Vec2::new(-6.0, 6.0), Vec2::new(-6.0, -3.5)];
    line.extend(knob(Vec2::new(-1.25, -3.9), 180.0));
    line.push(Vec2::new(3.5, -3.5));
    line.extend(knob(Vec2::new(3.9, 1.25), 270.0));
    line.push(Vec2::new(3.5, 6.0));
    ui.painter().add(egui::Shape::closed_line(line.into_iter().map(|v| c + v).collect(), s));
    if resp.clicked() {
        out.push(Action::Extensions);
    }
}

/// What was clicked in [`settings_panel`].
pub enum Setting {
    Choose,
    Remove,
    Close,
}

const SETTINGS_W: f32 = 340.0;

fn settings_rect(toolbar: Rect, work_area: Option<Rect>, mut size: Vec2) -> Rect {
    const GAP: f32 = 8.0;
    let below = toolbar.bottom() + GAP;
    let Some(area) = work_area else {
        return Rect::from_min_size(Pos2::new(toolbar.right() - size.x, below), size);
    };
    size = size.min(area.size());
    let above = toolbar.top() - GAP - size.y;
    let y = if below + size.y > area.bottom() && above >= area.top() { above } else { below };
    let x = (toolbar.right() - size.x).clamp(area.left(), area.right() - size.x);
    let y = y.clamp(area.top(), area.bottom() - size.y);
    Rect::from_min_size(Pos2::new(x, y), size)
}

/// A small window of Aero's own under the block or the page row, filled by `add`.
/// Returns what `add` did, whether Esc was pressed, and whether the window has the keyboard.
fn panel<R>(ctx: &egui::Context, title: &str, toolbar: Rect, work_area: Option<Rect>, height: f32, keyboard: bool, mut add: impl FnMut(&mut Ui, &t::Palette) -> R) -> (R, bool, bool) {
    let size = Vec2::new(SETTINGS_W, height);
    let rect = settings_rect(toolbar, work_area, size);
    let builder = egui::ViewportBuilder::default()
        .with_title(title)
        .with_position(rect.min)
        .with_inner_size(rect.size())
        .with_decorations(false)
        .with_transparent(true)
        .with_has_shadow(false)
        .with_resizable(false)
        .with_taskbar(false)
        .with_active(keyboard)
        .with_always_on_top();
    ctx.show_viewport_immediate(egui::ViewportId::from_hash_of((WINDOW.get(), title)), builder, |ui, _| {
        let pal = t::Palette::for_theme(ctx.theme());
        ui.painter().rect(ui.max_rect().shrink(0.5), 12, pal.row, Stroke::new(1.0, pal.line), StrokeKind::Middle);
        let (esc, focused) = ui.input(|i| (i.key_pressed(Key::Escape), i.viewport().focused.unwrap_or(false)));

        let v = ui.visuals_mut();
        v.override_text_color = Some(pal.text);
        v.selection.bg_fill = pal.active;
        v.slider_trailing_fill = true;
        v.widgets.inactive.bg_fill = pal.tile_active;
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
            w.corner_radius = CornerRadius::same(8);
            w.weak_bg_fill = pal.tile;
            w.bg_stroke = Stroke::NONE;
            w.fg_stroke = Stroke::new(1.5, pal.text);
        }
        v.widgets.hovered.weak_bg_fill = pal.tile_active;

        let done = egui::ScrollArea::vertical().show(ui, |ui| {
            let inside = egui::Frame::NONE.inner_margin(18).show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                ui.spacing_mut().button_padding = Vec2::new(12.0, 6.0);
                ui.spacing_mut().slider_width = (ui.available_width() - 92.0).max(0.0);
                add(ui, &pal)
            });
            inside.inner
        });
        (done.inner, esc, focused)
    })
}

/// Aero's settings. Changes to `s` show at once.
/// `picture` is the least darkening yours needs, if you have one.
/// Returns what was clicked, and whether the panel has the keyboard.
pub fn settings_panel(ctx: &egui::Context, toolbar: Rect, work_area: Option<Rect>, s: &mut Settings, picture: Option<f32>) -> (Option<Setting>, bool) {
    let least = picture.unwrap_or(0.0);
    let picture = picture.is_some();
    let (click, esc, focused) = panel(ctx, "Aero settings", toolbar, work_area, 394.0, true, |ui, pal| {
        let mut click = None;
        let text = |s: &str| egui::RichText::new(s).font(t::regular(13.0));
        let section = |ui: &mut Ui, name: &str| {
            ui.add_space(4.0);
            ui.label(egui::RichText::new(name).font(t::semibold(13.5)));
        };
        let key = uid("settings-category");
        let mut category = ui.data(|d| d.get_temp::<usize>(key)).unwrap_or(0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Settings").font(t::semibold(20.0)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("×").on_hover_text("Close settings").clicked() {
                    click = Some(Setting::Close);
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["Appearance", "Browsing", "Privacy"].into_iter().enumerate() {
                if ui.selectable_label(category == i, text(name)).clicked() { category = i; }
            }
        });
        ui.data_mut(|d| d.insert_temp(key, category));
        ui.separator();
        match category {
            0 => {
                section(ui, "Theme");
                ui.horizontal_wrapped(|ui| {
                    for (mode, label) in Appearance::OPTIONS {
                        ui.selectable_value(&mut s.appearance, mode, text(label));
                    }
                });
                ui.checkbox(&mut s.page_colors, text("Tint toolbar with page colors"));
                ui.checkbox(&mut s.animations, text("Animate window and side panel"));
                section(ui, "Background picture");
                ui.horizontal_wrapped(|ui| {
                    if ui.button(text(if picture { "Change picture…" } else { "Choose picture…" })).clicked() {
                        click = Some(Setting::Choose);
                    }
                    if picture && ui.button(text("Remove")).clicked() { click = Some(Setting::Remove); }
                });
                if picture {
                    for (name, value, range) in [("Darken", &mut s.dim, least..=MAX_DIM), ("Position", &mut s.at, 0.0..=1.0)] {
                        ui.horizontal(|ui| {
                            ui.label(text(name));
                            let slider = ui.add(egui::Slider::new(value, range).show_value(false));
                            slider.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, name));
                        });
                    }
                }
            }
            1 => {
                section(ui, "Search engine");
                ui.horizontal_wrapped(|ui| {
                    for (i, (name, _)) in SEARCH.iter().enumerate() {
                        ui.selectable_value(&mut s.search, i, text(name));
                    }
                });
                section(ui, "Tabs and side panel");
                ui.checkbox(&mut s.restore, text("Restore tabs at launch"));
                ui.add(egui::Slider::new(&mut s.side_w, SIDE_W).text("Panel width").suffix(" px"));
                section(ui, "Performance");
                ui.checkbox(&mut s.low_memory, text("Use less memory after restart"));
                ui.label(text("Idle tabs unload sooner. Unsaved edits in those tabs may be lost.").color(pal.dim));
            }
            _ => {
                ui.checkbox(&mut s.block_ads, text("Block ads and trackers"));
                ui.checkbox(&mut s.save_logins, text("Offer to save passwords"));
                ui.checkbox(&mut s.remember_sites, text("Remember new sites for suggestions"));
                ui.label(text("Manage saved passwords and visited sites from the browser toolbar.").color(pal.dim));
            }
        }
        click
    });
    (click.or(esc.then_some(Setting::Close)), focused)
}

/// The password list, while it's open.
#[derive(Default)]
pub struct Passwords {
    pub all: Vec<Login>,
    pub find: String,
    /// The one opened up (its place in `all`), whether its password shows, and whether "Delete" was pressed once.
    pub open: Option<usize>,
    pub shown: bool,
    pub deleting: bool,
    /// Adding one, or changing the open one: site, name and password as typed.
    pub form: Option<Login>,
    /// Says what happened, or what's wrong.
    pub note: String,
}

/// What was clicked in [`passwords_panel`]; the numbers are places in the list.
pub enum PasswordClick {
    Import,
    CopyName(usize),
    CopyPassword(usize),
    Delete(usize),
    /// Save what's in the form.
    Save,
    Close,
}

/// Your saved passwords, like [`settings_panel`].
pub fn passwords_panel(ctx: &egui::Context, toolbar: Rect, work_area: Option<Rect>, p: &mut Passwords) -> (Option<PasswordClick>, bool) {
    let (click, esc, focused) = panel(ctx, "Aero passwords", toolbar, work_area, 440.0, true, |ui, pal| {
        let mut click = None;
        let text = |s: &str| egui::RichText::new(s).font(t::regular(13.0));
        let field = |ui: &mut Ui, value: &mut String, hint: &str, hidden: bool| {
            ui.visuals_mut().text_cursor.stroke.color = pal.text;
            ui.visuals_mut().selection.bg_fill = pal.text.gamma_multiply(0.3);
            let edit = TextEdit::singleline(value)
                .hint_text(hint)
                .password(hidden)
                .font(t::regular(13.0))
                .text_color(pal.text)
                .background_color(pal.tile)
                .margin(egui::Margin::symmetric(10, 7))
                .desired_width(f32::INFINITY);
            let resp = ui.add(edit);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, hint));
            resp
        };
        ui.label(egui::RichText::new("Passwords").font(t::semibold(13.5)));
        if !p.note.is_empty() {
            ui.label(text(&p.note).color(pal.dim));
        }
        if let Some(form) = &mut p.form {
            field(ui, &mut form.origin, "Site, like example.com", false);
            field(ui, &mut form.user, "Name or email", false);
            let last = field(ui, &mut form.password, "Password", !p.shown);
            ui.checkbox(&mut p.shown, text("Show password"));
            let enter = last.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let mut cancel = false;
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(text("Save").color(pal.row)).fill(pal.text)).clicked() || enter {
                    click = Some(PasswordClick::Save);
                }
                cancel = ui.button(text("Cancel")).clicked();
            });
            if cancel {
                (p.form, p.shown) = (None, false);
                p.note.clear();
            }
            return click;
        }
        ui.horizontal(|ui| {
            if ui.button(text("Add…")).clicked() {
                p.form = Some(Login { origin: String::new(), user: String::new(), password: String::new() });
                (p.open, p.shown) = (None, false);
                p.note.clear();
            }
            if ui.button(text("Import from Firefox…")).clicked() {
                click = Some(PasswordClick::Import);
            }
        });
        if p.all.is_empty() {
            ui.label(text("None yet. After you log in somewhere, Aero offers to save the password.").color(pal.dim));
            return click;
        }
        if field(ui, &mut p.find, "Find a site or name", false).changed() {
            (p.open, p.shown, p.deleting) = (None, false, false);
        }
        let find = p.find.trim().to_lowercase();
        let mut any = false;
        for (i, l) in p.all.iter().enumerate() {
            let site = display_parts(&l.origin).0;
            if !site.contains(&find) && !l.user.to_lowercase().contains(&find) {
                continue;
            }
            any = true;
            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 42.0), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{site}, {}", l.user)));
            if resp.hovered() || resp.has_focus() || p.open == Some(i) {
                ui.painter().rect_filled(r, 8, pal.hover);
            }
            let user = if l.user.is_empty() { "no name" } else { &l.user };
            for (what, y, font, color) in [(site.as_str(), 5.0, t::regular(13.0), pal.text), (user, 22.0, t::regular(12.0), pal.dim)] {
                let mut job = LayoutJob::single_section(what.to_owned(), TextFormat { font_id: font, color, ..Default::default() });
                job.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - 20.0);
                let line = ui.painter().layout_job(job);
                ui.painter().galley(r.min + Vec2::new(10.0, y), line, color);
            }
            if resp.clicked() {
                p.open = (p.open != Some(i)).then_some(i);
                (p.shown, p.deleting) = (false, false);
                p.note.clear();
            }
            if p.open != Some(i) {
                continue;
            }
            if p.shown {
                ui.add(egui::Label::new(egui::RichText::new(&l.password).font(egui::FontId::monospace(13.0))).wrap());
            }
            ui.horizontal_wrapped(|ui| {
                if p.deleting {
                    ui.label(text("Delete it for good?"));
                    if ui.add(egui::Button::new(text("Delete").color(pal.row)).fill(pal.text)).clicked() {
                        click = Some(PasswordClick::Delete(i));
                    }
                    if ui.button(text("Keep")).clicked() {
                        p.deleting = false;
                    }
                    return;
                }
                if ui.button(text("Copy password")).clicked() {
                    click = Some(PasswordClick::CopyPassword(i));
                }
                if !l.user.is_empty() && ui.button(text("Copy name")).clicked() {
                    click = Some(PasswordClick::CopyName(i));
                }
                if ui.button(text(if p.shown { "Hide" } else { "Show" })).clicked() {
                    p.shown = !p.shown;
                }
                if ui.button(text("Change…")).clicked() {
                    p.form = Some(l.clone());
                }
                if ui.button(text("Delete…")).clicked() {
                    p.deleting = true;
                }
            });
        }
        if !any {
            ui.label(text("Nothing found.").color(pal.dim));
        }
        click
    });
    (click.or(esc.then_some(PasswordClick::Close)), focused)
}

/// The answer to "Save this password?".
pub enum SaveAnswer {
    Save,
    NotNow,
    Never,
}

/// Asks whether to save a login just used, or (`update`) its new password. Doesn't take the keyboard
/// from the page. `armed` is false at first, so a click already on its way doesn't count.
/// Also returns whether the mouse is over it.
pub fn save_panel(ctx: &egui::Context, toolbar: Rect, work_area: Option<Rect>, l: &Login, update: bool, armed: bool) -> (Option<SaveAnswer>, bool) {
    let ((click, over), esc, _) = panel(ctx, "Aero save password", toolbar, work_area, 126.0, false, |ui, pal| {
        let mut click = None;
        let text = |s: &str| egui::RichText::new(s).font(t::regular(13.0));
        let title = if update { "Save the new password?" } else { "Save this password?" };
        ui.label(egui::RichText::new(title).font(t::semibold(13.5)));
        let site = display_parts(&l.origin).0;
        let what = if l.user.is_empty() { site } else { format!("{site} · {}", l.user) };
        ui.add(egui::Label::new(text(&what).color(pal.dim)).truncate());
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new(text("Save").color(pal.row)).fill(pal.text)).clicked() {
                click = Some(SaveAnswer::Save);
            }
            if ui.button(text("Not now")).clicked() {
                click = Some(SaveAnswer::NotNow);
            }
            if !update && ui.button(text("Never here")).clicked() {
                click = Some(SaveAnswer::Never);
            }
        });
        (click, ui.input(|i| i.pointer.latest_pos()).is_some())
    });
    (click.filter(|_| armed).or(esc.then_some(SaveAnswer::NotNow)), over)
}

/// What was clicked in [`extensions_panel`]; the numbers are places in the list.
pub enum ExtensionClick {
    /// Add the one whose store page is open.
    Add,
    /// Open the Chrome Web Store.
    Find,
    Switch(usize),
    Open(usize),
    Remove(usize),
    Close,
}

/// The store page that's open, for [`extensions_panel`].
pub enum Store {
    None,
    /// An extension you don't have yet: its name.
    Offer(String),
    Busy,
}

/// Your extensions, like [`settings_panel`].
pub fn extensions_panel(ctx: &egui::Context, toolbar: Rect, work_area: Option<Rect>, list: &[Extension], store: &Store) -> (Option<ExtensionClick>, bool) {
    let height = 148.0 + 38.0 * list.len().min(8) as f32 + if matches!(store, Store::None) { 0.0 } else { 40.0 };
    let (click, esc, focused) = panel(ctx, "Aero extensions", toolbar, work_area, height, true, |ui, pal| {
        let mut click = None;
        let text = |s: &str| egui::RichText::new(s).font(t::regular(13.0));
        ui.label(egui::RichText::new("Extensions").font(t::semibold(13.5)));
        match store {
            Store::None => {}
            Store::Busy => {
                ui.add_enabled(false, egui::Button::new(text("Adding…")));
            }
            Store::Offer(name) => {
                let add = egui::Button::new(text(&format!("Add {name}")).color(pal.row)).fill(pal.text).truncate();
                if ui.add(add).clicked() {
                    click = Some(ExtensionClick::Add);
                }
            }
        }
        for (i, e) in list.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(text("Remove")).clicked() {
                        click = Some(ExtensionClick::Remove(i));
                    }
                    if !e.page.is_empty() && ui.add_enabled(e.on, egui::Button::new(text("Open"))).clicked() {
                        click = Some(ExtensionClick::Open(i));
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let mut on = e.on;
                        let tick = ui.checkbox(&mut on, "");
                        tick.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, e.on, &e.name));
                        let name = ui.add(egui::Label::new(text(&e.name)).truncate().sense(Sense::click()));
                        if tick.changed() || name.clicked() {
                            click = Some(ExtensionClick::Switch(i));
                        }
                    });
                });
            });
        }
        if ui.button(text("Find extensions…")).clicked() {
            click = Some(ExtensionClick::Find);
        }
        ui.label(text("Each one uses some memory. Open its page in the store, then add it here. Some only work in Chrome.").color(pal.dim));
        click
    });
    (click.or(esc.then_some(ExtensionClick::Close)), focused)
}

/// What happened in [`login_list`].
pub enum Pick {
    /// Nothing yet; whether the list has the keyboard.
    Wait(bool),
    Close,
    Row(usize),
}

/// The names saved for a site, under the login box that was clicked. It's a small window of Aero's
/// own and not part of the page, so a page can't read it, hide it or put it under a fake button.
/// `at` and `width` are in points on the screen; clicks count once `armed`.
pub fn login_list(ctx: &egui::Context, at: Pos2, width: f32, rows: &[String], selected: &mut Option<usize>, focus: bool, armed: bool) -> Pick {
    const ROW: f32 = 36.0;
    let size = Vec2::new(width, ROW * rows.len().min(6) as f32 + 10.0);
    let id = egui::ViewportId::from_hash_of((WINDOW.get(), "login-list"));
    let builder = egui::ViewportBuilder::default()
        .with_title("Aero saved logins")
        .with_position(at)
        .with_inner_size(size)
        .with_decorations(false)
        .with_transparent(true)
        .with_has_shadow(false)
        .with_resizable(false)
        .with_taskbar(false)
        .with_always_on_top()
        .with_active(false);
    if focus {
        ctx.send_viewport_cmd_to(id, egui::ViewportCommand::Focus);
    }
    ctx.show_viewport_immediate(id, builder, |ui, _| {
        let (pal, area) = (t::Palette::for_theme(ctx.theme()), ui.max_rect());
        ui.painter().rect(area.shrink(0.5), 9, pal.row, Stroke::new(1.0, pal.line), StrokeKind::Middle);
        let (up, down, enter, esc, focused) = ui.input(|i| {
            let k = |k| i.key_pressed(k);
            (k(Key::ArrowUp), k(Key::ArrowDown), k(Key::Enter), k(Key::Escape), i.viewport().focused.unwrap_or(false))
        });
        if esc {
            return Pick::Close;
        }
        if down || up {
            let last = rows.len() - 1;
            *selected = Some(match *selected {
                Some(i) if down => (i + 1).min(last),
                Some(i) => i.saturating_sub(1),
                None => 0,
            });
        }
        let mut pick = Pick::Wait(focused);
        if let (true, Some(i)) = (enter, *selected) {
            pick = Pick::Row(i);
        }
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink(5.0)));
        egui::ScrollArea::vertical().show(&mut ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            for (i, name) in rows.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(area.width() - 10.0, ROW), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
                let chosen = *selected == Some(i);
                if chosen && (up || down) {
                    resp.scroll_to_me(None);
                }
                if resp.hovered() || chosen {
                    ui.painter().rect_filled(r, 7, pal.hover);
                }
                let (c, s) = (Pos2::new(r.left() + 16.0, r.center().y), Stroke::new(1.5, pal.dim));
                ui.painter().circle_stroke(c, 3.4, s);
                ui.painter().line_segment([c + Vec2::new(3.4, 0.0), c + Vec2::new(10.0, 0.0)], s);
                ui.painter().line_segment([c + Vec2::new(7.5, 0.0), c + Vec2::new(7.5, 3.0)], s);
                let mut job = LayoutJob::single_section(name.clone(), TextFormat { font_id: t::regular(13.5), color: pal.text, ..Default::default() });
                job.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - 48.0);
                let text = ui.painter().layout_job(job);
                ui.painter().galley(Pos2::new(r.left() + 38.0, r.center().y - text.size().y / 2.0), text, pal.text);
                if resp.clicked() && armed {
                    pick = Pick::Row(i);
                }
            }
        });
        pick
    })
}

fn back_button(ui: &mut Ui, r: Rect, enabled: bool, pal: &t::Palette, out: &mut Vec<Action>) {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let resp = ui.interact(r, uid("back"), sense);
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

fn reload_button(ui: &mut Ui, r: Rect, pal: &t::Palette, out: &mut Vec<Action>) {
    let resp = ui.interact(r, uid("reload"), Sense::click()).on_hover_text("Reload");
    if resp.hovered() {
        ui.painter().rect_filled(r, 8, pal.hover);
    }
    let s = Stroke::new(1.5, if resp.hovered() { pal.text } else { pal.glyph });
    // Most of a circle, clockwise, ending at the top right in an arrowhead.
    let at = |deg: f32| r.center() + Vec2::angled(deg.to_radians()) * 5.5;
    ui.painter().add(egui::Shape::line((0..=24).map(|i| at(10.0 + i as f32 * 12.5)).collect(), s));
    let tip = at(310.0) + Vec2::new(1.2, 0.9);
    ui.painter().line_segment([tip, tip - Vec2::new(4.2, 0.0)], s);
    ui.painter().line_segment([tip, tip - Vec2::new(0.0, 4.2)], s);
    if resp.clicked() {
        out.push(Action::Reload);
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
    let resp = ui.interact(r, uid("login"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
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
fn text_input(ui: &mut Ui, r: Rect, input: &mut String, focus: bool, size: f32, pal: &t::Palette, sites: &Sites, search: &str, out: &mut Vec<Action>) -> bool {
    let edit = TextEdit::singleline(input)
        .id(uid("address-input"))
        .frame(egui::Frame::NONE)
        .font(t::regular(size))
        .text_color(pal.text)
        .hint_text(format!("Search {search} or type a URL"))
        .align(Align2::LEFT_CENTER)
        .desired_width(r.width());
    // Cursor and selection in the row's own ink: white on dark rows, black on light ones.
    ui.visuals_mut().text_cursor.stroke.color = pal.text;
    ui.visuals_mut().selection.bg_fill = pal.text.gamma_multiply(0.25);
    ui.visuals_mut().selection.stroke.color = pal.text;
    ui.visuals_mut().weak_text_color = Some(pal.dim); // the hint
    let resp = ui.put(r, edit);
    if resp.secondary_clicked() { out.push(Action::AddressMenu); }
    // Select it all, so typing replaces the old address. egui drops a selection made before the
    // box has the keyboard, so this waits until it does.
    let select = uid("address-select-all");
    if focus {
        resp.request_focus();
        ui.data_mut(|d| d.insert_temp(select, true));
    }
    if ui.data(|d| d.get_temp(select)).unwrap_or(false) && ui.memory(|m| m.owns_ime_events(resp.id)) {
        select_from(ui, resp.id, input, 0);
        ui.data_mut(|d| d.insert_temp(select, false));
    }
    let enter = ui.input(|i| i.key_pressed(Key::Enter));
    // Finish the name of a visited site, selected: typing on replaces it, Enter opens it,
    // Backspace drops it. Only after typing at the end, so deleting never brings it back.
    if resp.changed() && !enter && ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Text(_)))) {
        let typed = input.chars().count();
        let at_end = egui::text_edit::TextEditState::load(ui.ctx(), resp.id)
            .and_then(|s| s.cursor.char_range())
            .is_some_and(|r| r.primary == egui::text::CCursor::new(typed));
        if let (true, Some(rest)) = (at_end, sites.complete(input)) {
            input.push_str(rest);
            select_from(ui, resp.id, input, typed);
        }
    }
    if resp.lost_focus() && enter {
        out.push(Action::Go(input.clone()));
    }
    resp.has_focus()
}

/// Selects a text box's text from character `from` to the end.
fn select_from(ui: &Ui, id: Id, text: &str, from: usize) {
    use egui::text::{CCursor, CCursorRange};
    let mut edit = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
    edit.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(from), CCursor::new(text.chars().count()))));
    edit.store(ui.ctx(), id);
    ui.ctx().request_repaint();
}

/// Find in page, in the address pill's place: the text, "3/12", and × to close. Enter goes to
/// the next match, Shift+Enter to the one before, Esc closes.
fn find_box(ui: &mut Ui, r: Rect, st: &ChromeState<'_>, (at, of): (i32, i32), input: &mut String, out: &mut Vec<Action>) {
    let pal = &st.palette;
    ui.data_mut(|d| d.insert_temp(uid("address-editing"), false));
    ui.painter().rect_filled(r, 10, pal.pill);

    let close = Rect::from_center_size(Pos2::new(r.right() - 17.0, r.center().y), Vec2::splat(24.0));
    let x = ui.interact(close, uid("find-close"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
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
        .id(uid("find-input"))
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
    let editing_id = uid("address-editing");
    let mut editing = ui.data(|d| d.get_temp::<bool>(editing_id)).unwrap_or(false);
    let url = st.tabs.active().map(|t| t.url.as_str()).unwrap_or("");
    let resp = ui.interact(r, uid("address-pill"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::Text);
    if resp.secondary_clicked() { out.push(Action::AddressMenu); }
    let first = resp.clicked() && !editing;
    if first { out.push(Action::FocusAddress); }
    if editing && ui.input(|i| i.key_pressed(Key::Escape)) {
        input.clear();
        ui.memory_mut(|m| m.surrender_focus(uid("address-input")));
        out.push(Action::PageFocus);
        editing = false;
    }
    if (first || st.focus_input) && !editing {
        editing = true;
        *input = url.to_owned();
    }
    ui.painter().rect_filled(r, 10, pal.pill);

    let text_r = Rect::from_min_max(r.min + Vec2::new(14.0, 0.0), r.max - Vec2::new(12.0, 0.0));
    if editing {
        let focused = text_input(ui, text_r, input, first || st.focus_input, 13.5, pal, st.sites, st.search, out);
        if focused {
            ui.painter().rect_stroke(r, 10, Stroke::new(1.5, pal.glyph), StrokeKind::Inside);
        } else if !resp.clicked() && !st.focus_input {
            editing = false; // clicked elsewhere or pressed Enter
        }
    } else {
        let p = ui.painter_at(r);
        // Only the site name, centred (like Search and Helium), with a lock if the connection is safe and
        // "Not secure" if it isn't; the full address shows when you click.
        let width = |s: &str| p.layout_no_wrap(s.to_owned(), t::regular(13.0), pal.text).size().x;
        let host = display_parts(url).0;
        // In a narrow window the site's name matters more than the words.
        let warning = if width("Not secure") + 10.0 + width(&host) <= text_r.width() { "Not secure" } else { "!" };
        let mark = match st.secure {
            Some(true) => 18.0,
            Some(false) => width(warning) + 10.0,
            None => 0.0,
        };
        let host = keep_end(&host, |s| width(s) <= text_r.width() - mark);
        let left = r.center().x - (width(&host) + mark) / 2.0;
        match st.secure {
            Some(true) => {
                let c = Pos2::new(left + 5.0, r.center().y + 1.5);
                p.rect_stroke(Rect::from_center_size(c, Vec2::new(9.0, 7.0)), 1.5, Stroke::new(1.3, pal.dim), StrokeKind::Middle);
                p.circle_stroke(c - Vec2::new(0.0, 4.5), 2.6, Stroke::new(1.3, pal.dim));
                p.rect_filled(Rect::from_center_size(c - Vec2::new(0.0, 2.6), Vec2::new(4.0, 1.6)), 0, pal.pill);
            }
            Some(false) => {
                p.text(Pos2::new(left, r.center().y), Align2::LEFT_CENTER, warning, t::regular(13.0), pal.dim);
            }
            None => {}
        }
        p.text(Pos2::new(left + mark, r.center().y), Align2::LEFT_CENTER, host, t::regular(13.0), pal.text);
    }
    ui.data_mut(|d| d.insert_temp(editing_id, editing));
}

/// Plain Windows-style marks: no circles, no hover highlight. Each comes with how visible it is.
fn window_buttons(ui: &mut Ui, marks: Vec<(Action, Pos2, f32)>, st: &ChromeState<'_>, out: &mut Vec<Action>) {
    let pal = &st.side_palette;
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
            .interact(hit, uid(("window-button", i)), Sense::click())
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
    let bg = ui.interact(strip, uid("tab-strip"), Sense::click_and_drag());
    if bg.drag_started() {
        out.push(Action::StartDrag);
    }
    if bg.double_clicked() {
        out.push(Action::NewTab);
    }
    if st.banner.is_none() {
        ui.painter().rect_filled(strip, corner, pal.row);
    }

    // Outline around bar + strip as one shape.
    let block = Rect::from_min_max(strip.min - Vec2::new(0.0, t::BAR_H), strip.max);
    ui.painter().rect_stroke(block, t::RADIUS, Stroke::new(1.0, pal.line), StrokeKind::Inside);
    tabs_row(ui, inner, strip, st, out);
}

/// The tabs and "+" inside `inner`. The mouse wheel over `wheel_area` scrolls them.
/// How far out of the row a tab must be dragged to leave it.
const TEAR_AFTER: f32 = 14.0;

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

    let scroll_id = uid("tab-scroll");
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
    let seen_id = uid("tabs-seen");
    let mut seen: Vec<TabId> = ui.data(|d| d.get_temp(seen_id)).unwrap_or_default();
    // A tab being dragged stays under the mouse, and how far along it was grabbed.
    let grab_id = uid("tab-grab");
    let mouse = ui.input(|i| i.pointer.latest_pos());
    let dragged = ui.data(|d| d.get_temp::<(TabId, f32)>(grab_id)).filter(|g| tabs.len() > 1 && ctx.is_being_dragged(uid(("tab", g.0))));
    let dragged = dragged.zip(mouse).map(|((id, grab), at)| (id, (at.x - grab - view.left() + scroll).clamp(0.0, content_w - tab_w)));
    let slots: Vec<(f32, f32)> = tabs
        .tabs()
        .iter()
        .enumerate()
        .map(|(i, tab)| {
            let grow_id = uid(("tab-grow", tab.id));
            if !seen.contains(&tab.id) {
                ctx.animate_value_with_time(grow_id, 0.0, t::TAB_SECS); // start from nothing
            }
            let grow = ctx.animate_value_with_time(grow_id, 1.0, t::TAB_SECS);
            let (to, secs) = dragged.filter(|d| d.0 == tab.id).map_or((i as f32 * (tab_w + gap), t::TAB_SECS), |d| (d.1, 0.0));
            let x = ctx.animate_value_with_time(uid(("tab-x", tab.id)), to, secs);
            (x, tab_w * grow)
        })
        .collect();
    seen = tabs.tabs().iter().map(|t| t.id).collect();
    ui.data_mut(|d| d.insert_temp(seen_id, seen));
    // The active tab's highlight slides from the old tab to the new one.
    let (ax, aw) = slots.get(tabs.active_index()).copied().unwrap_or_default();
    let hx = ctx.animate_value_with_time(uid("tab-highlight"), ax, if dragged.is_some_and(|d| Some(d.0) == active_id) { 0.0 } else { t::TAB_SECS });
    p.rect_filled(Rect::from_min_size(Pos2::new(view.left() - scroll + hx, inner.top()), Vec2::new(aw, inner.height())), 9, pal.active);

    // The dragged one last, over the others.
    let mut order: Vec<_> = tabs.tabs().iter().zip(&slots).collect();
    order.sort_by_key(|(tab, _)| dragged.is_some_and(|d| d.0 == tab.id));
    for (tab, &(x, w)) in order {
        let r = Rect::from_min_size(Pos2::new(view.left() - scroll + x, inner.top()), Vec2::new(w, inner.height()));
        let hit = r.intersect(view);
        if hit.width() <= 0.0 {
            continue; // scrolled out of view
        }
        let active = tabs.is_active(tab.id);
        // Takes drags too, so only the empty row moves the window.
        let resp = ui.interact(hit, uid(("tab", tab.id)), Sense::click_and_drag());
        // By place, not `resp.hovered()`: that ends over the × on top, which would hide it, and flicker.
        let hovered = ui.rect_contains_pointer(hit);

        if dragged.is_some_and(|d| d.0 == tab.id) {
            p.rect_filled(r, 9, pal.row);
            p.rect_filled(r, 9, if active { pal.active } else { pal.hover });
        } else if hovered && !active && dragged.is_none() {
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
                .interact(x_rect.intersect(view), uid(("tab-close", tab.id)), Sense::click_and_drag())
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
                format!("{}{}{}", st.badges.get(&tab.id).map_or("", String::as_str), if tab.pinned { "◆ " } else { "" }, tab.title),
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

        if resp.secondary_clicked() { out.push(Action::TabMenu(tab.id)); }
        if resp.dragged_by(egui::PointerButton::Primary) {
            let out_of_row = ui.input(|i| i.pointer.latest_pos()).is_some_and(|at| !wheel_area.expand(TEAR_AFTER).contains(at));
            if tabs.len() == 1 {
                if resp.drag_started() {
                    out.push(Action::DragLastTab);
                }
            } else if out_of_row {
                out.push(Action::TearTab(tab.id));
            } else if resp.drag_started() {
                if let Some(from) = ui.input(|i| i.pointer.press_origin()) {
                    ui.data_mut(|d| d.insert_temp(grab_id, (tab.id, from.x - r.left())));
                }
            } else if let Some((id, x)) = dragged.filter(|d| d.0 == tab.id) {
                let to = (x / (tab_w + gap)).round() as usize;
                if tabs.tabs().get(to).is_some_and(|t| t.id != id) {
                    out.push(Action::MoveTab(id, to));
                }
            }
        }
        if x_clicked || resp.middle_clicked() {
            out.push(Action::CloseTab(tab.id));
        } else if resp.clicked() {
            out.push(Action::ActivateTab(tab.id));
        }
    }

    // Fades at the edges where tabs are hidden; they grow in over the first few pixels of scroll.
    let fade_w = 36.0;
    let strip_fill = if st.banner.is_some() { Color32::TRANSPARENT } else { pal.row };
    // Each fade reaches 1px past the clip edge, so no unfaded sliver of a tab shows at the cut.
    let left = Rect::from_min_max(Pos2::new(view.left() - 1.0, view.top()), Pos2::new(view.left() + fade_w, view.bottom()));
    let right = Rect::from_min_max(Pos2::new(view.right() - fade_w, view.top()), Pos2::new(view.right() + 1.0, view.bottom()));
    fade(&p, left, strip_fill.linear_multiply((scroll / fade_w).min(1.0)), true);
    fade(&p, right, strip_fill.linear_multiply(((max_scroll - scroll) / fade_w).min(1.0)), false);

    // "+" new tab button after the last tab; stays at the right end once tabs scroll.
    let plus_left = (view.left() + content_w).min(view.right()) + gap;
    let plus = Rect::from_min_size(Pos2::new(plus_left, inner.top()), Vec2::new(plus_w, inner.height()));
    let pr = ui
        .interact(plus, uid("new-tab"), Sense::click_and_drag())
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

/// The row melts into an open side panel's colour: all of it right of the address, easing in behind it.
fn side_glow(p: &egui::Painter, row: Rect, pill: Rect, st: &ChromeState<'_>) {
    let (from, to) = (st.palette.row, st.side_palette.row);
    if from == to || pill.width() <= 0.0 {
        return;
    }
    const STEPS: u32 = 24; // enough that the curve looks smooth
    let bottom = row.bottom() + 1.0; // over the line under the row too, so the panel and the row are one
    let mut m = egui::Mesh::default();
    for i in 0..=STEPS {
        let k = i as f32 / STEPS as f32;
        let color = to.gamma_multiply(k * k * (3.0 - 2.0 * k));
        let x = pill.left() + pill.width() * k;
        m.colored_vertex(Pos2::new(x, row.top()), color);
        m.colored_vertex(Pos2::new(x, bottom), color);
        if i > 0 {
            m.add_triangle(2 * i - 2, 2 * i - 1, 2 * i);
            m.add_triangle(2 * i - 1, 2 * i, 2 * i + 1);
        }
    }
    p.add(m);
    p.rect_filled(Rect::from_min_max(Pos2::new(pill.right(), row.top()), Pos2::new(row.right(), bottom)), 0, to);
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
        if i.consume_key(Modifiers::NONE, Key::F11) { out.push(Action::Fullscreen); }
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
        if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::E) { out.push(Action::Chat); }
        else if i.consume_key(Modifiers::COMMAND, Key::E) {
            out.push(Action::Side);
        }
        if i.consume_key(Modifiers::COMMAND, Key::H) { out.push(Action::History); }
        if i.consume_key(Modifiers::COMMAND, Key::J) { out.push(Action::Downloads); }
        if i.consume_key(Modifiers::COMMAND, Key::P) { out.push(Action::Print); }
        if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::D) { out.push(Action::Bookmarks); }
        else if i.consume_key(Modifiers::COMMAND, Key::D) { out.push(Action::Bookmark); }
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
        if i.consume_key(Modifiers::COMMAND, Key::N) {
            out.push(Action::NewWindow);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_stay_on_the_current_monitor() {
        let work_area = Rect::from_min_max(Pos2::new(-1200.0, 0.0), Pos2::new(0.0, 720.0));
        let size = Vec2::new(340.0, 420.0);
        let toolbar = Rect::from_min_max(Pos2::new(-1180.0, 640.0), Pos2::new(-900.0, 680.0));
        let above = settings_rect(toolbar, Some(work_area), size);
        assert_eq!(above.min, Pos2::new(-1200.0, 212.0));
        assert!(work_area.contains_rect(above));

        let toolbar = toolbar.translate(Vec2::new(0.0, -600.0));
        let below = settings_rect(toolbar, Some(work_area), size);
        assert_eq!(below.min, Pos2::new(-1200.0, 88.0));

        let short_area = Rect::from_min_size(work_area.min, Vec2::new(1200.0, 300.0));
        let short = settings_rect(toolbar, Some(short_area), size);
        assert_eq!(short.height(), short_area.height());
        assert!(short_area.contains_rect(short));
    }

    #[test]
    fn a_picture_fills_the_block_without_stretching() {
        let area = Vec2::new(600.0, 100.0);
        // A square picture: full width, a sixth of its height, from the top, middle or bottom.
        for (at, top) in [(0.0, 0.0), (0.5, 5.0 / 12.0), (1.0, 5.0 / 6.0)] {
            let r = cover(Vec2::splat(300.0), area, at);
            assert!((r.width() - 1.0).abs() < 1e-5 && (r.height() - 1.0 / 6.0).abs() < 1e-5 && (r.top() - top).abs() < 1e-5);
        }
        // A very wide one: full height, cut at the sides.
        let r = cover(Vec2::new(1200.0, 100.0), area, 1.0);
        assert!((r.width() - 0.5).abs() < 1e-5 && (r.right() - 1.0).abs() < 1e-5 && r.height() == 1.0);
    }

    /// Draws a page row with two tabs, frame after frame, with the mouse at each place in turn.
    /// Returns what was drawn and asked for in each frame.
    fn mouse_over_row(places: &[(f32, bool)]) -> Vec<(String, Vec<Action>)> {
        mouse_path(&places.iter().map(|&(x, press)| (x, t::ROW_H / 2.0, press)).collect::<Vec<_>>())
    }

    fn mouse_path(places: &[(f32, f32, bool)]) -> Vec<(String, Vec<Action>)> {
        let ctx = egui::Context::default();
        t::install_fonts(&ctx);
        let mut tabs = TabStrip::new();
        tabs.open("One", "https://one.example/");
        tabs.activate(tabs.tabs()[0].id);
        let sites = Sites::default();
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 600.0));
        let st = ChromeState {
            tabs: &tabs,
            badges: HashMap::new(),
            sites: &sites,
            search: "Google",
            banner: None,
            download: None,
            secure: None,
            window_focused: true,
            page: 1.0,
            growing: false,
            focus_input: false,
            find: None,
            can_go_back: false,
            palette: t::Palette::dark(),
            side_palette: t::Palette::dark(),
            blocked: None,
            loading: None,
            avatar: None,
            icons: HashMap::new(),
            side: None,
        };
        let mut down = false;
        let mut frames = Vec::new();
        for (i, &(x, y, press)) in places.iter().enumerate() {
            let pos = Pos2::new(x, y);
            let mut events = vec![egui::Event::PointerMoved(pos)];
            if press != down {
                down = press;
                events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: press, modifiers: Default::default() });
            }
            let raw = egui::RawInput { screen_rect: Some(area), time: Some(i as f64 * 0.1), events, ..Default::default() };
            let mut out = Vec::new();
            let mut drawn = ctx.run_ui(raw, |ui| show(ui, area, &st, &mut String::new(), &mut out));
            drawn.textures_delta.clear(); // These tests inspect shapes without a renderer.
            frames.push((format!("{:?}", drawn.shapes), out));
        }
        frames
    }

    #[test]
    fn tab_stays_still_under_the_mouse() {
        // The second tab's ×: everywhere along the tab, two frames in a row must look the same.
        for x in (90..480).step_by(5) {
            let frames = mouse_over_row(&[(x as f32, false); 8]);
            assert!(frames[4].0 == frames[5].0 && frames[5].0 == frames[6].0 && frames[6].0 == frames[7].0, "flickers at {x}");
        }
    }

    #[test]
    fn clicking_the_address_requests_keyboard_focus() {
        let frames = mouse_over_row(&[(900.0, false), (900.0, false), (900.0, true), (900.0, false)]);
        assert!(frames.iter().any(|f| f.1.contains(&Action::FocusAddress)));
    }

    #[test]
    fn only_the_empty_part_of_the_row_drags_the_window() {
        let drags = |x: f32| mouse_over_row(&[(x, false), (x, false), (x, true), (x + 20.0, true), (x + 30.0, true)]).iter().any(|f| f.1.contains(&Action::StartDrag));
        assert!(drags(600.0), "empty row");
        assert!(!drags(120.0), "a tab");
        assert!(!drags(900.0), "the address");
    }

    #[test]
    fn a_tab_leaves_the_row_only_when_dragged_out_of_it() {
        // Along the row, then down to `y` with the button held.
        let tears = |y: f32| {
            let path = [(120.0, 20.0, false), (120.0, 20.0, false), (120.0, 20.0, true), (160.0, 22.0, true), (170.0, y, true), (170.0, y, true)];
            mouse_path(&path).iter().any(|f| matches!(f.1[..], [Action::TearTab(_)]))
        };
        assert!(tears(100.0) && tears(-30.0));
        assert!(!tears(45.0), "a little below the row isn't out of it");
    }

    #[test]
    fn a_tab_dragged_along_the_row_changes_places() {
        let moves = |by: f32| {
            let path = [(0.0, false), (0.0, false), (0.0, true), (by / 2.0, true), (by, true), (by, true)].map(|(x, down)| (120.0 + x, 20.0, down));
            mouse_path(&path).into_iter().flat_map(|f| f.1).filter_map(|a| if let Action::MoveTab(_, to) = a { Some(to) } else { None }).last()
        };
        assert_eq!(moves(150.0), Some(1));
        assert_eq!(moves(40.0), None, "less than half a tab");
        assert_eq!(moves(-40.0), None, "it's the first already");
    }

    #[test]
    fn narrow_row_keeps_room_for_a_tab() {
        assert_eq!(fit_row(1200.0, Some(80.0)), (t::PILL_W, Some(80.0)));
        assert_eq!(fit_row(400.0, Some(80.0)), (182.0, None)); // the label goes before the address gets tiny
        // The smallest window, with a wide profile button and a download running.
        let smallest = t::PAGE_MIN[0] - 90.0 - 100.0 - 109.0 - 34.0;
        let (pill, label) = fit_row(smallest, Some(80.0));
        assert!(label.is_none() && pill + t::MIN_TAB_W + 34.0 + 44.0 + 30.0 <= smallest, "{pill}");
    }
}
