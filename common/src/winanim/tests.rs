use super::*;

const W: RECT = RECT { left: 300, top: 100, right: 1100, bottom: 700 };
const ICON: RECT = RECT { left: 900, top: 1010, right: 950, bottom: 1060 };

#[test]
fn the_genie_starts_at_the_window_and_ends_in_the_icon() {
    for icon in [ICON, RECT { top: 10, bottom: 60, ..ICON }, RECT { left: 5, top: 300, right: 55, bottom: 350 }] {
        for (t, r) in [(0.0, W), (1.0, icon)] {
            let s = genie(W, icon, t, 100, 600);
            let all = s.iter().map(|s| s.to).reduce(union).unwrap();
            assert_eq!((all.left, all.top, all.right, all.bottom), (r.left, r.top, r.right, r.bottom), "{t}");
        }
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

#[test]
fn the_strips_never_leave_a_gap() {
    for t in 0..=40 {
        let s = genie(W, ICON, t as f32 / 40.0, 120, 600);
        assert_eq!((s[0].from.0, s[119].from.1), (0, 600));
        assert!(s.windows(2).all(|p| p[0].from.1 == p[1].from.0 && p[0].to.bottom == p[1].to.top), "{t}");
        assert!(s.iter().all(|s| s.to.left >= W.left && s.to.right <= W.right && s.to.bottom <= ICON.bottom));
    }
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
