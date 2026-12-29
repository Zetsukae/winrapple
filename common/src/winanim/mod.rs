//! The windows' own animations of the Apple style: `minimize` and `restore` run a window into its dock icon and back (the
//! bar plays them for every program), `zoom` lets one of our own windows grow and shrink when it is maximized. The switch "Animations" in Settings turns them off with all others (`motion::enabled`).
//!
//! Nothing is copied: a click-through window over the screen shows live DWM pictures of the window, cut into strips.
use crate::motion;
use std::{
    ptr::{null, null_mut},
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

mod shape;
pub use shape::{Strip, genie, scaled};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

const DOWN_MS: f32 = 320.0;
const UP_MS: f32 = 260.0;
const ZOOM_MS: f32 = 220.0;

/// The window the pictures are shown in, gone when dropped.
struct Stage {
    h: HWND,
    at: RECT,
    thumbs: Vec<isize>,
    size: SIZE,
}

/// A window over `at` that lets every click through and never becomes the active one. Not shown yet.
unsafe fn layer(at: RECT, more: u32) -> HWND {
    unsafe {
        let class = wide("winrapple_stage");
        let hi = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), hInstance: hi, lpszClassName: class.as_ptr(), ..std::mem::zeroed() });
        let ex = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | more;
        let h = CreateWindowExW(ex, class.as_ptr(), null(), WS_POPUP, at.left, at.top, at.right - at.left, at.bottom - at.top, null_mut(), null_mut(), hi, null());
        let off = 1u32;
        DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED as u32, (&raw const off).cast(), 4);
        h
    }
}

