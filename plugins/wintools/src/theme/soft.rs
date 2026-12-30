//! The controls in the round Apple look: no frames and no grid. Lists and texts lie on the lighter card colour, trees on the
//! window's own, what is chosen is a filled capsule, and boxes to type or choose in are soft fields.
use super::{fill, label, ui_font};
use crate::{draw, gui::*, player::gdip as g};
use std::cell::Cell;
use std::ptr::null_mut;
use windows_sys::Win32::{Graphics::Gdi::*, UI::Shell::{DefSubclassProc, SetWindowSubclass}};
use winrust_common::style::{self, card, mix, pal};

const SIDE: i32 = 6; // from the edge of a list to its capsules
const CELL: i32 = 16; // from the edge of a column to its text

pub(crate) fn on() -> bool {
    style::apple() && !style::style().square()
}

/// A field's prop: its colour is asked for by the window around it.
pub(super) fn is_card(h: HWND) -> bool {
    on() && !unsafe { GetPropW(h, w("wr-card").as_ptr()) }.is_null()
}

pub(super) fn card_brush() -> HBRUSH {
    thread_local!(static MADE: Cell<(u32, isize)> = const { Cell::new((0, 0)) });
    let colour = card();
    if MADE.get().1 == 0 || MADE.get().0 != colour {
        // the old one stays, as in `brush`: another window may still paint with it
        MADE.set((colour, unsafe { CreateSolidBrush(colour) } as isize));
    }
    MADE.get().1 as HBRUSH
}

/// The ground of a control with an edge of its own.
pub(super) fn ground(h: HWND) -> u32 {
    if is_card(h) { card() } else { pal().bg }
}

fn mark(h: HWND) {
    unsafe { SetPropW(h, w("wr-card").as_ptr(), 1 as HANDLE) };
}

pub(super) fn list(h: HWND) {
    mark(h);
    for m in [LVM_SETBKCOLOR, LVM_SETTEXTBKCOLOR] {
        send(h, m, 0, if on() { card() } else { pal().bg } as isize);
    }
    // the height of a row is that of its picture
    let tall = if on() { unsafe { ImageList_Create(1, px(26), ILC_COLOR, 0, 1) } } else { 0 };
    let old = send(h, LVM_SETIMAGELIST, LVSIL_SMALL as usize, tall);
    if old != 0 {
        unsafe { ImageList_Destroy(old) };
    }
}

pub(super) fn tree(h: HWND) {
    let on = on();
    let was = unsafe { GetWindowLongW(h, GWL_STYLE) } as u32;
    // Windows takes whole rows only without the lines
    let new = if on { was & !TVS_HASLINES | TVS_FULLROWSELECT } else { was & !TVS_FULLROWSELECT | TVS_HASLINES };
    if new != was {
        unsafe { SetWindowLongW(h, GWL_STYLE, new as i32) };
    }
    send(h, TVM_SETITEMHEIGHT, if on { px(26) as usize } else { usize::MAX }, 0);
}

