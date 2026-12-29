use super::*;

const W: RECT = RECT { left: 300, top: 100, right: 1100, bottom: 700 };
const ICON: RECT = RECT { left: 900, top: 1010, right: 950, bottom: 1060 };

#[test]
fn the_genie_starts_at_the_window_and_ends_in_the_icon() {
    for icon in [ICON, RECT { top: 10, bottom: 60, ..ICON }, RECT { left: 5, top: 300, right: 55, bottom: 350 }] {
        for (t, r) in [(0.0, W), (1.0, icon)] {
            let b = genie(W, icon, t);
            let (top, bottom) = b.ends();
            assert_eq!((top.round() as i32, bottom.round() as i32), (r.top, r.bottom), "{t}");
            for y in [top, (top + bottom) / 2.0, bottom] {
                let (left, right, _) = b.row(y);
                assert_eq!((left.round() as i32, right.round() as i32), (r.left, r.right), "{t}");
            }
        }
    }
}

/// A picture with thin lines and letters' worth of detail.
fn sample(w: usize, h: usize) -> Vec<u32> {
    let dot = |x: usize, y: usize| if y < 40 { 0x3A3A3C } else if y % 24 < 10 && x % 9 < 5 && x > 30 && x < w - 60 { 0xF2F2F7 } else { 0x1E1E20 };
    (0..w * h).map(|i| dot(i % w, i / w)).collect()
}

const SHEET: RECT = RECT { left: 300, top: 100, right: 1100, bottom: 1060 };

fn frame(p: &Picture, t: f32, icon: RECT, opacity: f32) -> Vec<u32> {
    let (w, h) = ((SHEET.right - SHEET.left) as usize, (SHEET.bottom - SHEET.top) as usize);
    let mut out = vec![0x55555555; w * h];
    p.draw(&genie(W, icon, t), opacity, (SHEET.left, SHEET.top), w, 0, &mut out);
    out
}

#[test]
fn the_first_frame_is_the_window_to_the_pixel() {
    let px = sample(800, 600);
    let p = Picture::new(800, 600, px.clone(), 0.0);
    let out = frame(&p, 0.0, ICON, 1.0);
    assert!(out[..800 * 600].iter().zip(&px).all(|(a, b)| *a == b | 0xFF00_0000));
    assert!(out[800 * 600..].iter().all(|p| *p == 0));
    // the round corners: nothing outside, all inside
    let p = Picture::new(800, 600, px, 18.0);
    let out = frame(&p, 0.0, ICON, 1.0);
    assert!(out[0] == 0 && out[799] == 0 && out[599 * 800] == 0 && out[20 * 800 + 20] >> 24 == 255);
}

#[test]
fn a_bent_window_has_soft_sides_and_no_holes() {
    let p = Picture::new(800, 600, vec![0xFFFFFF; 800 * 600], 0.0);
    for t in 1..20 {
        let out = frame(&p, t as f32 / 20.0, ICON, 1.0);
        let (mut soft, mut last) = (0, None::<(usize, usize)>);
        for row in out.chunks(800) {
            let Some(l) = row.iter().position(|p| *p != 0) else { continue };
            let r = row.iter().rposition(|p| *p != 0).unwrap();
            assert!(row[(l + 1).min(r)..r].iter().all(|p| p >> 24 == 255 || row[l] >> 24 < 255), "hole at {t}");
            soft += [l, r].iter().filter(|x| (1..255).contains(&(row[**x] >> 24))).count();
            // premultiplied: no colour above its alpha
            assert!(row.iter().all(|p| p & 0xFF <= p >> 24));
            if let Some((a, b)) = last {
                assert!(l.abs_diff(a) < 12 && r.abs_diff(b) < 12, "a step at {t}");
            }
            last = Some((l, r));
        }
        assert!(soft > 20, "{t}: {soft}");
    }
}

#[test]
fn a_faded_picture_keeps_its_colours() {
    let out = frame(&Picture::new(800, 600, vec![0x00FF80; 800 * 600], 0.0), 0.0, ICON, 0.5);
    assert_eq!(out[400], 0x7F00_7F40);
}

