//! Pages you've opened, newest first, for the list under the search bar. Saved as plain text,
//! one page per line: "unix seconds<TAB>address<TAB>title".

/// Most pages remembered; the oldest go first.
const MAX: usize = 3000;

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub at: u64,
    pub url: String,
    pub title: String,
}

#[derive(Debug, Default)]
pub struct History {
    list: Vec<Entry>,
}

impl History {
    pub fn from_text(text: &str) -> Self {
        let list = text.lines().filter_map(|l| {
            let mut p = l.splitn(3, '\t');
            Some(Entry { at: p.next()?.parse().ok()?, url: p.next()?.to_owned(), title: p.next().unwrap_or("").to_owned() })
        });
        Self { list: list.collect() }
    }

    pub fn to_text(&self) -> String {
        self.list.iter().map(|e| format!("{}\t{}\t{}\n", e.at, e.url, e.title)).collect()
    }

    /// A page opened: it goes to the top, once. Only web pages are kept.
    pub fn visit(&mut self, url: &str, title: &str, at: u64) -> bool {
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return false;
        }
        let old = self.list.iter().position(|e| e.url == url).map(|i| self.list.remove(i));
        let title = clean(if title.trim().is_empty() { old.as_ref().map_or("", |e| e.title.as_str()) } else { title });
        self.list.insert(0, Entry { at, url: url.to_owned(), title });
        self.list.truncate(MAX);
        true
    }

    /// The page's title arrived after it opened.
    pub fn retitle(&mut self, url: &str, title: &str) -> bool {
        match self.list.iter_mut().find(|e| e.url == url) {
            Some(e) if !title.trim().is_empty() && e.title != clean(title) => {
                e.title = clean(title);
                true
            }
            _ => false,
        }
    }

    pub fn remove(&mut self, url: &str) {
        self.list.retain(|e| e.url != url);
    }

    pub fn clear(&mut self) {
        self.list.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Up to `n` pages whose title or address has every word typed, newest first.
    pub fn find(&self, typed: &str, n: usize) -> Vec<&Entry> {
        let words: Vec<String> = typed.split_whitespace().map(str::to_lowercase).collect();
        self.list
            .iter()
            .filter(|e| {
                let (title, url) = (e.title.to_lowercase(), e.url.to_lowercase());
                words.iter().all(|w| title.contains(w.as_str()) || url.contains(w.as_str()))
            })
            .take(n)
            .collect()
    }
}

/// Titles are kept on one line.
fn clean(title: &str) -> String {
    title.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// When, said briefly as in the list: "14:02" today, "Yesterday", "Tue" this week, "12 Dec" before.
/// Times are seconds since 1970 in local time.
pub fn when(at: u64, now: u64) -> String {
    let (day, today) = (at / 86_400, now / 86_400);
    if day == today {
        return format!("{:02}:{:02}", at % 86_400 / 3600, at % 3600 / 60);
    }
    if day + 1 == today {
        return "Yesterday".into();
    }
    if day + 7 > today {
        return ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][(day % 7) as usize].into();
    }
    // Days to month and day (Howard Hinnant's civil_from_days).
    let z = day as i64 + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{d} {}", months[(m - 1) as usize])
}

/// A date and time as seconds since 1970 (days_from_civil, the inverse of the above).
pub fn seconds(year: u16, month: u16, day: u16, hour: u16, minute: u16, second: u16) -> u64 {
    let (y, m) = (year as i64 - (month <= 2) as i64, month as i64);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    (days * 86_400 + hour as i64 * 3600 + minute as i64 * 60 + second as i64).max(0) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_first_once_and_narrowed_by_words() {
        let mut h = History::default();
        assert!(h.visit("https://en.wikipedia.org/wiki/Cat", "Cat - Wikipedia", 10));
        assert!(h.visit("https://github.com/0trying-ui/try-it", "", 20));
        assert!(h.retitle("https://github.com/0trying-ui/try-it", "GitHub  ·\n try-it"));
        assert!(!h.visit("about:blank", "x", 30) && !h.visit("chrome-extension://a/b", "x", 30));
        h.visit("https://en.wikipedia.org/wiki/Cat", "", 40);
        let all: Vec<_> = h.find("", 10).iter().map(|e| (e.at, e.title.as_str())).collect();
        assert_eq!(all, [(40, "Cat - Wikipedia"), (20, "GitHub · try-it")]);
        assert_eq!(h.find("WIKI cat", 10).len(), 1);
        assert_eq!(h.find("github dog", 10).len(), 0);
        let again = History::from_text(&h.to_text());
        assert_eq!(again.find("", 10), h.find("", 10));
        h.remove("https://en.wikipedia.org/wiki/Cat");
        assert_eq!(h.find("", 10).len(), 1);
    }

    #[test]
    fn says_when_briefly() {
        let now = 20_440 * 86_400 + 15 * 3600; // Thu 18 Dec 2025, 15:00
        assert_eq!(when(now - 3600 + 120, now), "14:02");
        assert_eq!(when(now - 86_400, now), "Yesterday");
        assert_eq!(when(now - 3 * 86_400, now), "Mon");
        assert_eq!(when(now - 30 * 86_400, now), "18 Nov");
        assert_eq!(when(0, now), "1 Jan");
    }

    #[test]
    fn dates_to_seconds() {
        assert_eq!(seconds(2025, 12, 18, 15, 0, 0), 20_440 * 86_400 + 15 * 3600);
        assert_eq!(seconds(1970, 1, 1, 0, 0, 7), 7);
        assert_eq!(when(seconds(2024, 2, 29, 9, 5, 0), seconds(2026, 1, 1, 0, 0, 0)), "29 Feb");
    }
}
