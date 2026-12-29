//! One bar per window: the page reaches the top edge, the program paints its tools there, and the three window buttons stand
//! in the same row. They answer as Windows' own; where the program says nothing is, the row drags the window.
use super::{Sign, State, WINDOWS, button_rect, change, get, paint_button, refresh, round_window, windows_corners};
use std::ptr::null_mut;
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::{HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi}, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

/// The height of the bar, logical px.
pub const TOP: i32 = 52;

/// Whether nothing of the program is at a point of the bar (client px).
pub type Free = fn(HWND, i32, i32) -> bool;

/// Whether windows have one bar at all: in the round Apple look. Programs lay their page out by it.
pub fn one_bar() -> bool {
    crate::windows_build() >= 22000 && super::super::apple() && !super::super::style().square() && !super::super::high_contrast()
}

/// Like `round_window`, and in the round Apple look the page gets the title bar's place. Call it when the window is made and
/// again with new colours.
pub fn one_bar_window(h: HWND, bg: u32, text: u32, free: Free) {
    round_window(h, bg, text, false);
    let first = WINDOWS.with_borrow_mut(|w| w.iter_mut().find(|x| x.0 == h as isize).is_some_and(|x| x.1.top.replace(free).is_none()));
    if first && get(h).is_some_and(|s| s.on) {
        reframe(h);
    }
}

