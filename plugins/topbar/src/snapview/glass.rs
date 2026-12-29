//! The preview of the Apple look: a pane of light glass with a bright rim and the corners of the windows themselves.
//! Drawn point by point, since the colour-with-opacity window of the other looks can only have hard corners.

use super::*;

/// Corner radius of the pane at 100 %, as the windows have it.
const ROUND: f32 = 18.0;

/// What the pane is made of: opacity of its white, of its rim, of the dark line around it and of the shade that sets it off
/// on white.
#[derive(Clone, Copy)]
struct Pane {
    fill: f32,
    rim: f32,
    line: f32,
    shade: f32,
}

fn pane(light: bool) -> Pane {
    if light { Pane { fill: 0.50, rim: 0.95, line: 0.22, shade: 0.16 } } else { Pane { fill: 0.28, rim: 0.65, line: 0.35, shade: 0.18 } }
}

/// Grey `v` at opacity `a`, premultiplied, over what is below it.
fn over(below: (f32, f32), v: f32, a: f32) -> (f32, f32) {
    (v * a + below.0 * (1.0 - a), a + below.1 * (1.0 - a))
}

/// The point `d` pixels inside the pane's edge (negative: outside).
fn point(d: f32, p: Pane, scale: f32) -> u32 {
    let cover = |d: f32| (d + 0.5).clamp(0.0, 1.0);
    let rim = 1.5 * scale;
    let c = over((0.0, 0.0), 0.0, p.line * cover(d) * (1.0 - cover(d - scale)));
    let c = over(c, 0.0, p.shade * cover(d - scale));
    let c = over(c, 0.96, p.fill * cover(d - scale));
    let (v, a) = over(c, 1.0, p.rim * cover(d - scale) * (1.0 - cover(d - scale - rim)));
    let (v, a) = ((v * 255.0).round() as u32, (a * 255.0).round() as u32);
    a << 24 | v << 16 | v << 8 | v
}

/// Fills `out` (`w` x `h`, premultiplied) with the pane.
pub(super) fn draw(out: &mut [u32], w: usize, h: usize, scale: f32, light: bool) {
    let p = pane(light);
    let r = (ROUND * scale).min(w.min(h) as f32 / 2.0);
    let band = (r.ceil() as usize + 1).min(w / 2).min(h / 2); // beyond it only the four straight sides matter
    let depth = |x: usize, y: usize| {
        let near = |i: usize, n: usize| i.min(n - 1 - i) as f32 + 0.5;
        let (dx, dy) = (near(x, w), near(y, h));
        if dx < r && dy < r { r - (r - dx).hypot(r - dy) } else { dx.min(dy) }
    };
    let inner = point(1000.0, p, scale);
    for (y, row) in out.chunks_exact_mut(w).enumerate().take(h) {
        let edge_row = y < band || y >= h - band;
        if edge_row {
            for x in (0..band).chain(w - band..w) {
                row[x] = point(depth(x, y), p, scale);
            }
            row[band..w - band].fill(point(depth(w / 2, y), p, scale));
        } else {
            row.fill(inner);
            for x in (0..band).chain(w - band..w) {
                row[x] = point(depth(x, y), p, scale);
            }
        }
    }
}

