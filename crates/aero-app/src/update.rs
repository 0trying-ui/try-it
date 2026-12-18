//! Aero keeps itself up to date: once a day it asks GitHub for the newest release, downloads
//! `AeroSetup.exe` in the background and checks it against the release's SHA-256 file. When you close
//! Aero, the new file installs itself quietly over the old one, so the next start is the new version.
// shortcut: the file isn't signed, so this trusts GitHub and the release's own checksum; sign it once there's a certificate.

use crate::{blocker, platform, web};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::time::Duration;

const LATEST: &str = "https://api.github.com/repos/0trying-ui/try-it/releases/latest";
const ASSET: &str = "AeroSetup.exe";

fn folder() -> PathBuf {
    web::data_dir().join("Update")
}

/// "v0.2.10" or "0.2.10" → (0, 2, 10).
fn version(text: &str) -> Option<(u32, u32, u32)> {
    let mut parts = text.trim().trim_start_matches('v').split('.').map(|p| p.parse().ok());
    Some((parts.next()??, parts.next()??, parts.next()??))
}

fn this_version() -> (u32, u32, u32) {
    version(env!("CARGO_PKG_VERSION")).unwrap_or_default()
}

/// Only the installed Aero updates itself; a copy run from elsewhere is someone testing.
fn installed() -> bool {
    let here = std::env::current_exe().ok().and_then(|e| fs::canonicalize(e).ok());
    let home = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join(r"Programs\Aero\Aero.exe"));
    here.is_some() && here == home.and_then(|h| fs::canonicalize(h).ok())
}

/// The downloaded update, if one is waiting: a newer version than this one.
fn waiting() -> Option<PathBuf> {
    let file = fs::read_dir(folder()).ok()?.flatten().map(|e| e.path()).find(|p| {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        name.strip_prefix("Aero-").and_then(|v| v.strip_suffix(".exe")).and_then(version).is_some_and(|v| v > this_version())
    });
    file
}

/// Once a day, in the background: downloads a newer release, if there is one.
pub fn check_in_background() {
    if !installed() {
        return;
    }
    std::thread::spawn(|| {
        let dir = folder();
        let _ = fs::create_dir_all(&dir);
        // An update that's been put in place (or an older one) is no longer needed.
        for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
            if e.path().extension().is_some_and(|x| x == "exe") && waiting().as_ref() != Some(&e.path()) {
                let _ = fs::remove_file(e.path());
            }
        }
        let asked = dir.join("latest.json");
        let age = fs::metadata(&asked).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        if waiting().is_some() || age.is_some_and(|a| a < Duration::from_secs(24 * 3600)) {
            return;
        }
        std::thread::sleep(Duration::from_secs(30)); // pages first
        if !blocker::download(LATEST, &asked, 100) {
            return; // offline: again at the next start
        }
        let Some((v, exe, sum)) = fs::read_to_string(&asked).ok().and_then(|t| newer(&t)) else { return };
        let (part, sums) = (dir.join("download.part"), dir.join("download.sha256"));
        let ok = blocker::download(&sum, &sums, 64)
            && blocker::download(&exe, &part, 1_000_000)
            && fs::read_to_string(&sums).ok().zip(fs::read(&part).ok()).is_some_and(|(s, b)| matches(&s, &b));
        if ok {
            let _ = fs::rename(&part, dir.join(format!("Aero-{v}.exe")));
        }
        let _ = fs::remove_file(part);
        let _ = fs::remove_file(sums);
    });
}

/// From GitHub's answer: a newer version than this one, with where its installer and checksum are.
fn newer(answer: &str) -> Option<(String, String, String)> {
    let release: serde_json::Value = serde_json::from_str(answer).ok()?;
    let tag = release["tag_name"].as_str()?;
    if release["draft"].as_bool() == Some(true) || release["prerelease"].as_bool() == Some(true) || version(tag)? <= this_version() {
        return None;
    }
    let url = |name: &str| {
        let assets = release["assets"].as_array()?;
        let url = assets.iter().find(|a| a["name"] == name)?["browser_download_url"].as_str()?;
        url.starts_with("https://github.com/0trying-ui/try-it/releases/download/").then(|| url.to_owned())
    };
    Some((tag.trim_start_matches('v').to_owned(), url(ASSET)?, url(&format!("{ASSET}.sha256"))?))
}

/// Whether the file is the one the checksum file names (its first word is the SHA-256 in hex).
fn matches(sums: &str, file: &[u8]) -> bool {
    let want = sums.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
    let have: Option<String> = platform::sha256(file).map(|h| h.iter().map(|b| format!("{b:02x}")).collect());
    want.len() == 64 && have.is_some_and(|h| h == want)
}

/// When Aero closes: a waiting update installs itself once this Aero has gone.
pub fn install_on_exit() {
    let Some(file) = waiting() else { return };
    let _ = std::process::Command::new(file)
        .args(["--install", "--quiet", "--after", &std::process::id().to_string()])
        .creation_flags(0x0800_0000) // no console window
        .spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_newer_releases_from_this_repository_are_taken() {
        let release = |tag: &str, base: &str| {
            format!(
                r#"{{"tag_name":"{tag}","draft":false,"prerelease":false,"assets":[
                {{"name":"AeroSetup.exe","browser_download_url":"{base}/{tag}/AeroSetup.exe"}},
                {{"name":"AeroSetup.exe.sha256","browser_download_url":"{base}/{tag}/AeroSetup.exe.sha256"}}]}}"#
            )
        };
        let ours = "https://github.com/0trying-ui/try-it/releases/download";
        let (v, exe, sum) = newer(&release("v99.0.0", ours)).unwrap();
        assert_eq!((v.as_str(), exe.ends_with("/v99.0.0/AeroSetup.exe"), sum.ends_with(".sha256")), ("99.0.0", true, true));
        assert!(newer(&release(&format!("v{}", env!("CARGO_PKG_VERSION")), ours)).is_none(), "the same version");
        assert!(newer(&release("v0.0.1", ours)).is_none(), "an older one");
        assert!(newer(&release("v99.0.0", "https://evil.example/releases/download")).is_none(), "from elsewhere");
        assert!(newer(&release("v99.0.0", ours).replace(r#""prerelease":false"#, r#""prerelease":true"#)).is_none());
        assert!(newer("not json").is_none());
        assert!(version("v1.2.x").is_none() && version("1.10.0") > version("1.9.9"));
    }

    #[test]
    fn a_changed_file_is_refused() {
        let sum = "dffd6021bb2bd5b0af676290809ec3a53191dd81c7f70a4b28688a362182986f"; // SHA-256 of "Hello, World!"
        assert!(matches(&format!("{sum}  AeroSetup.exe\n"), b"Hello, World!"));
        assert!(!matches(&format!("{sum}  AeroSetup.exe"), b"Hello, World?"));
        assert!(!matches("", b""));
    }
}