/// A box to type in: one line is a field, more are a page.
pub(super) fn edit(h: HWND, many: bool) {
    if unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32 & WS_EX_CLIENTEDGE == 0 {
        return;
    }
    mark(h);
    if many {
        page(h);
        return;
    }
    unsafe {
        SetWindowSubclass(h, Some(field_proc), 4, 0);
        SetWindowPos(h, null_mut(), 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

pub(super) fn combo(h: HWND) {
    if unsafe { GetWindowLongW(h, GWL_STYLE) } & 3 == CBS_DROPDOWNLIST {
        unsafe { SetWindowSubclass(h, Some(combo_proc), 4, 0) };
    }
}

/// The closed box as high as the fields beside it.
pub(crate) fn combo_height(h: HWND, tall: i32) {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetWindowRect(h, &mut r) };
    let now = send(h, CB_GETITEMHEIGHT, usize::MAX, 0) as i32;
    if r.bottom - r.top != tall {
        send(h, CB_SETITEMHEIGHT, usize::MAX, (now + tall - (r.bottom - r.top)) as isize);
    }
}

/// Room around the text of a page; Windows forgets it with every new size.
pub(crate) fn page(h: HWND) {
    if on() {
        let (cx, cy) = client(h);
        let r = RECT { left: px(CELL), top: px(12), right: cx - px(CELL), bottom: cy - px(6) };
        send(h, EM_SETRECT, 0, &raw const r as isize);
    }
}

fn field(dc: HDC, r: RECT, focus: bool) {
    let p = pal();
    fill(dc, &r, p.bg);
    let mut inner = r;
    if focus {
        g::round_fill(dc, r, mix(p.bg, p.accent, 0.7), px(16));
        unsafe { InflateRect(&mut inner, -px(2), -px(2)) };
    }
    g::round_fill(dc, inner, card(), px(if focus { 12 } else { 16 }));
}

unsafe extern "system" fn field_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    unsafe {
        if on() {
            match msg {
                WM_NCCALCSIZE => {
                    let r = &mut *(lp as *mut RECT); // the first of the three, when there are three
                    let above = ((r.bottom - r.top - px(16)) / 2).max(px(2));
                    *r = RECT { left: r.left + px(10), right: r.right - px(10), top: r.top + above, bottom: r.bottom - above };
                    return 0;
                }
                WM_NCHITTEST => return HTCLIENT as LRESULT, // a click beside the text is one into it
                WM_NCPAINT => {
                    let (mut win, mut page, mut at): (RECT, RECT, POINT) = std::mem::zeroed();
                    GetWindowRect(h, &mut win);
                    GetClientRect(h, &mut page);
                    ClientToScreen(h, &mut at);
                    OffsetRect(&mut page, at.x - win.left, at.y - win.top);
                    let dc = GetWindowDC(h);
                    ExcludeClipRect(dc, page.left, page.top, page.right, page.bottom);
                    field(dc, RECT { left: 0, top: 0, right: win.right - win.left, bottom: win.bottom - win.top }, GetFocus() == h);
                    ReleaseDC(h, dc);
                    return 0;
                }
                WM_SETFOCUS | WM_KILLFOCUS => {
                    let done = DefSubclassProc(h, msg, wp, lp);
                    RedrawWindow(h, std::ptr::null(), null_mut(), RDW_FRAME | RDW_INVALIDATE);
                    return done;
                }
                _ => {}
            }
        }
        DefSubclassProc(h, msg, wp, lp)
    }
}

unsafe extern "system" fn combo_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    if !on() {
        return unsafe { DefSubclassProc(h, msg, wp, lp) };
    }
    if msg == WM_PAINT {
        draw::paint(h, |dc, r| {
            field(dc, r, unsafe { GetFocus() } == h);
            unsafe { SelectObject(dc, ui_font()) };
            label(dc, &text(h), RECT { left: r.left + px(10), right: r.right - px(26), ..r }, pal().text, DT_LEFT | DT_NOPREFIX | DT_END_ELLIPSIS);
            draw::glyph(dc, "\u{E70D}", RECT { left: r.right - px(26), right: r.right - px(6), ..r }, pal().dim, 7);
        });
        return 0;
    }
    let done = unsafe { DefSubclassProc(h, msg, wp, lp) };
    // Windows draws the box at once on these, not through WM_PAINT
    if matches!(msg, WM_SETFOCUS | WM_KILLFOCUS | CB_SETCURSEL | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_KEYDOWN | WM_MOUSEWHEEL | WM_COMMAND | WM_MOUSELEAVE | WM_ENABLE) {
        unsafe { InvalidateRect(h, std::ptr::null(), 0) };
    }
    done
}

fn capsule(dc: HDC, h: HWND, r: RECT, back: u32) -> u32 {
    let p = pal();
    // as on a Mac: grey while the keys go somewhere else
    let focus = unsafe { GetFocus() } == h;
    let colour = if focus { p.accent } else { mix(back, p.text, 0.16) };
    g::round_fill(dc, RECT { left: r.left + px(SIDE), right: r.right - px(SIDE), top: r.top + 1, bottom: r.bottom - 1 }, colour, px(12));
    if focus { draw::on(p.accent) } else { p.text }
}

/// Draws the rows of a list or a tree. None: not one of them.
pub(super) fn row(c: &NMCUSTOMDRAW) -> Option<LRESULT> {
    let mut name = [0u16; 32];
    unsafe { GetClassNameW(c.hdr.hwndFrom, name.as_mut_ptr(), 32) };
    let list = match from_w(&name).as_str() {
        "SysListView32" => true,
        "SysTreeView32" => false,
        _ => return None,
    };
    match c.dwDrawStage {
        CDDS_PREPAINT => return Some((CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT) as LRESULT),
        CDDS_POSTPAINT if list => {
            below(c.hdr.hwndFrom, c.hdc);
            return Some(CDRF_DODEFAULT as LRESULT);
        }
        CDDS_ITEMPREPAINT => {}
        _ => return Some(CDRF_DODEFAULT as LRESULT),
    }
    let old = unsafe { SelectObject(c.hdc, ui_font()) };
    if list { list_row(c.hdr.hwndFrom, c.hdc, c.dwItemSpec) } else { tree_row(c.hdr.hwndFrom, c.hdc, c.dwItemSpec as HTREEITEM, c.rc) }
    unsafe { SelectObject(c.hdc, old) };
    Some(CDRF_SKIPDEFAULT as LRESULT)
}