impl Stage {
    /// `below`: a window it stays under (the dock), or null.
    fn new(of: HWND, at: RECT, n: usize, below: HWND) -> Option<Stage> {
        unsafe {
            let h = layer(at, WS_EX_NOREDIRECTIONBITMAP);
            if h.is_null() {
                return None;
            }
            SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
            let mut s = Stage { h, at, thumbs: Vec::with_capacity(n), size: SIZE { cx: 0, cy: 0 } };
            for _ in 0..n {
                let mut id = 0;
                if DwmRegisterThumbnail(h, of, &mut id) != 0 {
                    return None;
                }
                s.thumbs.push(id);
            }
            if DwmQueryThumbnailSourceSize(*s.thumbs.first()?, &mut s.size) != 0 || s.size.cx < 8 || s.size.cy < 8 {
                return None;
            }
            SetWindowPos(h, if below.is_null() { HWND_TOPMOST } else { below }, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            Some(s)
        }
    }

    /// `last`: the last strip first. Windows may draw a frame while they are being moved, so they are moved from the side they
    /// leave: neighbours then overlap for that frame instead of showing a gap.
    fn show(&self, strips: &[Strip], opacity: f32, last: bool) {
        let n = self.thumbs.len();
        for i in (0..n).map(|i| if last { n - 1 - i } else { i }) {
            let id = self.thumbs[i];
            let s = strips.get(i).filter(|s| s.to.right > s.to.left && s.to.bottom > s.to.top);
            let mut p: DWM_THUMBNAIL_PROPERTIES = unsafe { std::mem::zeroed() };
            p.dwFlags = DWM_TNP_VISIBLE;
            if let Some(s) = s {
                p.dwFlags |= DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY;
                p.fVisible = 1;
                p.opacity = (opacity.clamp(0.0, 1.0) * 255.0) as u8;
                p.rcSource = RECT { left: 0, top: s.from.0, right: self.size.cx, bottom: s.from.1 };
                let (x, y) = (self.at.left, self.at.top);
                p.rcDestination = RECT { left: s.to.left - x, top: s.to.top - y, right: s.to.right - x, bottom: s.to.bottom - y };
            }
            unsafe { DwmUpdateThumbnailProperties(id, &p) };
        }
    }

    /// Takes just the room `r`, and is there.
    fn appear(&mut self, r: RECT, first: &[Strip], opacity: f32) {
        self.at = r;
        unsafe { SetWindowPos(self.h, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE) };
        self.show(first, opacity, false);
        unsafe {
            ShowWindow(self.h, SW_SHOWNOACTIVATE);
            DwmFlush();
        }
    }

    /// Calls `frame` with 0..1 once per screen refresh until `ms` are over or `go` says no.
    fn play(&self, ms: f32, go: impl Fn() -> bool, mut frame: impl FnMut(&Stage, f32)) {
        let start = Instant::now();
        loop {
            let t = (start.elapsed().as_secs_f32() * 1000.0 / ms).min(1.0);
            frame(self, t);
            if unsafe { DwmFlush() } != 0 {
                std::thread::sleep(Duration::from_millis(8));
            }
            if t >= 1.0 || !go() {
                return;
            }
        }
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        unsafe {
            for &id in &self.thumbs {
                DwmUnregisterThumbnail(id);
            }
            DestroyWindow(self.h);
        }
    }
}

/// The place of the picture of a window whose rectangle is `r`: the picture lacks the invisible borders, and that of a
/// maximized one hangs over the work area on all sides.
fn seen(r: RECT, size: SIZE) -> RECT {
    let left = r.left + (r.right - r.left - size.cx) / 2;
    let top = r.top - ((size.cy - (r.bottom - r.top)) / 2).max(0);
    RECT { left, top, right: left + size.cx, bottom: top + size.cy }
}

/// Where windows were last seen; Windows does not tell for a snapped one that is minimized.
static SEEN: Mutex<Vec<(usize, RECT)>> = Mutex::new(Vec::new());

/// Notes the place of the window in front. For a timer of the bar.
pub fn look() {
    unsafe {
        let (h, mut r): (HWND, RECT) = (GetForegroundWindow(), std::mem::zeroed());
        if h.is_null() || IsIconic(h) != 0 || GetWindowRect(h, &mut r) == 0 {
            return;
        }
        let mut v = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        match v.iter_mut().find(|x| x.0 == h as usize) {
            Some(x) => x.1 = r,
            None => {
                v.retain(|x| IsWindow(x.0 as HWND) != 0);
                v.push((h as usize, r));
            }
        }
    }
}

/// `r`, or where the window was last seen when only that has the size of its picture.
fn placed(w: HWND, r: RECT, size: SIZE) -> RECT {
    let like = |r: &RECT| (r.right - r.left - size.cx).abs() <= 40 && (r.bottom - r.top - size.cy).abs() <= 40;
    if like(&r) {
        return r;
    }
    SEEN.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|x| x.0 == w as usize).map(|x| x.1).filter(like).unwrap_or(r)
}

fn union(a: RECT, b: RECT) -> RECT {
    RECT { left: a.left.min(b.left), top: a.top.min(b.top), right: a.right.max(b.right), bottom: a.bottom.max(b.bottom) }
}

fn monitor(r: &RECT) -> MONITORINFO {
    unsafe {
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromRect(r, MONITOR_DEFAULTTONEAREST), &mut mi);
        mi
    }
}

/// Whether a window of this rectangle is worth it: not a tiny one, and not one that fills the screen (a game).
fn fits(r: &RECT) -> bool {
    let m = monitor(r).rcMonitor;
    let covers = r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom;
    r.right - r.left > 80 && r.bottom - r.top > 60 && !covers
}

