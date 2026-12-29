//! A menu bar's names in the title bar, so a small program has one bar and not two. Windows keeps the menu itself: its
//! commands, marks and keys stay as they are, only the line under the title goes and the names are drawn by `caption`.
use super::{Place, buttons::paint_capsule, get, one_bar, place};
use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::Threading::GetCurrentThreadId, UI::{HiDpi::GetSystemMetricsForDpi, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

struct Names {
    window: isize,
    text: Vec<String>,
    /// Where each was drawn, in the window: left and right.
    at: Vec<(i32, i32)>,
    hot: Option<usize>,
}

thread_local! {
    static NAMES: RefCell<Vec<Names>> = const { RefCell::new(Vec::new()) };
    /// While a menu is open: its window, its number, and the one to open after it.
    static OPEN: Cell<Option<(isize, usize)>> = const { Cell::new(None) };
    static NEXT: Cell<Option<usize>> = const { Cell::new(None) };
    /// Whether the chosen item is one of the open menu itself and opens nothing: then the arrow keys go to the next menu.
    static PLAIN: Cell<(bool, bool)> = const { Cell::new((true, true)) };
}

/// The names of the window's menu bar, for menus that draw their items themselves (Windows knows no text of those).
pub fn title_menu(h: HWND, names: &[&str]) {
    let new = Names { window: h as isize, text: names.iter().map(|n| n.replace('&', "")).collect(), at: vec![], hot: None };
    NAMES.with_borrow_mut(|all| {
        all.retain(|n| n.window != h as isize);
        all.push(new);
    });
}

pub(super) fn forget(h: HWND) {
    NAMES.with_borrow_mut(|all| all.retain(|n| n.window != h as isize));
}

fn with<R>(h: HWND, f: impl FnOnce(&mut Names) -> R) -> Option<R> {
    NAMES.with_borrow_mut(|all| all.iter_mut().find(|n| n.window == h as isize).map(f))
}

/// Whether the names stand in this window's title bar.
pub(super) fn has(h: HWND) -> bool {
    one_bar() && unsafe { !GetMenu(h).is_null() } && with(h, |_| ()).is_some()
}

/// Lays the names out from `x`, not beyond `end`: those without room are left out.
fn lay(widths: &[i32], mut x: i32, end: i32, dpi: i32) -> Vec<(i32, i32)> {
    let pad = 8 * dpi / 96;
    widths.iter().map_while(|w| {
        let r = (x, x + w + 2 * pad);
        x = r.1;
        (r.1 <= end).then_some(r)
    }).collect()
}

/// Draws the names, `room` being the free part of the title bar; returns where they begin, so that the title can stand before them.
pub(super) fn paint(h: HWND, dc: HDC, font: HFONT, title: i32, room: RECT, ink: u32, dpi: i32) -> i32 {
    let px = |v: i32| v * dpi / 96;
    let open = OPEN.get().filter(|o| o.0 == h as isize).map(|o| o.1);
    with(h, |n| unsafe {
        let before = SelectObject(dc, font);
        let wide: Vec<Vec<u16>> = n.text.iter().map(|t| t.encode_utf16().collect()).collect();
        let widths: Vec<i32> = wide.iter().map(|t| {
            let mut s: SIZE = std::mem::zeroed();
            GetTextExtentPoint32W(dc, t.as_ptr(), t.len() as i32, &mut s);
            s.cx
        }).collect();
        let all: i32 = widths.iter().map(|w| w + px(16)).sum();
        // the title only where the menus leave it room
        let x = if room.left + title + px(8) + all <= room.right { room.left + title + px(8) } else { room.left - px(4) };
        n.at = lay(&widths, x, room.right, dpi);
        for (i, (&(left, right), t)) in n.at.iter().zip(&wide).enumerate() {
            let on = if open == Some(i) { 0.16 } else if n.hot == Some(i) { 0.08 } else { 0.0 };
            let mut r = RECT { left, right, top: room.top + px(4), bottom: room.bottom - px(4) };
            if on > 0.0 {
                paint_capsule(dc, r, ink, on);
            }
            SetTextColor(dc, ink);
            DrawTextW(dc, t.as_ptr(), t.len() as i32, &mut r, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
        }
        SelectObject(dc, before);
        x
    }).unwrap_or(room.right)
}

/// The name at `x`, `y` in the window.
fn at(h: HWND, p: &Place, x: i32, y: i32) -> Option<usize> {
    if y < p.seen.top + 4 * p.dpi / 96 || y >= p.caption {
        return None;
    }
    with(h, |n| n.at.iter().position(|r| x >= r.0 && x < r.1)).flatten()
}

fn under(h: HWND, lp: LPARAM) -> Option<usize> {
    let p = place(h);
    at(h, &p, lp as i16 as i32 - p.win.left, (lp >> 16) as i16 as i32 - p.win.top)
}

/// Keeps the page where a title bar alone would end: the menu's line goes.
unsafe fn page(h: HWND, lp: LPARAM, old: impl FnOnce() -> LRESULT) -> LRESULT {
    unsafe {
        let r: *mut RECT = &raw mut (*(lp as *mut NCCALCSIZE_PARAMS)).rgrc[0];
        let top = (*r).top;
        let res = old();
        let dpi = place(h).dpi as u32;
        let bar: i32 = [SM_CYCAPTION, SM_CYSIZEFRAME, SM_CXPADDEDBORDER].into_iter().map(|m| GetSystemMetricsForDpi(m, dpi)).sum();
        (*r).top = (*r).top.min(top + bar);
        res
    }
}

/// The step an arrow key takes among `n` menus.
fn step(i: usize, right: bool, n: usize) -> usize {
    if right { (i + 1) % n } else { (i + n - 1) % n }
}

/// While a menu is open the pointer over another name, or an arrow key, opens that one.
unsafe extern "system" fn watch(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == MSGF_MENU as i32 && let Some((h, i)) = OPEN.get() {
        let (h, m) = (h as HWND, unsafe { &*(lp as *const MSG) });
        let other = match m.message {
            WM_MOUSEMOVE => under(h, ((m.pt.y as u16 as u32) << 16 | m.pt.x as u16 as u32) as LPARAM).filter(|&n| n != i),
            WM_KEYDOWN if matches!(m.wParam as u16, VK_LEFT | VK_RIGHT) => {
                let right = m.wParam as u16 == VK_RIGHT;
                let (root, plain) = PLAIN.get();
                let n = with(h, |n| n.at.len()).unwrap_or(0);
                (root && (!right || plain) && n > 1).then(|| step(i, right, n))
            }
            _ => None,
        };
        if other.is_some() {
            NEXT.set(other);
            unsafe { EndMenu() };
            return 1;
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, wp, lp) }
}

fn open(h: HWND, first: usize, keys: bool) {
    let mut now = Some(first);
    while let Some(i) = now {
        let Some((left, _)) = with(h, |n| n.at.get(i).copied()).flatten() else { break };
        let p = place(h);
        OPEN.set(Some((h as isize, i)));
        NEXT.set(None);
        PLAIN.set((true, true));
        super::caption::paint(h);
        unsafe {
            let hook = SetWindowsHookExW(WH_MSGFILTER, Some(watch), null_mut(), GetCurrentThreadId());
            if keys {
                PostMessageW(h, WM_KEYDOWN, VK_DOWN as usize, 0); // the first item is chosen, as with Windows' own bar
            }
            TrackPopupMenu(GetSubMenu(GetMenu(h), i as i32), TPM_LEFTALIGN | TPM_TOPALIGN, p.win.left + left, p.win.top + p.caption, 0, h, null());
            UnhookWindowsHookEx(hook);
            if IsWindow(h) == 0 {
                OPEN.set(None);
                return;
            }
        }
        OPEN.set(None);
        now = NEXT.take();
    }
    super::caption::paint(h);
}

/// The menu a letter with Alt means: the first whose name begins with it.
fn letter(names: &[String], c: char) -> Option<usize> {
    names.iter().position(|n| n.chars().next().is_some_and(|f| f.to_lowercase().eq(c.to_lowercase())))
}

/// The messages of the names; None leaves the message to the title bar.
pub(super) unsafe fn message(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, old: impl FnOnce() -> LRESULT) -> Option<LRESULT> {
    if !matches!(msg, WM_NCCALCSIZE | WM_NCHITTEST | WM_NCMOUSEMOVE | WM_NCMOUSELEAVE | WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK | WM_SYSCOMMAND | WM_MENUSELECT) || !has(h) || !get(h)?.on {
        return None;
    }
    let hot = |to: Option<usize>| {
        if with(h, |n| std::mem::replace(&mut n.hot, to)) != Some(to) {
            super::caption::paint(h);
        }
    };
    unsafe {
        match msg {
            WM_NCCALCSIZE if wp != 0 => Some(page(h, lp, old)),
            WM_NCHITTEST if under(h, lp).is_some() => Some(HTMENU as LRESULT),
            WM_NCHITTEST => {
                // Windows still believes in its line under the title, which is page now
                let p = place(h);
                let y = (lp >> 16) as i16 as i32 - p.win.top;
                (y >= p.caption).then(|| match old() {
                    r if r == HTMENU as LRESULT => HTCLIENT as LRESULT,
                    r => r,
                })
            }
            WM_NCMOUSEMOVE => {
                hot(under(h, lp));
                None
            }
            WM_NCMOUSELEAVE => {
                hot(None);
                None
            }
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if wp as u32 == HTMENU => {
                if let Some(i) = under(h, lp) {
                    open(h, i, false);
                }
                Some(0)
            }
            WM_SYSCOMMAND if wp as u32 & 0xFFF0 == SC_KEYMENU && lp != ' ' as isize && lp != '-' as isize => {
                let i = if lp == 0 { Some(0) } else { char::from_u32(lp as u32).and_then(|c| with(h, |n| letter(&n.text, c)).flatten()) };
                if let Some(i) = i {
                    open(h, i, true);
                }
                Some(0)
            }
            WM_MENUSELECT if OPEN.get().is_some_and(|o| o.0 == h as isize) => {
                let (_, i) = OPEN.get()?;
                PLAIN.set((lp as HMENU == GetSubMenu(GetMenu(h), i as i32), (wp >> 16) as u32 & MF_POPUP == 0));
                None
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_stand_side_by_side_and_answer_to_their_letters() {
        assert_eq!(lay(&[40, 50], 10, 200, 96), [(10, 66), (66, 132)]);
        assert_eq!(lay(&[40, 50], 10, 100, 96), [(10, 66)], "no room for the second");
        assert_eq!([step(0, false, 3), step(2, true, 3), step(0, true, 3)], [2, 0, 1]);
        let names = ["Mode", "History"].map(String::from);
        assert_eq!([letter(&names, 'h'), letter(&names, 'M'), letter(&names, 'x')], [Some(1), Some(0), None]);
    }
}
