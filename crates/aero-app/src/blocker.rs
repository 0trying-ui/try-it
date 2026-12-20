//! Ad, tracker and cookie-banner blocking: Brave's adblock engine with the EasyList lists.
//! The lists are downloaded (not shipped, so Aero stays small), refreshed every few days and
//! turned into a ready-made engine file, so a normal start only has to load that file.
#![cfg_attr(not(windows), allow(dead_code))] // pages (and so blocking) are Windows-only for now

use adblock::lists::ParseOptions;
use adblock::request::Request;
use adblock::{Engine, FilterSet};
use aero_core::address::display_parts;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Ads, trackers, cookie banners.
const LISTS: [(&str, &str); 3] = [
    ("easylist.txt", "https://easylist.to/easylist/easylist.txt"),
    ("easyprivacy.txt", "https://easylist.to/easylist/easyprivacy.txt"),
    ("cookies.txt", "https://secure.fanboy.co.nz/fanboy-cookiemonster.txt"),
];
const REFRESH: Duration = Duration::from_secs(4 * 24 * 3600);
const ENGINE_FILE: &str = "engine.dat";
const OFF_FILE: &str = "off-sites.txt";
/// Boxes you clicked away (Ctrl+Shift+H): "site<TAB>selector" a line.
const HIDDEN_FILE: &str = "hidden.txt";

pub struct Blocker {
    engine: Option<Engine>,
    /// Off for every site when false.
    pub on: bool,
    /// Sites where the user turned blocking off.
    off: HashSet<String>,
    /// Per site, the boxes you hid yourself; kept also where blocking is off.
    hidden: HashMap<String, Vec<String>>,
    dir: PathBuf,
}

impl Blocker {
    pub fn new(dir: PathBuf) -> Self {
        let off = fs::read_to_string(dir.join(OFF_FILE))
            .map(|s| s.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect())
            .unwrap_or_default();
        let mut hidden: HashMap<String, Vec<String>> = HashMap::new();
        for line in fs::read_to_string(dir.join(HIDDEN_FILE)).unwrap_or_default().lines() {
            if let Some((site, sel)) = line.split_once('\t').filter(|(_, s)| safe_selector(s)) {
                hidden.entry(site.to_owned()).or_default().push(sel.to_owned());
            }
        }
        Self { engine: None, on: true, off, hidden, dir }
    }

    /// CSS for the boxes you hid on the page's site.
    pub fn hidden_css(&self, page_url: &str) -> String {
        let site = display_parts(page_url).0;
        self.hidden.get(&site).into_iter().flatten().map(|s| format!("{s}{{display:none!important}}\n")).collect()
    }

    pub fn hidden_count(&self, page_url: &str) -> usize {
        self.hidden.get(&display_parts(page_url).0).map_or(0, Vec::len)
    }

    /// Keeps a box hidden on the page's site (`hide`), or lets it show again.
    pub fn set_hidden(&mut self, page_url: &str, selector: &str, hide: bool) {
        if !safe_selector(selector) {
            return;
        }
        let list = self.hidden.entry(display_parts(page_url).0).or_default();
        list.retain(|s| s != selector);
        if hide {
            list.push(selector.to_owned());
        }
        self.save_hidden();
    }

    /// Shows every box you hid on the page's site again.
    pub fn clear_hidden(&mut self, page_url: &str) {
        if self.hidden.remove(&display_parts(page_url).0).is_some() {
            self.save_hidden();
        }
    }

    fn save_hidden(&mut self) {
        self.hidden.retain(|_, l| !l.is_empty());
        let mut lines: Vec<String> = self.hidden.iter().flat_map(|(site, l)| l.iter().map(move |s| format!("{site}\t{s}"))).collect();
        lines.sort_unstable();
        let _ = write_atomic(&self.dir.join(HIDDEN_FILE), lines.join("\n").as_bytes());
    }

    /// Takes an engine made by [`load_in_background`].
    pub fn load(&mut self, bytes: &[u8]) {
        let mut engine = Engine::default();
        if engine.deserialize(bytes).is_ok() {
            self.engine = Some(engine);
        }
    }

