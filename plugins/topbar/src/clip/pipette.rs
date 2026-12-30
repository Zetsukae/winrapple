//! Win+Shift+C: the colour picker. The screen stands still under a round loupe, a click copies the colour in its middle.
//! Arrows move by one pixel, Enter copies too, Esc or the right button leaves. The C key of the snipping overlay does the
//! same inside a screenshot (lens.rs); how the colour is written and the bar's notice are shared with it.
use super::*;

const CELLS: i32 = 15; // screen pixels across the loupe, odd: one is the middle

struct Pick { shot: HBITMAP, x: i32, y: i32, w: i32, h: i32, at: (i32, i32), scale: f32, font: HFONT, color: Option<u32> }

thread_local!(static PICK: RefCell<Option<Pick>> = const { RefCell::new(None) });

pub(crate) fn start() {
    crate::shared::spawn_one(&BUSY, || unsafe { run() }); // not over a screenshot, nor a second time
}

unsafe fn font(scale: f32) -> HFONT {
    CreateFontW(-((13.0 * scale).round() as i32), 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, crate::wide(ui_face()).as_ptr())
}

unsafe fn color_at(shot: HBITMAP, (x, y): (i32, i32)) -> Option<u32> {
    let dc = CreateCompatibleDC(null_mut());
    let old = SelectObject(dc, shot);
    let c = GetPixel(dc, x, y);
    SelectObject(dc, old);
    DeleteDC(dc);
    (c != CLR_INVALID).then_some(c)
}

/// The loupe around `at` and the plate with the colour's name: under it, or above where the monitor `m` ends.
fn places(at: (i32, i32), scale: f32, m: Rect) -> (Rect, Rect) {
    let px = |n: f32| (n * scale).round() as i32;
    let r = px(9.0).max(5) * CELLS / 2;
    let loupe = Rect { left: at.0 - r, top: at.1 - r, right: at.0 + r + 1, bottom: at.1 + r + 1 };
    let (w, h, gap) = (px(148.0), px(30.0), px(12.0));
    let top = if loupe.bottom + gap + h > m.bottom { loupe.top - gap - h } else { loupe.bottom + gap };
    let left = (at.0 - w / 2).clamp(m.left, (m.right - w).max(m.left));
    (loupe, Rect { left, top, right: left + w, bottom: top + h })
}

unsafe fn monitor(s: &Pick) -> Rect {
    let mut i: MONITORINFO = zeroed();
    i.cbSize = size_of::<MONITORINFO>() as _;
    GetMonitorInfoW(MonitorFromPoint(POINT { x: s.at.0 + s.x, y: s.at.1 + s.y }, MONITOR_DEFAULTTONEAREST), &mut i);
    let r = i.rcMonitor;
    Rect { left: r.left - s.x, top: r.top - s.y, right: r.right - s.x, bottom: r.bottom - s.y }
}

/// Everything that is drawn over the screen, with its soft edges.
unsafe fn around(s: &Pick) -> RECT {
    let (a, b) = places(s.at, s.scale, monitor(s));
    let edge = (8.0 * s.scale) as i32;
    RECT { left: a.left.min(b.left) - edge, top: a.top.min(b.top) - edge, right: a.right.max(b.right) + edge, bottom: a.bottom.max(b.bottom) + edge }
}

unsafe fn ring(dc: HDC, r: Rect, out: f32, color: u32, width: f32) {
    let mut g: *mut GpGraphics = null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 || g.is_null() { return; }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
    let (mut pen, mut path): (*mut GpPen, *mut GpPath) = (null_mut(), null_mut());
    GdipCreatePath(FillModeAlternate, &mut path);
    GdipAddPathArc(path, r.left as f32 - out, r.top as f32 - out, r.w() as f32 + out * 2.0, r.h() as f32 + out * 2.0, 0.0, 360.0);
    if GdipCreatePen1(color, width, UnitPixel, &mut pen) == 0 {
        GdipDrawPath(g, pen, path);
        GdipDeletePen(pen);
    }
    GdipDeletePath(path);
    GdipDeleteGraphics(g);
}

