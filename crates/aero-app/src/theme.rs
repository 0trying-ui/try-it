//! Colours, sizes and fonts for Aero's dark theme (from design/components/current-design.png).

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId};
use std::sync::Arc;

pub fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

// Search bar
pub const BAR_FILL: u32 = 0x1A1B1F;
pub const BAR_BORDER: u32 = 0x2C2D33;

// Tab strip
pub const STRIP_FILL: u32 = 0x141518;
pub const TAB_ACTIVE_FILL: u32 = 0x26272C;
pub const TAB_HOVER_FILL: u32 = 0x1D1E22;
pub const TAB_TEXT: u32 = 0x8B8B94;
pub const TAB_ACTIVE_TEXT: u32 = 0xF4F4F5;

pub const PILL_FILL: u32 = 0x1F2025; // address pill in the one-row layout
// Letter tiles: quiet greys, like Search; the active tab's tile is a touch lighter.
pub const TILE_FILL: u32 = 0x2C2D33;
pub const TILE_ACTIVE_FILL: u32 = 0x3A3B40;

// Window buttons (Windows-style minimize and close marks)
pub const BTN_GLYPH: u32 = 0xC8C8CC;


// Layout, in points
pub const PAD: f32 = 24.0; // room around the block for its shadow
pub const BLOCK_W: f32 = 640.0;
pub const BTN_D: f32 = 10.0; // size of the - and x marks
pub const BTN_GAP: f32 = 26.0;
pub const BAR_H: f32 = 56.0;
pub const STRIP_H: f32 = 46.0;
pub const MIN_TAB_W: f32 = 110.0; // narrower than this and the tab strip scrolls instead
pub const RADIUS: u8 = 16;
pub const ROW_H: f32 = 40.0; // the one row above an open page (thin, like Helium's compact layout)
pub const PILL_W: f32 = 300.0;
/// The slim row of bookmarks under the page's row (shown once there is one).
pub const BOOKMARKS_H: f32 = 28.0;
/// The draggable gap between the page and the side panel.
pub const SIDE_EDGE: f32 = 6.0;
/// The page window can't be made smaller than this: everything in the row still fits.
pub const PAGE_MIN: [f32; 2] = [716.0, 320.0];
pub const EDGE: f32 = 7.0; // how far in from the page window's edge the mouse can grab it to resize
/// With a page open the window grows to this share of the screen, centred.
pub const PAGE_SCREEN_SHARE: f32 = 0.8;
pub const GROW_SECS: f32 = 0.28;
pub const SHRINK_SECS: f32 = 0.42; // slower: the search bar comes back during it
/// Tabs sliding to new places, growing in, and the active highlight moving.
pub const TAB_SECS: f32 = 0.16;

pub const WINDOW_W: f32 = BLOCK_W + 2.0 * PAD;
pub const WINDOW_H: f32 = PAD + BAR_H + STRIP_H + PAD + 8.0;

pub const MEDIUM: &str = "inter-medium";
pub const SEMIBOLD: &str = "inter-semibold";

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}
pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(MEDIUM.into()))
}
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

/// Installs Inter (bundled, OFL licence) as the UI font.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let add = |fonts: &mut FontDefinitions, name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    };
    add(&mut fonts, "inter", include_bytes!("../assets/fonts/Inter-Regular.otf"));
    add(&mut fonts, MEDIUM, include_bytes!("../assets/fonts/Inter-Medium.otf"));
    add(&mut fonts, SEMIBOLD, include_bytes!("../assets/fonts/Inter-SemiBold.otf"));

    // Keep egui's default fonts as fallbacks for symbols and other scripts.
    let fallbacks = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let family = |first: &str| {
        let mut v = vec![first.to_owned()];
        v.extend(fallbacks.iter().cloned());
        v
    };
    fonts.families.insert(FontFamily::Proportional, family("inter"));
    fonts.families.insert(FontFamily::Name(MEDIUM.into()), family(MEDIUM));
    fonts.families.insert(FontFamily::Name(SEMIBOLD.into()), family(SEMIBOLD));
    ctx.set_fonts(fonts);
}

