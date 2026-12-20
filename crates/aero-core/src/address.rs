//! What the search bar does with typed text: open it as an address, or search for it.

/// Site shortcuts: a short word before a search searches that site ("yt cats"): word, site, address.
/// No one-letter words: "r language" or "w hotel" are ordinary searches.
pub const SHORTCUTS: [(&str, &str, &str); 5] = [
    ("yt", "YouTube", "https://www.youtube.com/results?search_query="),
    ("wiki", "Wikipedia", "https://en.wikipedia.org/w/index.php?search="),
    ("gh", "GitHub", "https://github.com/search?q="),
    ("maps", "Google Maps", "https://www.google.com/maps/search/?api=1&query="),
    ("reddit", "Reddit", "https://www.reddit.com/search/?q="),
];

/// The site a shortcut in `text` searches, its address, and the words to search for.
pub fn shortcut(text: &str) -> Option<(&'static str, &'static str, &str)> {
    let (word, rest) = text.trim_start().split_once(char::is_whitespace)?;
    let rest = rest.trim();
    let (_, site, url) = SHORTCUTS.iter().find(|(w, ..)| w.eq_ignore_ascii_case(word))?;
    (!rest.is_empty()).then_some((*site, *url, rest))
}

/// Turns typed text into the URL to open, or `search` (see [`crate::settings::SEARCH`]) with the
/// text after it. `None` for blank input.
pub fn resolve(input: &str, search: &str) -> Option<String> {
    let text = input.trim();
    if text.is_empty() {
        return None;
    }
    if text.contains("://") || text.starts_with("about:") || text.starts_with("data:") {
        return Some(text.to_owned());
    }
    if let Some((_, url, words)) = shortcut(text) {
        return Some(format!("{url}{}", encode(words)));
    }
    if !text.contains(char::is_whitespace) && looks_like_host(text) {
        let host = text.split(['/', '?', '#']).next().unwrap_or(text);
        let name = host.split(':').next().unwrap_or(host);
        let local = name == "localhost" || name.parse().is_ok_and(|ip: std::net::Ipv4Addr| ip.is_loopback());
        return Some(format!("{}://{text}", if local { "http" } else { "https" }));
    }
    Some(format!("{search}{}", encode(text)))
}

/// "example.com/x", "localhost:3000", "10.0.0.1": a dot or port in the host part, or localhost.
fn looks_like_host(text: &str) -> bool {
    let host = text.split(['/', '?', '#']).next().unwrap_or("");
    let name = host.split(':').next().unwrap_or("");
    let port_ok = host.split(':').nth(1).is_none_or(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    port_ok
        && (name == "localhost"
            || (name.contains('.')
                && !name.starts_with('.')
                && !name.ends_with('.')
                && name.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '-')))
}

/// Query-string encoding: spaces become `+`, anything not plain ASCII becomes %XX.
pub fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Splits a URL for the address pill: the host (shown bright) and the rest (shown dim).
/// "https://www.example.com/a?b" → ("example.com", "/a?b"). The scheme and "www." are hidden, and
/// so is a login before "@": "google.com@evil.com" is evil.com, and must look like it.
pub fn display_parts(url: &str) -> (String, String) {
    let (web, rest) = url.split_once("://").map_or((false, url), |(_, r)| (true, r));
    let cut = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, path) = rest.split_at(cut);
    let host = if web { host.rsplit('@').next().unwrap_or(host) } else { host };
    let host = host.strip_prefix("www.").unwrap_or(host);
    (host.to_owned(), if path == "/" { String::new() } else { path.to_owned() })
}

/// Cuts a site name that's too long at its start, where a fake site puts the real one's name:
/// "accounts.google.com.evil.example" → "….evil.example".
pub fn keep_end(host: &str, fits: impl Fn(&str) -> bool) -> String {
    if fits(host) {
        return host.to_owned();
    }
    let starts: Vec<usize> = host.char_indices().map(|(i, _)| i).skip(1).collect();
    let i = starts.partition_point(|&s| !fits(&format!("…{}", &host[s..])));
    format!("…{}", starts.get(i).map_or("", |&s| &host[s..]))
}

