//! How far a glass window has come in or gone out: Windows mixes its finished picture with the screen, nothing is painted again.
use super::*;

thread_local! { static VEIL: RefCell<HashMap<isize, u8>> = RefCell::default(); }

/// The opacity the next frame of `hwnd` is shown with.
pub(super) fn alpha(hwnd: HWND) -> u8 {
    VEIL.with_borrow(|v| v.get(&(hwnd as isize)).copied().unwrap_or(255))
}

pub(crate) fn opacity(hwnd: HWND) -> f32 {
    alpha(hwnd) as f32 / 255.0
}

pub(super) fn lift(hwnd: HWND) {
    VEIL.with_borrow_mut(|v| v.remove(&(hwnd as isize)));
}

/// Shows `hwnd` with `opacity` at (x, y).
pub(crate) unsafe fn veil(hwnd: HWND, opacity: f32, x: i32, y: i32) {
    let a = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    if a == 255 { lift(hwnd) } else { VEIL.with_borrow_mut(|v| _ = v.insert(hwnd as isize, a)) }
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: a, AlphaFormat: AC_SRC_ALPHA as u8 };
    let at = POINT { x, y };
    if UpdateLayeredWindow(hwnd, null_mut(), &at, std::ptr::null(), null_mut(), std::ptr::null(), 0, &blend, ULW_ALPHA) == 0 {
        SetWindowPos(hwnd, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); // no frame yet
    }
}