/// Hover tips in Aero's greys, like its menus.
pub fn style_tips(ctx: &egui::Context) {
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        let pal = Palette::for_theme(theme);
        ctx.style_mut_of(theme, |s| {
            s.visuals.window_fill = if theme == egui::Theme::Dark { pal.pill } else { pal.row };
            s.visuals.window_stroke = egui::Stroke::new(1.0, pal.line);
            s.visuals.menu_corner_radius = 8.into();
            s.visuals.popup_shadow = egui::Shadow { offset: [0, 3], blur: 10, spread: 0, color: Color32::from_black_alpha(70) };
            s.visuals.widgets.noninteractive.fg_stroke.color = pal.text;
            s.text_styles.insert(egui::TextStyle::Body, regular(12.0));
        });
    }
}

/// How light a colour looks to the eye (WCAG relative luminance), 0 (black) to 1 (white).
pub fn luminance(c: Color32) -> f32 {
    let ch = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
}

/// WCAG contrast ratio between two luminances: 1 (same) to 21 (black on white).
pub fn contrast(a: f32, b: f32) -> f32 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// A site icon with less contrast than this against the row gets a plate behind it.
pub const ICON_PLATE_BELOW: f32 = 1.6;

/// Colours for the top row. Dark by default; with a page open it takes the colour of the
/// page's top edge (like Firefox's "Adaptive Tab Bar Color"), with dark text on light pages.
#[derive(Clone, Copy)]
pub struct Palette {
    pub row: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub glyph: Color32,
    pub line: Color32,
    pub active: Color32,
    pub hover: Color32,
    pub pill: Color32,
    pub tile: Color32,
    pub tile_active: Color32,
}

/// The least a picture must be darkened so white text reads on it (4.5:1), going by the
/// lightest tenth of it.
pub fn needed_dim(picture: &egui::ColorImage) -> f32 {
    let mut light: Vec<f32> = picture.pixels().iter().step_by(97).map(|c| luminance(*c)).collect();
    light.sort_by(f32::total_cmp);
    let brightest = light.get(light.len() * 9 / 10).copied().unwrap_or(0.0);
    (0..=18).map(|i| i as f32 * 0.05).find(|d| contrast(1.0, brightest * (1.0 - d).powf(2.2)) >= 4.5).unwrap_or(0.9)
}

impl Palette {
    /// The same colours, `a` of the way visible (0 = see-through).
    pub fn faded(self, a: f32) -> Self {
        let f = |c: Color32| c.gamma_multiply(a);
        Palette {
            row: f(self.row),
            text: f(self.text),
            dim: f(self.dim),
            glyph: f(self.glyph),
            line: f(self.line),
            active: f(self.active),
            hover: f(self.hover),
            pill: f(self.pill),
            tile: f(self.tile),
            tile_active: f(self.tile_active),
        }
    }

    /// For the block with your own picture behind it: white ink, and see-through fills.
    pub fn over_picture() -> Self {
        let white = |a: f32| Color32::WHITE.gamma_multiply(a);
        Palette {
            text: Color32::WHITE,
            dim: white(0.82),
            glyph: white(0.9),
            line: white(0.16),
            active: white(0.18),
            hover: white(0.1),
            tile: Color32::from_black_alpha(110),
            tile_active: Color32::from_black_alpha(110),
            ..Self::dark()
        }
    }

    /// Part of the way (0–1) from these colours to `to`.
    pub fn toward(self, to: Self, k: f32) -> Self {
        let f = |a: Color32, b: Color32| a.lerp_to_gamma(b, k);
        Palette {
            row: f(self.row, to.row),
            text: f(self.text, to.text),
            dim: f(self.dim, to.dim),
            glyph: f(self.glyph, to.glyph),
            line: f(self.line, to.line),
            active: f(self.active, to.active),
            hover: f(self.hover, to.hover),
            pill: f(self.pill, to.pill),
            tile: f(self.tile, to.tile),
            tile_active: f(self.tile_active, to.tile_active),
        }
    }

