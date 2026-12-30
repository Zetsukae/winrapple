//! Quick Look: Space shows the selected file on a card over its folder, Space or Esc closes it again. The card never takes
//! the focus, so the arrow keys still go through the files, and it follows them. A picture, the text of a text file or
//! the icon with kind, size and date; a video plays (video.rs). shortcut: a PDF shows Windows' thumbnail when there is one.
#![allow(unsafe_op_in_unsafe_fn)]
use crate::{desk_widgets::canvas::{Canvas, MARGIN}, fences::mouse_point, ui::{self, sc}, w};
use std::{cell::{Cell, RefCell}, mem::zeroed, path::PathBuf, ptr::{null, null_mut}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::{Controls::{LVM_GETNEXTITEM, LVNI_FOCUSED, LVNI_SELECTED}, Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent}, WindowsAndMessaging::*}};
use winrust_common::{motion, style};

mod draw;
mod load;
mod video;
pub(crate) use load::picture;
pub(crate) use load::Loaded;
#[cfg(test)]
mod tests;

const FOLLOW: usize = 1; // looks at the selection
const FADE: usize = 2;
const TIME: usize = 3; // of the video
const WM_OPEN: u32 = WM_USER; // a double click on the video
const WM_MOUSELEAVE: u32 = 0x02A3;

struct Shown { got: load::Found, path: PathBuf, card: draw::Card, first: usize }

thread_local! {
    static WND: Cell<isize> = const { Cell::new(0) };
    static ASKED: RefCell<PathBuf> = const { RefCell::new(PathBuf::new()) };
    static SHOWN: RefCell<Option<Shown>> = const { RefCell::new(None) };
    static ALPHA: Cell<u8> = const { Cell::new(0) };
    static HOT: Cell<bool> = const { Cell::new(false) }; // the pointer is on the close button
    static LAST: Cell<u64> = const { Cell::new(0) }; // when the key came last
}

/// The selected file, the one with the focus first. None for what is no file: a heading, an entry of an archive or a phone.
fn picked() -> Option<PathBuf> {
    crate::ST.with_borrow(|st| {
        let next = |how: u32| usize::try_from(crate::put(st.list, LVM_GETNEXTITEM, usize::MAX, how as isize)).ok();
        let r = st.rows.get(next(LVNI_FOCUSED | LVNI_SELECTED).or_else(|| next(LVNI_SELECTED))?)?;
        (!r.hdr && !crate::is_special_row(&r.name)).then(|| crate::exact::row_path(&st.dir, &r.name))
    }).filter(|p| !crate::sh::is_portable(p))
}

/// The key: shows the selected file or closes the card. Holding it down counts once.
pub(crate) unsafe fn toggle(owner: HWND) {
    let now = ui::now();
    if now - LAST.replace(now) < 200 { return; }
    if !close() && let Some(p) = picked() { open(owner, p); }
}

unsafe fn open(owner: HWND, path: PathBuf) {
    let (inst, class) = (GetModuleHandleW(null()), w("WinRappleQuickLook"));
    let wc = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: inst, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: class.as_ptr(), ..zeroed() };
    RegisterClassW(&wc); // the second time it only says that it is there
    // over the desktop's own window it has to be above the programs
    let top = if crate::desk() { WS_EX_TOPMOST } else { 0 };
    let h = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | top, class.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, owner, null_mut(), inst, null());
    if h.is_null() { return; }
    WND.set(h as isize);
    ALPHA.set(if motion::enabled() { 0 } else { 255 });
    ask(h, path);
    SetTimer(h, FOLLOW, 50, None);
}

/// Closes the card; whether there was one.
pub(crate) unsafe fn close() -> bool {
    let h = WND.replace(0) as HWND;
    if h.is_null() { return false; }
    load::forget();
    video::stop();
    KillTimer(h, FOLLOW);
    if motion::enabled() && IsWindowVisible(h) != 0 { SetTimer(h, FADE, 10, None); } else { DestroyWindow(h); }
    true
}

/// The work area of the monitor the folder's window is on.
unsafe fn work(h: HWND) -> RECT {
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..zeroed() };
    GetMonitorInfoW(MonitorFromWindow(GetWindow(h, GW_OWNER), MONITOR_DEFAULTTOPRIMARY), &mut mi);
    mi.rcWork
}

/// The most a card may take of the screen, in px.
unsafe fn room(h: HWND) -> (i32, i32) {
    let a = work(h);
    ((a.right - a.left) * 3 / 4, (a.bottom - a.top) * 4 / 5)
}

