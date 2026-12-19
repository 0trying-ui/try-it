//! Adds extensions from the Chrome Web Store. The engine can only load an unpacked folder, so Aero
//! downloads the package, checks it's the one asked for, and unpacks it into `Extensions\<id>`.

use crate::{blocker, platform, web};
use aero_core::extensions::{id_of, open_crx};
use base64::Engine as _;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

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

const HELPER: &str = include_str!("../assets/claude-shim.js");

/// Marks an extension that was updated since the engine loaded it.
const UPDATED: &str = "aero-updated.txt";

/// The helper the engine last loaded Claude's extension with.
const LOADED: &str = "aero-loaded.txt";

/// Whether the engine still runs Claude's extension as it was before Aero's helper went in or changed.
/// It remembers the background script, and without this that wouldn't start: no signing in.
pub fn outdated(id: &str) -> bool {
    folder(id).join(UPDATED).exists() || id == CLAUDE && fs::read_to_string(folder(id).join(LOADED)).ok().as_deref() != Some(HELPER)
}

/// The engine has just loaded the extension from its folder.
pub fn loaded(id: &str) {
    let _ = fs::remove_dir_all(folder(id).with_extension("old"));
    let _ = fs::remove_file(folder(id).join(UPDATED));
    if id == CLAUDE {
        let _ = blocker::write_atomic(&folder(id).join(LOADED), HELPER.as_bytes());
    }
}

/// Puts Aero's helper in front of the code of Claude's extension, where it isn't yet.
fn help_claude(dir: &Path) -> Option<()> {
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
    let _ = fs::remove_dir_all(waiting(&folder(id))); // an update left from before it was removed
    fetch_to(id, &folder(id))
}

fn fetch_to(id: &str, to: &Path) -> Result<Ready, &'static str> {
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
    let ready = unpack(id, &bytes.map_err(|_| DOWNLOAD)?, to)?;
    if id == CLAUDE {
        help_claude(to); // before the engine loads it
    }
    Ok(ready)
}

/// Where an update waits for the next start: the engine is using the extension's own folder.
fn waiting(dir: &Path) -> PathBuf {
    dir.with_extension("next")
}

fn manifest(dir: &Path) -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(dir.join("manifest.json")).ok()?).ok()
}

/// Looks in the store for newer versions once a day, and downloads them for the next start.
pub fn update_in_background(ids: Vec<String>) {
    std::thread::spawn(move || {
        let checked = folder("").join("checked.txt");
        let age = fs::metadata(&checked).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        if ids.is_empty() || age.is_some_and(|a| a < Duration::from_secs(24 * 3600)) {
            return;
        }
        std::thread::sleep(Duration::from_secs(20)); // the first page goes first
        for id in ids {
            let dir = folder(&id);
            let Some(now) = manifest(&dir).filter(|_| !waiting(&dir).exists()) else { continue };
            let version = now["version"].as_str().unwrap_or_default();
            let url = format!("https://clients2.google.com/service/update2/crx?response=updatecheck&prodversion=140.0.0.0&acceptformat=crx3&x=id%3D{id}%26v%3D{version}%26uc");
            if !blocker::download(&url, &checked, 100) {
                return; // offline: again at the next start
            }
            if !fs::read_to_string(&checked).is_ok_and(|answer| newer(&answer)) {
                continue;
            }
            if fetch_to(&id, &waiting(&dir)).is_ok() && !safe_update(&now, &waiting(&dir)) {
                let _ = fs::remove_dir_all(waiting(&dir));
            }
        }
    });
}

