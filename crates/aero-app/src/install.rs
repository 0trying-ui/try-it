//! A simple installer built into Aero itself. `Aero.exe --install`, or the same file named
//! `AeroSetup….exe` and double-clicked, copies Aero to `%LOCALAPPDATA%\Programs\Aero`, adds it to
//! the Start menu and to Windows' list of installed apps (where it can be uninstalled). No admin
//! rights are needed. `--uninstall` undoes all of it.

use crate::platform::{ask, info, message};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Aero";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Installs or uninstalls when the command line (or the file's name) asks for it, and returns
/// the exit code; `None` means start the browser as usual.
pub fn run_if_asked() -> Option<i32> {
    let exe = std::env::current_exe().ok()?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let setup_name = exe.file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase().starts_with("aerosetup"));
    if args.iter().any(|a| a == "--uninstall") {
        Some(uninstall())
    } else if args.iter().any(|a| a == "--install") || setup_name {
        Some(install(&exe))
    } else {
        None
    }
}

fn install_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join(r"Programs\Aero"))
}

fn shortcut_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join(r"Microsoft\Windows\Start Menu\Programs\Aero.lnk"))
}

fn install(from: &Path) -> i32 {
    let (Some(dir), Some(lnk)) = (install_dir(), shortcut_path()) else {
        message("Aero couldn't be installed", "Windows didn't say where your user folders are.");
        return 1;
    };
    let to = dir.join("Aero.exe");
    let steps = || -> Result<(), String> {
        fs::create_dir_all(&dir).map_err(|e| format!("Couldn't make the folder {}: {e}", dir.display()))?;
        let same = fs::canonicalize(from).ok().is_some_and(|f| fs::canonicalize(&to).ok() == Some(f));
        if !same {
            fs::copy(from, &to).map_err(|e| format!("Couldn't copy Aero into {} ({e}).\n\nIf Aero is open, close it and try again.", dir.display()))?;
        }
        shortcut(&to, &lnk).map_err(|e| format!("Couldn't add Aero to the Start menu: {}", e.message()))?;
        register(&to, &dir).map_err(|e| format!("Couldn't add Aero to Windows' list of apps (error {e})."))
    };
    match steps() {
        Ok(()) => {
            info("Aero is installed", "You'll find Aero in the Start menu.\n\nTo remove it later: Settings > Apps > Installed apps > Aero.");
            let _ = Command::new(&to).spawn();
            0
        }
        Err(e) => {
            message("Aero couldn't be installed", &e);
            1
        }
    }
}

fn uninstall() -> i32 {
    if !ask("Uninstall Aero", "Remove Aero from this PC?") {
        return 0;
    }
    let wipe = ask(
        "Uninstall Aero",
        "Also delete your browsing data: open tabs, cookies, saved passwords and history?\n\nChoose No to keep them in case you install Aero again.",
    );
    if let Some(lnk) = shortcut_path() {
        let _ = fs::remove_file(lnk);
    }
    unsafe {
        use windows_sys::Win32::System::Registry::{RegDeleteTreeW, HKEY_CURRENT_USER};
        RegDeleteTreeW(HKEY_CURRENT_USER, wide(UNINSTALL_KEY).as_ptr());
    }
    if wipe {
        let _ = fs::remove_dir_all(crate::web::data_dir());
    }
    info("Aero was removed", "Thanks for trying Aero.");
    // Aero can't delete its own running file: a hidden helper removes the folder once it has closed.
    if let Some(dir) = install_dir().filter(|d| d.join("Aero.exe").is_file()) {
        let cmd = std::env::var_os("SystemRoot").map_or(PathBuf::from("cmd.exe"), |r| Path::new(&r).join(r"System32\cmd.exe"));
        let _ = Command::new(cmd)
            .raw_arg(format!("/d /c ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\"", dir.display()))
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    0
}

/// The Start menu shortcut.
fn shortcut(target: &Path, lnk: &Path) -> windows::core::Result<()> {
    use windows::core::{w, Interface, HSTRING};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(target.as_os_str()))?;
        if let Some(dir) = target.parent() {
            link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()))?;
        }
        link.SetDescription(w!("A light, fast web browser"))?;
        link.cast::<IPersistFile>()?.Save(&HSTRING::from(lnk.as_os_str()), true)
    }
}

/// The entry in Settings > Apps > Installed apps, with its Uninstall button.
fn register(exe: &Path, dir: &Path) -> Result<(), u32> {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY_CURRENT_USER, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
    };
    let exe_s = exe.display().to_string();
    let strings = [
        ("DisplayName", "Aero".to_owned()),
        ("DisplayVersion", env!("CARGO_PKG_VERSION").to_owned()),
        ("Publisher", "Aero".to_owned()),
        ("DisplayIcon", format!("{exe_s},0")),
        ("InstallLocation", dir.display().to_string()),
        ("UninstallString", format!("\"{exe_s}\" --uninstall")),
    ];
    let size_kb = fs::metadata(exe).map_or(0, |m| (m.len() / 1024) as u32);
    let numbers = [("EstimatedSize", size_kb), ("NoModify", 1), ("NoRepair", 1)];
    let mut key = std::ptr::null_mut();
    unsafe {
        let e = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            wide(UNINSTALL_KEY).as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        );
        if e != 0 {
            return Err(e);
        }
        let mut failed = 0;
        for (name, value) in &strings {
            let v = wide(value);
            failed |= RegSetValueExW(key, wide(name).as_ptr(), 0, REG_SZ, v.as_ptr().cast(), (v.len() * 2) as u32);
        }
        for (name, value) in &numbers {
            failed |= RegSetValueExW(key, wide(name).as_ptr(), 0, REG_DWORD, (value as *const u32).cast(), 4);
        }
        RegCloseKey(key);
        if failed != 0 {
            return Err(failed);
        }
    }
    Ok(())
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
