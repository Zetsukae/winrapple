//! The title bar of a rounded window: icon, title and the three buttons, which answer as Windows' own (snap layouts,
//! dragging and the system menu keep working).
use super::{Place, Sign, button_rect, change, get, invalidate_frame, paint_button, place};
use crate::style::{mix, ui_face};
use std::ptr::null_mut;
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

/// The buttons the window has, from the left: hit code and rectangle in the window.
fn buttons(style: u32, p: &Place) -> impl Iterator<Item = (u32, RECT)> {
    let all = [(HTMINBUTTON, WS_MINIMIZEBOX), (HTMAXBUTTON, WS_MAXIMIZEBOX), (HTCLOSE, WS_SYSMENU)];
    let has: Vec<u32> = all.into_iter().filter(|b| style & WS_SYSMENU != 0 && style & b.1 != 0).map(|b| b.0).collect();
    let (n, p) = (has.len() as i32, *p);
    has.into_iter().enumerate().map(move |(i, b)| (b, button_rect(n - 1 - i as i32, p.seen.right, p.seen.top, p.caption, p.dpi)))
}

fn style(h: HWND) -> u32 {
    unsafe { GetWindowLongW(h, GWL_STYLE) as u32 }
}

/// Lets the window procedure paint what is not ours between the borders: the menu bar and scroll bars.
pub(super) unsafe fn rest(h: HWND, f: impl FnOnce(WPARAM) -> LRESULT) {
    let p = place(h);
    unsafe {
        let r = &p.seen;
        let region = CreateRectRgn(p.win.left + r.left + 1, p.win.top + p.caption, p.win.left + r.right - 1, p.win.top + r.bottom - 1);
        // never over the page: a program that draws its own top would get Windows' old title bar there
        let (mut at, mut page): (POINT, RECT) = std::mem::zeroed();
        GetClientRect(h, &mut page);
        ClientToScreen(h, &mut at);
        let inside = CreateRectRgn(at.x, at.y, at.x + page.right, at.y + page.bottom);
        if CombineRgn(region, region, inside, RGN_DIFF) > NULLREGION {
            f(region as WPARAM);
        }
        DeleteObject(inside);
        DeleteObject(region);
    }
}

fn icon(h: HWND) -> HICON {
    unsafe {
        for kind in [ICON_SMALL2, ICON_SMALL, ICON_BIG] {
            let mut i = 0usize;
            if SendMessageTimeoutW(h, WM_GETICON, kind as usize, 0, SMTO_ABORTIFHUNG, 50, &mut i) != 0 && i != 0 {
                return i as HICON;
            }
        }
        match GetClassLongPtrW(h, GCLP_HICONSM) {
            0 => GetClassLongPtrW(h, GCLP_HICON) as HICON,
            i => i as HICON,
        }
    }
}

/// Makes painted pixels opaque: GDI leaves them see-through, and Windows then adds its own frame's light to them.
unsafe fn solid(dc: HDC, r: &RECT) {
    let (w, hgt) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || hgt <= 0 {
        return;
    }
    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -hgt, biPlanes: 1, biBitCount: 32, ..info.bmiHeader };
        let mut bits = null_mut();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bmp.is_null() {
            return;
        }
        let mem = CreateCompatibleDC(dc);
        let old = SelectObject(mem, bmp);
        BitBlt(mem, 0, 0, w, hgt, dc, r.left, r.top, SRCCOPY);
        GdiFlush();
        for px in std::slice::from_raw_parts_mut(bits as *mut u32, (w * hgt) as usize) {
            *px |= 0xFF000000;
        }
        BitBlt(dc, r.left, r.top, w, hgt, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old);
        DeleteDC(mem);
        DeleteObject(bmp);
    }
}

