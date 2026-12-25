//! Per-OS window tweaks.

/// Floating block (`page == false`): Windows 11 gives frameless windows a system shadow, a 1px
/// border and rounded corners over the whole window area, which shows up as a dark rectangle
/// behind the bar. Turn all three off; Aero draws its own shadow.
/// Page window (`page == true`): the window is opaque, so let Windows round its corners
/// (this also rounds the page inside) and give it its normal shadow.
#[cfg(windows)]
pub fn style_window(frame: Option<&eframe::Frame>, hwnd: isize, page: bool) {
    use windows_sys::Win32::Graphics::Dwm::{
        DwmEnableBlurBehindWindow, DwmSetWindowAttribute, DWM_BB_BLURREGION, DWM_BB_ENABLE,
        DWM_BLURBEHIND, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_DONOTROUND, DWMWCP_ROUND,
    };
    use winit::platform::windows::WindowExtWindows;

    let window = frame.and_then(|f| f.winit_window());
    if let Some(window) = window {
        window.set_undecorated_shadow(page);
    }
    let hwnd = hwnd as windows_sys::Win32::Foundation::HWND;
    if hwnd.is_null() {
        return;
    }
    let set = |attr: i32, value: u32| unsafe {
        // Fails harmlessly on Windows 10, which has no such attributes.
        DwmSetWindowAttribute(hwnd, attr as u32, (&value as *const u32).cast(), size_of::<u32>() as u32);
    };
    set(DWMWA_WINDOW_CORNER_PREFERENCE, if page { DWMWCP_ROUND } else { DWMWCP_DONOTROUND } as u32);
    set(DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE);
    // The page window's row is frosted glass: Windows' own Mica shows through it (Windows 11
    // 22H2 and later; elsewhere the call fails and the row stays solid).
    const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
    let backdrop = |kind: u32| unsafe {
        DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, (&kind as *const u32).cast(), size_of::<u32>() as u32) >= 0
    };
    let glass = page && backdrop(2); // Mica
    if !page {
        backdrop(1); // none: the block's corners stay clear
    }
    GLASS.store(glass, std::sync::atomic::Ordering::Relaxed);
    // Only the block, and the page window when it has glass, need an alpha-composited window.
    // Otherwise the page draws its whole client area, also when a WebView goes fullscreen.
    let opaque = page && !glass;
    unsafe {
        use windows_sys::Win32::Graphics::Gdi::{CreateRectRgn, DeleteObject};
        let region = if opaque { std::ptr::null_mut() } else { CreateRectRgn(0, 0, -1, -1) };
        let blur = DWM_BLURBEHIND {
            dwFlags: if opaque { DWM_BB_ENABLE } else { DWM_BB_ENABLE | DWM_BB_BLURREGION },
            fEnable: (!opaque).into(),
            hRgnBlur: region,
            fTransitionOnMaximized: 0,
        };
        DwmEnableBlurBehindWindow(hwnd, &blur);
        if !region.is_null() { DeleteObject(region); }
    }
    if window.is_none() {
        // Windows after the first are out of winit's reach, so their shadow is taken away in its stead.
        use windows_sys::Win32::UI::Shell::SetWindowSubclass;
        use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER};
        unsafe {
            SetWindowSubclass(hwnd, Some(shadowless), 1, page as usize);
            SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER);
        }
    }
}

/// winit leaves Windows a sliver of frame to hang a shadow on. The block (`page` = 0) has none.
#[cfg(windows)]
unsafe extern "system" fn shadowless(hwnd: windows_sys::Win32::Foundation::HWND, msg: u32, w: usize, l: isize, _id: usize, page: usize) -> isize {
    use windows_sys::Win32::UI::{Shell::DefSubclassProc, WindowsAndMessaging::WM_NCCALCSIZE};
    if msg == WM_NCCALCSIZE && w != 0 && page == 0 {
        return 0; // all of it is the window's inside
    }
    unsafe { DefSubclassProc(hwnd, msg, w, l) }
}

