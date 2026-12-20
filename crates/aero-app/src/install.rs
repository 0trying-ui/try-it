//! A simple installer built into Aero itself. `Aero.exe --install`, or the same file named
//! `AeroSetup….exe` and double-clicked, copies Aero to `%LOCALAPPDATA%\Programs\Aero`, adds it to
//! the Start menu, the desktop and to Windows' list of installed apps (where it can be uninstalled). No admin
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
        // An update (see update.rs) waits for the old Aero to close, then installs without a word.
        let after = args.iter().position(|a| a == "--after").and_then(|i| args.get(i + 1)).and_then(|p| p.parse().ok());
        if let Some(pid) = after {
            wait_for(pid);
        }
        Some(install(&exe, args.iter().any(|a| a == "--quiet")))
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

/// Aero Lite's shortcut from earlier versions, when it was Aero started with `--lite`.
fn lite_shortcut_path() -> Option<PathBuf> {
    shortcut_path().map(|p| p.with_file_name("Aero Lite.lnk"))
}

/// Asked from Windows, as OneDrive often moves the desktop.
fn desktop_path() -> Option<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None).ok()?;
        let dir = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast()));
        dir.map(|d| Path::new(&d).join("Aero.lnk"))
    }
}

/// Makes Windows draw Aero's icon again, instead of one it remembers from an older Aero.
fn refresh_icons() {
    use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

/// Until that program has closed, at most a minute.
fn wait_for(pid: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
    unsafe {
        let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !process.is_null() {
            WaitForSingleObject(process, 60_000);
            CloseHandle(process);
        }
    }
}

fn install(from: &Path, quiet: bool) -> i32 {
    let say = |title: &str, text: &str| {
        if !quiet {
            message(title, text);
        }
    };
    let (Some(dir), Some(lnk)) = (install_dir(), shortcut_path()) else {
        say("Aero couldn't be installed", "Windows didn't say where your user folders are.");
        return 1;
    };
    let to = dir.join("Aero.exe");
    let steps = || -> Result<(), String> {
        fs::create_dir_all(&dir).map_err(|e| format!("Couldn't make the folder {}: {e}", dir.display()))?;
        let same = fs::canonicalize(from).ok().is_some_and(|f| fs::canonicalize(&to).ok() == Some(f));
        if !same {
            fs::copy(from, &to).map_err(|e| format!("Couldn't copy Aero into {} ({e}).\n\nIf Aero is open, close it and try again.", dir.display()))?;
        }
        shortcut(&to, &lnk, "").map_err(|e| format!("Couldn't add Aero to the Start menu: {}", e.message()))?;
        // Aero works without these, so a desktop that can't be written to doesn't stop the install.
        let _ = desktop_path().map(|d| shortcut(&to, &d, ""));
        let _ = lite_shortcut_path().map(fs::remove_file); // Lite is its own app now
        refresh_icons();
        register(&to, &dir).map_err(|e| format!("Couldn't add Aero to Windows' list of apps (error {e})."))
    };
    match steps() {
        Ok(()) if quiet => 0,
        Ok(()) => {
            info("Aero is installed", "You'll find Aero on your desktop and in the Start menu.\n\nTo remove it later: Settings > Apps > Installed apps > Aero.");
            let _ = Command::new(&to).spawn();
            0
        }
        Err(e) => {
            say("Aero couldn't be installed", &e);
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
    // Windows can't delete a program that's running. Holding the lock also keeps Aero from starting meanwhile.
    let _only = loop {
        match crate::platform::OnlyAero::claim(&crate::web::data_dir()) {
            Some(only) => break only,
            None if ask("Close Aero first", "Aero is still open. Close it, then press Yes to go on.\n\nNo stops here, and nothing is removed.") => {}
            None => return 0,
        }
    };
    for lnk in [shortcut_path(), desktop_path(), lite_shortcut_path()].into_iter().flatten() {
        let _ = fs::remove_file(lnk);
    }
    unsafe {
        use windows_sys::Win32::System::Registry::{RegDeleteTreeW, HKEY_CURRENT_USER};
        RegDeleteTreeW(HKEY_CURRENT_USER, wide(UNINSTALL_KEY).as_ptr());
        for key in BROWSER_KEYS {
            RegDeleteTreeW(HKEY_CURRENT_USER, wide(key).as_ptr());
        }
        windows_sys::Win32::System::Registry::RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(r"Software\RegisteredApplications").as_ptr(), wide("Aero").as_ptr());
    }
    let data = crate::web::data_dir();
    if wipe {
        let _ = remove_folder(&data.with_file_name("Aero Lite"));
    }
    if wipe && !remove_folder(&data) {
        message("Aero was removed, but some data is left", &format!("Some of your browsing data couldn't be deleted. You can delete this folder yourself:\n\n{}", data.display()));
    } else {
        info("Aero was removed", "Thanks for trying Aero.");
    }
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

/// Whether the folder is gone. The engine's programs hold on to it for a few seconds after Aero closes.
fn remove_folder(dir: &Path) -> bool {
    for _ in 0..20 {
        let _ = fs::remove_dir_all(dir);
        if !dir.exists() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    false
}

#[test]
fn a_folder_in_use_is_removed_once_let_go_of() {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = std::env::temp_dir().join(format!("aero-remove-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let held = fs::OpenOptions::new().write(true).create(true).truncate(true).share_mode(0).open(dir.join("held")).unwrap();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(700));
        drop(held);
    });
    assert!(remove_folder(&dir) && !dir.exists());
}

/// A shortcut to Aero, for the Start menu or the desktop, started with `args`.
fn shortcut(target: &Path, lnk: &Path, args: &str) -> windows::core::Result<()> {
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
        link.SetArguments(&HSTRING::from(args))?;
        link.SetDescription(if args.is_empty() { w!("A light, fast web browser") } else { w!("Aero with only what's needed, for the least memory") })?;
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

/// Where Windows looks for Aero as a browser (all per user, no admin).
const BROWSER_KEYS: [&str; 3] = [r"Software\Clients\StartMenuInternet\Aero", r"Software\Classes\AeroURL", r"Software\Classes\AeroHTML"];

/// Tells Windows that Aero is a browser, then opens Windows' Default apps page at Aero: Windows
/// lets only you make a browser the default, with one click there.
pub fn make_default() {
    let Ok(exe) = std::env::current_exe() else { return };
    let exe = exe.display().to_string();
    let open = format!("\"{exe}\" \"%1\"");
    let caps = format!(r"{}\Capabilities", BROWSER_KEYS[0]);
    let values = [
        (BROWSER_KEYS[0].to_owned(), "", "Aero".to_owned()),
        (format!(r"{}\shell\open\command", BROWSER_KEYS[0]), "", format!("\"{exe}\"")),
        (caps.clone(), "ApplicationName", "Aero".to_owned()),
        (caps.clone(), "ApplicationDescription", "A light, fast web browser".to_owned()),
        (caps.clone(), "ApplicationIcon", format!("{exe},0")),
        (format!(r"{caps}\URLAssociations"), "http", "AeroURL".to_owned()),
        (format!(r"{caps}\URLAssociations"), "https", "AeroURL".to_owned()),
        (format!(r"{caps}\FileAssociations"), ".html", "AeroHTML".to_owned()),
        (format!(r"{caps}\FileAssociations"), ".htm", "AeroHTML".to_owned()),
        (BROWSER_KEYS[1].to_owned(), "", "Aero link".to_owned()),
        (BROWSER_KEYS[1].to_owned(), "URL Protocol", String::new()),
        (format!(r"{}\shell\open\command", BROWSER_KEYS[1]), "", open.clone()),
        (BROWSER_KEYS[2].to_owned(), "", "Aero page".to_owned()),
        (format!(r"{}\shell\open\command", BROWSER_KEYS[2]), "", open),
        (r"Software\RegisteredApplications".to_owned(), "Aero", caps),
    ];
    for (key, name, value) in &values {
        set_string(key, name, value);
    }
    unsafe {
        use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
        SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null());
    }
    let explorer = std::env::var_os("SystemRoot").map_or(PathBuf::from("explorer.exe"), |r| Path::new(&r).join("explorer.exe"));
    let _ = Command::new(explorer).arg("ms-settings:defaultapps?registeredAppUser=Aero").spawn();
}

fn set_string(key: &str, name: &str, value: &str) {
    use windows_sys::Win32::System::Registry::{RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ};
    let mut k = std::ptr::null_mut();
    unsafe {
        if RegCreateKeyExW(HKEY_CURRENT_USER, wide(key).as_ptr(), 0, std::ptr::null(), REG_OPTION_NON_VOLATILE, KEY_WRITE, std::ptr::null(), &mut k, std::ptr::null_mut()) == 0 {
            let v = wide(value);
            RegSetValueExW(k, wide(name).as_ptr(), 0, REG_SZ, v.as_ptr().cast(), (v.len() * 2) as u32);
            RegCloseKey(k);
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
