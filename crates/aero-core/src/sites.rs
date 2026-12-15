//! Sites you've visited, so the search bar can finish their names as you type. Saved as plain
//! text, one site per line: "visits<TAB>host". Only site names are kept, not pages.

use crate::address::{display_parts, resolve};

/// Most sites remembered; the least visited go first.
const MAX: usize = 2000;

#[derive(Debug, Default)]
pub struct Sites {
    list: Vec<(u32, String)>,
}

impl Sites {
    pub fn from_text(text: &str) -> Self {
        let list = text.lines().filter_map(|l| l.split_once('\t')).filter_map(|(n, h)| Some((n.parse().ok()?, h.to_owned())));
        Self { list: list.collect() }
    }

    pub fn to_text(&self) -> String {
        self.list.iter().map(|(n, h)| format!("{n}\t{h}\n")).collect()
    }

    /// Counts a visit. Skips addresses that typing the site's name alone wouldn't open again.
    pub fn visit(&mut self, url: &str) -> bool {
        let host = display_parts(url).0.to_ascii_lowercase();
        let scheme = |u: &str| u.split_once("://").map(|s| s.0.to_owned());
        if !url.starts_with("http") || !host.contains(['.', ':']) || resolve(&host, "").and_then(|u| scheme(&u)) != scheme(url) {
            return false;
        }
        match self.list.iter_mut().find(|s| s.1 == host) {
            Some(s) => s.0 = s.0.saturating_add(1),
            None => {
                if self.list.len() >= MAX {
                    if let Some(i) = (0..self.list.len()).min_by_key(|&i| self.list[i].0) {
                        self.list.remove(i);
                    }
                }
                self.list.push((1, host));
            }
        }
        true
    }

    /// The rest of the most visited site starting with `typed`: "you" → "tube.com".
    pub fn complete(&self, typed: &str) -> Option<&str> {
        let t = typed.to_ascii_lowercase();
        if t.is_empty() {
            return None;
        }
        let best = self.list.iter().filter(|s| s.1.len() > t.len() && s.1.starts_with(&t)).max_by_key(|s| s.0)?;
        Some(&best.1[t.len()..])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finishes_the_most_visited_match() {
        let mut s = Sites::default();
        assert_eq!(s.complete("y"), None);
        s.visit("https://www.yourblog.com/post");
        s.visit("https://www.youtube.com/");
        s.visit("https://www.youtube.com/watch?v=1");
        assert_eq!(s.complete("You"), Some("tube.com"));
        assert_eq!(s.complete("your"), Some("blog.com"));
        assert_eq!(s.complete("youtube.com"), None);
        assert_eq!(s.complete(""), None);
        assert_eq!(Sites::from_text(&s.to_text()).complete("you"), Some("tube.com"));
    }

    #[test]
    fn skips_what_its_name_would_not_open() {
        let mut s = Sites::default();
        assert!(!s.visit("http://plain.example.com/")); // typed, it would open https
        assert!(!s.visit("about:blank") && !s.visit("data:text/html,x") && !s.visit(""));
        assert!(s.visit("http://127.0.0.1:8123/a"));
    }
}