/// Dark or light glass, to match the row's colour; only tells Windows when it changes.
#[cfg(windows)]
pub fn glass_tone(hwnd: isize, dark: bool) {
    thread_local!(static TONE: std::cell::RefCell<std::collections::HashMap<isize, bool>> = Default::default());
    if !glass() || TONE.with_borrow(|t| t.get(&hwnd) == Some(&dark)) {
        return;
    }
    TONE.with_borrow_mut(|t| t.insert(hwnd, dark));
    let value = dark as u32;
    unsafe {
        windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(hwnd as _, 20, (&value as *const u32).cast(), 4);
    }
}
#[cfg(not(windows))]
pub fn glass_tone(_hwnd: isize, _dark: bool) {}

/// Frosted glass (Windows' Mica) behind one of Aero's small windows, found by its title among
/// this thread's windows, in the dark or light tone. False where Windows has no Mica.
#[cfg(windows)]
pub fn glass_panel(title: &str, dark: bool) -> bool {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumThreadWindows, GetWindowTextW};
    thread_local!(static DONE: std::cell::RefCell<std::collections::HashMap<isize, (bool, bool)>> = Default::default());
    struct Find(Vec<u16>, HWND);
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> i32 {
        let find = unsafe { &mut *(l as *mut Find) };
        let mut buf = [0u16; 64];
        let n = unsafe { GetWindowTextW(h, buf.as_mut_ptr(), 64) }.max(0) as usize;
        if buf[..n] == find.0[..] { find.1 = h; 0 } else { 1 }
    }
    let mut find = Find(title.encode_utf16().collect(), std::ptr::null_mut());
    unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(each), &mut find as *mut Find as LPARAM) };
    let hwnd = find.1;
    if hwnd.is_null() {
        return false;
    }
    let set = |attr: u32, value: u32| unsafe { DwmSetWindowAttribute(hwnd, attr, (&value as *const u32).cast(), 4) >= 0 };
    let ok = match DONE.with_borrow(|d| d.get(&(hwnd as isize)).copied()) {
        Some((ok, was)) if was == dark => return ok,
        Some((ok, _)) => ok,
        // Windows rounds it (8 px) and draws Mica behind it; no border line of its own.
        None => { set(33, 2); set(34, 0xFFFF_FFFE); set(38, 2) }
    };
    set(20, dark as u32);
    DONE.with_borrow_mut(|d| d.insert(hwnd as isize, (ok, dark)));
    ok
}
#[cfg(not(windows))]
pub fn glass_panel(_title: &str, _dark: bool) -> bool { false }

/// Whether the page window's row is glass (set by `style_window`).
pub static GLASS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn glass() -> bool {
    GLASS.load(std::sync::atomic::Ordering::Relaxed)
}

#[cfg(not(windows))]
pub fn style_window(_frame: Option<&eframe::Frame>, _hwnd: isize, _page: bool) {}

#[cfg(windows)]
pub fn animations() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let mut enabled = 1i32;
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&mut enabled as *mut i32).cast(), 0); }
    enabled != 0
}
#[cfg(not(windows))]
pub fn animations() -> bool { true }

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
pub fn visible_rect([left, top, right, bottom]: [i32; 4]) -> bool {
    use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::{MonitorFromRect, MONITOR_DEFAULTTONULL}};
    let rect = RECT { left, top, right, bottom };
    right > left && bottom > top && unsafe { !MonitorFromRect(&rect, MONITOR_DEFAULTTONULL).is_null() }
}
#[cfg(not(windows))]
pub fn visible_rect(_: [i32; 4]) -> bool { false }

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

/// Aero's own window with this title. 0 if there's none.
#[cfg(windows)]
pub fn window_titled(title: &str) -> isize {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumThreadWindows, GetWindowTextW};
    unsafe extern "system" fn look(hwnd: HWND, find: LPARAM) -> i32 {
        let find = unsafe { &mut *(find as *mut (Vec<u16>, isize)) };
        let mut title = [0; 64];
        let n = unsafe { GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32) } as usize;
        if title[..n] == find.0[..] {
            find.1 = hwnd as isize;
        }
        (find.1 == 0) as i32 // go on until found
    }
    let mut find = (title.encode_utf16().collect::<Vec<u16>>(), 0);
    unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(look), &raw mut find as LPARAM) };
    find.1
}

#[cfg(not(windows))]
pub fn window_titled(_title: &str) -> isize {
    0
}

