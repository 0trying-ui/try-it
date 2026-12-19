//! Bookmarks, in the order of the row under the page's row, and how far each site is zoomed.
//! Both are saved as plain text: "address<TAB>name" and "site<TAB>percent", one per line.

use crate::address::display_parts;

#[derive(Debug, Clone, PartialEq)]
pub struct Bookmark {
    pub url: String,
    pub name: String,
}

#[derive(Debug, Default)]
pub struct Bookmarks {
    pub list: Vec<Bookmark>,
}

impl Bookmarks {
    pub fn from_text(text: &str) -> Self {
        let list = text.lines().filter_map(|l| l.split_once('\t')).map(|(u, n)| Bookmark { url: u.to_owned(), name: n.to_owned() });
        Self { list: list.collect() }
    }

    pub fn to_text(&self) -> String {
        self.list.iter().map(|b| format!("{}\t{}\n", b.url, b.name)).collect()
    }

    pub fn has(&self, url: &str) -> bool {
        self.list.iter().any(|b| b.url == url)
    }

    /// Ctrl+D: keeps the page, named after its title, or lets it go. Returns whether it's kept now.
    pub fn toggle(&mut self, url: &str, title: &str) -> bool {
        if self.has(url) {
            self.list.retain(|b| b.url != url);
            return false;
        }
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return false;
        }
        self.list.push(Bookmark { url: url.to_owned(), name: short_name(title, url) });
        true
    }
}

/// A short name for the row: the title's first part ("Cat - Wikipedia" → "Cat"), or the site.
pub fn short_name(title: &str, url: &str) -> String {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let first = [" - ", " | ", " · ", " — ", " – "].iter().filter_map(|s| title.split_once(s)).map(|p| p.0).min_by_key(|p| p.len());
    let name = match first {
        Some(p) if p.chars().count() >= 3 => p,
        _ => &title,
    };
    if name.is_empty() { display_parts(url).0 } else { name.to_owned() }
}

/// Zoom per site, in percent; sites at 100% aren't listed.
#[derive(Debug, Default)]
pub struct Zooms {
    list: Vec<(String, u32)>,
}

/// The steps Ctrl + and Ctrl − go through, as in Edge and Chrome.
pub const STEPS: [u32; 15] = [25, 33, 50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300];

impl Zooms {
    pub fn from_text(text: &str) -> Self {
        Self { list: text.lines().filter_map(|l| l.split_once('\t')).filter_map(|(h, p)| Some((h.to_owned(), p.parse().ok()?))).collect() }
    }

    pub fn to_text(&self) -> String {
        self.list.iter().map(|(h, p)| format!("{h}\t{p}\n")).collect()
    }

    pub fn get(&self, url: &str) -> u32 {
        let host = display_parts(url).0;
        self.list.iter().find(|z| z.0 == host).map_or(100, |z| z.1)
    }

    /// Remembers the site's zoom; returns whether that changed anything.
    pub fn set(&mut self, url: &str, percent: u32) -> bool {
        let host = display_parts(url).0;
        if host.is_empty() || self.get(url) == percent {
            return false;
        }
        self.list.retain(|z| z.0 != host);
        if percent != 100 {
            self.list.push((host, percent));
        }
        true
    }
}

/// One step in or out from `percent`.
pub fn step(percent: u32, bigger: bool) -> u32 {
    if bigger {
        STEPS.iter().copied().find(|&s| s > percent).unwrap_or(STEPS[STEPS.len() - 1])
    } else {
        STEPS.iter().rev().copied().find(|&s| s < percent).unwrap_or(STEPS[0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_and_lets_go() {
        let mut b = Bookmarks::default();
        assert!(b.toggle("https://en.wikipedia.org/wiki/Cat", "Cat - Wikipedia"));
        assert!(b.toggle("https://github.com/", "GitHub"));
        assert!(!b.toggle("about:blank", "Nothing"));
        assert_eq!(b.list[0].name, "Cat");
        let b2 = Bookmarks::from_text(&b.to_text());
        assert_eq!(b2.list, b.list);
        assert!(!b.toggle("https://github.com/", ""));
        assert!(!b.has("https://github.com/"));
    }

    #[test]
    fn short_names() {
        assert_eq!(short_name("GitHub · Change is constant", "https://github.com"), "GitHub");
        assert_eq!(short_name("Hacker News", "https://news.ycombinator.com/"), "Hacker News");
        assert_eq!(short_name("", "https://www.example.com/a"), "example.com");
        assert_eq!(short_name("X - a long site name", "https://x.com"), "X - a long site name");
    }

    #[test]
    fn zoom_per_site_and_steps() {
        let mut z = Zooms::default();
        assert_eq!(z.get("https://example.com/a"), 100);
        assert!(z.set("https://www.example.com/a", 125));
        assert_eq!(z.get("https://example.com/b"), 125);
        assert!(!z.set("https://example.com/", 125));
        assert_eq!(Zooms::from_text(&z.to_text()).get("https://example.com"), 125);
        assert!(z.set("https://example.com/", 100));
        assert!(z.to_text().is_empty());
        assert_eq!((step(100, true), step(100, false), step(300, true), step(25, false), step(120, true)), (110, 90, 300, 25, 125));
    }
}
