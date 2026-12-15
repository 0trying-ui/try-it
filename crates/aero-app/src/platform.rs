//! Per-OS window tweaks.

/// Floating block (`page == false`): Windows 11 gives frameless windows a system shadow, a 1px
/// border and rounded corners over the whole window area, which shows up as a dark rectangle
/// behind the bar. Turn all three off; Aero draws its own shadow.
/// Page window (`page == true`): the window is opaque, so let Windows round its corners
/// (this also rounds the page inside) and give it its normal shadow.
#[cfg(windows)]
pub fn style_window(frame: &eframe::Frame, page: bool) {
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_DONOTROUND, DWMWCP_ROUND,
    };
    use winit::platform::windows::WindowExtWindows;

    let Some(window) = frame.winit_window() else { return };
    window.set_undecorated_shadow(page);
    let hwnd = hwnd(frame) as windows_sys::Win32::Foundation::HWND;
    if hwnd.is_null() {
        return;
    }
    let set = |attr: i32, value: u32| unsafe {
        // Fails harmlessly on Windows 10, which has no such attributes.
        DwmSetWindowAttribute(hwnd, attr as u32, (&value as *const u32).cast(), size_of::<u32>() as u32);
    };
    set(DWMWA_WINDOW_CORNER_PREFERENCE, if page { DWMWCP_ROUND } else { DWMWCP_DONOTROUND } as u32);
    set(DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE);
}

#[cfg(not(windows))]
pub fn style_window(_frame: &eframe::Frame, _page: bool) {}

/// Aero's window handle, which pages are placed inside. 0 if unavailable.
#[cfg(windows)]
pub fn hwnd(frame: &eframe::Frame) -> isize {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Some(window) = frame.winit_window() else { return 0 };
    let Ok(handle) = window.window_handle() else { return 0 };
    match handle.as_raw() {
        RawWindowHandle::Win32(h) => h.hwnd.get(),
        _ => 0,
    }
}

#[cfg(not(windows))]
pub fn hwnd(_frame: &eframe::Frame) -> isize {
    0
}

/// The usable part of Aero's current monitor, in egui screen coordinates.
#[cfg(windows)]
pub fn work_area(hwnd: isize, pixels_per_point: f32) -> Option<eframe::egui::Rect> {
    use eframe::egui::{pos2, Rect};
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};

    if hwnd == 0 {
        return None;
    }
    let monitor = unsafe { MonitorFromWindow(hwnd as _, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return None;
    }
    let area = info.rcWork;
    let point = |x, y| pos2(x as f32 / pixels_per_point, y as f32 / pixels_per_point);
    Some(Rect::from_min_max(point(area.left, area.top), point(area.right, area.bottom)))
}

#[cfg(not(windows))]
pub fn work_area(_hwnd: isize, _pixels_per_point: f32) -> Option<eframe::egui::Rect> {
    None
}

/// Whether Aero is the window in front. egui alone says "not focused" while a page
/// (WebView2's child window) has the keyboard, which would grey out the window buttons.
#[cfg(windows)]
pub fn is_foreground(hwnd: isize) -> bool {
    hwnd != 0 && unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() } as isize == hwnd
}

/// Two Aeros would overwrite each other's tabs, so only one runs per data folder. The first holds
/// a named lock; a later one finds it taken, asks the first to show its window, and should close.
#[cfg(windows)]
pub struct OnlyAero(std::sync::atomic::AtomicPtr<std::ffi::c_void>);

/// Aero's main window, for when a second Aero asks to see it.
#[cfg(windows)]
pub static MAIN_WINDOW: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