/// Makes Aero's small window `title` belong to `owner`: it stays just above it, hides when it's
/// minimized, and never covers other apps. Done once per window.
#[cfg(windows)]
pub fn own(title: &str, owner: isize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowLongPtrW, GWLP_HWNDPARENT};
    thread_local!(static DONE: std::cell::RefCell<std::collections::HashSet<isize>> = Default::default());
    let h = window_titled(title);
    if h != 0 && owner != 0 && DONE.with_borrow_mut(|d| d.insert(h)) {
        unsafe { SetWindowLongPtrW(h as _, GWLP_HWNDPARENT, owner) };
    }
}

#[cfg(not(windows))]
pub fn own(_title: &str, _owner: isize) {}

/// Whether the window is on the screen, not minimized.
#[cfg(windows)]
pub fn is_showing(hwnd: isize) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible};
    unsafe { IsWindowVisible(hwnd as _) != 0 && IsIconic(hwnd as _) == 0 }
}

#[cfg(not(windows))]
pub fn is_showing(_hwnd: isize) -> bool {
    false
}

#[cfg(windows)]
pub fn is_minimized(hwnd: isize) -> bool {
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(hwnd as _) != 0 }
}

/// The colour along the top of `(x, y, w)` in the window, as it's shown on the screen: a panel's own
/// page can't say, as it may show another site inside. None if something covers it or it isn't one colour.
#[cfg(windows)]
pub fn shown_color(hwnd: isize, x: i32, y: i32, w: i32) -> Option<[u8; 3]> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::{BitBlt, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetPixel, ReleaseDC, SelectObject, SRCCOPY};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetAncestor, WindowFromPoint, GA_ROOT};
    if w < 10 {
        return None;
    }
    let spots = [1, 3, 5, 7, 9].map(|i| w * i / 10);
    unsafe {
        let mut at = POINT { x, y: y + 3 };
        ClientToScreen(hwnd as _, &mut at);
        if spots.iter().any(|s| GetAncestor(WindowFromPoint(POINT { x: at.x + s, y: at.y }), GA_ROOT) as isize != hwnd) {
            return None;
        }
        let screen = GetDC(std::ptr::null_mut());
        let copy = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, w, 1);
        let before = SelectObject(copy, bitmap);
        let copied = BitBlt(copy, 0, 0, w, 1, screen, at.x, at.y, SRCCOPY) != 0;
        let seen = spots.map(|s| GetPixel(copy, s, 0));
        SelectObject(copy, before);
        DeleteObject(bitmap);
        DeleteDC(copy);
        ReleaseDC(std::ptr::null_mut(), screen);
        let most = seen.into_iter().find(|c| seen.iter().filter(|o| *o == c).count() >= 4)?;
        (copied && most != u32::MAX).then_some([most as u8, (most >> 8) as u8, (most >> 16) as u8])
    }
}

#[cfg(not(windows))]
pub fn shown_color(_hwnd: isize, _x: i32, _y: i32, _w: i32) -> Option<[u8; 3]> {
    None
}

#[cfg(not(windows))]
pub fn is_minimized(_hwnd: isize) -> bool {
    false
}

/// Hands the memory a program isn't using back to Windows; what it does use comes straight back as
/// it's touched. Starting up leaves a lot behind: the graphics driver alone about 50 MB in Aero.
#[cfg(windows)]
pub fn hand_back_memory(program: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, SetProcessWorkingSetSize, PROCESS_SET_QUOTA};
    unsafe {
        let handle = OpenProcess(PROCESS_SET_QUOTA, 0, program);
        if !handle.is_null() {
            SetProcessWorkingSetSize(handle, usize::MAX, usize::MAX);
            CloseHandle(handle);
        }
    }
}

#[cfg(not(windows))]
pub fn hand_back_memory(_program: u32) {}

/// Whether the main mouse button is held, whichever window has the mouse.
#[cfg(windows)]
pub fn mouse_held() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};
    unsafe { GetAsyncKeyState(if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON } as i32) < 0 }
}

#[cfg(not(windows))]
pub fn mouse_held() -> bool {
    false
}