    pub fn is_off(&self, page_url: &str) -> bool {
        self.off.contains(&display_parts(page_url).0)
    }

    /// Turns blocking off for the page's site, or back on. Returns whether it is now off.
    pub fn toggle(&mut self, page_url: &str) -> bool {
        let site = display_parts(page_url).0;
        let now_off = !self.off.remove(&site);
        if now_off {
            self.off.insert(site);
        }
        let mut list: Vec<&str> = self.off.iter().map(String::as_str).collect();
        list.sort_unstable();
        let _ = write_atomic(&self.dir.join(OFF_FILE), list.join("\n").as_bytes());
        now_off
    }

    /// `kind` is an adblock request type: "script", "image", "subdocument", "xmlhttprequest"...
    pub fn should_block(&self, url: &str, page_url: &str, kind: &str) -> bool {
        let Some(engine) = &self.engine else { return false };
        if !self.on || self.is_off(page_url) {
            return false;
        }
        Request::new(url, page_url, kind, "get").is_ok_and(|r| engine.check_network_request(&r).should_block())
    }

    /// CSS hiding ads and cookie banners on the page. `first` adds the rules written for this
    /// site; `classes` and `ids` are the ones found on the page, for the general rules.
    pub fn cosmetic_css(&self, page_url: &str, classes: &[&str], ids: &[&str], first: bool) -> String {
        let Some(engine) = &self.engine else { return String::new() };
        if !self.on || self.is_off(page_url) {
            return String::new();
        }
        let res = engine.url_cosmetic_resources(page_url);
        let mut selectors: Vec<String> = if first { res.hide_selectors.into_iter().collect() } else { Vec::new() };
        if !res.generichide {
            selectors.extend(engine.hidden_class_id_selectors(classes, ids, &res.exceptions));
        }
        // One rule per selector: a browser drops a whole rule when one selector in it is invalid.
        selectors.iter().map(|s| format!("{s}{{display:none!important}}\n")).collect()
    }
}

/// A selector from the page script, safe to put in front of `{display:none!important}`: nothing
/// that could end the rule or start another one.
fn safe_selector(s: &str) -> bool {
    !s.is_empty() && s.len() <= 300 && !s.contains(['{', '}', ';', '<', '@', '\\', '\n', '\r', '\t', '/', '"', '\''])
}

/// Gets an engine ready off the UI thread and hands it over as bytes: the saved one first (fast),
/// then a fresh one whenever the lists were re-downloaded.
pub fn load_in_background(dir: PathBuf, send: impl Fn(Vec<u8>) + Send + 'static) {
    std::thread::spawn(move || {
        let _ = fs::create_dir_all(&dir);
        let saved = fs::read(dir.join(ENGINE_FILE)).ok();
        let stale: Vec<_> = LISTS.iter().filter(|(file, _)| is_stale(&dir.join(file))).collect();
        if let Some(bytes) = saved.clone() {
            send(bytes);
            if stale.is_empty() {
                return;
            }
            // Let the window and the first page start before the network and CPU work.
            std::thread::sleep(Duration::from_secs(5));
        }
        let mut fresh = false;
        for (file, url) in &stale {
            fresh |= download(url, &dir.join(file), 10_000);
        }
        if saved.is_some() && !fresh {
            return; // offline: keep the saved engine
        }
        let mut set = FilterSet::new(false);
        let mut any = false;
        for (file, _) in LISTS {
            if let Ok(text) = fs::read_to_string(dir.join(file)) {
                set.add_filter_list(text, ParseOptions::default());
                any = true;
            }
        }
        if any {
            let bytes = Engine::new_with_filter_set(set).serialize();
            let _ = write_atomic(&dir.join(ENGINE_FILE), &bytes);
            send(bytes);
        }
    });
}

fn is_stale(file: &Path) -> bool {
    let age = fs::metadata(file).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok());
    age.is_none_or(|a| a > REFRESH)
}