#[cfg(windows)]
impl OnlyAero {
    /// `None`: there is one already.
    pub fn claim(folder: &std::path::Path) -> Option<Self> {
        use std::sync::atomic::Ordering::Relaxed;
        use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, WAIT_OBJECT_0};
        use windows_sys::Win32::System::Threading::{CreateEventW, CreateMutexW, SetEvent, WaitForSingleObject, INFINITE};
        use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, IsIconic, ShowWindowAsync, ASFW_ANY, SW_RESTORE};
        let id: String = sha256(folder.to_string_lossy().to_lowercase().as_bytes()).unwrap_or_default()[..8].iter().map(|b| format!("{b:02x}")).collect();
        let name = |what: &str| format!("Local\\Aero-{what}-{id}\0").encode_utf16().collect::<Vec<u16>>();
        unsafe {
            let lock = CreateMutexW(std::ptr::null(), 0, name("open").as_ptr());
            let taken = GetLastError() == ERROR_ALREADY_EXISTS;
            let show = CreateEventW(std::ptr::null(), 0, 0, name("show").as_ptr());
            if taken {
                AllowSetForegroundWindow(ASFW_ANY); // Windows only lets the program you just started hand this on
                SetEvent(show);
                CloseHandle(show);
                CloseHandle(lock);
                return None;
            }
            let show = show as isize;
            std::thread::spawn(move || {
                while WaitForSingleObject(show as _, INFINITE) == WAIT_OBJECT_0 {
                    let window = MAIN_WINDOW.load(Relaxed);
                    if IsIconic(window as _) != 0 {
                        ShowWindowAsync(window as _, SW_RESTORE);
                    }
                    to_front(window);
                }
            });
            Some(Self(lock.into()))
        }
    }

    /// Lets the next Aero start properly, once this one has saved its tabs.
    pub fn let_go(&self) {
        let lock = self.0.swap(std::ptr::null_mut(), std::sync::atomic::Ordering::Relaxed);
        if !lock.is_null() {
            unsafe { windows_sys::Win32::Foundation::CloseHandle(lock) };
        }
    }
}

#[cfg(all(test, windows))]
#[test]
fn only_one_aero_per_folder() {
    let folder = std::env::temp_dir().join(format!("aero-only-{}", std::process::id()));
    let first = OnlyAero::claim(&folder).unwrap();
    assert!(OnlyAero::claim(&folder).is_none() && OnlyAero::claim(&folder).is_none());
    assert!(OnlyAero::claim(&folder.join("other")).is_some());
    first.let_go();
    assert!(OnlyAero::claim(&folder).is_some());
}

/// Brings Aero's main window back in front, after one of its small windows had the keyboard.
#[cfg(windows)]
pub fn to_front(hwnd: isize) {
    if hwnd != 0 {
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::SetForegroundWindow(hwnd as _) };
    }
}

/// Gives the keyboard back to Aero's own window (from a page), so typing reaches the address field.
#[cfg(windows)]
pub fn take_keyboard(hwnd: isize) {
    if hwnd != 0 {
        unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(hwnd as _) };
    }
}

/// Moves and resizes the window in one step (physical pixels), so growing and shrinking look smooth.
#[cfg(windows)]
pub fn set_window_rect(hwnd: isize, x: i32, y: i32, w: i32, h: i32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER};
    if hwnd != 0 {
        unsafe { SetWindowPos(hwnd as _, std::ptr::null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE) };
    }
}

#[cfg(not(windows))]
pub fn set_window_rect(_hwnd: isize, _x: i32, _y: i32, _w: i32, _h: i32) {}