/// Draws the loupe and its plate into `dc`, whose origin stands at `org` of the screen picture.
unsafe fn draw(dc: HDC, s: &Pick, org: (i32, i32), m: Rect) {
    let Some(color) = s.color else { return };
    let (loupe, plate) = places(s.at, s.scale, m);
    let (loupe, plate) = (loupe.offset(-org.0, -org.1), plate.offset(-org.0, -org.1));
    let k = (loupe.w() + CELLS - 1) / CELLS;
    let src = CreateCompatibleDC(dc);
    let old = SelectObject(src, s.shot);
    let hole = CreateEllipticRgn(loupe.left, loupe.top, loupe.right + 1, loupe.bottom + 1);
    SelectClipRgn(dc, hole);
    FillRect(dc, &to_win_rect(loupe), GetStockObject(BLACK_BRUSH) as _); // past the end of the screen
    let (mx, my) = ((loupe.left + loupe.right - k) / 2, (loupe.top + loupe.bottom - k) / 2);
    let half = CELLS / 2 + 1;
    let (x0, y0) = ((s.at.0 - half).max(0), (s.at.1 - half).max(0));
    let (nx, ny) = ((s.at.0 + half + 1).min(s.w) - x0, (s.at.1 + half + 1).min(s.h) - y0);
    SetStretchBltMode(dc, COLORONCOLOR);
    StretchBlt(dc, mx + (x0 - s.at.0) * k, my + (y0 - s.at.1) * k, nx * k, ny * k, src, x0, y0, nx, ny, SRCCOPY);
    // the pixel that is taken: white in black, seen on every colour
    let mut mid = RECT { left: mx - 1, top: my - 1, right: mx + k + 1, bottom: my + k + 1 };
    FrameRect(dc, &mid, GetStockObject(WHITE_BRUSH) as _);
    InflateRect(&mut mid, 1, 1);
    FrameRect(dc, &mid, GetStockObject(BLACK_BRUSH) as _);
    SelectClipRgn(dc, null_mut());
    DeleteObject(hole);
    SelectObject(src, old);
    DeleteDC(src);
    // a ring in the colour itself between two thin lines
    let u = s.scale;
    ring(dc, loupe, 1.5 * u, argb(color, 255), 5.0 * u);
    ring(dc, loupe, 4.5 * u, 0xFFFF_FFFF, 1.5 * u);
    ring(dc, loupe, 5.75 * u, 0x5000_0000, u);
    ring(dc, loupe, -u, 0x5000_0000, u);

    let pal = pal();
    draw::draw_bar_frame(dc, plate, pal.bg, pal.line, plate.h()); // a corner is given by its width
    let old = SelectObject(dc, s.font);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, pal.text);
    let text = crate::wide(&lens::value(color, crate::opt(crate::Opt::ColorRgb) != 0));
    let mut size: SIZE = zeroed();
    GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32 - 1, &mut size);
    let (dot, gap) = ((14.0 * u).round() as i32, (8.0 * u).round() as i32);
    let left = plate.left + (plate.w() - dot - gap - size.cx) / 2;
    let top = plate.top + (plate.h() - dot) / 2;
    draw_rrect(dc, Rect { left, top, right: left + dot, bottom: top + dot }, color, Some(pal.line), dot);
    let mut r = RECT { left: left + dot + gap, right: plate.right, ..to_win_rect(plate) };
    DrawTextW(dc, text.as_ptr(), -1, &mut r, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
    SelectObject(dc, old);
}

unsafe fn paint(hw: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let to = BeginPaint(hw, &mut ps);
    let r = ps.rcPaint;
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    PICK.with_borrow(|s| if let Some(s) = s && w > 0 && h > 0 {
        let (dc, src) = (CreateCompatibleDC(to), CreateCompatibleDC(to));
        let back = CreateCompatibleBitmap(to, w, h);
        let (o1, o2) = (SelectObject(dc, back), SelectObject(src, s.shot));
        BitBlt(dc, 0, 0, w, h, src, r.left, r.top, SRCCOPY);
        SelectObject(src, o2);
        draw(dc, s, (r.left, r.top), monitor(s));
        BitBlt(to, r.left, r.top, w, h, dc, 0, 0, SRCCOPY);
        SelectObject(dc, o1);
        DeleteObject(back);
        DeleteDC(dc);
        DeleteDC(src);
    });
    EndPaint(hw, &ps);
}