/// curl.exe comes with Windows 10 and 11, so Aero needs no web library of its own for this.
/// Files of `min_bytes` or less count as failed (an error page instead of the file).
pub fn download(url: &str, to: &Path, min_bytes: u64) -> bool {
    let part = to.with_extension("part");
    // Windows' own copy, not whatever curl.exe sits next to Aero or on PATH.
    let curl = std::env::var_os("SystemRoot").map_or("curl.exe".into(), |root| Path::new(&root).join(r"System32\curl.exe"));
    let mut cmd = std::process::Command::new(curl);
    cmd.args(["-fsSL", "--proto", "=https", "--proto-redir", "=https", "--max-time", "90", "--max-filesize", "30000000", "-o"])
        .arg(&part)
        .arg(url);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flashing up
    }
    let ok = cmd.status().is_ok_and(|s| s.success()) && fs::metadata(&part).is_ok_and(|m| m.len() > min_bytes);
    let ok = ok && fs::rename(&part, to).is_ok();
    let _ = fs::remove_file(&part);
    ok
}

/// Writes next to the file first, then swaps it in, so a crash never leaves half a file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocker(rules: &str) -> Blocker {
        let dir = std::env::temp_dir().join(format!("aero-blocker-test-{}", std::process::id()));
        let mut set = FilterSet::new(false);
        set.add_filter_list(rules.to_owned(), ParseOptions::default());
        let mut b = Blocker::new(dir);
        b.off.clear();
        b.load(&Engine::new_with_filter_set(set).serialize());
        b
    }

    #[test]
    fn blocks_listed_requests_and_respects_off_sites() {
        let mut b = blocker("||ads.example.net^\n##.cookie-banner\nnews.example.com##.promo");
        let page = "https://news.example.com/story";
        assert!(b.should_block("https://ads.example.net/a.js", page, "script"));
        assert!(!b.should_block("https://cdn.example.org/app.js", page, "script"));

        let css = b.cosmetic_css(page, &["cookie-banner", "content"], &[], true);
        assert!(css.contains(".cookie-banner{display:none!important}"), "{css}");
        assert!(css.contains(".promo{display:none!important}"), "{css}");

        assert!(b.toggle(page));
        assert!(!b.should_block("https://ads.example.net/a.js", page, "script"));
        assert!(b.cosmetic_css(page, &["cookie-banner"], &[], true).is_empty());
        assert!(!b.toggle(page));
        let _ = fs::remove_dir_all(&b.dir);
    }

    #[test]
    fn global_switch_controls_network_and_cosmetic_rules() {
        let mut b = blocker("||ads.example.net^\n##.cookie-banner");
        let page = "https://news.example.com/story";
        for on in [true, false, true] {
            b.on = on;
            assert_eq!(b.should_block("https://ads.example.net/a.js", page, "script"), on);
            assert_eq!(b.cosmetic_css(page, &["cookie-banner"], &[], true).contains(".cookie-banner"), on);
        }
    }
}

#[test]
fn hidden_boxes_are_kept_per_site_and_only_safe_ones() {
    let dir = std::env::temp_dir().join(format!("aero-hidden-test-{}", std::process::id()));
    let _ = fs::create_dir_all(&dir);
    let mut b = Blocker::new(dir.clone());
    b.set_hidden("https://news.example/a", "#promo>div:nth-of-type(2)", true);
    b.set_hidden("https://news.example/b", "x}body{display:none", true); // would end the rule
    b.set_hidden("https://other.example/", ".banner", true);
    assert_eq!(b.hidden_css("https://news.example/z"), "#promo>div:nth-of-type(2){display:none!important}\n");
    let again = Blocker::new(dir.clone()); // read back from the file
    assert_eq!(again.hidden_count("https://news.example/"), 1);
    b.set_hidden("https://news.example/", "#promo>div:nth-of-type(2)", false);
    b.clear_hidden("https://other.example/");
    assert_eq!(Blocker::new(dir.clone()).hidden_count("https://other.example/"), 0);
    assert_eq!(b.hidden_css("https://news.example/"), "");
    let _ = fs::remove_dir_all(dir);
}