/// Puts the pane into the window, at the size the window has now.
pub(super) unsafe fn show(h: HWND) -> bool {
    let mut r: RECT = zeroed();
    GetWindowRect(h, &mut r);
    let (w, t) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || t <= 0 {
        return false;
    }
    let mut done = false;
    let screen = GetDC(null_mut());
    let dc = CreateCompatibleDC(screen);
    let mut bi: BITMAPINFO = zeroed();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -t, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..zeroed() };
    let mut bits: *mut std::ffi::c_void = null_mut();
    let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if !bmp.is_null() && !bits.is_null() {
        let old = SelectObject(dc, bmp);
        let scale = GetDpiForWindow(h).max(96) as f32 / 96.0;
        draw(std::slice::from_raw_parts_mut(bits.cast(), (w * t) as usize), w as usize, t as usize, scale, i18n::style::mac_light());
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        done = UpdateLayeredWindow(h, screen, null(), &SIZE { cx: w, cy: t }, dc, &POINT { x: 0, y: 0 }, 0, &blend, ULW_ALPHA) != 0;
        SelectObject(dc, old);
    }
    if !bmp.is_null() {
        DeleteObject(bmp);
    }
    DeleteDC(dc);
    ReleaseDC(null_mut(), screen);
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pane_has_round_corners_a_rim_and_an_even_middle() {
        for (w, h, scale) in [(400usize, 300usize, 1.0f32), (333, 501, 1.75), (20, 14, 1.0), (1, 1, 2.0)] {
            let mut px = vec![7u32; w * h];
            draw(&mut px, w, h, scale, true);
            let at = |x: usize, y: usize| px[y * w + x];
            assert!(px.iter().all(|p| (p & 255) <= p >> 24), "premultiplied");
            for (x, y) in [(3, 1), (w / 3, h / 4)] {
                let (x, y) = (x.min(w - 1), y.min(h - 1));
                assert_eq!(at(x, y), at(w - 1 - x, h - 1 - y), "the same on every side");
            }
            if w > 100 {
                assert_eq!(at(0, 0), 0, "nothing in the corner");
                let (middle, rim) = (at(w / 2, h / 2), at(w / 2, (2.0 * scale) as usize));
                assert_eq!(middle, at(w / 2 + 40, h / 2 - 30));
                assert!(rim >> 24 > middle >> 24);
            }
        }
    }

    #[test]
    #[ignore = "shows windows; run it on a desktop of its own, with WINRUST_STYLE=mac"]
    fn the_pane_grows_out_of_the_window_into_its_place() {
        unsafe {
            assert!(crate::mac());
            let w = CreateWindowExW(0, wide("STATIC").as_ptr(), null(), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 300, 200, 500, 300, null_mut(), null_mut(), null_mut(), null());
            let to = RECT { left: 8, top: 40, right: 700, bottom: 800 };
            show_at(w, to);
            let p = PREVIEW.get();
            let began = std::time::Instant::now();
            let mut sizes = std::collections::BTreeSet::new();
            let mut r: RECT = zeroed();
            while began.elapsed().as_millis() < 900 {
                let mut m: MSG = zeroed();
                while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&m);
                }
                GetWindowRect(p, &mut r);
                sizes.insert(r.right - r.left);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert_eq!(t(r), t(to));
            println!("{} sizes on the way", sizes.len());
            assert!(IsWindowVisible(p) != 0 && show(p), "the window takes the pane");
            let now = std::time::Instant::now();
            show(p);
            println!("one picture: {:?}", now.elapsed());
            super::super::overlay::hide(p);
            assert_eq!(IsWindowVisible(p), 0);
            DestroyWindow(w);
        }
    }

    /// A picture for people: the pane at both ends of a page that is white and black.
    #[test]
    #[ignore = "makes a picture for people, checks nothing"]
    fn snap_picture() {
        let Some(out) = std::env::var_os("SNAP_SHOT") else { return };
        let (w, h, m) = (1280usize, 800usize, 8usize);
        let mut page: Vec<u32> = (0..w * h).map(|i| {
            let (x, y) = (i % w, i / w);
            if y % 40 < 14 && x % 320 < 250 && x % 320 > 20 { if y < h / 2 { 0x333333 } else { 0xBBBBBB } } else if y < h / 2 { 0xFAFAFA } else if x < w / 2 { 0x1C1C1E } else { 0x2F6FD0 }
        }).collect();
        for (left, light) in [(0, true), (w / 2, false)] {
            let (pw, ph) = (w / 2 - 2 * m, h - 2 * m);
            let mut px = vec![0; pw * ph];
            draw(&mut px, pw, ph, 1.0, light);
            for (i, p) in px.iter().enumerate() {
                let to = &mut page[(i / pw + m) * w + left + m + i % pw];
                let a = 255 - (*p >> 24);
                *to = [16, 8, 0].iter().map(|k| ((*to >> k & 255) * a / 255 + (*p >> k & 255)).min(255) << k).sum();
            }
        }
        let mut file = b"BM".to_vec();
        for v in [54 + (w * h * 4) as i32, 0, 54, 40, w as i32, -(h as i32), 32 << 16 | 1, 0, 0, 0, 0, 0, 0] { file.extend(v.to_le_bytes()); }
        for p in &page { file.extend(p.to_le_bytes()); }
        std::fs::write(out, file).unwrap();
    }
}
