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
/// (WebView2's child window) has the keyboard, which would grey out the window buttons.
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

#[cfg(not(windows))]
pub fn message(title: &str, text: &str) {
    eprintln!("{title}: {text}");
}

/// Decodes a PNG, JPEG or WebP with Windows' own decoders into `size`×`size` RGBA pixels.
#[cfg(windows)]
pub fn decode_image(bytes: &[u8], size: u32) -> Option<Vec<u8>> {
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); // already done on the UI thread; harmless
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = wic.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let frame = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?.GetFrame(0).ok()?;
        let scaled = wic.CreateBitmapScaler().ok()?;
        scaled.Initialize(&frame, size, size, WICBitmapInterpolationModeHighQualityCubic).ok()?;
        let rgba = wic.CreateFormatConverter().ok()?;
        rgba.Initialize(&scaled, &GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, None::<&IWICPalette>, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let mut px = vec![0; (size * size * 4) as usize];
        rgba.CopyPixels(std::ptr::null(), size * 4, &mut px).ok()?;
        Some(px)
    }
}

#[cfg(not(windows))]
pub fn decode_image(_bytes: &[u8], _size: u32) -> Option<Vec<u8>> {
    None
}

#[cfg(not(windows))]
pub fn take_keyboard(_hwnd: isize) {}

#[cfg(not(windows))]
pub fn is_foreground(_hwnd: isize) -> bool {
    false
}
