//! One bar in the round Apple look: the page's header takes the title bar's place, and the window's own buttons stand at its
//! right end. Where the header has nothing of its own it drags the window. The other looks keep Windows' title bar.
use crate::{app::Lay, ui::{R, Theme}};
use std::cell::RefCell;
use winapi::shared::windef::{HDC, HWND};
use winrust_common::style;

thread_local! {
    /// What the header has of its own, from the last paint.
    static BUSY: RefCell<Vec<R>> = const { RefCell::new(Vec::new()) };
}

pub fn one_bar() -> bool {
    style::one_bar()
}

/// How much of the header's right end the window's buttons take, logical px.
pub fn buttons_w() -> f64 {
    if one_bar() { f64::from(style::buttons_width(3)) } else { 0.0 }
}

/// How much wider the smallest window is, for the header to keep its search.
pub fn more_w() -> f64 {
    if one_bar() { 60.0 } else { 0.0 }
}

/// How much of the page stands in the title bar's place, logical px: a new window is made with a title bar, so its saved
/// height must not have this, or the window would grow at every start.
pub fn title_h(scale: f64) -> u32 {
    use winapi::um::winuser::{AdjustWindowRectEx, WS_OVERLAPPEDWINDOW};
    if !one_bar() {
        return 0;
    }
    let mut r: winapi::shared::windef::RECT = unsafe { std::mem::zeroed() };
    unsafe { AdjustWindowRectEx(&mut r, WS_OVERLAPPEDWINDOW, 0, 0) };
    (f64::from(-r.top) / scale).round() as u32
}

fn free(_: windows_sys::Win32::Foundation::HWND, x: i32, y: i32) -> bool {
    BUSY.with_borrow(|b| !b.iter().any(|r| r.contains(x, y)))
}

pub fn dress(h: HWND, th: Theme) {
    style::one_bar_window(h.cast(), th.bg.c(), th.text.c(), free);
}

/// The window's buttons over the finished page.
pub fn paint(h: HWND, dc: HDC, ui: &crate::app::Ui, lay: &Lay) {
    if !one_bar() {
        return;
    }
    let busy = [lay.nav_toggle].into_iter().chain(ui.page_has_search().then_some(lay.search)).chain(lay.buttons.iter().map(|b| b.0));
    BUSY.set(busy.collect());
    style::paint_top(h.cast(), dc.cast());
}

#[cfg(test)]
mod tests {
    use crate::*;

    /// The window as it is, on a desktop nobody sees: `RTASKMGR_PICTURES` names the folder for the pictures.
    #[test]
    #[ignore = "opens the window; run it on a desktop of its own"]
    fn pictures() {
        let out = std::path::PathBuf::from(std::env::var_os("RTASKMGR_PICTURES").expect("RTASKMGR_PICTURES"));
        nwg::enable_visual_styles();
        nwg::init().unwrap();
        let scale = nwg::scale_factor();
        let mut cfg = store::load();
        cfg.etw = false;
        let mut win = nwg::Window::default();
        nwg::Window::builder().flags(nwg::WindowFlags::MAIN_WINDOW).size((1100, 680)).position((40, 40)).title("Task Manager").build(&mut win).unwrap();
        let app = make_app(win, nwg::Icon::default(), nwg::Icon::default(), cfg, Page::Processes, scale);
        app.apply_theme();
        app.rebuild();
        let a = app.clone();
        let done = std::thread::spawn({
            let h = app.win.handle.hwnd().unwrap() as usize;
            move || pictures_of(h, &out)
        });
        // the thread ends the loop when it has every picture
        events::run_loop(a, true);
        done.join().unwrap();
    }

    fn pictures_of(h: usize, out: &std::path::Path) {
        use winapi::shared::windef::{POINT, RECT};
        let h = h as winapi::shared::windef::HWND;
        let send = |m, w, l| unsafe { SendMessageW(h, m, w, l) };
        let at = |x: i32, y: i32| ((y << 16) | (x & 0xFFFF)) as isize;
        let client = || unsafe {
            let mut r: RECT = std::mem::zeroed();
            GetClientRect(h, &mut r);
            r
        };
        let hit = |x: i32, y: i32| {
            let mut p = POINT { x, y };
            unsafe { ClientToScreen(h, &mut p) };
            send(WM_NCHITTEST, 0, at(p.x, p.y))
        };
        let shot = |name: &str| std::fs::write(out.join(name), raw(h)).unwrap();
        std::thread::sleep(Duration::from_secs(4));
        send(WM_NCACTIVATE, 1, 0);
        shot("processes.raw");
        let bar = crate::top::one_bar();
        let w = client().right;
        let scale = nwg::scale_factor();
        assert_eq!(sys::bounds(h, scale).1.1 - crate::top::title_h(scale), 680);
        println!("one bar {bar}: close {} max {} min {} edge {} toggle {} title {} page {}", hit(w - 20, 26), hit(w - 50, 26), hit(w - 85, 26), hit(300, 2), hit(20, 26), hit(100, 26), hit(300, 300));
        if bar {
            assert_eq!([hit(w - 20, 26), hit(w - 50, 26), hit(w - 85, 26), hit(300, 2)], [20, 9, 8, 12]);
            assert_eq!([hit(20, 26), hit(100, 26), hit(300, 300)], [1, 2, 1]);
        }
        let press = |x, y| {
            send(WM_MOUSEMOVE, 0, at(x, y));
            send(WM_LBUTTONDOWN, 1, at(x, y));
            send(WM_LBUTTONUP, 0, at(x, y));
            std::thread::sleep(Duration::from_millis(700));
        };
        press(20, 28); // the names of the pages
        unsafe { MoveWindow(h, 40, 40, 300, 300, 1) };
        std::thread::sleep(Duration::from_millis(500));
        shot("narrow.raw");
        press(20, 28);
        unsafe { MoveWindow(h, 40, 40, 1100, 680, 1) };
        press(20, 56 + 44 + 20);
        shot("performance.raw");
        if bar {
            let before = client();
            for zoomed in [1, 0] {
                send(WM_NCLBUTTONDOWN, 9, 0);
                send(WM_NCLBUTTONUP, 9, 0);
                std::thread::sleep(Duration::from_millis(900));
                assert_eq!(unsafe { IsZoomed(h) }, zoomed);
                if zoomed == 1 {
                    shot("maximized.raw");
                }
            }
            assert_eq!(client().right, before.right);
        }
        unsafe { PostMessageW(h, WM_QUIT, 0, 0) };
    }

    /// Width, height and the pixels (BGRX) of a window with its frame.
    pub fn raw(h: winapi::shared::windef::HWND) -> Vec<u8> {
        use winapi::um::wingdi::*;
        unsafe {
            let mut r = std::mem::zeroed();
            GetWindowRect(h, &mut r);
            let (w, hh) = (r.right - r.left, r.bottom - r.top);
            let screen = GetDC(std::ptr::null_mut());
            let dc = CreateCompatibleDC(screen);
            let bmp = CreateCompatibleBitmap(screen, w, hh);
            let old = SelectObject(dc, bmp as _);
            PrintWindow(h, dc, 2);
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -hh, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
            let mut px = vec![0u8; (w * hh * 4) as usize];
            SelectObject(dc, old);
            GetDIBits(dc, bmp, 0, hh as u32, px.as_mut_ptr().cast(), &mut info, 0);
            DeleteObject(bmp as _);
            DeleteDC(dc);
            ReleaseDC(std::ptr::null_mut(), screen);
            [&w.to_le_bytes()[..], &hh.to_le_bytes()[..], &px[..]].concat()
        }
    }
}
