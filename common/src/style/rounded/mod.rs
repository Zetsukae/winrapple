//! Rounder windows for the Apple style. Windows has one radius (8 px) and gives a window with a region its old frame, so here
//! the region cuts the corners, `caption` paints the title bar and `edge` adds the smooth rim, the shadow and the resize grip.
//! Maximized and snapped windows keep the title bar and get square corners. Full-screen windows, the other styles, high contrast
//! and Windows 10 keep Windows' own frame.
use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Foundation::*, Graphics::{Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DwmSetWindowAttribute}, Gdi::*}, System::Threading::GetCurrentThreadId, UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*}};

mod buttons;
mod caption;
mod edge;
mod menu;
mod top;

pub use buttons::{Sign, button_rect, buttons_width, paint_button, paint_round};
pub use menu::title_menu;
pub use top::{TOP, one_bar, one_bar_window, paint_top, top_part};

/// The radius of a window's corners, logical px.
pub const RADIUS: i32 = 18;

#[derive(Clone, Copy)]
struct State {
    old: isize,
    bg: u32,
    text: u32,
    /// A window that is Apple-like in every style (the installer).
    always: bool,
    on: bool,
    busy: bool,
    active: bool,
    /// The size and radius the region was made for.
    cut: (i32, i32, i32),
    /// The caption button under the pointer and the one held down (HT* codes).
    button: (u32, u32),
    edge: edge::Edge,
    /// One bar: the page has the title bar's place.
    top: Option<top::Free>,
}

thread_local! {
    static WINDOWS: RefCell<Vec<(isize, State)>> = const { RefCell::new(Vec::new()) };
    static PROC_BUSY: Cell<bool> = const { Cell::new(false) };
}

fn get(h: HWND) -> Option<State> {
    WINDOWS.with_borrow(|w| w.iter().find(|x| x.0 == h as isize).map(|x| x.1))
}

fn change(h: HWND, f: impl FnOnce(&mut State)) {
    WINDOWS.with_borrow_mut(|w| {
        if let Some(x) = w.iter_mut().find(|x| x.0 == h as isize) {
            f(&mut x.1);
        }
    });
}

/// Gives a window with a title bar the round corners, or new colours. Call it on the window's own thread.
pub fn round_window(h: HWND, bg: u32, text: u32, always: bool) {
    if crate::windows_build() < 22000 || h.is_null() || unsafe { GetWindowThreadProcessId(h, null_mut()) != GetCurrentThreadId() } {
        return;
    }
    if get(h).is_none() {
        // plain subclassing: comctl32's needs version 6 in the manifest of every program that links this crate
        let old = unsafe { SetWindowLongPtrW(h, GWLP_WNDPROC, proc as *const () as isize) };
        if old == 0 {
            return;
        }
        let active = unsafe { GetForegroundWindow() } == h;
        let new = State { old, bg, text, always, on: false, busy: false, active, cut: (0, 0, 0), button: (0, 0), edge: edge::Edge::default(), top: None };
        WINDOWS.with_borrow_mut(|w| w.push((h as isize, new)));
    }
    change(h, |s| (s.bg, s.text, s.always) = (bg, text, always));
    refresh(h, true);
}

fn wanted(h: HWND, s: &State) -> bool {
    let style = unsafe { GetWindowLongW(h, GWL_STYLE) } as u32;
    (s.always || (super::apple() && !super::style().square()))
        && style & WS_CAPTION == WS_CAPTION
        && style & WS_CHILD == 0
        && !super::high_contrast()
}

/// Where the visible window is inside its rectangle, which has invisible borders at the sides and the bottom.
#[derive(Clone, Copy)]
struct Place {
    win: RECT,
    /// Relative to `win`. A maximized window hangs over the screen on all sides.
    seen: RECT,
    /// Where the title bar ends; 0 when the program draws its own.
    caption: i32,
    dpi: i32,
}

fn place(h: HWND) -> Place {
    unsafe {
        let (mut win, mut at, mut client): (RECT, POINT, RECT) = std::mem::zeroed();
        GetWindowRect(h, &mut win);
        GetClientRect(h, &mut client);
        ClientToScreen(h, &mut at);
        let zoomed = IsZoomed(h) != 0;
        let side = (at.x - win.left - i32::from(!zoomed)).max(0);
        let (w, hgt) = (win.right - win.left, win.bottom - win.top);
        let mut top = at.y - win.top;
        let mut bar: MENUBARINFO = std::mem::zeroed();
        bar.cbSize = size_of::<MENUBARINFO>() as u32;
        if !GetMenu(h).is_null() && GetMenuBarInfo(h, OBJID_MENU, 0, &mut bar) != 0 && bar.rcBar.bottom > bar.rcBar.top {
            top = bar.rcBar.top - win.top;
        }
        let dpi = match GetDpiForWindow(h) {
            0 => 96,
            d => d as i32,
        };
        Place { win, seen: RECT { left: side, top: if zoomed { side } else { 0 }, right: w - side, bottom: hgt - side }, caption: if top > side { top } else { 0 }, dpi }
    }
}

/// With its own small corners on, Windows draws a second frame and shadow around the whole rectangle, behind the round window.
/// Programs that set the corners themselves must do it before `round_window`.
fn windows_corners(h: HWND, on: bool) {
    let corners: u32 = if on { 2 } else { 1 }; // DWMWCP_ROUND, DWMWCP_DONOTROUND
    unsafe { DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&raw const corners).cast(), 4) };
}