/// Frames as files and the time they take: WARP_SHOT=<folder>.
#[test]
#[ignore = "writes pictures"]
fn frames_as_files() {
    let Ok(dir) = std::env::var("WARP_SHOT") else { return };
    let p = Picture::new(800, 600, sample(800, 600), 18.0);
    for i in [0, 3, 6, 9, 12, 14, 16] {
        let out = frame(&p, i as f32 / 20.0, ICON, 1.0);
        let mut f = [800i32.to_le_bytes(), 960i32.to_le_bytes()].concat();
        f.extend(out.iter().flat_map(|p| p.to_le_bytes()));
        std::fs::write(format!("{dir}/warp{i:02}.raw"), f).unwrap();
    }
    // the largest there is here: a maximized window on 2560 x 1440
    let (w, icon) = (RECT { left: 0, top: 40, right: 2560, bottom: 1360 }, RECT { left: 1300, top: 1370, right: 1350, bottom: 1420 });
    let start = Instant::now();
    let p = Picture::new(2560, 1320, sample(2560, 1320), 0.0);
    println!("made in {:?}", start.elapsed());
    let mut out = vec![0; 2560 * 1380];
    for i in 0..8 {
        let start = Instant::now();
        p.draw(&genie(w, icon, i as f32 / 8.0), 1.0, (0, 40), 2560, 0, &mut out);
        println!("frame {i} in {:?}", start.elapsed());
    }
}

#[test]
fn a_growing_window_fills_the_area_with_its_visible_part() {
    let part = RECT { left: 307, right: 1093, bottom: 693, ..W };
    let area = RECT { left: 0, top: 30, right: 1920, bottom: 1040 };
    let r = filling(W, part, area);
    assert!(r.left < 0 && r.left > -20 && r.top == 30 && r.right == 1920 - r.left && r.bottom > 1040 && r.bottom < 1055);
}

#[test]
fn a_second_way_ends_the_first_and_the_same_one_is_not_begun_twice() {
    let w = 0x7FFF_0001usize as HWND;
    let down = Road::new(w, false).unwrap();
    assert!(down.open() && Road::new(w, false).is_none());
    let up = Road::new(w, true).unwrap();
    assert!(!down.open() && up.open());
    drop(down);
    assert!(up.open());
}