/// Where a minimized window comes back to; None for one that is not animated.
fn home(w: HWND) -> Option<RECT> {
    unsafe {
        let mut p: WINDOWPLACEMENT = std::mem::zeroed();
        p.length = size_of::<WINDOWPLACEMENT>() as u32;
        if IsIconic(w) == 0 || GetWindowPlacement(w, &mut p) == 0 {
            return None;
        }
        let mi = monitor(&p.rcNormalPosition);
        if p.flags & WPF_RESTORETOMAXIMIZED != 0 {
            return Some(mi.rcWork);
        }
        let mut r = p.rcNormalPosition; // counted from the work area
        if GetWindowLongW(w, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW == 0 {
            OffsetRect(&mut r, mi.rcWork.left - mi.rcMonitor.left, mi.rcWork.top - mi.rcMonitor.top);
        }
        Some(r).filter(fits)
    }
}

/// The windows on their way: (window, number, upwards). A new way of the same window ends the one before.
static ROADS: Mutex<Vec<(usize, u32, bool)>> = Mutex::new(Vec::new());
/// "Show desktop" minimizes everything at once: more pictures than these would only stutter.
const MOST: usize = 4;

static COUNT: AtomicU32 = AtomicU32::new(0);

struct Road(usize, u32);

fn roads() -> MutexGuard<'static, Vec<(usize, u32, bool)>> {
    ROADS.lock().unwrap_or_else(|e| e.into_inner())
}

impl Road {
    fn new(w: HWND, up: bool) -> Option<Road> {
        let mut v = roads();
        if v.iter().any(|x| x.0 == w as usize && x.2 == up) {
            return None; // already on it
        }
        v.retain(|x| x.0 != w as usize);
        if v.len() >= MOST {
            return None;
        }
        let n = COUNT.fetch_add(1, Relaxed);
        v.push((w as usize, n, up));
        Some(Road(w as usize, n))
    }

    fn open(&self) -> bool {
        roads().iter().any(|x| (x.0, x.1) == (self.0, self.1))
    }
}

impl Drop for Road {
    fn drop(&mut self) {
        roads().retain(|x| (x.0, x.1) != (self.0, self.1));
    }
}

fn strips(r: &RECT) -> usize {
    ((r.bottom - r.top) / 6).clamp(1, 110) as usize
}

/// `w` was just minimized but is still on the screen (Windows asks the bar for the place of its button): lets its picture run
/// into `icon`, on a thread of its own. False: nothing will be shown.
pub fn minimize(w: HWND, icon: RECT, dock: HWND) -> bool {
    let Some(r) = home(w).filter(|_| motion::enabled()) else { return false };
    let Some(road) = Road::new(w, false) else { return false };
    let (w, dock) = (w as usize, dock as usize);
    let run = move || {
        let w = w as HWND;
        let Some(mut s) = Stage::new(w, r, strips(&r), dock as HWND) else { return };
        let from = seen(placed(w, r, s.size), s.size);
        let (n, rows) = (s.thumbs.len(), s.size.cy);
        s.appear(union(from, icon), &genie(from, icon, 0.0, n, rows), 1.0);
        s.play(DOWN_MS, || road.open(), |s, t| s.show(&genie(from, icon, t, n, rows), ((1.0 - t) * 6.0).min(1.0), icon.top < from.top));
    };
    std::thread::Builder::new().name("minimize".into()).spawn(run).is_ok()
}

/// Brings the picture of the minimized `w` out of `icon`, calls `show` to restore the window itself and leaves when it is
/// there. Takes the time of the animation: not for a thread with windows. False: nothing was shown and `show` not called.
pub fn restore(w: HWND, icon: RECT, dock: HWND, show: impl FnOnce()) -> bool {
    let Some(r) = home(w).filter(|_| motion::enabled()) else { return false };
    let Some(road) = Road::new(w, true) else { return false };
    let Some(mut s) = Stage::new(w, r, strips(&r), dock) else { return false };
    let to = seen(placed(w, r, s.size), s.size);
    let (n, rows) = (s.thumbs.len(), s.size.cy);
    s.appear(union(to, icon), &genie(to, icon, 1.0, n, rows), 0.0);
    s.play(UP_MS, || road.open(), |s, t| s.show(&genie(to, icon, 1.0 - t, n, rows), (t * 6.0).min(1.0), icon.top >= to.top));
    let _still = crate::fg::NoTransitions::new(w); // ours instead of Windows' own
    show();
    // a frame or two: until the window is painted under its picture
    for _ in 0..3 {
        unsafe { DwmFlush() };
    }
    true
}