/// Whether the store's answer offers a newer version.
fn newer(answer: &str) -> bool {
    answer.split_once("<updatecheck").and_then(|(_, rest)| rest.split_once('>')).is_some_and(|(tag, _)| tag.contains(r#" status="ok""#))
}

/// Puts a waiting update in its place. Only before the engine starts. Returns the extension's own page.
pub fn take_update(id: &str) -> Option<String> {
    take(&folder(id))
}

pub fn rollback(dir: &Path) -> Option<String> {
    let old = dir.with_extension("old");
    let page = own_page(&manifest(&old)?);
    let failed = dir.with_extension("failed");
    let _ = fs::remove_dir_all(&failed);
    fs::rename(dir, &failed).ok()?;
    if fs::rename(&old, dir).is_err() {
        let _ = fs::rename(&failed, dir);
        return None;
    }
    let _ = fs::remove_dir_all(&failed);
    Some(page)
}

fn safe_update(current: &Value, next: &Path) -> bool {
    let Some(new) = manifest(next) else { return false };
    for name in ["permissions", "host_permissions", "optional_permissions", "optional_host_permissions"] {
        if let Some(list) = new.get(name) {
            let Some(list) = list.as_array() else { return false };
            if list.iter().any(|item| !current[name].as_array().is_some_and(|old| old.contains(item))) {
                return false;
            }
        }
    }
    // A changed match, exclusion, frame scope or injection rule needs review.
    let scopes = |m: &Value| {
        let mut scripts = m["content_scripts"].clone();
        for s in scripts.as_array_mut().into_iter().flatten() {
            if let Some(obj) = s.as_object_mut() {
                obj.remove("js");
                obj.remove("css");
            }
        }
        scripts
    };
    scopes(current) == scopes(&new) && new["externally_connectable"] == current["externally_connectable"]
}

fn take(dir: &Path) -> Option<String> {
    let (next, old) = (waiting(dir), dir.with_extension("old"));
    if !safe_update(&manifest(dir)?, &next) { return None; }
    let page = own_page(&manifest(&next)?);
    fs::write(next.join(UPDATED), "").ok()?;
    let _ = fs::remove_dir_all(&old);
    fs::rename(dir, &old).ok()?;
    if fs::rename(&next, dir).is_err() {
        let _ = fs::rename(&old, dir);
        return None;
    }
    // The engine confirms the update in loaded(). Until then retain the last good copy.
    Some(page)
}

// A key alone proves nothing. Bind the requested id, signed header and exact archive.
fn verified<'a>(id: &str, bytes: &'a [u8]) -> Option<(&'a [u8], &'a [u8])> {
    use aero_core::extensions::fields;
    use ring::signature::{self, UnparsedPublicKey};
    let (_, zip) = open_crx(bytes)?;
    let header = fields(&bytes[12..bytes.len() - zip.len()])?;
    fn one<'a>(fields: &[(u64, &'a [u8])], number: u64) -> Option<&'a [u8]> {
        let mut items = fields.iter().filter(|f| f.0 == number);
        let value = items.next()?.1;
        items.next().is_none().then_some(value)
    }
    let signed = one(&header, 10000)?;
    let expected = one(&fields(signed)?, 1)?;
    let message = [b"CRX3 SignedData\0".as_slice(), &(signed.len() as u32).to_le_bytes(), signed, zip].concat();
    let mut found = None;
    for (kind, proof) in header.into_iter().filter(|f| matches!(f.0, 2 | 3)) {
        let proof = fields(proof)?;
        let key = one(&proof, 1)?;
        let sig = one(&proof, 2)?;
        if kind == 3 {
            let point = key.strip_prefix(b"\x30\x59\x30\x13\x06\x07\x2a\x86\x48\xce\x3d\x02\x01\x06\x08\x2a\x86\x48\xce\x3d\x03\x01\x07\x03\x42\0")?;
            UnparsedPublicKey::new(&signature::ECDSA_P256_SHA256_ASN1, point).verify(&message, sig).ok()?;
        } else {
            // SubjectPublicKeyInfo wraps an RSA public key in a byte-aligned BIT STRING.
            fn der<'a>(data: &'a [u8], tag: u8) -> Option<&'a [u8]> {
                let data = data.strip_prefix(&[tag])?;
                let (len, body) = match *data.first()? {
                    n @ 0..=127 => (n as usize, &data[1..]),
                    0x81 => (*data.get(1)? as usize, &data[2..]),
                    0x82 => (u16::from_be_bytes(data.get(1..3)?.try_into().ok()?) as usize, &data[3..]),
                    _ => return None,
                };
                (len == body.len()).then_some(body)
            }
            let bits = der(key, 0x30)?.strip_prefix(b"\x30\x0d\x06\x09\x2a\x86\x48\x86\xf7\x0d\x01\x01\x01\x05\0")?;
            let rsa = der(bits, 3)?.strip_prefix(&[0])?;
            UnparsedPublicKey::new(&signature::RSA_PKCS1_2048_8192_SHA256, rsa).verify(&message, sig).ok()?;
        }
        let hash = platform::sha256(key)?;
        if hash[..16] == *expected && id_of(&hash) == id { found = Some((key, zip)); }
    }
    found
}

fn unpack(id: &str, crx: &[u8], to: &Path) -> Result<Ready, &'static str> {
    const DAMAGED: &str = "The store sent something that isn't this extension. Nothing was added.";
    const DISK: &str = "It couldn't be unpacked on this PC. Nothing was added.";
    let (key, zip) = verified(id, crx).ok_or(DAMAGED)?;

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

