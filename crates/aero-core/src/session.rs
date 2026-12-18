//! The open tabs, saved between runs as plain text: one tab per line, "address<TAB>title".
//! Only tabs with a web page are kept; empty "New Tab"s are not worth remembering.

use crate::tabs::TabStrip;

pub fn to_text(tabs: &TabStrip) -> String {
    let mut out = String::new();
    for t in tabs.tabs().iter().filter(|t| is_web(&t.url)) {
        let title: String = t.title.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        if t.pinned { out.push_str("pin\t"); }
        out.push_str(&format!("{}\t{}\n", t.url, title));
    }
    out
}

/// The saved tabs as (address, title), oldest first. Lines that aren't a web address are skipped.
pub fn from_text(text: &str) -> Vec<(String, String)> {
    entries(text).into_iter().map(|(url, title, _)| (url, title)).collect()
}

pub fn entries(text: &str) -> Vec<(String, String, bool)> {
    text.lines()
        .filter_map(|line| {
            let pinned = line.starts_with("pin\t");
            let line = line.strip_prefix("pin\t").unwrap_or(line);
            let (url, title) = line.split_once('\t').unwrap_or((line, ""));
            is_web(url).then(|| (url.to_owned(), title.to_owned(), pinned))
        })
        .collect()
}

/// Old sessions had no window header. Leave the blank tab active for lazy loading.
pub fn windows(text: &str) -> Vec<(Option<[i32; 4]>, TabStrip)> {
    let mut windows = Vec::new();
    let mut bounds = None;
    let mut strip = TabStrip::new();
    let finish = |mut tabs: TabStrip, bounds| {
        let blank = tabs.tabs().iter().find(|t| t.url.is_empty()).unwrap().id;
        tabs.move_tab(blank, tabs.len());
        tabs.activate(blank);
        (bounds, tabs)
    };
    for line in text.lines() {
        if let Some(coords) = line.strip_prefix("#window\t") {
            if strip.len() > 1 { windows.push(finish(std::mem::take(&mut strip), bounds)); }
            bounds = coords.split('\t').map(str::parse).collect::<Result<Vec<i32>, _>>().ok().and_then(|v| v.try_into().ok());
        } else if let Some((url, title, pinned)) = entries(line).pop() {
            let title = if title.trim().is_empty() { crate::address::display_parts(&url).0 } else { title };
            let id = strip.open(&title, &url);
            if pinned { strip.toggle_pin(id); }
        }
    }
    if strip.len() > 1 { windows.push(finish(strip, bounds)); }
    windows
}

fn is_web(url: &str) -> bool {
    (url.starts_with("https://") || url.starts_with("http://")) && !url.contains(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_and_pins_survive_restart() {
        let mut tabs = TabStrip::new();
        let first = tabs.open("a", "https://a.example");
        let second = tabs.open("b", "https://b.example");
        tabs.toggle_pin(second);
        tabs.move_tab(first, 0);
        let saved = format!("#window\t-900\t10\t-100\t600\n{}#window\tbroken\nhttps://c.example\tc\n", to_text(&tabs));
        let restored = windows(&saved);
        assert_eq!(restored.len(), 2);
        assert_eq!(restored[0].0, Some([-900, 10, -100, 600]));
        assert_eq!(restored[1].0, None);
        let mut tabs = windows(&saved).remove(0).1;
        assert_eq!(tabs.tabs()[0].title, "b");
        assert!(tabs.tabs()[0].pinned);
        assert!(tabs.active().unwrap().url.is_empty());
        tabs.close(tabs.tabs()[0].id);
        tabs.reopen();
        assert!(tabs.tabs()[0].pinned);
    }

    #[test]
    fn saved_tabs_come_back() {
        let mut tabs = TabStrip::new();
        tabs.open("Wiki\tpedia\n", "https://wikipedia.org/");
        tabs.open("Script", "javascript:alert(1)");
        tabs.open("Example", "http://example.com/a b");
        tabs.open("News", "https://news.ycombinator.com/");
        let text = to_text(&tabs);
        assert_eq!(
            from_text(&text),
            vec![
                ("https://wikipedia.org/".to_owned(), "Wiki pedia ".to_owned()),
                ("https://news.ycombinator.com/".to_owned(), "News".to_owned()),
            ]
        );
        assert!(from_text("garbage\n\nfile:///c:/x\tx").is_empty());
    }
}