/// The pointer is at `at` of the picture.
unsafe fn follow(hw: HWND, at: (i32, i32)) {
    PICK.with_borrow_mut(|s| if let Some(s) = s {
        InvalidateRect(hw, &around(s), 0);
        s.at = at;
        s.color = color_at(s.shot, at);
        let scale = capture::scale_at(POINT { x: at.0 + s.x, y: at.1 + s.y });
        if scale != s.scale {
            DeleteObject(s.font);
            (s.scale, s.font) = (scale, font(scale));
        }
        InvalidateRect(hw, &around(s), 0);
    });
}

unsafe fn copy(hw: HWND) {
    if let Some(c) = PICK.with_borrow(|s| s.as_ref().and_then(|s| s.color)) { lens::copy_value(hw, c, 0); }
}

unsafe extern "system" fn proc(hw: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_ERASEBKGND => 1,
        WM_SETCURSOR => { SetCursor(null_mut()); 1 } // the middle of the loupe is the pointer
        WM_PAINT => { paint(hw); 0 }
        WM_MOUSEMOVE => { follow(hw, ((lp & 0xFFFF) as i16 as i32, (lp >> 16 & 0xFFFF) as i16 as i32)); 0 }
        WM_LBUTTONDOWN => { copy(hw); 0 }
        // gone when the button is let go: that must not reach what is behind
        WM_LBUTTONUP | WM_RBUTTONUP => { DestroyWindow(hw); 0 }
        WM_KEYDOWN => {
            let mut p: POINT = zeroed();
            match wp as u16 {
                VK_ESCAPE => _ = DestroyWindow(hw),
                VK_RETURN => { copy(hw); DestroyWindow(hw); }
                key @ (VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN) if GetCursorPos(&mut p) != 0 => {
                    let d = match key { VK_LEFT => (-1, 0), VK_RIGHT => (1, 0), VK_UP => (0, -1), _ => (0, 1) };
                    SetCursorPos(p.x + d.0, p.y + d.1);
                }
                _ => {}
            }
            0
        }
        WM_DESTROY => { PostQuitMessage(0); 0 }
        _ => DefWindowProcW(hw, m, wp, lp),
    }
}