/// Whether the extension can reach (nearly) every site, or the whole browser, so the question
/// before adding it says so. Access it may ask for later counts too.
fn every_site(manifest: &Value) -> bool {
    let scripts = manifest["content_scripts"].as_array().into_iter().flatten().map(|s| &s["matches"]);
    let lists = [&manifest["permissions"], &manifest["host_permissions"], &manifest["optional_permissions"], &manifest["optional_host_permissions"]];
    let broad = |p: &str| {
        let host = p.split_once("://").map(|(_, rest)| rest.split('/').next().unwrap_or_default());
        // "*", or a wildcard over a whole ending such as "*.com", is every site; so is your files.
        p == "<all_urls>" || p == "debugger" || p == "proxy" || p.starts_with("file://")
            || host.is_some_and(|h| h == "*" || h.strip_prefix("*.").is_some_and(|end| !end.contains('.')))
    };
    lists.into_iter().chain(scripts).filter_map(Value::as_array).flatten().filter_map(Value::as_str).any(broad)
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
        assert!(unpack(&id, &crx, &to).is_err() && !to.exists());
        use ring::{rand::SystemRandom, signature::{ECDSA_P256_SHA256_ASN1_SIGNING as ALG, EcdsaKeyPair, KeyPair}};
        let rng = SystemRandom::new();
        let private = EcdsaKeyPair::generate_pkcs8(&ALG, &rng).unwrap();
        let pair = EcdsaKeyPair::from_pkcs8(&ALG, private.as_ref(), &rng).unwrap();
        let key = [b"\x30\x59\x30\x13\x06\x07\x2a\x86\x48\xce\x3d\x02\x01\x06\x08\x2a\x86\x48\xce\x3d\x03\x01\x07\x03\x42\0".as_slice(), pair.public_key().as_ref()].concat();
        let hash = platform::sha256(&key).unwrap();
        let id = id_of(&hash);
        let signed = [b"\x0a\x10".as_slice(), &hash[..16]].concat();
        let data = fs::read(zip).unwrap();
        let sig = pair.sign(&rng, &[b"CRX3 SignedData\0\x12\0\0\0".as_slice(), &signed, &data].concat()).unwrap();
        let proof = [b"\x0a\x5b".as_slice(), &key, &[18, sig.as_ref().len() as u8], sig.as_ref()].concat();
        let header = [&[26, proof.len() as u8, 1][..], &proof, b"\x82\xf1\x04\x12", &signed].concat();
        let mut crx = [b"Cr24".as_slice(), &3u32.to_le_bytes(), &(header.len() as u32).to_le_bytes(), &header, &data].concat();
        let ready = unpack(&id, &crx, &to).unwrap();
        *crx.last_mut().unwrap() ^= 1;
        assert!(verified(&id, &crx).is_none());
        *crx.last_mut().unwrap() ^= 1;
        assert!(ready.page == "p.html" && ready.every_site);
        assert!(fs::read_to_string(to.join("manifest.json")).unwrap().contains(r#""key":""#) && !to.join("_metadata").exists());
        // Another extension's package under this name is refused, and leaves nothing behind.
        let other = dir.join("other");
        assert!(unpack(&"a".repeat(32), &crx, &other).is_err() && !other.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_update_takes_the_old_ones_place() {
        let dir = std::env::temp_dir().join(format!("aero-update-test-{}", std::process::id()));
        let ext = dir.join("abc");
        fs::create_dir_all(&ext).unwrap();
        fs::write(ext.join("manifest.json"), r#"{"version":"1"}"#).unwrap();
        assert!(take(&ext).is_none() && ext.is_dir(), "nothing waiting");
        fs::create_dir_all(waiting(&ext)).unwrap();
        fs::write(waiting(&ext).join("manifest.json"), r#"{"version":"2","options_page":"o.html"}"#).unwrap();
        assert_eq!(take(&ext).as_deref(), Some("o.html"));
        assert!(manifest(&ext).unwrap()["version"] == "2" && ext.join(UPDATED).exists());
        assert!(rollback(&ext).is_some());
        assert!(manifest(&ext).unwrap()["version"] == "1");
        assert!(fs::read_dir(&dir).unwrap().count() == 1, "nothing left behind");
        let _ = fs::remove_dir_all(&dir);

        assert!(newer(r#"<app status="ok"><updatecheck codebase="https://x" size="9" status="ok" version="2"/></app>"#));
        assert!(!newer(r#"<app status="ok"><updatecheck status="noupdate"/></app>"#) && !newer("<html>"));
    }

    #[test]
    fn update_cannot_silently_add_a_site() {
        let dir = std::env::temp_dir().join(format!("aero-scope-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let old = serde_json::json!({"host_permissions":["https://one.example/*"]});
        fs::write(dir.join("manifest.json"), old.to_string()).unwrap();
        assert!(safe_update(&old, &dir));
        fs::write(dir.join("manifest.json"), r#"{"host_permissions":["https://two.example/*"]}"#).unwrap();
        assert!(!safe_update(&old, &dir));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn knows_which_extensions_see_every_site() {
        let m = |s: &str| serde_json::from_str::<Value>(s).unwrap();
        assert!(every_site(&m(r#"{"content_scripts":[{"matches":["https://*/*"]}]}"#)));
        assert!(every_site(&m(r#"{"permissions":["tabs","<all_urls>"]}"#)));
        assert!(!every_site(&m(r#"{"permissions":["storage"],"host_permissions":["https://*.example.com/*"]}"#)));
        assert!(every_site(&m(r#"{"host_permissions":["*://*.com/*","*://*.org/*"]}"#)));
        assert!(every_site(&m(r#"{"content_scripts":[{"matches":["file:///*"]}]}"#)));
        assert!(every_site(&m(r#"{"optional_host_permissions":["*://*/*"]}"#)));
        assert!(every_site(&m(r#"{"permissions":["debugger"]}"#)));
        assert!(!every_site(&m(r#"{"host_permissions":["https://*.co.uk/*","https://example.org/*"]}"#)));
    }
}
