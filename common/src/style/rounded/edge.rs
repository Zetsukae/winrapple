//! What surrounds a rounded window: a click-through picture with the smooth rim and the shadow, and an unseen ring to resize by.
//! Both are owned by the window, so Windows keeps them right above it and hides them with it.
use super::Place;
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*};

/// How far the shadow reaches, logical px.
const REACH: i32 = 30;
/// How far outside the window its edge can still be grabbed, logical px.
const GRIP: i32 = 8;

#[derive(Clone, Copy, Default)]
pub(super) struct Edge {
    shade: isize,
    grip: isize,
    /// Size, radius, colour and whether active: what the picture shows.
    drawn: (i32, i32, i32, u32, bool),
}

/// The distance from the pixel's middle to a `w` by `h` box with corners of `r`; negative inside.
fn distance(x: i32, y: i32, w: i32, h: i32, r: f32) -> f32 {
    let far = |v: i32, len: i32| (v as f32 + 0.5 - len as f32 / 2.0).abs() - (len as f32 / 2.0 - r);
    let (dx, dy) = (far(x, w), far(y, h));
    dx.max(dy).min(0.0) + dx.max(0.0).hypot(dy.max(0.0)) - r
}

/// The whole pixels inside the visible window; those the curve cuts through belong to the picture.
pub(super) fn region(seen: &RECT, r: i32) -> HRGN {
    let (w, h) = (seen.right - seen.left, seen.bottom - seen.top);
    unsafe {
        let all = CreateRectRgn(seen.left, seen.top + r, seen.right, seen.bottom - r);
        for y in (0..r.min(h / 2)).flat_map(|y| [y, h - 1 - y]) {
            let x = (0..r).find(|&x| distance(x, y, w, h, r as f32) <= -0.5).unwrap_or(r);
            let row = CreateRectRgn(seen.left + x, seen.top + y, seen.right - x, seen.top + y + 1);
            CombineRgn(all, all, row, RGN_OR);
            DeleteObject(row);
        }
        all
    }
}

/// Paints rim and shadow into `out`, a zeroed picture of the window with `m` px around it (premultiplied BGRA).
pub(super) fn draw(out: &mut [u32], (w, h): (i32, i32), r: i32, m: i32, bg: u32, active: bool) {
    let (tw, th) = (w + 2 * m, h + 2 * m);
    let rgb = [bg >> 16 & 255, bg >> 8 & 255, bg & 255].map(|c| c as f32); // blue, green, red
    let light = rgb.iter().sum::<f32>() > 384.0;
    // a hairline: a darker one on light windows, a lighter one on dark ones
    let (line, line_a) = if light { (0.0, 0.16) } else { (255.0, 0.2) };
    let strong = if active { 0.34 } else { 0.18 };
    let drop = m / 4;
    let mut pixel = |x: i32, y: i32| {
        let d = distance(x - m, y - m, w, h, r as f32);
        let cover = (0.5 - d).clamp(0.0, 1.0);
        let rim = cover * (d + 1.5).clamp(0.0, 1.0) * line_a;
        let body = if d > -0.5 { cover } else { 0.0 }; // further in the window itself shows
        let near = distance(x - m, y - m - drop, w, h, r as f32).max(0.0) / (m - drop) as f32;
        let shade = if cover < 1.0 { (1.0 - near).max(0.0).powi(3) * strong * (1.0 - cover) } else { 0.0 };
        // line over body, both over the shadow
        let under = body * (1.0 - rim);
        let a = rim + under + shade * (1.0 - rim);
        if a > 0.0 {
            let c = |i: usize| (line * rim + rgb[i] * under).round().min(255.0) as u32;
            out[(y * tw + x) as usize] = ((a * 255.0).round().min(255.0) as u32) << 24 | c(2) << 16 | c(1) << 8 | c(0);
        }
    };
    let band = m + r + 1;
    for y in 0..th {
        if y < band || y >= th - band {
            (0..tw).for_each(|x| pixel(x, y));
        } else {
            (0..m + 2).chain(tw - m - 2..tw).for_each(|x| pixel(x, y));
        }
    }
}

