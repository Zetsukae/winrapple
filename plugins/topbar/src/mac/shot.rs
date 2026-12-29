//! A picture of the dock with sample apps, painted into a file: nothing of the bar starts and the taskbar stays.
//!   WINRUST_APPEARANCE=light|dark DOCK_SHOT=out.bmp DOCK_ICONS=a.exe;b.exe cargo test -p topbar dock_picture -- --ignored
//! The glass is only hinted at (a flat tint over a gradient); the real one bends the screen behind it.
use super::*;
use windows_sys::Win32::UI::WindowsAndMessaging::PrivateExtractIconsW;

/// Whether the pixel is inside a `w` by `h` box with round corners of `r`.
fn inside(x: i32, y: i32, w: i32, h: i32, r: i32) -> bool {
    let (dx, dy) = ((r - x).max(x - (w - 1 - r)).max(0), (r - y).max(y - (h - 1 - r)).max(0));
    dx * dx + dy * dy <= r * r
}

#[test]
#[ignore = "makes a picture for people, checks nothing"]
fn dock_picture() {
    let Some(out) = std::env::var_os("DOCK_SHOT") else { return };
    unsafe {
        let (mut tok, mut inp): (usize, crate::GdiplusStartupInput) = (0, zeroed());
        inp.GdiplusVersion = 1;
        assert_eq!(crate::GdiplusStartup(&mut tok, &inp, null_mut()), 0);
        crate::SCALE.set(2.0);
        let size = icon_load_px();
        let icon = |path: &str| {
            let (mut name, mut ic, mut id) = ([0u16; 260], null_mut(), 0u32);
            for (to, c) in name.iter_mut().take(259).zip(path.encode_utf16()) { *to = c; }
            PrivateExtractIconsW(name.as_ptr(), 0, size, size, &mut ic, &mut id, 1, 0);
            ic
        };
        let mut btns = vec![Btn { pin: None, wins: vec![], icon: null_mut(), mon: 0, title: String::new() }];
        for (i, path) in std::env::var("DOCK_ICONS").unwrap_or_default().split(';').enumerate() {
            let wins = if i % 2 == 0 { vec![(i + 1) as HWND] } else { vec![] };
            btns.push(Btn { pin: None, wins, icon: icon(path), mon: 0, title: String::new() });
        }
        PRIMARY_N.set(btns.len());
        BTNS.set(btns);
        if let Some(k) = std::env::var("DOCK_HOT").ok().and_then(|v| v.parse().ok()) {
            HOT.set(k);
        }
        let (w, h) = (fitted_w(4000), bar_height());
        let scr = GetDC(null_mut());
        let dc = CreateCompatibleDC(scr);
        let (bmp, bits) = dib(scr, w, h);
        ReleaseDC(null_mut(), scr);
        let old = SelectObject(dc, bmp);
        let px = std::slice::from_raw_parts_mut(bits, (w * h) as usize);
        let light = style().light();
        // two frames with a wait between them: icons that pop in have to be done
        for _ in 0..12 {
            for (i, p) in px.iter_mut().enumerate() {
                let (x, y) = (i as i32 % w, i as i32 / w);
                let wall = [60 + 90 * x / w, 110 + 40 * y / h, 200 - 50 * x / w];
                let k = if !inside(x, y, w, h, radius(h)) { 0 } else if light { 62 } else { 66 };
                let glass = if light { 250 } else { 30 };
                *p = wall.iter().fold(0xFF, |a, c| a << 8 | ((c * (100 - k) + glass * k) / 100) as u32);
            }
            let _frame = liquid::frame(dc, bits, w, h);
            SetBkMode(dc, TRANSPARENT as i32);
            paint(dc, RECT { left: 0, top: 0, right: w, bottom: h }, bar_fonts());
            windows_sys::Win32::Graphics::Gdi::GdiFlush();
            std::thread::sleep(std::time::Duration::from_millis(45));
        }
        let mut file = b"BM".to_vec();
        for v in [54 + w * h * 4, 0, 54, 40, w, -h, 32 << 16 | 1, 0, 0, 0, 0, 0, 0] { file.extend(v.to_le_bytes()); }
        for p in px.iter() { file.extend(p.to_le_bytes()); }
        std::fs::write(out, file).unwrap();
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
    }
}