/// Lets the mouse grab the page window's edges. Pages fill the window and would take those
/// clicks, so an invisible child window, only `edge` pixels wide all round, lies on top of them
/// and hands its clicks to Aero's window as "resize from this side". `None` takes it away.
#[cfg(windows)]
pub fn resize_edges(hwnd: isize, edge: Option<i32>) {
    use std::cell::Cell;
    use windows_sys::core::w;
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, DeleteObject, SetWindowRgn, RGN_DIFF};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    thread_local!(static FRAME: Cell<(HWND, [i32; 3])> = const { Cell::new((std::ptr::null_mut(), [0; 3])) });

    if hwnd == 0 {
        return;
    }
    let (mut frame, last) = FRAME.get();
    unsafe {
        let Some(edge) = edge else {
            if !frame.is_null() && last != [0; 3] {
                ShowWindow(frame, SW_HIDE);
                FRAME.set((frame, [0; 3]));
            }
            return;
        };
        if frame.is_null() {
            let class = WNDCLASSW { lpfnWndProc: Some(edge_window), lpszClassName: w!("AeroEdges"), ..std::mem::zeroed() };
            RegisterClassW(&class);
            frame = CreateWindowExW(WS_EX_LAYERED, w!("AeroEdges"), w!(""), WS_CHILD | WS_CLIPSIBLINGS, 0, 0, 0, 0, hwnd as _, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null());
            if frame.is_null() {
                return;
            }
            // As good as invisible. Fully invisible (0) would let clicks fall through.
            SetLayeredWindowAttributes(frame, 0, 1, LWA_ALPHA);
        }
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(hwnd as _, &mut r);
        let now = [r.right, r.bottom, edge];
        if now != last {
            let ring = CreateRectRgn(0, 0, r.right, r.bottom);
            let inside = CreateRectRgn(edge, edge, r.right - edge, r.bottom - edge);
            CombineRgn(ring, ring, inside, RGN_DIFF);
            DeleteObject(inside);
            SetWindowRgn(frame, ring, 0); // Windows owns the region from here
            SetWindowLongPtrW(frame, GWLP_USERDATA, edge as _);
        }
        // Also when a new page has been put on top of it.
        if now != last || GetTopWindow(hwnd as _) != frame {
            SetWindowPos(frame, HWND_TOP, 0, 0, r.right, r.bottom, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        FRAME.set((frame, now));
    }
}

#[cfg(windows)]
unsafe extern "system" fn edge_window(hwnd: windows_sys::Win32::Foundation::HWND, msg: u32, w: usize, l: isize) -> isize {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        match msg {
            WM_NCHITTEST => {
                let mut r = std::mem::zeroed();
                GetWindowRect(hwnd, &mut r);
                let (x, y) = (l as i16 as i32, (l >> 16) as i16 as i32);
                // Corners reach a little further along the sides, so they're easy to hit.
                let corner = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as i32 * 3;
                let edge = corner / 3;
                let (left, right) = (x < r.left + edge, x >= r.right - edge);
                let (top, bottom) = (y < r.top + edge, y >= r.bottom - edge);
                let (near_left, near_right) = (x < r.left + corner, x >= r.right - corner);
                let (near_top, near_bottom) = (y < r.top + corner, y >= r.bottom - corner);
                (match () {
                    _ if (top && near_left) || (left && near_top) => HTTOPLEFT,
                    _ if (top && near_right) || (right && near_top) => HTTOPRIGHT,
                    _ if (bottom && near_left) || (left && near_bottom) => HTBOTTOMLEFT,
                    _ if (bottom && near_right) || (right && near_bottom) => HTBOTTOMRIGHT,
                    _ if left => HTLEFT,
                    _ if right => HTRIGHT,
                    _ if top => HTTOP,
                    _ => HTBOTTOM,
                }) as isize
            }
            WM_NCLBUTTONDOWN => {
                ReleaseCapture();
                PostMessageW(GetParent(hwnd), WM_NCLBUTTONDOWN, w, l);
                0
            }
            WM_ERASEBKGND => 1,
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }
}

#[cfg(not(windows))]
pub fn resize_edges(_hwnd: isize, _edge: Option<i32>) {}

/// A plain Windows message box, for problems Aero can't show in its own window.
#[cfg(windows)]
pub fn message(title: &str, text: &str) {
    message_box(title, text, windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONWARNING);
}

/// A plain Windows message box with good news (the installer's).
#[cfg(windows)]
pub fn info(title: &str, text: &str) {
    message_box(title, text, windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONINFORMATION);
}

/// A Yes/No question; true for Yes.
#[cfg(windows)]
pub fn ask(title: &str, text: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONQUESTION, MB_YESNO};
    message_box(title, text, MB_YESNO | MB_ICONQUESTION) == IDYES
}

#[cfg(windows)]
fn message_box(title: &str, text: &str, style: u32) -> i32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_SETFOREGROUND};
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide(title).as_ptr(), style | MB_SETFOREGROUND) }
}