unsafe fn ask(h: HWND, path: PathBuf) {
    video::stop(); // the arrow keys went on
    ASKED.set(path.clone());
    let (w, high) = room(h);
    load::ask(h, path, w.max(high), sc(draw::ICON));
}

/// Shows what was loaded, around the middle of the card before it or of the screen.
unsafe fn show(h: HWND, l: load::Loaded) {
    if !load::live(l.seq) { return; }
    let Some(got) = l.found else { close(); return };
    let ((w, high), k) = (room(h), ui::scale());
    let card = draw::measure(&got.body, got.video, ((w as f32 / k) as i32, (high as f32 / k) as i32), k);
    let (mut r, a): (RECT, _) = (zeroed(), work(h));
    GetWindowRect(h, &mut r);
    if SHOWN.with_borrow(|s| s.is_none()) { r = a; }
    let (cw, ch) = (sc(card.size.0 + 2 * MARGIN), sc(card.size.1 + 2 * MARGIN));
    let put = |lo: i32, hi: i32, from: i32, to: i32, len: i32| ((lo + hi - len) / 2).min(to - len).max(from);
    SetWindowPos(h, null_mut(), put(r.left, r.right, a.left, a.right, cw), put(r.top, r.bottom, a.top, a.bottom, ch), 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    SHOWN.set(Some(Shown { got, path: l.path, card, first: 0 }));
    paint(h);
    if IsWindowVisible(h) == 0 {
        ShowWindow(h, SW_SHOWNOACTIVATE);
        SetTimer(h, FADE, 10, None);
    }
    let film = SHOWN.with_borrow(|s| s.as_ref().filter(|s| s.got.video).map(|s| s.path.clone()));
    if let Some((path, r)) = film.zip(picture_rect(h)) {
        video::start(h, &path, r);
        SetTimer(h, TIME, 100, None);
    } else {
        KillTimer(h, TIME);
    }
}

/// Where the picture of a video is on the screen.
unsafe fn picture_rect(h: HWND) -> Option<RECT> {
    let (x, y, w, high) = SHOWN.with_borrow(|s| s.as_ref().filter(|s| s.got.video).map(|s| draw::picture_at(&s.card, true)))?;
    let mut r: RECT = zeroed();
    GetWindowRect(h, &mut r);
    let (left, top) = (r.left + sc(MARGIN + x), r.top + sc(MARGIN + y));
    Some(RECT { left, top, right: left + sc(w), bottom: top + sc(high) })
}

/// The place in the video a point on its line stands for. None: beside it.
fn place_at((x, y): (i32, i32)) -> Option<f32> {
    let (w, h) = SHOWN.with_borrow(|s| s.as_ref().filter(|s| s.got.video).map(|s| s.card.size))?;
    let (from, to) = draw::line_at(w);
    (y >= h - draw::FOOT && x >= from - 8 && x <= to + 8).then(|| ((x - from) as f32 / (to - from) as f32).clamp(0.0, 1.0))
}

unsafe fn seek(h: HWND, at: (i32, i32)) {
    if let Some(f) = place_at(at) { video::seek(f); video::tick(); paint(h); }
}

fn blend() -> BLENDFUNCTION {
    BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: ALPHA.get(), AlphaFormat: AC_SRC_ALPHA as u8 }
}

unsafe fn paint(h: HWND) {
    SHOWN.with_borrow(|s| {
        let Some(s) = s else { return };
        let Some(c) = render(s) else { return };
        let (size, from) = (SIZE { cx: c.s.w, cy: c.s.h }, POINT { x: 0, y: 0 });
        UpdateLayeredWindow(h, null_mut(), null(), &size, c.s.dc, &from, 0, &blend(), ULW_ALPHA);
    });
}

unsafe fn render(s: &Shown) -> Option<Canvas> {
    let texts = match s.path.file_name().map(|n| n.to_string_lossy()) {
        Some(raw) => draw::Texts {
            kind: crate::type_text(&raw, s.got.dir),
            name: crate::shown_name(&raw, false),
            size: if s.got.dir { String::new() } else { crate::size_text(s.got.size) },
            date: crate::date_text(s.got.time),
            time: video::at(),
        },
        None => { // a drive
            let root = s.path.to_string_lossy();
            let (name, kind, room) = ui::drive_info(&root).unwrap_or_else(|| (root.to_string(), "", None));
            let size = room.map_or_else(String::new, |(free, all)| format!("{} / {}", crate::size_text(all - free.min(all)), crate::size_text(all)));
            draw::Texts { name, kind: kind.into(), size, date: String::new(), time: None }
        }
    };
    let c = Canvas::new(s.card.size)?;
    draw::paint(&c, &s.card, &s.got, &texts, s.first, style::style().light(), HOT.get());
    GdiFlush();
    Some(c)
}

