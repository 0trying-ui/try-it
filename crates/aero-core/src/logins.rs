//! Saved logins: reading a browser's exported CSV file, and finding the ones for a site.

use std::collections::HashMap;

#[derive(Clone, PartialEq)]
pub struct Login {
    /// "https://example.com": scheme, host and port, no path.
    pub origin: String,
    pub user: String,
    pub password: String,
}

/// Scheme, host and port of an address Aero may fill passwords on: https, or this PC itself.
pub fn safe_origin(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let host = rest.split(['/', '?', '#', '\\']).next()?.to_ascii_lowercase();
    let scheme = scheme.to_ascii_lowercase();
    let name = host.split(':').next()?;
    let ok = !name.is_empty() && !host.contains('@') && (scheme == "https" || (scheme == "http" && matches!(name, "localhost" | "127.0.0.1")));
    let host = if scheme == "https" { host.strip_suffix(":443").unwrap_or(&host) } else { host.strip_suffix(":80").unwrap_or(&host) };
    ok.then(|| format!("{scheme}://{host}"))
}

/// The logins saved for `origin`. Only the same site, with or without "www.", never a subdomain.
pub fn for_origin<'a>(logins: &'a [Login], origin: &str) -> Vec<&'a Login> {
    let bare = |o: &str| o.replacen("://www.", "://", 1);
    let want = bare(origin);
    logins.iter().filter(|l| bare(&l.origin) == want).collect()
}

/// Adds `new` logins; one for the same site and name replaces the old one.
pub fn merge(logins: &mut Vec<Login>, new: Vec<Login>) {
    let mut at: HashMap<(String, String), usize> = logins.iter().enumerate().map(|(i, l)| ((l.origin.clone(), l.user.clone()), i)).collect();
    for l in new {
        let key = (l.origin.clone(), l.user.clone());
        match at.get(&key) {
            Some(&i) => logins[i] = l,
            None => {
                at.insert(key, logins.len());
                logins.push(l);
            }
        }
    }
}

/// Reads an exported CSV (Firefox's; Chrome's has the same column names). `None` if it isn't
/// one. Entries without a password, or for addresses Aero won't fill, are left out.
pub fn from_csv(text: &str) -> Option<Vec<Login>> {
    let mut rows = rows(text.trim_start_matches('\u{feff}')).into_iter();
    let head = rows.next()?;
    let col = |name: &str| head.iter().position(|h| h.trim().eq_ignore_ascii_case(name));
    let (url, user, password) = (col("url")?, col("username")?, col("password")?);
    Some(
        rows.filter_map(|r| {
            let password = r.get(password).filter(|p| !p.is_empty())?.clone();
            Some(Login { origin: safe_origin(r.get(url)?)?, user: r.get(user)?.clone(), password })
        })
        .collect(),
    )
}

pub fn to_csv(logins: &[Login]) -> String {
    let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut out = String::from("\"url\",\"username\",\"password\"\n");
    for l in logins {
        out.push_str(&format!("{},{},{}\n", q(&l.origin), q(&l.user), q(&l.password)));
    }
    out
}

/// Splits CSV text into rows of fields; quoted fields may hold commas, line breaks and "".
fn rows(text: &str) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut field, mut quoted) = (Vec::new(), Vec::new(), String::new(), false);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if field.is_empty() => quoted = true,
            ',' if !quoted => row.push(std::mem::take(&mut field)),
            '\r' if !quoted && chars.peek() == Some(&'\n') => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            c => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIREFOX: &str = "\u{feff}\"url\",\"username\",\"password\",\"httpRealm\",\"formActionOrigin\",\"guid\"\r\n\
        \"https://shop.example.com\",\"sam@example.com\",\"a,\"\"b\"\"\nc\",,\"https://shop.example.com\",\"{1}\"\r\n\
        \"http://plain.example.com\",\"sam\",\"x\",,,\"{2}\"\r\n\
        \"https://empty.example.com\",\"sam\",\"\",,,\"{3}\"\r\n";

    #[test]
    fn reads_firefox_export_and_round_trips() {
        let logins = from_csv(FIREFOX).unwrap();
        assert_eq!(logins.len(), 1); // not the http one, not the empty one
        assert_eq!((logins[0].user.as_str(), logins[0].password.as_str()), ("sam@example.com", "a,\"b\"\nc"));
        assert!(from_csv(&to_csv(&logins)).unwrap() == logins);
        assert!(from_csv("name,color\nx,y\n").is_none() && from_csv("").is_none());
    }

    #[test]
    fn only_the_same_site_gets_a_login() {
        let l = from_csv(FIREFOX).unwrap();
        let n = |u: &str| safe_origin(u).map_or(0, |o| for_origin(&l, &o).len());
        assert_eq!(n("https://shop.example.com/login?x=1"), 1);
        assert_eq!(n("https://WWW.shop.example.com:443/"), 1);
        for bad in [
            "http://shop.example.com/", "https://example.com/", "https://evil.shop.example.com/", "https://shop.example.com.evil.com/",
            "https://shop.example.com:8443/", "https://shop.example.com@evil.com/", "https://evil.com\\@shop.example.com/", "data:text/html,x",
        ] {
            assert_eq!(n(bad), 0, "{bad}");
        }
    }

    #[test]
    fn importing_again_replaces_the_old_password() {
        let mut all = from_csv(FIREFOX).unwrap();
        let mut changed = all.clone();
        changed[0].password = "new".into();
        merge(&mut all, changed);
        assert_eq!((all.len(), all[0].password.as_str()), (1, "new"));
    }
}
