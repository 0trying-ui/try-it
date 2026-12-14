//! What the search bar does with typed text: open it as an address, or search Google for it.

const SEARCH: &str = "https://www.google.com/search?q=";

/// Turns typed text into the URL to open. `None` for blank input.
pub fn resolve(input: &str) -> Option<String> {
    let text = input.trim();
    if text.is_empty() {
        return None;
    }
    if text.contains("://") || text.starts_with("about:") || text.starts_with("data:") {
        return Some(text.to_owned());
    }
    if !text.contains(char::is_whitespace) && looks_like_host(text) {
        let host = text.split(['/', '?', '#']).next().unwrap_or(text);
        let local = host.starts_with("localhost") || host.starts_with("127.");
        return Some(format!("{}://{text}", if local { "http" } else { "https" }));
    }
    Some(format!("{SEARCH}{}", encode(text)))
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
fn encode(text: &str) -> String {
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
/// "https://www.example.com/a?b" → ("example.com", "/a?b"). The scheme and "www." are hidden.
pub fn display_parts(url: &str) -> (String, String) {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    let cut = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, path) = rest.split_at(cut);
    (host.to_owned(), if path == "/" { String::new() } else { path.to_owned() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_open_directly() {
        assert_eq!(resolve("example.com").as_deref(), Some("https://example.com"));
        assert_eq!(resolve(" news.ycombinator.com/item?id=1 ").as_deref(), Some("https://news.ycombinator.com/item?id=1"));
        assert_eq!(resolve("http://x.org").as_deref(), Some("http://x.org"));
        assert_eq!(resolve("localhost:3000").as_deref(), Some("http://localhost:3000"));
        assert_eq!(resolve("127.0.0.1:8080/a").as_deref(), Some("http://127.0.0.1:8080/a"));
        assert_eq!(resolve("about:blank").as_deref(), Some("about:blank"));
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
}