unsafe extern "system" fn grip_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let owner = GetWindow(h, GW_OWNER);
        match msg {
            WM_NCHITTEST => {
                let mut r: RECT = std::mem::zeroed();
                GetWindowRect(h, &mut r);
                side(&r, lp as i16 as i32, (lp >> 16) as i16 as i32) as LRESULT
            }
            WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
                SetForegroundWindow(owner);
                PostMessageW(owner, msg, wp, lp);
                0
            }
            _ => DefWindowProcW(h, msg, wp, lp),
        }
    }
}

/// Which edge of the ring `r` the point pulls; near a corner both.
fn side(r: &RECT, x: i32, y: i32) -> u32 {
    let corner = ((r.bottom - r.top).min(r.right - r.left) / 4).min(32);
    let (left, right) = (x < r.left + corner, x >= r.right - corner);
    match (y < r.top + corner, y >= r.bottom - corner) {
        (true, _) if left => HTTOPLEFT,
        (true, _) if right => HTTOPRIGHT,
        (_, true) if left => HTBOTTOMLEFT,
        (_, true) if right => HTBOTTOMRIGHT,
        (true, _) => HTTOP,
        (_, true) => HTBOTTOM,
        _ if left => HTLEFT,
        _ => HTRIGHT,
    }
}

fn make(owner: HWND, through: bool) -> isize {
    use std::sync::Once;
    static CLASSES: Once = Once::new();
    let name = |t: bool| if t { windows_sys::w!("winrapple-shade") } else { windows_sys::w!("winrapple-grip") };
    unsafe {
        let module = GetModuleHandleW(null());
        CLASSES.call_once(|| {
            for t in [true, false] {
                let mut c: WNDCLASSW = std::mem::zeroed();
                (c.lpfnWndProc, c.hInstance, c.lpszClassName) = (Some(if t { DefWindowProcW } else { grip_proc }), module, name(t));
                RegisterClassW(&c);
            }
        });
        let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | if through { WS_EX_TRANSPARENT } else { 0 };
        CreateWindowExW(ex, name(through), null(), WS_POPUP, 0, 0, 0, 0, owner, null_mut(), module, null()) as isize
    }
}

impl Edge {
    #[cfg(test)]
    pub(super) fn is_shown(&self) -> bool {
        unsafe { IsWindowVisible(self.shade as HWND) != 0 && IsWindowVisible(self.grip as HWND) != 0 }
    }

    pub(super) fn destroy(self) {
        for h in [self.shade, self.grip] {
            if h != 0 {
                unsafe { DestroyWindow(h as HWND) };
            }
        }
    }

    /// Follows the window: moves both, and draws them again when the size or look changed.
    pub(super) fn update(&mut self, owner: HWND, p: &Place, r: i32, bg: u32, active: bool, again: bool) {
        unsafe {
            if IsWindowVisible(owner) == 0 {
                for h in [self.shade, self.grip].into_iter().filter(|&h| h != 0) {
                    ShowWindow(h as HWND, SW_HIDE);
                }
                return;
            }
            let (w, h) = (p.seen.right - p.seen.left, p.seen.bottom - p.seen.top);
            let (x, y) = (p.win.left + p.seen.left, p.win.top + p.seen.top);
            let (m, g) = (REACH * p.dpi / 96, GRIP * p.dpi / 96);
            if self.shade == 0 {
                self.shade = make(owner, true);
            }
            let sizes = GetWindowLongW(owner, GWL_STYLE) as u32 & WS_THICKFRAME != 0;
            if self.grip == 0 && sizes {
                self.grip = make(owner, false);
                SetLayeredWindowAttributes(self.grip as HWND, 0, 1, LWA_ALPHA);
            }
            let look = (w, h, r, bg, active);
            let new = look != self.drawn || again;
            if new {
                show(self.shade as HWND, (x - m, y - m), (w, h), r, m, bg, active);
            }
            if self.grip != 0 && (self.drawn.0, self.drawn.1, self.drawn.2) != (w, h, r) {
                let ring = CreateRectRgn(0, 0, w + 2 * g, h + 2 * g);
                let hole = region(&RECT { left: g, top: g, right: g + w, bottom: g + h }, r);
                CombineRgn(ring, ring, hole, RGN_DIFF);
                DeleteObject(hole);
                SetWindowRgn(self.grip as HWND, ring, 0);
            }
            self.drawn = look;
            let flags = SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW | SWP_NOOWNERZORDER;
            SetWindowPos(self.shade as HWND, null_mut(), x - m, y - m, w + 2 * m, h + 2 * m, flags);
            if self.grip != 0 {
                SetWindowPos(self.grip as HWND, null_mut(), x - g, y - g, w + 2 * g, h + 2 * g, flags);
            }
        }
    }
}