/// The file changed under the card, or its window is not in front any more.
unsafe fn follow(h: HWND) {
    let (owner, front) = (GetWindow(h, GW_OWNER), GetForegroundWindow());
    if !front.is_null() && front != owner && front != h || IsIconic(owner) != 0 {
        close();
        return;
    }
    match picked() {
        None => { close(); }
        Some(p) => if ASKED.with_borrow(|a| *a != p) { ask(h, p); }
    }
}

/// Where the pointer is on the card, in its units.
unsafe fn spot(lp: LPARAM) -> (i32, i32) {
    let (p, k) = (mouse_point(lp), ui::scale());
    ((p.x as f32 / k) as i32 - MARGIN, (p.y as f32 / k) as i32 - MARGIN)
}

fn on_close((x, y): (i32, i32)) -> bool {
    SHOWN.with_borrow(|s| s.as_ref().is_some_and(|s| {
        let (cx, cy) = draw::close_at(s.card.size.0);
        (x - cx).pow(2) + (y - cy).pow(2) <= 14 * 14
    }))
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        m if m == crate::wm::QUICK_LOOK.id => { show(h, crate::wm::QUICK_LOOK.take(wp)); 0 }
        WM_TIMER if wp == FOLLOW => { follow(h); 0 }
        WM_TIMER if wp == TIME => { if video::tick() { paint(h); } 0 }
        WM_WINDOWPOSCHANGED => { if let Some(r) = picture_rect(h) { video::place(r); } DefWindowProcW(h, m, wp, lp) }
        WM_TIMER if wp == FADE => {
            let going = WND.get() != h as isize;
            let a = if going { ALPHA.get().saturating_sub(40) } else { ALPHA.get().saturating_add(32) };
            ALPHA.set(a);
            UpdateLayeredWindow(h, null_mut(), null(), null(), null_mut(), null(), 0, &blend(), ULW_ALPHA);
            if going && a == 0 { DestroyWindow(h); } else if a == 255 { KillTimer(h, FADE); }
            0
        }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_NCHITTEST => {
            let mut p = mouse_point(lp);
            ScreenToClient(h, &mut p);
            let at = spot((p.y << 16 | p.x & 0xFFFF) as LPARAM);
            let Some((w, high)) = SHOWN.with_borrow(|s| s.as_ref().map(|s| s.card.size)) else { return HTTRANSPARENT as LRESULT };
            if !(0..w).contains(&at.0) || !(0..high).contains(&at.1) { HTTRANSPARENT as LRESULT } // the shadow
            else if at.1 < draw::HEAD && !on_close(at) { HTCAPTION as LRESULT } // moves the card
            else { HTCLIENT as LRESULT }
        }
        WM_LBUTTONDOWN => { seek(h, spot(lp)); 0 }
        WM_MOUSEMOVE | WM_MOUSELEAVE => {
            if m == WM_MOUSEMOVE && wp & 1 != 0 { seek(h, spot(lp)); } // the button is held
            let hot = m == WM_MOUSEMOVE && on_close(spot(lp));
            if HOT.replace(hot) != hot {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                if hot { TrackMouseEvent(&mut t); }
                paint(h);
            }
            0
        }
        WM_LBUTTONUP => {
            let at = spot(lp);
            if on_close(at) { close(); } else if place_at(at).is_none() { video::toggle(); }
            0
        }
        WM_LBUTTONDBLCLK | WM_OPEN if m == WM_OPEN || !on_close(spot(lp)) && place_at(spot(lp)).is_none() => {
            let at = SHOWN.with_borrow(|s| s.as_ref().map(|s| (s.path.clone(), s.got.dir)));
            let owner = GetWindow(h, GW_OWNER);
            close();
            if let Some((p, dir)) = at { crate::activate(owner, p, dir); }
            0
        }
        WM_MOUSEWHEEL => {
            let moved = SHOWN.with_borrow_mut(|s| s.as_mut().is_some_and(|s| {
                let load::Body::Text(lines) = &s.got.body else { return false };
                let to = s.first as i32 - 3 * i32::from((wp >> 16) as i16) / 120;
                let to = to.clamp(0, lines.len().saturating_sub(s.card.rows) as i32) as usize;
                std::mem::replace(&mut s.first, to) != to
            }));
            if moved { paint(h); }
            0
        }
        WM_NCDESTROY => {
            if WND.get() == h as isize { WND.set(0); } // its folder was closed
            if WND.get() == 0 { SHOWN.set(None); HOT.set(false); video::stop(); }
            DefWindowProcW(h, m, wp, lp)
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
