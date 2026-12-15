//! What you chose in Aero's settings, saved as "name=value" lines.

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// How much the background picture is darkened. Light pictures get at least what their text needs.
    pub dim: f32,
    /// Which part of the picture shows: 0 = its top (or left), 1 = its bottom (or right).
    pub at: f32,
    /// Pages are drawn without the graphics card. Used from the next start.
    pub low_memory: bool,
}

pub const MAX_DIM: f32 = 0.9;

impl Default for Settings {
    fn default() -> Self {
        Self { dim: 0.55, at: 0.5, low_memory: false }
    }
}

impl Settings {
    /// Anything missing or unreadable keeps its default.
    pub fn from_text(text: &str) -> Self {
        let mut s = Self::default();
        for (name, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let number = value.trim().parse::<f32>().ok().filter(|n| n.is_finite());
            match (name.trim(), number) {
                ("dim", Some(n)) => s.dim = n.clamp(0.0, MAX_DIM),
                ("at", Some(n)) => s.at = n.clamp(0.0, 1.0),
                ("low_memory", _) => s.low_memory = value.trim() == "true",
                _ => {}
            }
        }
        s
    }

    pub fn to_text(&self) -> String {
        format!("dim={}\nat={}\nlow_memory={}\n", self.dim, self.at, self.low_memory)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_back_and_bad_ones_are_ignored() {
        let s = Settings { dim: 0.7, at: 0.25, low_memory: true };
        assert_eq!(Settings::from_text(&s.to_text()), s);
        assert_eq!(Settings::from_text("dim=NaN\nat=oops\nlow_memory=maybe\nnew=1\njunk"), Settings::default());
        assert_eq!(Settings::from_text("dim=3\nat=9"), Settings { dim: MAX_DIM, at: 1.0, low_memory: false });
    }
}