/// Whether a mouse button went down since this was last asked, in whatever window.
#[cfg(windows)]
pub fn mouse_pressed() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
    let pressed = |key: u16| unsafe { GetAsyncKeyState(key as i32) } != 0; // lowest bit: since last asked
    pressed(VK_LBUTTON) | pressed(VK_RBUTTON)
}

#[cfg(not(windows))]
pub fn mouse_pressed() -> bool {
    false
}

/// A point in the window as a point on the screen, in physical pixels.
#[cfg(windows)]
pub fn on_screen(hwnd: isize, x: i32, y: i32) -> (i32, i32) {
    let mut p = windows_sys::Win32::Foundation::POINT { x, y };
    unsafe { windows_sys::Win32::Graphics::Gdi::ClientToScreen(hwnd as _, &mut p) };
    (p.x, p.y)
}

/// Where the mouse is on the screen, in physical pixels.
#[cfg(windows)]
pub fn mouse() -> (i32, i32) {
    let mut p = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) };
    (p.x, p.y)
}

#[cfg(not(windows))]
pub fn mouse() -> (i32, i32) {
    (0, 0)
}

/// A window's place on the screen, in physical pixels: left, top, right, bottom.
#[cfg(windows)]
pub fn window_rect(hwnd: isize) -> [i32; 4] {
    let mut r = windows_sys::Win32::Foundation::RECT::default();
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd as _, &mut r) };
    [r.left, r.top, r.right, r.bottom]
}

#[cfg(not(windows))]
pub fn window_rect(_hwnd: isize) -> [i32; 4] {
    [0; 4]
}

/// Saved Windows placement, including the maximized state and the size restored by the title bar.
#[cfg(windows)]
pub struct Fullscreen(windows_sys::Win32::UI::WindowsAndMessaging::WINDOWPLACEMENT);

#[cfg(windows)]
impl Fullscreen {
    pub fn enter(hwnd: isize) -> Option<Self> {
        use windows_sys::Win32::Foundation::{POINT, RECT};
        use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let mut placement = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let hwnd = hwnd as _;
        unsafe {
            if GetWindowPlacement(hwnd, &mut placement) == 0
                || GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) == 0
            {
                return None;
            }
            if IsZoomed(hwnd) != 0 { ShowWindow(hwnd, SW_RESTORE); }

            // Fill the monitor with the client area, allowing for the invisible resize frame.
            let mut origin = POINT::default();
            let mut outer = RECT::default();
            let mut client = RECT::default();
            let monitor = info.rcMonitor;
            let positioned = ClientToScreen(hwnd, &mut origin) != 0
                && GetWindowRect(hwnd, &mut outer) != 0
                && GetClientRect(hwnd, &mut client) != 0
                && SetWindowPos(
                    hwnd, std::ptr::null_mut(),
                    monitor.left + outer.left - origin.x, monitor.top + outer.top - origin.y,
                    monitor.right - monitor.left + outer.right - outer.left - client.right,
                    monitor.bottom - monitor.top + outer.bottom - outer.top - client.bottom,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                ) != 0;
            if !positioned {
                SetWindowPlacement(hwnd, &placement);
                return None;
            }
            Some(Self(placement))
        }
    }

    pub fn restore(&self, hwnd: isize) {
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::SetWindowPlacement(hwnd as _, &self.0); }
    }
}

#[cfg(not(windows))]
pub struct Fullscreen;

#[cfg(not(windows))]
impl Fullscreen {
    pub fn enter(_: isize) -> Option<Self> { None }
    pub fn restore(&self, _: isize) {}
}

/// Lets the held mouse carry `hwnd` along, as if by its title bar. The button was pressed in
/// `from`, which is told it was let go, as it won't see that happen.
#[cfg(windows)]
pub fn carry(from: isize, hwnd: isize) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
    use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, HTCAPTION, WM_LBUTTONUP, WM_NCLBUTTONDOWN};
    let (x, y) = mouse();
    let at = ((y as u32) << 16 | (x as u32 & 0xffff)) as i32 as isize;
    unsafe {
        ReleaseCapture();
        PostMessageW(from as _, WM_LBUTTONUP, 0, -1); // nowhere: it must not click anything
        PostMessageW(hwnd as _, WM_NCLBUTTONDOWN, HTCAPTION as usize, at);
    }
}