unsafe fn show(shade: HWND, at: (i32, i32), size: (i32, i32), r: i32, m: i32, bg: u32, active: bool) {
    let (tw, th) = (size.0 + 2 * m, size.1 + 2 * m);
    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: tw, biHeight: -th, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mem = CreateCompatibleDC(null_mut());
        let mut bits = null_mut();
        let bmp = CreateDIBSection(mem, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if !bmp.is_null() && !bits.is_null() {
            draw(std::slice::from_raw_parts_mut(bits.cast(), (tw * th) as usize), size, r, m, bg, active);
            let old = SelectObject(mem, bmp);
            let (to, all, zero) = (POINT { x: at.0, y: at.1 }, SIZE { cx: tw, cy: th }, POINT { x: 0, y: 0 });
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(shade, null_mut(), &to, &all, mem, &zero, 0, &blend, ULW_ALPHA);
            SelectObject(mem, old);
            DeleteObject(bmp);
        }
        DeleteDC(mem);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pixel_is_the_windows_or_the_rims() {
        let (w, h, r, m) = (300, 200, 18, 30);
        let mut out = vec![0u32; ((w + 2 * m) * (h + 2 * m)) as usize];
        draw(&mut out, (w, h), r, m, 0xF7F5F5, true);
        let cut = region(&RECT { left: 0, top: 0, right: w, bottom: h }, r);
        let alpha = |x: i32, y: i32| out[((y + m) * (w + 2 * m) + x + m) as usize] >> 24;
        for (x, y) in (0..r + 3).flat_map(|y| (0..r + 3).map(move |x| (x, y))) {
            let inside = unsafe { PtInRegion(cut, x, y) } != 0;
            assert_eq!(inside, distance(x, y, w, h, r as f32) <= -0.5, "{x} {y}");
            assert!(!inside || alpha(x, y) < 60, "the rim hides the window at {x} {y}");
        }
        unsafe { DeleteObject(cut) };
        assert_eq!([alpha(150, 100), alpha(20, 20), alpha(-m, -m)], [0, 0, 0]);
        assert!(alpha(150, h + 2) > alpha(150, h + 20) && alpha(150, h + 2) > alpha(150, -3));
    }

    #[test]
    fn the_ring_pulls_the_edge_it_is_at() {
        let r = RECT { left: 100, top: 100, right: 500, bottom: 400 };
        let at = |x, y| side(&r, x, y);
        assert_eq!([at(101, 101), at(499, 101), at(101, 399), at(499, 399)], [HTTOPLEFT, HTTOPRIGHT, HTBOTTOMLEFT, HTBOTTOMRIGHT]);
        assert_eq!([at(300, 101), at(300, 399), at(101, 250), at(499, 250)], [HTTOP, HTBOTTOM, HTLEFT, HTRIGHT]);
    }
}
