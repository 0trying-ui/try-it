//! Per-OS tweaks so that only Aero's floating block is visible.

/// Windows 11 gives frameless windows a system shadow, a 1px border and rounded
/// corners over the whole window area, which shows up as a dark rectangle behind
/// the bar. Turn all three off; Aero draws its own shadow.
#[cfg(windows)]
pub fn make_window_invisible_around_content(window: &winit::window::Window) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_DONOTROUND,
    };
    use winit::platform::windows::WindowExtWindows;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    window.set_undecorated_shadow(false);

    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::Win32(h) = handle.as_raw() else { return };
    let hwnd = h.hwnd.get() as HWND;

    let set = |attr: i32, value: u32| unsafe {
        // Fails harmlessly on Windows 10, which has no such attributes.
        DwmSetWindowAttribute(hwnd, attr as u32, (&value as *const u32).cast(), size_of::<u32>() as u32);
    };
    set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND as u32);
    set(DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE);
}