#[cfg(not(windows))]
pub fn carry(_from: isize, _hwnd: isize) {}

/// Puts `hwnd` exactly where `other` is, maximized if that is, and in front.
#[cfg(windows)]
pub fn take_place(hwnd: isize, other: isize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, IsZoomed, ShowWindow, SW_MAXIMIZE, SW_RESTORE};
    unsafe {
        if IsIconic(hwnd as _) != 0 || IsZoomed(hwnd as _) != 0 {
            ShowWindow(hwnd as _, SW_RESTORE);
        }
        let [l, t, r, b] = window_rect(other);
        set_window_rect(hwnd, l, t, r - l, b - t);
        if IsZoomed(other as _) != 0 {
            ShowWindow(hwnd as _, SW_MAXIMIZE);
        }
    }
    to_front(hwnd);
}

#[cfg(not(windows))]
pub fn take_place(_hwnd: isize, _other: isize) {}

/// Two Aeros would overwrite each other's tabs, so only one runs per data folder. The first holds
/// a named lock; a later one finds it taken, asks the first to show its window, and should close.
#[cfg(windows)]
pub struct OnlyAero(std::sync::atomic::AtomicPtr<std::ffi::c_void>);

/// Set when Aero starts and when a second Aero hands it links (in `open.txt`): open them.
pub static OPEN_ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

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
                    OPEN_ASKED.store(true, Relaxed);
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
    use std::cell::RefCell;
    use std::collections::HashMap;
    use windows_sys::core::w;
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, DeleteObject, SetWindowRgn, RGN_DIFF};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    // For each of Aero's windows: its edges, and the size they were last made for.
    thread_local!(static FRAMES: RefCell<HashMap<isize, (HWND, [i32; 3])>> = RefCell::default());

    if hwnd == 0 {
        return;
    }
    let known = FRAMES.with_borrow(|f| f.get(&hwnd).copied());
    let set = |frame, now| FRAMES.with_borrow_mut(|f| f.insert(hwnd, (frame, now)));
    unsafe {
        // Windows may give a closed window's number to a new one, whose edges don't exist yet.
        let (mut frame, last) = known.filter(|k| GetParent(k.0) as isize == hwnd).unwrap_or((std::ptr::null_mut(), [0; 3]));
        let Some(edge) = edge else {
            if !frame.is_null() && last != [0; 3] {
                ShowWindow(frame, SW_HIDE);
                set(frame, [0; 3]);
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
        set(frame, now);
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

/// Notices waiting to be shown in Aero's own window, while Aero is running (`main.rs` sets it).
pub static NOTICES: std::sync::Mutex<Option<(eframe::egui::Context, Vec<(String, String)>)>> = std::sync::Mutex::new(None);

/// Hands a notice to the running Aero. False when it isn't running (the installer).
#[cfg(windows)]
fn notice(title: &str, text: &str) -> bool {
    let mut waiting = NOTICES.lock().unwrap_or_else(|e| e.into_inner());
    let Some((ctx, list)) = waiting.as_mut() else { return false };
    let new = (title.to_owned(), text.to_owned());
    if !list.contains(&new) {
        list.push(new);
    }
    ctx.request_repaint();
    true
}

/// Says what went wrong, in Aero's own window; in a plain Windows message box if Aero isn't running.
#[cfg(windows)]
pub fn message(title: &str, text: &str) {
    if !notice(title, text) {
        plain_message(title, text);
    }
}

/// A plain Windows message box, for when Aero can't draw anything itself.
#[cfg(windows)]
pub fn plain_message(title: &str, text: &str) {
    message_box(title, text, windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONWARNING);
}

/// The same with good news.
#[cfg(windows)]
pub fn info(title: &str, text: &str) {
    if notice(title, text) {
        return;
    }
    message_box(title, text, windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONINFORMATION);
}

/// The installer's Yes/No question; true for Yes. Aero itself asks in its own window (`Aero::ask`).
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

/// Asks with Windows Hello (PIN, face, fingerprint) that it's you; `true` too when this PC has none
/// set up. Waits for the answer, so not on the window's thread.
#[cfg(windows)]
pub fn is_it_you(hwnd: isize, why: &str) -> bool {
    use windows::core::{factory, Interface, Result, HSTRING};
    use windows::Security::Credentials::UI::{UserConsentVerificationResult as Answer, UserConsentVerifier, UserConsentVerifierAvailability as Hello};
    use windows::Win32::{Foundation::HWND, System::WinRT::IUserConsentVerifierInterop};
    let Ok(hello) = UserConsentVerifier::CheckAvailabilityAsync().and_then(|a| a.join()) else { return false };
    if matches!(hello, Hello::DeviceNotPresent | Hello::NotConfiguredForUser | Hello::DisabledByPolicy) {
        return true;
    }
    // Same answer type as the plain call, which has no window to belong to.
    fn ask<T: Interface>(_like: fn(&HSTRING) -> Result<T>, hwnd: isize, why: &str) -> Result<T> {
        let asker = factory::<UserConsentVerifier, IUserConsentVerifierInterop>()?;
        unsafe { asker.RequestVerificationForWindowAsync(HWND(hwnd as _), &HSTRING::from(why)) }
    }
    ask(UserConsentVerifier::RequestVerificationAsync, hwnd, why).and_then(|a| a.join()).is_ok_and(|a| a == Answer::Verified)
}

#[cfg(not(windows))]
pub fn is_it_you(_hwnd: isize, _why: &str) -> bool {
    false
}

/// Copies a password: kept out of Windows' clipboard history and its sync to other devices, and
/// wiped after 30 seconds unless something else was copied since.
#[cfg(windows)]
pub fn copy_secret(hwnd: isize, secret: &str) -> bool {
    use windows_sys::core::w;
    use windows_sys::Win32::System::DataExchange::*;
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    const CF_UNICODETEXT: u32 = 13;
    unsafe fn put(format: u32, bytes: &[u8]) -> bool {
        unsafe {
            let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
            let at = GlobalLock(memory);
            if at.is_null() {
                return false;
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), at.cast(), bytes.len());
            GlobalUnlock(memory);
            !SetClipboardData(format, memory).is_null()
        }
    }
    let text: Vec<u8> = secret.encode_utf16().chain(Some(0)).flat_map(u16::to_le_bytes).collect();
    unsafe {
        if OpenClipboard(hwnd as _) == 0 {
            return false;
        }
        EmptyClipboard();
        // Marked private first, so it's never there without the marks.
        for private in [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("CanIncludeInClipboardHistory"), w!("CanUploadToCloudClipboard")] {
            put(RegisterClipboardFormatW(private), &0u32.to_le_bytes());
        }
        let done = put(CF_UNICODETEXT, &text);
        CloseClipboard();
        let mine = GetClipboardSequenceNumber();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(30));
            if GetClipboardSequenceNumber() == mine && OpenClipboard(std::ptr::null_mut()) != 0 {
                EmptyClipboard();
                CloseClipboard();
            }
        });
        done
    }
}