fn refresh(h: HWND, colours: bool) {
    let Some(s) = get(h) else { return };
    if s.busy || unsafe { IsIconic(h) } != 0 {
        return;
    }
    change(h, |s| s.busy = true);
    if wanted(h, &s) {
        windows_corners(h, false);
        let p = place(h);
        let zoomed = unsafe { IsZoomed(h) } != 0;
        let r = if zoomed || unsafe { IsWindowArranged(h) } != 0 { 0 } else { RADIUS * p.dpi / 96 };
        let cut = (p.win.right - p.win.left, p.win.bottom - p.win.top, r);
        let mut have: RECT = unsafe { std::mem::zeroed() };
        if !s.on || s.cut != cut || unsafe { GetWindowRgnBox(h, &mut have) } == 0 {
            change(h, |s| (s.on, s.cut) = (true, cut));
            unsafe { SetWindowRgn(h, edge::region(&p.seen, r), 1) }; // the window owns the region from here on
        }
        let mut e = s.edge;
        if zoomed {
            std::mem::take(&mut e).destroy(); // nothing of the screen is left around it
        } else {
            e.update(h, &p, r, s.bg, s.active, colours);
        }
        change(h, |s| s.edge = e);
        if colours {
            caption::paint(h);
        }
    } else if s.on {
        change(h, |s| (s.on, s.cut, s.edge) = (false, (0, 0, 0), edge::Edge::default()));
        s.edge.destroy();
        let framed = unsafe { GetWindowLongW(h, GWL_STYLE) } as u32 & WS_CAPTION == WS_CAPTION;
        windows_corners(h, framed && (s.always || !super::style().square()));
        unsafe { SetWindowRgn(h, null_mut(), 1) };
    }
    change(h, |s| s.busy = false);
    if (s.top.is_some() || menu::has(h)) && get(h).is_some_and(|now| now.on != s.on) {
        top::reframe(h); // the page gets the title bar's place, or gives it back
    }
}

/// Windows paints its old title bar on its own at a new text or icon; not while the window counts as hidden.
unsafe fn quietly(h: HWND, f: impl FnOnce() -> LRESULT) -> LRESULT {
    unsafe {
        let style = GetWindowLongW(h, GWL_STYLE);
        let seen = style as u32 & WS_VISIBLE != 0 && !PROC_BUSY.replace(true);
        if seen {
            SetWindowLongW(h, GWL_STYLE, style & !(WS_VISIBLE as i32));
        }
        let r = f();
        if seen {
            SetWindowLongW(h, GWL_STYLE, GetWindowLongW(h, GWL_STYLE) | WS_VISIBLE as i32);
            PROC_BUSY.set(false);
        }
        r
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    const NC_DRAW_CAPTION: u32 = 0xAE; // Windows' themes ask for the old title bar with these two
    const NC_DRAW_FRAME: u32 = 0xAF;
    unsafe {
        let Some(s) = get(h) else { return DefWindowProcW(h, msg, wp, lp) };
        let old = |wp, lp| CallWindowProcW(std::mem::transmute::<isize, WNDPROC>(s.old), h, msg, wp, lp);
        if msg == WM_NCDESTROY {
            s.edge.destroy();
            menu::forget(h);
            WINDOWS.with_borrow_mut(|w| w.retain(|x| x.0 != h as isize));
            SetWindowLongPtrW(h, GWLP_WNDPROC, s.old);
            return old(wp, lp);
        }
        if PROC_BUSY.get() && matches!(msg, WM_STYLECHANGING | WM_STYLECHANGED) {
            return DefWindowProcW(h, msg, wp, lp);
        }
        if s.on {
            match msg {
                WM_NCPAINT => {
                    caption::rest(h, |region| old(region, 0));
                    caption::paint(h);
                    return 0;
                }
                WM_NCACTIVATE => {
                    change(h, |s| s.active = wp != 0);
                    let r = old(wp, -1); // -1: without painting
                    caption::paint(h);
                    refresh(h, false);
                    if s.top.is_some() {
                        top::repaint(h);
                    }
                    return r;
                }
                WM_SETTEXT | WM_SETICON => {
                    let r = quietly(h, || old(wp, lp));
                    caption::paint(h);
                    return r;
                }
                NC_DRAW_CAPTION | NC_DRAW_FRAME => {
                    caption::paint(h);
                    return 0;
                }
                _ => {}
            }
            let command = if msg == WM_SYSCOMMAND { wp as u32 & 0xFFF0 } else { 0 };
            if matches!(command, SC_MAXIMIZE | SC_RESTORE) {
                let mut r = 0;
                crate::winanim::zoom(h, command == SC_MAXIMIZE, || r = old(wp, lp));
                return r;
            }
            if let Some(r) = top::message(h, &s, msg, wp, lp, || old(wp, lp)) {
                return r;
            }
            if let Some(r) = menu::message(h, msg, wp, lp, || old(wp, lp)) {
                return r;
            }
            if let Some(r) = caption::mouse(h, msg, wp, lp) {
                return r;
            }
        } else if msg == WM_NCACTIVATE {
            change(h, |s| s.active = wp != 0);
        }
        let r = old(wp, lp);
        if matches!(msg, WM_WINDOWPOSCHANGED | WM_SHOWWINDOW | WM_STYLECHANGED | WM_DPICHANGED | WM_EXITSIZEMOVE) {
            refresh(h, false);
        }
        r
    }
}

fn invalidate_frame(h: HWND) {
    unsafe { RedrawWindow(h, null(), null_mut(), RDW_FRAME | RDW_INVALIDATE) };
}

#[cfg(test)]
mod tests;