#[cfg(test)]
mod tests {
    #[test]
    fn site_shortcuts_search_that_site() {
        use super::{resolve, shortcut};
        let g = "https://www.google.com/search?q=";
        assert_eq!(resolve("yt cats playing", g).as_deref(), Some("https://www.youtube.com/results?search_query=cats+playing"));
        assert_eq!(resolve("Wiki  Bauhaus ", g).as_deref(), Some("https://en.wikipedia.org/w/index.php?search=Bauhaus"));
        assert_eq!(resolve("r language", g).as_deref(), Some("https://www.google.com/search?q=r+language"));
        assert_eq!(resolve("yt", g).as_deref(), Some("https://www.google.com/search?q=yt")); // nothing to search for
        assert_eq!(resolve("ytcats", g).as_deref(), Some("https://www.google.com/search?q=ytcats"));
        assert_eq!(shortcut("gh aero").map(|s| s.0), Some("GitHub"));
    }

    use super::*;

    const SEARCH: &str = crate::settings::SEARCH[0].1;

    fn resolve(text: &str) -> Option<String> {
        super::resolve(text, SEARCH)
    }

    #[test]
    fn addresses_open_directly() {
        assert_eq!(resolve("example.com").as_deref(), Some("https://example.com"));
        assert_eq!(resolve(" news.ycombinator.com/item?id=1 ").as_deref(), Some("https://news.ycombinator.com/item?id=1"));
        assert_eq!(resolve("http://x.org").as_deref(), Some("http://x.org"));
        assert_eq!(resolve("localhost:3000").as_deref(), Some("http://localhost:3000"));
        assert_eq!(resolve("127.0.0.1:8080/a").as_deref(), Some("http://127.0.0.1:8080/a"));
        assert_eq!(resolve("about:blank").as_deref(), Some("about:blank"));
        // Only this PC itself may skip https.
        assert_eq!(resolve("127.evil.com").as_deref(), Some("https://127.evil.com"));
        assert_eq!(resolve("localhost.evil.com").as_deref(), Some("https://localhost.evil.com"));
    }

    #[test]
    fn everything_else_is_searched() {
        assert_eq!(resolve("hth").as_deref(), Some("https://www.google.com/search?q=hth"));
        assert_eq!(resolve("miso ramen").as_deref(), Some("https://www.google.com/search?q=miso+ramen"));
        assert_eq!(resolve("c++ & rust").as_deref(), Some("https://www.google.com/search?q=c%2B%2B+%26+rust"));
        assert_eq!(resolve("привет").as_deref(), Some("https://www.google.com/search?q=%D0%BF%D1%80%D0%B8%D0%B2%D0%B5%D1%82"));
        assert_eq!(resolve("e.g. this"), Some(format!("{SEARCH}e.g.+this")));
        assert_eq!(resolve("   "), None);
    }

    #[test]
    fn display_hides_scheme_and_www() {
        assert_eq!(display_parts("https://www.google.com/search?q=hth"), ("google.com".into(), "/search?q=hth".into()));
        assert_eq!(display_parts("https://example.com/"), ("example.com".into(), String::new()));
        assert_eq!(display_parts("about:blank"), ("about:blank".into(), String::new()));
    }

    #[test]
    fn a_fake_site_cannot_show_a_real_ones_name() {
        assert_eq!(display_parts("https://google.com:pass@evil.com/x"), ("evil.com".into(), "/x".into()));
        assert_eq!(display_parts("https://evil.com/@google.com").0, "evil.com");
        let short = |s: &str| s.chars().count() <= 14;
        assert_eq!(keep_end("accounts.google.com.evil.example", short), "….evil.example");
        assert_eq!(keep_end("example.com", short), "example.com");
        assert_eq!(keep_end("example.com", |_| false), "…");
    }
}