/// Windows draws the lines between the columns on under the last row.
fn below(h: HWND, dc: HDC) {
    let (mut r, mut last): (RECT, RECT) = unsafe { std::mem::zeroed() };
    unsafe { GetClientRect(h, &mut r) };
    let n = send(h, LVM_GETITEMCOUNT, 0, 0);
    let head = send(h, LVM_GETHEADER, 0, 0) as HWND;
    r.top = client(head).1;
    last.left = LVIR_BOUNDS as i32;
    if n > 0 && send(h, LVM_GETITEMRECT, n as usize - 1, &raw mut last as isize) != 0 {
        r.top = r.top.max(last.bottom);
    }
    if r.top < r.bottom {
        fill(dc, &r, card());
    }
}

fn list_row(h: HWND, dc: HDC, i: usize) {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    r.left = LVIR_BOUNDS as i32;
    send(h, LVM_GETITEMRECT, i, &raw mut r as isize);
    r.right = r.right.max(client(h).0); // also beside the last column
    fill(dc, &r, card());
    let chosen = send(h, LVM_GETITEMSTATE, i, LVIS_SELECTED as isize) != 0;
    let ink = if chosen { capsule(dc, h, r, card()) } else { pal().text };
    let mut b = [0u16; 1024];
    let mut x = r.left;
    for col in 0..send(send(h, LVM_GETHEADER, 0, 0) as HWND, HDM_GETITEMCOUNT, 0, 0).max(0) {
        let wide = send(h, LVM_GETCOLUMNWIDTH, col as usize, 0) as i32;
        let mut it: LVITEMW = unsafe { std::mem::zeroed() };
        (it.iSubItem, it.pszText, it.cchTextMax) = (col as i32, b.as_mut_ptr(), b.len() as i32);
        b[0] = 0;
        send(h, LVM_GETITEMTEXTW, i, &raw mut it as isize);
        label(dc, &from_w(&b), RECT { left: x + px(CELL), right: x + wide - px(4), ..r }, ink, DT_LEFT | DT_NOPREFIX | DT_END_ELLIPSIS);
        x += wide;
    }
}

fn tree_row(h: HWND, dc: HDC, item: HTREEITEM, r: RECT) {
    if r.bottom <= r.top {
        return;
    }
    let mut at: RECT = unsafe { std::mem::zeroed() };
    unsafe { (&raw mut at as *mut HTREEITEM).write_unaligned(item) }; // the message takes the item where it leaves the place
    if send(h, TVM_GETITEMRECT, 1, &raw mut at as isize) == 0 {
        return;
    }
    let mut b = [0u16; 1024];
    let mut it: TVITEMW = unsafe { std::mem::zeroed() };
    (it.mask, it.hItem, it.stateMask) = (TVIF_TEXT | TVIF_STATE | TVIF_CHILDREN, item, TVIS_SELECTED | TVIS_EXPANDED);
    (it.pszText, it.cchTextMax) = (b.as_mut_ptr(), b.len() as i32);
    send(h, TVM_GETITEMW, 0, &raw mut it as isize);
    let back = pal().bg;
    fill(dc, &r, back);
    let ink = if it.state & TVIS_SELECTED != 0 { capsule(dc, h, r, back) } else { pal().text };
    if it.cChildren != 0 {
        let sign = if it.state & TVIS_EXPANDED != 0 { "\u{E70D}" } else { "\u{E76C}" };
        draw::glyph(dc, sign, RECT { left: at.left - px(12), right: at.left + px(4), ..r }, if ink == pal().text { pal().dim } else { ink }, 7);
    }
    label(dc, &from_w(&b), RECT { left: at.left + px(9), right: r.right - px(SIDE + 4), ..r }, ink, DT_LEFT | DT_NOPREFIX | DT_END_ELLIPSIS);
}

/// A title of a list: its text over a thin line.
pub(super) fn title(dc: HDC, r: RECT, s: &str) {
    fill(dc, &r, card());
    fill(dc, &RECT { top: r.bottom - 1, ..r }, mix(card(), pal().text, 0.1));
    label(dc, s, RECT { left: r.left + px(CELL), right: r.right - px(4), ..r }, pal().dim, DT_LEFT | DT_END_ELLIPSIS);
}
