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

/// Whether Aero is the window in front. egui alone says "not focused" while a page
/// (Chromium's child window) has the keyboard, which would grey out the window buttons.
#[cfg(windows)]
pub fn is_foreground(hwnd: isize) -> bool {
    hwnd != 0 && unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() } as isize == hwnd
}

/// Gives the keyboard back to Aero's own window (from a page), so typing reaches the address field.
#[cfg(windows)]
pub fn take_keyboard(hwnd: isize) {
    if hwnd != 0 {
        unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(hwnd as _) };
    }
}

/// The colour along the page's top edge, read from the screen: `(x, y, w)` is the page's top
/// line in Aero's window, in physical pixels. None when the edge has no one main colour
/// (a photo or a busy header), so the row keeps its last colour.
#[cfg(windows)]
pub fn page_top_color(hwnd: isize, x: i32, y: i32, w: i32) -> Option<[u8; 3]> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, GetDC, GetPixel, ReleaseDC};
    const N: i32 = 17;
    let usable = w - 40; // skip the page's scrollbar at the right
    if hwnd == 0 || usable < 100 {
        return None;
    }
    let mut pt = POINT { x, y: y + 1 };
    let mut seen: Vec<(u32, i32)> = Vec::new();
    unsafe {
        ClientToScreen(hwnd as _, &mut pt);
        let dc = GetDC(std::ptr::null_mut());
        for i in 0..N {
            let c = GetPixel(dc, pt.x + 4 + usable * i / (N - 1), pt.y);
            if c == u32::MAX {
                continue; // off screen
            }
            match seen.iter_mut().find(|(k, _)| *k == c) {
                Some((_, n)) => *n += 1,
                None => seen.push((c, 1)),
            }
        }
        ReleaseDC(std::ptr::null_mut(), dc);
    }
    let (c, n) = seen.into_iter().max_by_key(|&(_, n)| n)?;
    // COLORREF is 0x00BBGGRR.
    (n * 10 >= N * 6).then(|| [c as u8, (c >> 8) as u8, (c >> 16) as u8])
}

#[cfg(not(windows))]
pub fn page_top_color(_hwnd: isize, _x: i32, _y: i32, _w: i32) -> Option<[u8; 3]> {
    None
}

#[cfg(not(windows))]
pub fn take_keyboard(_hwnd: isize) {}

#[cfg(not(windows))]
pub fn is_foreground(_hwnd: isize) -> bool {
    false
}