/// Windows asks again how much of the window is page.
pub(super) fn reframe(h: HWND) {
    unsafe { SetWindowPos(h, null_mut(), 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
    windows_corners(h, false);
    refresh(h, true);
}

fn dpi(h: HWND) -> i32 {
    match unsafe { GetDpiForWindow(h) } {
        0 => 96,
        d => d as i32,
    }
}

fn style_of(h: HWND) -> u32 {
    unsafe { GetWindowLongW(h, GWL_STYLE) as u32 }
}

/// The buttons the window has, from the left: hit code and rectangle on the page.
fn buttons(style: u32, right: i32, dpi: i32) -> Vec<(u32, RECT)> {
    let all = [(HTMINBUTTON, WS_MINIMIZEBOX), (HTMAXBUTTON, WS_MAXIMIZEBOX), (HTCLOSE, WS_SYSMENU)];
    let has: Vec<u32> = all.into_iter().filter(|b| style & WS_SYSMENU != 0 && style & b.1 != 0).map(|b| b.0).collect();
    let n = has.len() as i32;
    has.into_iter().enumerate().map(|(i, b)| (b, button_rect(n - 1 - i as i32, right, 0, TOP * dpi / 96, dpi))).collect()
}

fn part(style: u32, right: i32, dpi: i32, x: i32, y: i32) -> u32 {
    let zoomed = style & WS_MAXIMIZE != 0; // then the top edge belongs to the buttons and pulls nothing
    let edge = !zoomed && style & WS_THICKFRAME != 0 && y < 5 * dpi / 96;
    if edge {
        return HTTOP;
    }
    buttons(style, right, dpi).iter().find(|(_, r)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map_or(0, |b| b.0)
}

/// What of the frame is at a point of the page: a window button, the edge that resizes, or 0. A child window over the bar
/// answers HTTRANSPARENT there, and where it has nothing itself.
pub fn top_part(h: HWND, x: i32, y: i32) -> u32 {
    if !get(h).is_some_and(|s| s.on && s.top.is_some()) {
        return 0;
    }
    let mut page: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetClientRect(h, &mut page) };
    part(style_of(h), page.right, dpi(h), x, y)
}

/// Paints the window's buttons over the finished bar, `dc` having the page's coordinates.
pub fn paint_top(h: HWND, dc: HDC) {
    let Some(s) = get(h).filter(|s| s.on && s.top.is_some()) else { return };
    let (dpi, zoomed) = (dpi(h), unsafe { IsZoomed(h) } != 0);
    let mut page: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetClientRect(h, &mut page) };
    for (b, r) in buttons(style_of(h), page.right, dpi) {
        let sign = match b {
            HTMINBUTTON => Sign::Minimize,
            HTMAXBUTTON if zoomed => Sign::Restore,
            HTMAXBUTTON => Sign::Maximize,
            _ => Sign::Close,
        };
        paint_button(dc, &r, sign, s.text, (s.button.0 == b, s.button.1 == b), s.active, dpi);
    }
}

pub(super) fn repaint(h: HWND) {
    let mut page: RECT = unsafe { std::mem::zeroed() };
    unsafe {
        GetClientRect(h, &mut page);
        page.bottom = TOP * dpi(h) / 96;
        RedrawWindow(h, &page, null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
    }
}

/// The page keeps Windows' side and bottom borders, which resize, and takes the title bar's place.
unsafe fn page(h: HWND, lp: LPARAM, old: impl FnOnce() -> LRESULT) -> LRESULT {
    unsafe {
        let r: *mut RECT = &raw mut (*(lp as *mut NCCALCSIZE_PARAMS)).rgrc[0];
        let top = (*r).top;
        let res = old();
        // a maximized window hangs over the screen's edges by its border
        let over = if IsZoomed(h) != 0 {
            let d = dpi(h) as u32;
            GetSystemMetricsForDpi(SM_CYSIZEFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d)
        } else {
            0
        };
        (*r).top = top + over;
        res
    }
}

/// The messages of the bar; None leaves the message to the window procedure.
pub(super) unsafe fn message(h: HWND, s: &State, msg: u32, wp: WPARAM, lp: LPARAM, old: impl FnOnce() -> LRESULT) -> Option<LRESULT> {
    let free = s.top?;
    let button = matches!(wp as u32, HTMINBUTTON | HTMAXBUTTON | HTCLOSE);
    let set = |now: (u32, u32)| {
        if s.button != now {
            change(h, |s| s.button = now);
            repaint(h);
        }
    };
    unsafe {
        match msg {
            WM_NCCALCSIZE if wp != 0 => Some(page(h, lp, old)),
            WM_NCHITTEST => {
                let def = old();
                if def != HTCLIENT as LRESULT {
                    return Some(def);
                }
                let mut at = POINT { x: lp as i16 as i32, y: (lp >> 16) as i16 as i32 };
                ScreenToClient(h, &mut at);
                Some(match top_part(h, at.x, at.y) {
                    0 if at.y < TOP * dpi(h) / 96 && free(h, at.x, at.y) => HTCAPTION as LRESULT,
                    0 => def,
                    part => part as LRESULT,
                })
            }
            WM_NCMOUSEMOVE => {
                set((if button { wp as u32 } else { 0 }, s.button.1));
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 };
                TrackMouseEvent(&mut t);
                button.then_some(0)
            }
            WM_NCMOUSELEAVE => {
                set((0, 0));
                None
            }
            // Windows' own handling would draw its old buttons over the page
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if button => {
                set((wp as u32, wp as u32));
                Some(0)
            }
            WM_NCLBUTTONUP if button => {
                let held = s.button.1;
                set((0, 0));
                if held == wp as u32 {
                    let command = match held {
                        HTMINBUTTON => SC_MINIMIZE,
                        HTMAXBUTTON if IsZoomed(h) != 0 => SC_RESTORE,
                        HTMAXBUTTON => SC_MAXIMIZE,
                        _ => SC_CLOSE,
                    };
                    PostMessageW(h, WM_SYSCOMMAND, command as usize, 0);
                }
                Some(0)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_has_the_buttons_the_edge_and_nothing_else() {
        let full = WS_OVERLAPPEDWINDOW;
        for dpi in [96, 144, 192] {
            let px = |v: i32| v * dpi / 96;
            let ask = |style, x, y| part(style, px(800), dpi, px(x), px(y));
            assert_eq!([ask(full, 795, 26), ask(full, 745, 26), ask(full, 715, 26)], [HTCLOSE, HTMAXBUTTON, HTMINBUTTON]);
            assert_eq!([ask(full, 400, 2), ask(full, 400, 26), ask(full, 795, 60)], [HTTOP, 0, 0]);
            assert_eq!([ask(full | WS_MAXIMIZE, 795, 0), ask(full | WS_MAXIMIZE, 400, 0)], [HTCLOSE, 0]);
            assert_eq!(ask(WS_CAPTION | WS_SYSMENU, 745, 26), 0);
        }
    }
}
