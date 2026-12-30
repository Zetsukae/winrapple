use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::{Dwm::{DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_COLOR_DEFAULT, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE}, Gdi::{RedrawWindow, RDW_FRAME, RDW_INVALIDATE}},
};

const CANVAS: u32 = crate::BG[2] as u32 | (crate::BG[1] as u32) << 8 | (crate::BG[0] as u32) << 16;

/// The viewer keeps a neutral canvas for photos; the native frame follows WinRust.
pub(super) fn apply(hwnd: HWND) {
    let (dark, caption, text) = if winrust_common::style::high_contrast() {
        // Leave the caption and its buttons to Windows when a contrast theme is active.
        (false, DWMWA_COLOR_DEFAULT, DWMWA_COLOR_DEFAULT)
    } else {
        let p = winrust_common::style::pal();
        if winrust_common::style::apple() { (true, CANVAS, 0xE6_E6_E6) } else { (!winrust_common::style::style().light(), p.bg, p.text) }
    };
    let set = |attr: i32, value: u32| unsafe { DwmSetWindowAttribute(hwnd, attr as u32, (&raw const value).cast(), size_of::<u32>() as u32) };
    set(DWMWA_USE_IMMERSIVE_DARK_MODE, u32::from(dark));
    // The immersive flag alone can keep a light caption when Windows uses Light.
    // Older Windows without explicit caption colors retains its own native frame.
    set(DWMWA_CAPTION_COLOR, caption);
    set(DWMWA_TEXT_COLOR, text);
    let p = winrust_common::style::pal();
    // in the Apple style the frame is as dark as the canvas, also by day: one surface around the photo
    let (bg, text) = if winrust_common::style::apple() && !winrust_common::style::high_contrast() { (CANVAS, 0xE6_E6_E6) } else { (p.bg, p.text) };
    winrust_common::style::round_window(hwnd, bg, text, false);
    winrust_common::style::menus(); // the right-click menu follows too
}

pub(super) fn refresh(hwnd: HWND) {
    winrust_common::style::reload();
    apply(hwnd);
    unsafe { RedrawWindow(hwnd, std::ptr::null(), std::ptr::null_mut(), RDW_FRAME | RDW_INVALIDATE) };
}