/// Shows a window of its own on the real screen for two seconds, minimizes, restores and maximizes it as a user would and takes
/// pictures: STAGE_SHOT=<folder>. Never takes the focus.
#[test]
#[ignore]
fn pictures() {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    let Ok(dir) = std::env::var("STAGE_SHOT") else { return };
    static HOOK: AtomicU32 = AtomicU32::new(0);
    const DOCK: RECT = RECT { left: 500, top: 740, right: 550, bottom: 790 };
    unsafe extern "system" fn bar(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe {
            if m == HOOK.load(Relaxed) && w == 5 {
                let of = *(l as *const HWND);
                let mut name = [0u16; 32];
                GetClassNameW(of, name.as_mut_ptr(), 32);
                if String::from_utf16_lossy(&name).starts_with("winrapple_stage_test") && IsIconic(of) != 0 {
                    let t = Instant::now();
println!("played {} after {:?}", minimize(of, DOCK, null_mut()), t.elapsed());
                    let v = [0i16; 4]; // Windows only fades the window out behind its picture then
                    std::ptr::copy_nonoverlapping(v.as_ptr(), (l as *mut u8).add(8).cast::<i16>(), 4);
                    return 1;
                }
                return 0;
            }
            DefWindowProcW(h, m, w, l)
        }
    }
    unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe {
            if m == WM_PAINT {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(h, &mut ps);
                let mut r: RECT = std::mem::zeroed();
                GetClientRect(h, &mut r);
                for i in 0..12 {
                    let b = CreateSolidBrush(if i % 2 == 0 { 0xE0A060 } else { 0xF7F5F5 });
                    FillRect(dc, &RECT { top: r.bottom * i / 12, bottom: r.bottom * (i + 1) / 12, ..r }, b);
                    DeleteObject(b);
                }
                EndPaint(h, &ps);
                return 0;
            }
            DefWindowProcW(h, m, w, l)
        }
    }
    fn shot(dir: &str, name: &str) {
        unsafe {
            let area = if name.starts_with(['c', 'd']) { monitor(&DOCK).rcMonitor } else { RECT { left: 30, top: 30, right: 830, bottom: 800 } };
            let (w, h) = (area.right - area.left, area.bottom - area.top);
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
            let mut bits = null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            let old = SelectObject(dc, bmp);
            BitBlt(dc, 0, 0, w, h, screen, area.left, area.top, SRCCOPY | CAPTUREBLT);
            let mut f = b"BM".to_vec();
            for v in [54 + w * h * 4, 0, 54, 40, w, -h, 32 << 16 | 1, 0, 0, 0, 0, 0, 0] {
                f.extend(v.to_le_bytes());
            }
            f.extend(std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize));
            std::fs::write(format!("{dir}/{name}.bmp"), f).unwrap();
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
            ReleaseDC(null_mut(), screen);
        }
    }
    fn pump(ms: u64) {
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(ms) {
            unsafe {
                let mut m: MSG = std::mem::zeroed();
                while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&m);
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    let make = |name: &str, p: WNDPROC, ex: u32| unsafe {
        let class = wide(name);
        RegisterClassW(&WNDCLASSW { style: CS_HREDRAW | CS_VREDRAW, lpfnWndProc: p, lpszClassName: class.as_ptr(), ..std::mem::zeroed() });
        CreateWindowExW(ex, class.as_ptr(), class.as_ptr(), WS_OVERLAPPEDWINDOW, 100, 100, 600, 420, null_mut(), null_mut(), null_mut(), null())
    };
    // pictures every 40 ms from another thread while the window's own is busy
    let watch = |what: &'static str| {
        let dir = dir.clone();
        std::thread::spawn(move || {
            let t = Instant::now();
            for i in 0..9 {
                std::thread::sleep(Duration::from_millis(i * 45).saturating_sub(t.elapsed()));
                shot(&dir, &format!("{what}{i}"));
            }
        })
    };
    unsafe {
        windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        std::thread::spawn(move || {
            HOOK.store(RegisterWindowMessageW(wide("SHELLHOOK").as_ptr()), Relaxed);
            RegisterShellHookWindow(make("winrapple_bar_test", Some(bar), WS_EX_TOOLWINDOW));
            pump(6000);
        });
        let h = make("winrapple_stage_test", Some(proc), 0);
        crate::style::round_window(h, 0xF7F5F5, 0, true);
        ShowWindow(h, SW_SHOWNOACTIVATE);
        pump(400);
        let w = watch("a");
        ShowWindow(h, SW_SHOWMINNOACTIVE);
        pump(50);
        w.join().unwrap();
        pump(200);
        let w = watch("b");
        let id = h as usize;
        let back = std::thread::spawn(move || restore(id as HWND, DOCK, null_mut(), || _ = ShowWindow(id as HWND, SW_SHOWNOACTIVATE)));
        pump(450);
        println!("restored {}", back.join().unwrap());
        w.join().unwrap();
        for (name, command) in [("c", SC_MAXIMIZE), ("d", SC_RESTORE)] {
            pump(150);
            let w = watch(name);
            SendMessageW(h, WM_SYSCOMMAND, command as usize, 0);
            pump(50);
            w.join().unwrap();
        }
        DestroyWindow(h);
    }
}

/// Windows takes the pictures: a refused one leaves the window empty, and the animation is simply not there.
#[test]
fn windows_takes_the_pictures_of_the_sheet() {
    let at = RECT { left: 100, top: 100, right: 500, bottom: 400 };
    let icon = RECT { left: 280, top: 600, right: 330, bottom: 650 };
    let picture = Picture::new(400, 300, vec![0x0033_6699; 400 * 300], 18.0);
    let mut sheet = Sheet::new(union(at, icon), null_mut()).unwrap();
    for t in [0.0, 0.3, 0.6, 1.0] {
        assert!(sheet.draw(&picture, &genie(at, icon, t), 1.0), "{t}: {}", std::io::Error::last_os_error());
    }
    assert!(sheet::fade(sheet.window(), 0.5), "{}", std::io::Error::last_os_error());
}

/// The old look once lay over half of the way: the window seemed to jump.
#[test]
fn the_way_of_a_maximized_window_is_seen() {
    assert_eq!((zoomed(0.0), zoomed(1.0)), ((0.0, 1.0), (1.0, 0.0)));
    let clear = (0..=100).map(|i| zoomed(i as f32 / 100.0)).find(|z| z.1 == 0.0).unwrap();
    assert!(clear.0 < 0.15, "{clear:?}");
}
