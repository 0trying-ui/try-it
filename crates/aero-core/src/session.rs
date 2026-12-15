//! The open tabs, saved between runs as plain text: one tab per line, "address<TAB>title".
//! Only tabs with a web page are kept; empty "New Tab"s are not worth remembering.

use crate::tabs::TabStrip;

pub fn to_text(tabs: &TabStrip) -> String {
    let mut out = String::new();
    for t in tabs.tabs().iter().filter(|t| is_web(&t.url)) {
        let title: String = t.title.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        out.push_str(&format!("{}\t{}\n", t.url, title));
    }
    out
}

/// The saved tabs as (address, title), oldest first. Lines that aren't a web address are skipped.
pub fn from_text(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let (url, title) = line.split_once('\t').unwrap_or((line, ""));
            is_web(url).then(|| (url.to_owned(), title.to_owned()))
        })
        .collect()
}

fn is_web(url: &str) -> bool {
    (url.starts_with("https://") || url.starts_with("http://")) && !url.contains(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    use super::*;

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
