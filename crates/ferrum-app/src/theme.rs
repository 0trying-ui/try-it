//! Colours, sizes and fonts for Ferrum's dark theme (from design/components/current-design.png).

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId};
use std::sync::Arc;

pub fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

// Search bar
pub const BAR_FILL: u32 = 0x1A1B1F;
pub const BAR_BORDER: u32 = 0x2C2D33;
pub const BAR_TEXT: u32 = 0x8B8B94;

// Tab strip
pub const STRIP_FILL: u32 = 0x141518;
pub const TAB_ACTIVE_FILL: u32 = 0x26272C;
pub const TAB_HOVER_FILL: u32 = 0x1D1E22;
pub const TAB_TEXT: u32 = 0x8B8B94;
pub const TAB_ACTIVE_TEXT: u32 = 0xF4F4F5;

// Window buttons (macOS colours, Windows order)
pub const BTN_MIN: u32 = 0xFEBC2E;
pub const BTN_MAX: u32 = 0x28C840;
pub const BTN_CLOSE: u32 = 0xFF5F57;
pub const BTN_INACTIVE: u32 = 0x3A3B40;


// Layout, in points
pub const PAD: f32 = 24.0; // room around the block for its shadow
pub const BLOCK_W: f32 = 640.0;
pub const BTN_D: f32 = 14.0;
pub const BTN_GAP: f32 = 9.0;
pub const BTN_ROW_GAP: f32 = 10.0;
pub const BAR_H: f32 = 56.0;
pub const STRIP_H: f32 = 46.0;
pub const RADIUS: u8 = 16;

pub const WINDOW_W: f32 = BLOCK_W + 2.0 * PAD;
pub const WINDOW_H: f32 = PAD + BTN_D + BTN_ROW_GAP + BAR_H + STRIP_H + PAD + 8.0;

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

/// A stable colour for a site's letter tile, picked from its title.
pub fn tile_color(seed: &str) -> Color32 {
    const PALETTE: [u32; 8] =
        [0xC2410C, 0x0EA5E9, 0x16A34A, 0xEA580C, 0x7C3AED, 0x2563EB, 0xCA8A04, 0xDB2777];
    let h = seed.bytes().fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    rgb(PALETTE[(h as usize) % PALETTE.len()])
}