    pub fn for_theme(theme: egui::Theme) -> Self {
        match theme {
            egui::Theme::Dark => Self::dark(),
            egui::Theme::Light => Self::on(rgb(0xf2f4f8)),
        }
    }

    pub fn dark() -> Self {
        Palette {
            row: rgb(STRIP_FILL),
            text: rgb(TAB_ACTIVE_TEXT),
            dim: rgb(TAB_TEXT),
            glyph: rgb(BTN_GLYPH),
            line: rgb(BAR_BORDER),
            active: rgb(TAB_ACTIVE_FILL),
            hover: rgb(TAB_HOVER_FILL),
            pill: rgb(PILL_FILL),
            tile: rgb(TILE_FILL),
            tile_active: rgb(TILE_ACTIVE_FILL),
        }
    }

    /// Everything mixed from the row colour toward dark or light ink, so it fits any colour.
    pub fn on(row: Color32) -> Self {
        if row == rgb(STRIP_FILL) {
            return Self::dark();
        }
        let lum = 0.2126 * row.r() as f32 + 0.7152 * row.g() as f32 + 0.0722 * row.b() as f32;
        let ink = if lum > 150.0 { rgb(BAR_FILL) } else { rgb(TAB_ACTIVE_TEXT) };
        let mix = |a: f32| {
            let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * a).round() as u8;
            Color32::from_rgb(m(row.r(), ink.r()), m(row.g(), ink.g()), m(row.b(), ink.b()))
        };
        Palette {
            row,
            text: ink,
            dim: mix(0.65), // still 4.5:1 or better on white and on near-black
            glyph: mix(0.8),
            line: mix(0.1),
            active: mix(0.1),
            hover: mix(0.05),
            pill: mix(0.07),
            tile: mix(0.14),
            tile_active: mix(0.22),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn white_text_reads_on_any_picture() {
        let dim = |v: u8| needed_dim(&egui::ColorImage::filled([40, 40], Color32::from_gray(v)));
        assert_eq!(dim(0), 0.0);
        for v in [120, 190, 255] {
            let shown = (v as f32 * (1.0 - dim(v))).round() as u8; // how painting black over it ends up
            assert!(contrast(1.0, luminance(Color32::from_gray(shown))) >= 4.4, "{v}");
        }
        assert!(dim(255) < 0.7);
    }

    #[test]
    fn ink_contrasts_with_row() {
        assert_eq!(Palette::on(Color32::WHITE).text, rgb(BAR_FILL));
        assert_eq!(Palette::on(rgb(0x0D1117)).text, rgb(TAB_ACTIVE_TEXT));
        assert_eq!(Palette::on(rgb(STRIP_FILL)).active, rgb(TAB_ACTIVE_FILL));
        // Dim text (inactive tabs, "12 blocked") stays readable: WCAG 4.5:1 for small text.
        for row in [Color32::WHITE, rgb(0xF6F8FA), rgb(0x0D1117), Color32::BLACK, rgb(STRIP_FILL)] {
            let p = Palette::on(row);
            let ratio = contrast(luminance(p.dim), luminance(row));
            assert!(ratio >= 4.5, "{row:?}: {ratio}");
        }
    }

    #[test]
    fn icon_plate_only_when_icon_blends_in() {
        let on = |icon: u32, row: u32| contrast(luminance(rgb(icon)), luminance(rgb(row)));
        assert!(on(0xFFFFFF, 0xFFFFFF) < ICON_PLATE_BELOW); // white GitHub icon on a white page
        assert!(on(0x000000, 0x0D1117) < ICON_PLATE_BELOW); // black icon on a dark row
        assert!(on(0xE00000, 0x0F0F0F) > ICON_PLATE_BELOW); // red YouTube icon on its dark page
        assert!(on(0xE00000, 0xFFFFFF) > ICON_PLATE_BELOW); // and on white
    }
}
