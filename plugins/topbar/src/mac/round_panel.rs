//! A panel without glass (clipboard, emoji) with the round corners of the glass ones: Windows itself rounds by 8 px at most,
//! so the finished picture gets its own transparency and a thin rim.

use super::*;
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;

pub(crate) const RADIUS: i32 = 20;

/// How far (x, y), a pixel's middle, is inside a `w` x `h` rectangle with corners of `r`; negative outside.
fn depth(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let (dx, dy) = ((x - w / 2.0).abs() - w / 2.0 + r, (y - h / 2.0).abs() - h / 2.0 + r);
    r - dx.max(0.0).hypot(dy.max(0.0)) - dx.max(dy).min(0.0)
}

/// Makes `px` (BGRX, `w` wide) opaque inside the round shape and clear outside it, premultiplied, with a rim of `rim`.
pub(crate) fn cut(px: &mut [u8], w: usize, r: f32, rim: u32) {
    let h = px.len() / 4 / w.max(1);
    let rim = [(rim >> 16) as u8, (rim >> 8) as u8, rim as u8];
    for (i, p) in px.chunks_exact_mut(4).enumerate() {
        let d = depth((i % w) as f32 + 0.5, (i / w) as f32 + 0.5, w as f32, h as f32, r);
        let (a, edge) = ((d + 0.5).clamp(0.0, 1.0), (1.5 - d).clamp(0.0, 1.0));
        for (c, e) in p.iter_mut().zip(rim) {
            *c = ((*c as f32 * (1.0 - edge) + e as f32 * edge) * a) as u8;
        }
        p[3] = (a * 255.0) as u8;
    }
}

pub(crate) fn rim() -> u32 {
    if style().light() { mix(pal().bg, pal().dim, 0.3) } else { mix(pal().bg, pal().text, 0.16) }
}

/// Paints the window `hw` with `draw`. In the Apple look it is shown round; otherwise `draw` paints straight onto `wdc`.
pub(crate) unsafe fn show(hw: HWND, wdc: HDC, rc: RECT, draw: impl Fn(HDC, RECT)) {
    let (ex, round) = (GetWindowLongPtrW(hw, GWL_EXSTYLE), mac());
    let layered = ex & WS_EX_LAYERED as isize != 0;
    if round != layered {
        SetWindowLongPtrW(hw, GWL_EXSTYLE, ex ^ WS_EX_LAYERED as isize);
        let corner: i32 = if round || style().square() { 1 } else { 2 }; // DWMWCP_DONOTROUND, DWMWCP_ROUND
        DwmSetWindowAttribute(hw, 33, &corner as *const i32 as _, 4);
    }
    let (w, h) = (rc.right, rc.bottom);
    if !round || w <= 0 || h <= 0 {
        return draw(wdc, rc);
    }
    let mut bi: BITMAPINFO = zeroed();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..zeroed() };
    let (dc, mut bits) = (CreateCompatibleDC(wdc), null_mut());
    let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if !bmp.is_null() {
        let old = SelectObject(dc, bmp as _);
        draw(dc, rc);
        GdiFlush();
        cut(std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize), w as usize, sc(RADIUS) as f32, rim());
        let (size, from) = (SIZE { cx: w, cy: h }, POINT { x: 0, y: 0 });
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        UpdateLayeredWindow(hw, null_mut(), null(), &size, dc, &from, 0, &blend, ULW_ALPHA);
        SelectObject(dc, old);
        DeleteObject(bmp as _);
    }
    DeleteDC(dc);
}

#[test]
fn corners_are_clear_the_middle_is_left_alone_and_the_rim_is_drawn() {
    let (w, h) = (60usize, 50usize);
    let mut px = vec![100u8; w * h * 4];
    cut(&mut px, w, 20.0, 0x00ff_0000);
    let at = |x: usize, y: usize| &px[(y * w + x) * 4..][..4];
    for (x, y) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)] { assert_eq!(at(x, y), [0; 4]); }
    assert_eq!(at(w / 2, h / 2), [100, 100, 100, 255]);
    assert_eq!(at(w / 2, 0), [255, 0, 0, 255]); // COLORREF: blue is the high byte
    assert!((0..w).any(|x| (1..255).contains(&at(x, 0)[3])), "smooth where the corner begins");
}