#[cfg(not(windows))]
pub fn copy_secret(_hwnd: isize, _secret: &str) -> bool {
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

#[cfg(windows)]
pub fn clipboard_text(hwnd: isize) -> Option<String> {
    use windows_sys::Win32::System::{DataExchange::*, Memory::*};
    unsafe {
        if OpenClipboard(hwnd as _) == 0 { return None; }
        let handle = GetClipboardData(13);
        let ptr = GlobalLock(handle).cast::<u16>();
        let result = if ptr.is_null() { None } else {
            let data = std::slice::from_raw_parts(ptr, (GlobalSize(handle) / 2).min(65536));
            let result = data.iter().position(|c| *c == 0).map(|end| String::from_utf16_lossy(&data[..end]));
            GlobalUnlock(handle);
            result
        };
        CloseClipboard();
        result
    }
}
#[cfg(not(windows))]
pub fn plain_message(title: &str, text: &str) {
    message(title, text);
}
#[cfg(not(windows))]
pub fn clipboard_text(_: isize) -> Option<String> { None }

/// Now, in seconds since 1970 as the clock on the wall reads, for history's "14:02".
#[cfg(windows)]
pub fn local_now() -> u64 {
    let mut t = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    aero_core::history::seconds(t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

#[cfg(not(windows))]
pub fn local_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