/// Locks bytes to this Windows account (DPAPI): another account, or the file copied to another
/// PC, can't open them.
#[cfg(windows)]
pub fn lock(bytes: &[u8]) -> Option<Vec<u8>> {
    dpapi(bytes, true)
}

#[cfg(windows)]
pub fn unlock(bytes: &[u8]) -> Option<Vec<u8>> {
    dpapi(bytes, false)
}

#[cfg(windows)]
fn dpapi(bytes: &[u8], lock: bool) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::*;
    let input = CRYPT_INTEGER_BLOB { cbData: bytes.len().try_into().ok()?, pbData: bytes.as_ptr().cast_mut() };
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        let done = if lock {
            CryptProtectData(&input, windows::core::PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        } else {
            CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        };
        done.ok()?;
        let copy = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        std::ptr::write_bytes(out.pbData, 0, out.cbData as usize);
        let _ = LocalFree(Some(HLOCAL(out.pbData.cast())));
        Some(copy)
    }
}

#[cfg(windows)]
pub fn sha256(bytes: &[u8]) -> Option<[u8; 32]> {
    use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};
    let mut out = [0; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, bytes, &mut out) }.is_ok().then_some(out)
}

#[cfg(not(windows))]
pub fn sha256(_bytes: &[u8]) -> Option<[u8; 32]> {
    None
}

/// Unpacks a zip into a folder with Windows' own tar, which never writes outside that folder.
#[cfg(windows)]
pub fn unzip(zip: &std::path::Path, to: &std::path::Path) -> bool {
    use std::os::windows::process::CommandExt;
    let Some(root) = std::env::var_os("SystemRoot") else { return false };
    let mut tar = std::process::Command::new(std::path::Path::new(&root).join(r"System32\tar.exe"));
    tar.arg("-xf").arg(zip).arg("-C").arg(to).creation_flags(0x0800_0000); // no console flashing up
    tar.status().is_ok_and(|s| s.success())
}

#[cfg(not(windows))]
pub fn unzip(_zip: &std::path::Path, _to: &std::path::Path) -> bool {
    false
}

/// Windows' "Open file" window, for one kind of file: its name ("Pictures") and endings ("*.png;*.jpg").
#[cfg(windows)]
pub fn pick_file(hwnd: isize, title: &str, kind: &str, endings: &str) -> Option<std::path::PathBuf> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Shell::{Common::COMDLG_FILTERSPEC, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dialog.SetTitle(&HSTRING::from(title)).ok()?;
        let (kind, endings) = (HSTRING::from(kind), HSTRING::from(endings));
        dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(kind.as_ptr()), pszSpec: PCWSTR(endings.as_ptr()) }]).ok()?;
        dialog.Show(Some(HWND(hwnd as _))).ok()?;
        let path = dialog.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let picked = path.to_string().ok();
        CoTaskMemFree(Some(path.0.cast()));
        picked.map(Into::into)
    }
}

/// Opens File Explorer with the file selected, or just its folder while the file isn't there yet.
#[cfg(windows)]
pub fn show_in_folder(file: &std::path::Path) {
    use std::os::windows::process::CommandExt;
    let mut explorer = std::process::Command::new("explorer.exe");
    match file.parent() {
        _ if file.exists() => explorer.raw_arg(format!("/select,\"{}\"", file.display())),
        Some(dir) => explorer.arg(dir),
        None => return,
    };
    let _ = explorer.spawn();
}

#[cfg(not(windows))]
pub fn lock(_bytes: &[u8]) -> Option<Vec<u8>> {
    None
}

#[cfg(not(windows))]
pub fn unlock(_bytes: &[u8]) -> Option<Vec<u8>> {
    None
}

#[cfg(not(windows))]
pub fn pick_file(_hwnd: isize, _title: &str, _kind: &str, _endings: &str) -> Option<std::path::PathBuf> {
    None
}

#[cfg(not(windows))]
pub fn show_in_folder(_file: &std::path::Path) {}

#[cfg(not(windows))]
pub fn info(title: &str, text: &str) {
    message(title, text);
}