/// Where the picture of a window goes whose rectangle is `win` and visible part `part`, so that this part fills `area`.
fn filling(win: RECT, part: RECT, area: RECT) -> RECT {
    let x = (area.right - area.left) as f32 / (part.right - part.left).max(1) as f32;
    let y = (area.bottom - area.top) as f32 / (part.bottom - part.top).max(1) as f32;
    let by = |d: i32, k: f32| (d as f32 * k).round() as i32;
    RECT {
        left: area.left - by(part.left - win.left, x),
        top: area.top - by(part.top - win.top, y),
        right: area.right + by(win.right - part.right, x),
        bottom: area.bottom + by(win.bottom - part.bottom, y),
    }
}

/// A still picture of a part of the screen over that part, gone when dropped: nobody sees what happens behind it.
struct Still(HWND);

impl Still {
    fn new(r: RECT) -> Option<Still> {
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        unsafe {
            let hwnd = layer(r, 0);
            if hwnd.is_null() {
                return None;
            }
            let still = Still(hwnd);
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            let bmp = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(dc, bmp);
            let (at, zero, size) = (POINT { x: r.left, y: r.top }, POINT { x: 0, y: 0 }, SIZE { cx: w, cy: h });
            let done = BitBlt(dc, 0, 0, w, h, screen, r.left, r.top, SRCCOPY) != 0 && UpdateLayeredWindow(hwnd, screen, &at, &size, dc, &zero, 0, null(), ULW_OPAQUE) != 0;
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
            ReleaseDC(null_mut(), screen);
            if done {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                DwmFlush();
            }
            done.then_some(still)
        }
    }
}

impl Drop for Still {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.0) };
    }
}

/// Runs `change`, which maximizes (`up`) or restores our own window `h`, and lets it grow or shrink to its new place: the
/// window is always under its picture, it takes the large place last and the small one first.
pub fn zoom(h: HWND, up: bool, change: impl FnOnce()) {
    let mut win: RECT = unsafe { std::mem::zeroed() };
    if !motion::enabled() || unsafe { IsIconic(h) != 0 || IsWindowVisible(h) == 0 || (IsZoomed(h) != 0) == up || GetWindowRect(h, &mut win) == 0 } {
        return change();
    }
    let area = monitor(&win).rcWork;
    let _still = crate::fg::NoTransitions::new(h);
    let change = || unsafe {
        let ice = Still::new(area);
        change();
        RedrawWindow(h, null(), null_mut(), RDW_ALLCHILDREN | RDW_UPDATENOW);
        for _ in 0..2 {
            DwmFlush();
        }
        ice
    };
    let play = || unsafe {
        let mut s = Stage::new(h, area, 1, null_mut())?;
        let (mut win, mut part): (RECT, RECT) = std::mem::zeroed();
        GetWindowRect(h, &mut win);
        DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS as u32, (&raw mut part).cast(), size_of::<RECT>() as u32);
        let (small, large) = (seen(win, s.size), filling(win, part, area));
        let one = |to: RECT| [Strip { from: (0, s.size.cy), to }];
        let first = one(if up { small } else { large });
        s.appear(area, &first, 1.0);
        Some((s, small, large))
    };
    let run = |s: &Stage, small: RECT, large: RECT| {
        s.play(ZOOM_MS, || true, |s, t| {
            let k = motion::ease_out(t);
            s.show(&[Strip { from: (0, s.size.cy), to: scaled(small, large, if up { k } else { 1.0 - k }) }], 1.0, false);
        });
    };
    if up {
        let stage = play();
        if let Some((s, a, b)) = &stage {
            run(s, *a, *b);
        }
        let _ice = change();
        drop(stage);
    } else {
        let ice = change();
        let stage = play();
        drop(ice);
        if let Some((s, a, b)) = &stage {
            run(s, *a, *b);
        }
    }
}

#[cfg(test)]
mod tests;
