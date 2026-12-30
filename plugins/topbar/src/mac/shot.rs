//! A picture of the dock with sample apps, painted into a file: nothing of the bar starts and the taskbar stays.
//!   WINRUST_APPEARANCE=light|dark DOCK_SHOT=out.bmp DOCK_ICONS=a.exe;b.exe cargo test -p topbar dock_picture -- --ignored
//! The glass is the real one over a drawn wallpaper; without a GPU it is only hinted at (a flat tint).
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
        let size = 256.min(2 * icon_load_px());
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
            // DOCK_ZOOM: the growth in percent
            if let Some(v) = std::env::var("DOCK_ZOOM").ok().and_then(|v| v.parse().ok()) { crate::opt_vals()[Opt::DockZoom as usize].store(v, Relaxed); }
            // DOCK_X: the pointer, in tenths of a cell from the first app
            if let Some(x) = std::env::var("DOCK_X").ok().and_then(|v| v.parse::<i32>().ok()) { pointed(null_mut(), apps_x0() + x * cell() / 10, true); }
        }
        if std::env::var_os("DOCK_ONE").is_some() { crate::opt_vals()[Opt::OneDock as usize].store(1, Relaxed); }
        if std::env::var_os("DOCK_MUSIC").is_some() { music_show(Playing::On); }
        let (w, h) = (fitted_w(4000), bar_height());
        let scr = GetDC(null_mut());
        let dc = CreateCompatibleDC(scr);
        let (bmp, bits) = dib(scr, w, h);
        ReleaseDC(null_mut(), scr);
        let old = SelectObject(dc, bmp);
        let px = std::slice::from_raw_parts_mut(bits, (w * h) as usize);
        let light = style().light();
        let (left, right) = split(w).unwrap_or((w, w));
        let wall = |x: i32, y: i32| [(60 + 90 * x / w).clamp(0, 255), 110 + 40 * y / h, (200 - 50 * x / w).clamp(0, 255)].map(|v| (v + if (x + y * 2) / 60 % 2 == 0 { 0 } else { 18 }).clamp(0, 255) as u8);
        // DOCK_WALL=page: a page of text behind it, on white. DOCK_EDGE=black: nothing below the screen, as it once was.
        let page = std::env::var("DOCK_WALL").is_ok_and(|v| v == "page");
        let black = std::env::var_os("DOCK_EDGE").is_some();
        let wall = move |x: i32, y: i32| match () {
            _ if black && y >= h + 16 => [0; 3],
            _ if page => {
                let (line, y, word) = (y.min(h + 16).div_euclid(34), y.min(h + 16).rem_euclid(34), (x + 4000) / 9);
                if (10..24).contains(&y) && (word * 7 + line * 13) % 11 > 2 && (x + y) % 5 > 1 { [40, 44, 60] } else if line == 1 && x % 900 < 260 { [230, 70, 90] } else { [252; 3] }
            }
            _ => wall(x, y),
        };
        let glass = liquid::sample(w, h, radius(h), split(w).unwrap_or_default(), light, wall);
        // two frames with a wait between them: icons that pop in have to be done
        for _ in 0..12 {
            for (i, p) in px.iter_mut().enumerate() {
                let (x, y) = (i as i32 % w, i as i32 / w);
                let back = wall(x, y).map(i32::from);
                let over = |c: [i32; 3], k: i32| back.iter().zip(c).fold(0xFF, |a, (&w, c)| a << 8 | ((w * (255 - k) + c * k) / 255) as u32);
                *p = match &glass {
                    // premultiplied: the wallpaper shows through what is cut away
                    Some(g) => {
                        let (g, a) = (g[i], (g[i] >> 24) as i32);
                        let c = [g >> 16, g >> 8, g].map(|v| (v & 255) as i32);
                        back.iter().zip(c).fold(0xFF, |s, (&w, c)| s << 8 | (c + w * (255 - a) / 255).min(255) as u32)
                    }
                    None if !inside(x, y, left, h, radius(h)) && !inside(x - right, y, w - right, h, radius(h)) => over([0; 3], 0),
                    None => over([if light { 250 } else { 30 }; 3], 160),
                };
            }
            let _frame = liquid::frame(dc, bits, w, h);
            SetBkMode(dc, TRANSPARENT as i32);
            paint(null_mut(), dc, RECT { left: 0, top: 0, right: w, bottom: h }, bar_fonts());
            windows_sys::Win32::Graphics::Gdi::GdiFlush();
            std::thread::sleep(std::time::Duration::from_millis(45));
        }
        // the icons that stand above it
        let top = sc(60);
        let (dock, h) = (px.to_vec(), h + top);
        let mut px: Vec<u32> = (0..w * h).map(|i| if i / w >= top { dock[(i - top * w) as usize] } else { wall(i % w, i / w - top).iter().fold(0xFF, |a, &c| a << 8 | c as u32) }).collect();
        let (lw, lx, ly, over) = super::zoom::tests::LAST.take();
        for (i, &p) in over.iter().enumerate() {
            let (x, y) = (i as i32 % lw + lx, i as i32 / lw + ly + top);
            if (0..w).contains(&x) && (0..h).contains(&y) {
                let to = &mut px[(y * w + x) as usize];
                *to = [16, 8, 0].iter().fold(0xFF, |a, k| a << 8 | ((p >> k & 255) + (*to >> k & 255) * (255 - (p >> 24)) / 255).min(255));
            }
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

#[test]
fn the_two_docks_stand_apart_and_hold_their_own_things() {
    if !mac_dock() {
        return;
    }
    let btn = || Btn { pin: None, wins: vec![], icon: null_mut(), mon: 0, title: String::new() };
    unsafe {
        for n in [1, 2, 6, 40] {
            BTNS.set((0..n).map(|_| btn()).collect());
            PRIMARY_N.set(n);
            let w = fitted_w(1920);
            let (l, (left, right)) = (layout(w), split(w).expect("two docks"));
            assert_eq!(right - left, split_gap(), "{n} buttons");
            assert_eq!(l.apps.0 - right, pad());
            let last = n as i32 - 1;
            assert!(l.btn_pos(last) + l.btn_width(last) <= left - pad() + 1, "{n} buttons");
            assert!(w <= 1920 && right < w);
            // joined: no gap in the glass, the line stands in the free room between both sides, and it is narrower
            let one = &crate::opt_vals()[Opt::OneDock as usize];
            one.store(1, Relaxed);
            let (w1, l1) = (fitted_w(1920), layout(fitted_w(1920)));
            let (gap, line) = (split(w1), tray_line(&l1));
            one.store(0, Relaxed);
            assert_eq!(gap, None);
            assert!(w1 <= w && l1.btn_pos(last) + l1.btn_width(last) <= l1.apps.0, "{n} buttons");
            assert_eq!(line.is_some(), n > 1);
            assert!(line.is_none_or(|x| x > l1.btn_pos(last) + l1.btn_width(last) && x < l1.apps.0), "{n} buttons");
        }
    }
}
