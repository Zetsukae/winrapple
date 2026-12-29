//! The three window buttons of the Apple style: thin signs in the text colour, a soft circle under the pointer. The title bar
//! here and the programs with their own top share them.
use std::ptr::null_mut;
use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*};

// the circle, the room between two and from the last one to the window's edge, logical px
const SIZE: i32 = 24;
const GAP: i32 = 8;
const EDGE: i32 = 10;

#[derive(Clone, Copy, PartialEq)]
pub enum Sign { Minimize, Maximize, Restore, Close }

/// How wide `count` buttons are together, logical px.
pub const fn buttons_width(count: i32) -> i32 {
    EDGE + count * (SIZE + GAP)
}

/// Where the button answers, `from_right` 0 being the last one: up to its neighbours and to the window's edge, without dead gaps.
pub fn button_rect(from_right: i32, right: i32, top: i32, bottom: i32, dpi: i32) -> RECT {
    let px = |v: i32| v * dpi / 96;
    let end = if from_right == 0 { right } else { right - px(buttons_width(from_right)) + px(GAP / 2) };
    RECT { left: right - px(buttons_width(from_right + 1)) + px(GAP / 2), top, right: end, bottom }
}

fn segment((x, y): (f32, f32), (ax, ay): (f32, f32), (bx, by): (f32, f32)) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (x - ax - dx * t).hypot(y - ay - dy * t)
}

fn square((x, y): (f32, f32), half: f32, r: f32) -> f32 {
    let (dx, dy) = (x.abs() - half + r, y.abs() - half + r);
    dx.max(dy).min(0.0) + dx.max(0.0).hypot(dy.max(0.0)) - r
}

/// The distance of a point (logical px from the button's middle) to the sign's line.
fn sign_distance(sign: Sign, p: (f32, f32)) -> f32 {
    const H: f32 = 4.5;
    match sign {
        Sign::Minimize => segment(p, (-H, 0.0), (H, 0.0)),
        Sign::Close => segment(p, (-H, -H), (H, H)).min(segment(p, (-H, H), (H, -H))),
        Sign::Maximize => square(p, H, 1.8).abs(),
        Sign::Restore => {
            let front = square((p.0 + 1.0, p.1 - 1.0), H - 1.0, 1.5);
            let back = square((p.0 - 1.0, p.1 + 1.0), H - 1.0, 1.5).abs();
            // the one behind stops short of the one in front
            front.abs().min(back.max(1.4 - front))
        }
    }
}

/// Draws one over what is there. `ink` is the colour of the window's text.
pub fn paint_button(dc: HDC, r: &RECT, sign: Sign, ink: u32, (hot, held): (bool, bool), active: bool, dpi: i32) {
    let k = dpi as f32 / 96.0;
    let size = (SIZE as f32 * k).round() as i32;
    // the last button answers up to the edge, its circle stands where the others' do
    let x = r.left + (GAP * dpi / 96) / 2;
    let y = r.top + (r.bottom - r.top - size) / 2;
    let fill = match (hot, held) {
        (true, true) => 0.24,
        (true, false) => 0.12,
        _ => 0.0,
    };
    let line = if hot { 1.0 } else if active { 0.72 } else { 0.38 };
    let middle = size as f32 / 2.0;
    // a level line between two rows of pixels would be a blur over both
    let level = if sign == Sign::Minimize && size % 2 == 0 { 0.5 } else { 0.0 };
    blend(dc, RECT { left: x, top: y, right: x + size, bottom: y + size }, ink, |x, y| {
        let at = (x - middle, y - middle);
        let circle = (middle - at.0.hypot(at.1) + 0.5).clamp(0.0, 1.0) * fill;
        let half = 0.6 * k; // of the line's width
        let mark = (half - sign_distance(sign, (at.0 / k, (at.1 + level) / k)) * k + 0.5).clamp(0.0, 1.0) * line;
        circle + mark * (1.0 - circle)
    });
}

/// A capsule of `ink`, `share` strong, over what is there: what lies under a chosen menu's name.
pub(super) fn paint_capsule(dc: HDC, r: RECT, ink: u32, share: f32) {
    paint_round(dc, r, ink, share, i32::MAX);
}

/// The same with corners of this radius, px.
pub fn paint_round(dc: HDC, r: RECT, ink: u32, share: f32, radius: i32) {
    let (w, h) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
    let end = (w.min(h) / 2.0).min(radius as f32);
    blend(dc, r, ink, |x, y| {
        let (dx, dy) = (((x - w / 2.0).abs() - w / 2.0 + end).max(0.0), ((y - h / 2.0).abs() - h / 2.0 + end).max(0.0));
        (end - dx.hypot(dy) + 0.5).clamp(0.0, 1.0) * share
    });
}

/// Lays `ink` over the picture in `r`, as strong at each pixel's middle as `share` says.
fn blend(dc: HDC, r: RECT, ink: u32, share: impl Fn(f32, f32) -> f32) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return;
    }
    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..info.bmiHeader };
        let mut bits = null_mut();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bmp.is_null() {
            return;
        }
        let mem = CreateCompatibleDC(dc);
        let old = SelectObject(mem, bmp);
        BitBlt(mem, 0, 0, w, h, dc, r.left, r.top, SRCCOPY);
        GdiFlush();
        let ink = (ink & 0xFF) << 16 | ink & 0xFF00 | ink >> 16 & 0xFF; // COLORREF to the bitmap's order
        for (i, px) in std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize).iter_mut().enumerate() {
            let a = share((i as i32 % w) as f32 + 0.5, (i as i32 / w) as f32 + 0.5);
            let c = |s: u32| {
                let (from, to) = ((*px >> s & 255) as f32, (ink >> s & 255) as f32);
                ((from + (to - from) * a).round() as u32) << s
            };
            *px = *px & 0xFF000000 | c(16) | c(8) | c(0);
        }
        BitBlt(dc, r.left, r.top, w, h, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old);
        DeleteDC(mem);
        DeleteObject(bmp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_answer_without_gaps_and_up_to_the_edge() {
        for dpi in [96, 120, 144, 192] {
            let [close, max, min] = [0, 1, 2].map(|i| button_rect(i, 1000, 0, 31, dpi));
            assert_eq!((close.right, close.left, max.left), (1000, max.right, min.right));
            assert_eq!(1000 - min.left, buttons_width(3) * dpi / 96 - (GAP / 2) * dpi / 96);
            assert_eq!(max.right - max.left, (SIZE + GAP) * dpi / 96);
        }
    }

    #[test]
    fn the_signs_are_centred() {
        for sign in [Sign::Minimize, Sign::Maximize, Sign::Close] {
            for p in [(3.0, 1.0), (4.5, 4.5), (0.5, 2.0)] {
                assert_eq!(sign_distance(sign, p), sign_distance(sign, (-p.0, p.1)));
                assert_eq!(sign_distance(sign, p), sign_distance(sign, (p.0, -p.1)));
            }
        }
    }
}