unsafe fn run() {
    // physical pixels on every monitor, as in the snipping overlay
    windows_sys::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(-4isize as _);
    let (x, y, w, h) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
    if w <= 0 || h <= 0 { return; }
    let scr = GetDC(null_mut());
    let (dc, shot) = (CreateCompatibleDC(scr), CreateCompatibleBitmap(scr, w, h));
    let old = SelectObject(dc, shot);
    BitBlt(dc, 0, 0, w, h, scr, x, y, SRCCOPY | 0x4000_0000); // CAPTUREBLT: layered windows too
    SelectObject(dc, old);
    DeleteDC(dc);
    ReleaseDC(null_mut(), scr);
    let mut p: POINT = zeroed();
    GetCursorPos(&mut p);
    let (at, scale) = ((p.x - x, p.y - y), capture::scale_at(p));
    PICK.set(Some(Pick { shot, x, y, w, h, at, scale, font: font(scale), color: color_at(shot, at) }));
    let (class, inst) = (crate::wide("WinRapplePipette"), GetModuleHandleW(null()));
    let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: class.as_ptr(), ..zeroed() };
    RegisterClassW(&wc);
    let hw = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, class.as_ptr(), null(), WS_POPUP | WS_VISIBLE, x, y, w, h, null_mut(), null_mut(), inst, null());
    if !hw.is_null() {
        crate::force_fg(hw);
        let mut m: MSG = zeroed();
        while winrust_common::msg::next(&mut m) { DispatchMessageW(&m); }
    }
    if let Some(s) = PICK.take() { DeleteObject(s.font); }
    DeleteObject(shot);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plate_stays_on_the_monitor() {
        let m = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for at in [(960, 540), (0, 0), (1919, 0), (0, 1079), (1919, 1079)] {
                let (loupe, plate) = places(at, scale, m);
                assert_eq!((loupe.left + loupe.right - 1, loupe.top + loupe.bottom - 1), (at.0 * 2, at.1 * 2), "the pointer is its middle");
                assert!(plate.left >= 0 && plate.right <= m.right && plate.top >= 0 && plate.bottom <= m.bottom, "{at:?} {scale}: {plate:?}");
                assert!(plate.top >= loupe.bottom || plate.bottom <= loupe.top);
            }
        }
    }

    /// PIPETTE_SHOT=<folder>: also saves what it draws.
    #[test]
    fn the_middle_is_the_pixel_under_the_pointer() {
        unsafe {
            if std::env::var_os("PIPETTE_SHOT").is_some() { // soft edges; for the whole process, and other tests count on hard ones
                let (mut tok, mut inp): (usize, crate::GdiplusStartupInput) = (0, zeroed());
                inp.GdiplusVersion = 1;
                assert_eq!(crate::GdiplusStartup(&mut tok, &inp, null_mut()), 0);
            }
            let (w, h) = (640, 400);
            let scr = GetDC(null_mut());
            let (dc, shot) = (CreateCompatibleDC(scr), CreateCompatibleBitmap(scr, w, h));
            let old = SelectObject(dc, shot);
            for y in 0..h / 4 { for x in 0..w / 4 {
                let b = CreateSolidBrush(rgb((x * 255 / 160) as u8, (y * 255 / 100) as u8, if (x + y) % 5 == 0 { 230 } else { 120 }));
                FillRect(dc, &RECT { left: x * 4, top: y * 4, right: x * 4 + 4, bottom: y * 4 + 4 }, b);
                DeleteObject(b);
            } }
            SetPixel(dc, 200, 150, rgb(255, 128, 0));
            SelectObject(dc, old);
            for (i, (at, scale)) in [((200, 150), 1.0), ((636, 396), 1.5), ((200, 150), 2.0)].into_iter().enumerate() {
                let s = Pick { shot, x: 0, y: 0, w, h, at, scale, font: font(scale), color: color_at(shot, at) };
                let out = CreateCompatibleBitmap(scr, w, h);
                let (src, o1) = (CreateCompatibleDC(scr), SelectObject(dc, out));
                let o2 = SelectObject(src, shot);
                BitBlt(dc, 0, 0, w, h, src, 0, 0, SRCCOPY);
                SelectObject(src, o2);
                DeleteDC(src);
                draw(dc, &s, (0, 0), Rect { left: 0, top: 0, right: w, bottom: h });
                if at.0 == 200 {
                    assert_eq!(s.color, Some(rgb(255, 128, 0)));
                    assert_eq!(GetPixel(dc, at.0, at.1), rgb(255, 128, 0));
                }
                if let Some(dir) = std::env::var_os("PIPETTE_SHOT") {
                    let mut px = Vec::new();
                    for y in 0..h { for x in 0..w { px.extend_from_slice(&GetPixel(dc, x, y).to_le_bytes()[..3]); } }
                    std::fs::write(std::path::Path::new(&dir).join(format!("{i}.ppm")), [format!("P6 {w} {h} 255\n").into_bytes(), px].concat()).unwrap();
                }
                SelectObject(dc, o1);
                DeleteObject(out);
                DeleteObject(s.font);
            }
            DeleteDC(dc);
            DeleteObject(shot);
            ReleaseDC(null_mut(), scr);
        }
    }

    /// Only where nobody sees it: it covers the whole screen. Copies nothing.
    #[test]
    #[ignore = "covers the screen: hidden desktop only"]
    fn it_opens_follows_and_leaves() {
        unsafe {
            start();
            let find = || FindWindowW(crate::wide("WinRapplePipette").as_ptr(), null());
            let wait = |f: &dyn Fn() -> bool| (0..100).any(|_| f() || { std::thread::sleep(std::time::Duration::from_millis(30)); false });
            assert!(wait(&|| !find().is_null() && IsWindowVisible(find()) != 0));
            let hw = find();
            for i in 0..200 { PostMessageW(hw, WM_MOUSEMOVE, 0, (300 + i) as isize | (200 + i as isize) << 16); }
            assert!(running());
            start(); // a second one does not come
            PostMessageW(hw, WM_KEYDOWN, VK_ESCAPE as usize, 0);
            assert!(wait(&|| find().is_null() && !running()));
        }
    }
}
