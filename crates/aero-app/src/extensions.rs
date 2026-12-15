//! Adds extensions from the Chrome Web Store. The engine can only load an unpacked folder, so Aero
//! downloads the package, checks it's the one asked for, and unpacks it into `Extensions\<id>`.
// shortcut: added extensions don't update by themselves, until Aero checks the store for newer ones.

use crate::{blocker, platform, web};
use aero_core::extensions::{id_of, open_crx};
use base64::Engine as _;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

pub fn folder(id: &str) -> PathBuf {
    web::data_dir().join("Extensions").join(id)
}

/// An extension that works in a panel beside the page.
pub struct Side {
    pub id: String,
    pub name: String,
    /// The panel's page, from the top: "/sidepanel.html?tabId=".
    pub page: String,
    /// The page wants the engine's number of the tab it's for at its end.
    pub for_tab: bool,
    pub icon: Option<Vec<u8>>,
}

/// Claude's extension names its panel only while running, so Aero knows it by id.
const CLAUDE: &str = "fcoeoabgfenejglbffodgkkbkcdhcgfn";

/// Puts Aero's helper in front of the code of Claude's extension, where it isn't yet.
fn help_claude(dir: &Path) -> Option<()> {
    const HELPER: &str = include_str!("../assets/claude-shim.js");
    const WORKER: &str = "aero-worker.js";
    let file = dir.join("manifest.json");
    let mut manifest: Value = serde_json::from_str(&fs::read_to_string(&file).ok()?).ok()?;
    blocker::write_atomic(&dir.join("aero-shim.js"), HELPER.as_bytes()).ok()?;
    for page in ["sidepanel.html", "options.html"] {
        let html = fs::read_to_string(dir.join(page)).ok()?;
        if !html.contains("/aero-shim.js") {
            let html = html.replacen("<head>", "<head><script src=\"/aero-shim.js\"></script>", 1);
            blocker::write_atomic(&dir.join(page), html.as_bytes()).ok()?;
        }
    }
    let worker = manifest.pointer("/background/service_worker")?.as_str()?.to_owned();
    if worker != WORKER {
        let code = format!("import './aero-shim.js';\nimport './{worker}';\n");
        blocker::write_atomic(&dir.join(WORKER), code.as_bytes()).ok()?;
        *manifest.pointer_mut("/background/service_worker")? = WORKER.into();
        blocker::write_atomic(&file, manifest.to_string().as_bytes()).ok()?;
    }
    Some(())
}

pub fn side(id: &str, name: &str) -> Option<Side> {
    if id == CLAUDE && help_claude(&folder(id)).is_none() {
        eprintln!("aero: couldn't prepare Claude's extension");
    }
    let manifest: Value = serde_json::from_str(&fs::read_to_string(folder(id).join("manifest.json")).ok()?).ok()?;
    let (page, for_tab) = match manifest.pointer("/side_panel/default_path").and_then(Value::as_str) {
        _ if id == CLAUDE => ("sidepanel.html?tabId=", true),
        Some(page) => (page, false),
        None => return None,
    };
    let icon = manifest["icons"].as_object().and_then(|i| i.iter().max_by_key(|(size, _)| size.parse().unwrap_or(0)));
    let icon = icon.and_then(|(_, file)| fs::read(folder(id).join(file.as_str()?.trim_start_matches('/'))).ok());
    Some(Side { id: id.to_owned(), name: name.to_owned(), page: format!("/{}", page.trim_start_matches('/')), for_tab, icon })
}

/// An unpacked extension, not yet added: its own page, and whether it works on every site.
pub struct Ready {
    pub page: String,
    pub every_site: bool,
}

/// Downloads and unpacks an extension. Takes a while, so not on the window's thread.
pub fn fetch(id: &str) -> Result<Ready, &'static str> {
    const DOWNLOAD: &str = "It couldn't be downloaded. Check your internet connection and try again.";
    let crx = folder(id).with_extension("crx");
    fs::create_dir_all(folder("")).map_err(|_| DOWNLOAD)?;
    // The store only offers what works with this version of the engine or older.
    let url = format!("https://clients2.google.com/service/update2/crx?response=redirect&prodversion=140.0.0.0&acceptformat=crx3&x=id%3D{id}%26uc");
    if !blocker::download(&url, &crx, 100) {
        return Err(DOWNLOAD);
    }
    let bytes = fs::read(&crx);
    let _ = fs::remove_file(&crx);
    unpack(id, &bytes.map_err(|_| DOWNLOAD)?, &folder(id))
}

