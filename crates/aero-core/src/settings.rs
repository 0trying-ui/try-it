//! What you chose in Aero's settings, saved as "name=value" lines.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    pub const OPTIONS: [(Self, &'static str); 3] = [
        (Self::System, "System"), (Self::Light, "Light"), (Self::Dark, "Dark"),
    ];
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// How much the background picture is darkened. Light pictures get at least what their text needs.
    pub dim: f32,
    /// Which part of the picture shows: 0 = its top (or left), 1 = its bottom (or right).
    pub at: f32,
    /// Use software rendering and release idle pages sooner, starting next launch.
    pub low_memory: bool,
    /// Which of [`SEARCH`] looks up what you type.
    pub search: usize,
    /// Last time's tabs come back when Aero starts.
    pub restore: bool,
    pub block_ads: bool,
    /// Offer to save the password after you log in somewhere.
    pub save_logins: bool,
    /// Width of an extension's side panel.
    pub side_w: f32,
    pub appearance: Appearance,
    pub page_colors: bool,
    pub animations: bool,
    pub remember_sites: bool,
    /// The side panel shows Claude rather than ChatGPT.
    pub claude: bool,
    /// Reading mode's look, an index into [`READING`].
    pub reading: usize,
}

pub const SIDE_W: std::ops::RangeInclusive<f32> = 320.0..=800.0;

/// Search engines: name, and the address the search words go after.
pub const SEARCH: [(&str, &str); 3] = [
    ("Google", "https://www.google.com/search?q="),
    ("DuckDuckGo", "https://duckduckgo.com/?q="),
    ("Bing", "https://www.bing.com/search?q="),
];

/// Reading mode's looks: warm paper, Aero's own theme, plain white.
pub const READING: [&str; 3] = ["Paper", "Theme", "White"];

pub const MAX_DIM: f32 = 0.9;

impl Default for Settings {
    fn default() -> Self {
        Self { dim: 0.55, at: 0.5, low_memory: false, search: 0, restore: true, block_ads: true, save_logins: true, side_w: 400.0, appearance: Appearance::System, page_colors: true, animations: true, remember_sites: true, claude: false, reading: 0 }
    }
}

impl Settings {
    /// Anything missing or unreadable keeps its default.
    pub fn from_text(text: &str) -> Self {
        let mut s = Self::default();
        for (name, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let number = value.trim().parse::<f32>().ok().filter(|n| n.is_finite());
            match (name.trim(), number) {
                ("appearance", _) => s.appearance = Appearance::OPTIONS.into_iter()
                    .find(|(_, label)| *label == value.trim()).map_or(Appearance::System, |(mode, _)| mode),
                ("page_colors", _) => s.page_colors = value.trim() != "false",
                ("animations", _) => s.animations = value.trim() != "false",
                ("remember_sites", _) => s.remember_sites = value.trim() != "false",
                ("panel", _) => s.claude = value.trim() == "Claude",
                ("dim", Some(n)) => s.dim = n.clamp(0.0, MAX_DIM),
                ("at", Some(n)) => s.at = n.clamp(0.0, 1.0),
                ("side_w", Some(n)) => s.side_w = n.clamp(*SIDE_W.start(), *SIDE_W.end()),
                ("low_memory", _) => s.low_memory = value.trim() == "true",
                ("search", _) => s.search = SEARCH.iter().position(|e| e.0 == value.trim()).unwrap_or(0),
                ("restore", _) => s.restore = value.trim() != "false",
                ("save_logins", _) => s.save_logins = value.trim() != "false",
                ("reading", _) => s.reading = READING.iter().position(|r| *r == value.trim()).unwrap_or(0),
                ("block_ads", _) => s.block_ads = value.trim() != "false",
                _ => {}
            }
        }
        s
    }

    pub fn to_text(&self) -> String {
        let Self { dim, at, low_memory, search, restore, block_ads, save_logins, side_w, appearance, page_colors, animations, remember_sites, claude, reading } = self;
        let appearance = Appearance::OPTIONS.into_iter().find(|(mode, _)| mode == appearance).unwrap().1;
        format!("dim={dim}\nat={at}\nlow_memory={low_memory}\nsearch={}\nrestore={restore}\nblock_ads={block_ads}\nsave_logins={save_logins}\nside_w={side_w}\nappearance={appearance}\npage_colors={page_colors}\nanimations={animations}\nremember_sites={remember_sites}\npanel={}\nreading={}\n", SEARCH[*search].0, if *claude { "Claude" } else { "ChatGPT" }, READING[*reading])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_back_and_bad_ones_are_ignored() {
        let s = Settings { dim: 0.7, at: 0.25, low_memory: true, search: 1, restore: false, block_ads: false, save_logins: false, side_w: 512.5, appearance: Appearance::Light, page_colors: false, animations: false, remember_sites: false, claude: true, reading: 2 };
        assert_eq!(Settings::from_text(&s.to_text()), s);
        assert_eq!(Settings::from_text("dim=NaN\nat=oops\nlow_memory=maybe\nsearch=Nope\nrestore=\nnew=1\njunk"), Settings::default());
        assert_eq!(Settings::from_text("dim=3\nat=9"), Settings { dim: MAX_DIM, at: 1.0, ..Settings::default() });
    }
}