pub(super) fn paint(h: HWND) {
    let Some(s) = get(h).filter(|s| s.on) else { return };
    let p = place(h);
    let (seen, px) = (p.seen, |v: i32| v * p.dpi / 96);
    unsafe {
        let dc = GetWindowDC(h);
        if dc.is_null() {
            return;
        }
        let brush = CreateSolidBrush(s.bg);
        // the borders of one pixel beside and under the page; a maximized window has none
        let line = i32::from(IsZoomed(h) == 0);
        for r in [
            RECT { right: seen.left + line, ..seen },
            RECT { left: seen.right - line, ..seen },
            RECT { top: seen.bottom - line, ..seen },
        ] {
            FillRect(dc, &r, brush);
        }
        if !GetMenu(h).is_null() {
            // Windows draws a bright line under a menu bar, in the dark too
            let mut at = POINT { x: 0, y: 0 };
            ClientToScreen(h, &mut at);
            let y = at.y - p.win.top;
            FillRect(dc, &RECT { top: y - 1, bottom: y, ..seen }, brush);
            solid(dc, &RECT { top: p.caption, bottom: y, ..seen });
        }
        if p.caption > 0 {
            let (w, all) = (seen.right, RECT { left: 0, top: seen.top, right: seen.right, bottom: p.caption });
            let mem = CreateCompatibleDC(dc);
            let bmp = CreateCompatibleBitmap(dc, w, p.caption);
            let old = SelectObject(mem, bmp);
            FillRect(mem, &all, brush);
            SetBkMode(mem, TRANSPARENT as i32);
            let ink = if s.active { s.text } else { mix(s.bg, s.text, 0.5) };
            let font = |pt: f32, face: &str| {
                let name: Vec<u16> = face.encode_utf16().chain([0]).collect();
                CreateFontW(-(pt * p.dpi as f32 / 96.0).round() as i32, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, name.as_ptr())
            };
            let write = |f: HFONT, text: &[u16], mut r: RECT, colour: u32, flags: u32| {
                let before = SelectObject(mem, f);
                SetTextColor(mem, colour);
                DrawTextW(mem, text.as_ptr(), text.len() as i32, &mut r, flags | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
                SelectObject(mem, before);
            };
            let names = font(12.0, ui_face());
            let zoomed = IsZoomed(h) != 0;
            let mut end = seen.right;
            for (b, r) in buttons(style(h), &p) {
                end = end.min(r.left);
                let sign = match b {
                    HTMINBUTTON => Sign::Minimize,
                    HTMAXBUTTON if zoomed => Sign::Restore,
                    HTMAXBUTTON => Sign::Maximize,
                    _ => Sign::Close,
                };
                paint_button(mem, &r, sign, s.text, (s.button.0 == b, s.button.1 == b), s.active, p.dpi);
            }
            let mut x = seen.left + px(12);
            let small = icon(h);
            if !small.is_null() && GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_DLGMODALFRAME == 0 {
                DrawIconEx(mem, x, (seen.top + p.caption - px(16)) / 2, small, px(16), px(16), 0, null_mut(), DI_NORMAL);
                x += px(24);
            }
            let mut title = [0u16; 256];
            let n = InternalGetWindowText(h, title.as_mut_ptr(), 256).max(0) as usize;
            let mut stop = end - px(8);
            if super::menu::has(h) {
                let mut size: SIZE = std::mem::zeroed();
                let before = SelectObject(mem, names);
                GetTextExtentPoint32W(mem, title.as_ptr(), n as i32, &mut size);
                SelectObject(mem, before);
                let from = super::menu::paint(h, mem, names, size.cx, RECT { left: x, right: stop, ..all }, ink, p.dpi);
                stop = if from > x { from } else { x };
            }
            write(names, &title[..n], RECT { left: x, right: stop, ..all }, ink, DT_LEFT | DT_END_ELLIPSIS);
            BitBlt(dc, seen.left, seen.top, w - seen.left, p.caption - seen.top, mem, seen.left, seen.top, SRCCOPY);
            SelectObject(mem, old);
            for o in [bmp as HGDIOBJ, names as HGDIOBJ] {
                DeleteObject(o);
            }
            DeleteDC(mem);
            solid(dc, &RECT { left: seen.left, ..all });
        }
        DeleteObject(brush);
        ReleaseDC(h, dc);
    }
}

/// What the point (in the window) of a title bar is.
fn hit(style: u32, p: &Place, x: i32, y: i32) -> u32 {
    let px = |v: i32| v * p.dpi / 96;
    let zoomed = style & WS_MAXIMIZE != 0; // then the top edge belongs to the buttons and pulls nothing
    if let Some((b, _)) = buttons(style, p).find(|(_, r)| x >= r.left && x < r.right && (zoomed || y >= px(4))) {
        return b;
    }
    match () {
        _ if y < px(5) && !zoomed && style & WS_THICKFRAME != 0 => HTTOP,
        _ if x < p.seen.left + px(34) && style & WS_SYSMENU != 0 => HTSYSMENU,
        _ => HTCAPTION,
    }
}

/// The pointer on the title bar; None leaves the message to the window procedure.
pub(super) unsafe fn mouse(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if !matches!(msg, WM_NCHITTEST | WM_NCMOUSEMOVE | WM_NCMOUSELEAVE | WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK | WM_NCLBUTTONUP) {
        return None;
    }
    let p = place(h);
    if p.caption == 0 {
        return None; // the program's own title bar answers itself
    }
    let button = matches!(wp as u32, HTMINBUTTON | HTMAXBUTTON | HTCLOSE);
    let was = get(h)?.button;
    let set = |now: (u32, u32)| {
        if was != now {
            change(h, |s| s.button = now);
            paint(h);
        }
    };
    unsafe {
        match msg {
            WM_NCHITTEST => {
                let (x, y) = (lp as i16 as i32 - p.win.left, (lp >> 16) as i16 as i32 - p.win.top);
                (y >= 0 && y < p.caption && x >= p.seen.left && x < p.seen.right).then(|| hit(style(h), &p, x, y) as LRESULT)
            }
            WM_NCMOUSEMOVE => {
                set((if button { wp as u32 } else { 0 }, was.1));
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 };
                TrackMouseEvent(&mut t);
                button.then_some(0)
            }
            WM_NCMOUSELEAVE => {
                set((0, 0));
                None
            }
            // Windows' own handling would draw its old buttons
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if button => {
                set((wp as u32, wp as u32));
                Some(0)
            }
            WM_NCLBUTTONUP if button => {
                set((wp as u32, 0));
                if was.1 == wp as u32 {
                    let command = match was.1 {
                        HTMINBUTTON => SC_MINIMIZE,
                        HTMAXBUTTON if IsZoomed(h) != 0 => SC_RESTORE,
                        HTMAXBUTTON => SC_MAXIMIZE,
                        _ => SC_CLOSE,
                    };
                    set((0, 0));
                    PostMessageW(h, WM_SYSCOMMAND, command as usize, 0);
                    invalidate_frame(h);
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

    fn at(dpi: i32) -> Place {
        let zero = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        Place { win: zero, seen: RECT { left: 7, top: 0, right: 607, bottom: 400 }, caption: 31 * dpi / 96, dpi }
    }

    #[test]
    fn the_title_bar_answers_as_windows_does() {
        let full = WS_OVERLAPPEDWINDOW;
        let p = at(96);
        let ask = |x, y| hit(full, &p, x, y);
        assert_eq!([ask(600, 15), ask(550, 15), ask(520, 15)], [HTCLOSE, HTMAXBUTTON, HTMINBUTTON]);
        assert_eq!([ask(300, 2), ask(300, 15), ask(15, 15)], [HTTOP, HTCAPTION, HTSYSMENU]);
        // a dialog has only its cross and cannot be resized
        let dialog = WS_POPUP | WS_CAPTION | WS_SYSMENU;
        assert_eq!([hit(dialog, &p, 600, 15), hit(dialog, &p, 550, 15), hit(dialog, &p, 300, 2)], [HTCLOSE, HTCAPTION, HTCAPTION]);
        assert_eq!(buttons(WS_CAPTION, &p).count(), 0);
        assert_eq!(hit(full, &at(192), 540, 30), HTCLOSE);
        assert_eq!([hit(full | WS_MAXIMIZE, &p, 600, 1), hit(full | WS_MAXIMIZE, &p, 300, 2)], [HTCLOSE, HTCAPTION]);
    }
}