#[cfg(not(windows))]
pub fn ask(_title: &str, _text: &str) -> bool {
    false
}

#[cfg(not(windows))]
pub fn message(title: &str, text: &str) {
    eprintln!("{title}: {text}");
}

/// Decodes a PNG, JPEG or WebP into `size`×`size` RGBA pixels.
pub fn decode_image(bytes: &[u8], size: u32) -> Option<Vec<u8>> {
    decode(bytes, |_, _| (size, size)).map(|(px, _)| px)
}

/// Decodes a picture to at most `w`×`h`, keeping its shape. Returns RGBA pixels and their size.
pub fn decode_picture(bytes: &[u8], w: u32, h: u32) -> Option<(Vec<u8>, [usize; 2])> {
    decode(bytes, |pw, ph| {
        let k = (w as f32 / pw as f32).min(h as f32 / ph as f32).min(1.0);
        (((pw as f32 * k) as u32).max(1), ((ph as f32 * k) as u32).max(1))
    })
}

/// Decodes with Windows' own decoders, scaled to what `fit` makes of the picture's size, and turned
/// the right way up (phones save photos sideways, with a note saying so).
#[cfg(windows)]
fn decode(bytes: &[u8], fit: impl Fn(u32, u32) -> (u32, u32)) -> Option<(Vec<u8>, [usize; 2])> {
    use windows::Win32::Graphics::Imaging::*;
    use windows::core::w;
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); // already done on the UI thread; harmless
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = wic.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let frame = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?.GetFrame(0).ok()?;
        let scaled = wic.CreateBitmapScaler().ok()?;
        let turn = || -> Option<u16> {
            let mut note = PROPVARIANT::default();
            frame.GetMetadataQueryReader().ok()?.GetMetadataByName(w!("/app1/ifd/{ushort=274}"), &mut note).ok()?;
            u16::try_from(&note).ok()
        };
        let turn = match turn() {
            Some(3) => WICBitmapTransformRotate180,
            Some(6) => WICBitmapTransformRotate90,
            Some(8) => WICBitmapTransformRotate270,
            _ => WICBitmapTransformRotate0,
        };
        let sideways = turn == WICBitmapTransformRotate90 || turn == WICBitmapTransformRotate270;
        let (mut pw, mut ph) = (0, 0);
        frame.GetSize(&mut pw, &mut ph).ok()?;
        let (w, h) = if sideways { fit(ph, pw) } else { fit(pw, ph) };
        let (sw, sh) = if sideways { (h, w) } else { (w, h) };
        scaled.Initialize(&frame, sw, sh, WICBitmapInterpolationModeHighQualityCubic).ok()?;
        let upright = wic.CreateBitmapFlipRotator().ok()?;
        upright.Initialize(&wic.CreateBitmapFromSource(&scaled, WICBitmapCacheOnLoad).ok()?, turn).ok()?;
        let rgba = wic.CreateFormatConverter().ok()?;
        rgba.Initialize(&upright, &GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, None::<&IWICPalette>, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let mut px = vec![0; (w * h * 4) as usize];
        rgba.CopyPixels(std::ptr::null(), w * 4, &mut px).ok()?;
        Some((px, [w as usize, h as usize]))
    }
}

#[cfg(not(windows))]
fn decode(_bytes: &[u8], _fit: impl Fn(u32, u32) -> (u32, u32)) -> Option<(Vec<u8>, [usize; 2])> {
    None
}

#[cfg(not(windows))]
pub fn to_front(_hwnd: isize) {}

#[cfg(not(windows))]
pub fn take_keyboard(_hwnd: isize) {}

#[cfg(not(windows))]
pub fn is_foreground(_hwnd: isize) -> bool {
    false
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn locked_bytes_open_again_and_hide_their_text() {
        let locked = super::lock(b"made-up password").unwrap();
        assert!(!locked.windows(7).any(|w| w == b"made-up"));
        assert_eq!(super::unlock(&locked).unwrap(), b"made-up password");
        assert!(super::unlock(b"not locked by Windows").is_none());
    }
}