fn unpack(id: &str, crx: &[u8], to: &Path) -> Result<Ready, &'static str> {
    const DAMAGED: &str = "The store sent something that isn't this extension. Nothing was added.";
    const DISK: &str = "It couldn't be unpacked on this PC. Nothing was added.";
    let (keys, zip) = open_crx(crx).ok_or(DAMAGED)?;
    let key = keys.into_iter().find(|k| platform::sha256(k).is_some_and(|h| id_of(&h) == id)).ok_or(DAMAGED)?;

    let (part, file) = (to.with_extension("new"), to.with_extension("zip"));
    let _ = fs::remove_dir_all(&part);
    let unpacked = fs::create_dir_all(&part).and_then(|()| fs::write(&file, zip)).is_ok() && platform::unzip(&file, &part);
    let _ = fs::remove_file(&file);
    let done = if unpacked { prepare(&part, key).ok_or(DAMAGED) } else { Err(DISK) };
    let done = done.and_then(|ready| {
        let _ = fs::remove_dir_all(to);
        fs::rename(&part, to).map(|()| ready).map_err(|_| DISK)
    });
    let _ = fs::remove_dir_all(&part);
    done
}

/// Makes a store package loadable as a folder, and reads what it is.
fn prepare(dir: &Path, key: &[u8]) -> Option<Ready> {
    let _ = fs::remove_dir_all(dir.join("_metadata")); // the store's own; the engine refuses it in a folder
    let file = dir.join("manifest.json");
    let text = fs::read_to_string(&file).ok()?;
    let mut manifest: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    // With its key the extension keeps its real id; otherwise the engine makes one up from the folder.
    manifest.as_object_mut()?.insert("key".into(), base64::engine::general_purpose::STANDARD.encode(key).into());
    fs::write(&file, manifest.to_string()).ok()?;
    Some(Ready { page: own_page(&manifest), every_site: every_site(&manifest) })
}

fn own_page(manifest: &Value) -> String {
    let places = ["/action/default_popup", "/browser_action/default_popup", "/options_ui/page", "/options_page"];
    places.iter().find_map(|p| manifest.pointer(p)?.as_str()).unwrap_or_default().trim_start_matches('/').to_owned()
}

fn every_site(manifest: &Value) -> bool {
    let scripts = manifest["content_scripts"].as_array().into_iter().flatten().map(|s| &s["matches"]);
    let lists = [&manifest["permissions"], &manifest["host_permissions"]].into_iter().chain(scripts);
    lists.filter_map(Value::as_array).flatten().filter_map(Value::as_str).any(|p| p == "<all_urls>" || p.contains("://*/"))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn a_package_is_checked_and_unpacked() {
        let dir = std::env::temp_dir().join(format!("aero-ext-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let src = dir.join("src");
        fs::create_dir_all(src.join("_metadata")).unwrap();
        fs::write(src.join("manifest.json"), "\u{feff}{\"name\":\"T\",\"action\":{\"default_popup\":\"/p.html\"},\"host_permissions\":[\"*://*/*\"]}").unwrap();
        let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\tar.exe");
        let zip = dir.join("t.zip");
        assert!(std::process::Command::new(tar).args(["-a", "-cf"]).arg(&zip).arg("-C").arg(&src).args(["manifest.json", "_metadata"]).status().unwrap().success());

        let header = [&[0x12, 5, 0x0a, 3][..], b"KEY"].concat();
        let crx = [b"Cr24".as_slice(), &3u32.to_le_bytes(), &(header.len() as u32).to_le_bytes(), &header, &fs::read(&zip).unwrap()].concat();
        let id = id_of(&platform::sha256(b"KEY").unwrap());
        let to = dir.join(&id);
        let ready = unpack(&id, &crx, &to).ok().unwrap();
        assert!(ready.page == "p.html" && ready.every_site);
        assert!(fs::read_to_string(to.join("manifest.json")).unwrap().contains(r#""key":"S0VZ""#) && !to.join("_metadata").exists());
        // Another extension's package under this name is refused, and leaves nothing behind.
        let other = dir.join("other");
        assert!(unpack(&"a".repeat(32), &crx, &other).is_err() && !other.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn knows_which_extensions_see_every_site() {
        let m = |s: &str| serde_json::from_str::<Value>(s).unwrap();
        assert!(every_site(&m(r#"{"content_scripts":[{"matches":["https://*/*"]}]}"#)));
        assert!(every_site(&m(r#"{"permissions":["tabs","<all_urls>"]}"#)));
        assert!(!every_site(&m(r#"{"permissions":["storage"],"host_permissions":["https://*.example.com/*"]}"#)));
    }
}
