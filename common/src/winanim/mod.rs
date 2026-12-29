//! The windows' own animations of the Apple style: `minimize` and `restore` run a window into its dock icon and back (the
//! bar plays them for every program), `zoom` lets one of our own windows grow and shrink when it is maximized. The switch "Animations" in Settings turns them off with all others (`motion::enabled`).
//!
//! Into the dock goes a copy of the window taken at that moment, bent by ourselves (`warp`) on a window of its own (`sheet`);
//! where that cannot be had, and for `zoom`, a live DWM picture in one piece. One piece on purpose: Windows may draw a frame
//! between two changes, and a picture made of parts flickers then.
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

mod road;
mod shape;
mod sheet;
mod slide;
mod warp;
use road::{Kept, Road, keep, kept, roads};
pub use shape::{Bend, genie, scaled};
use sheet::{Sheet, Still, grab};
pub use slide::{Change, slide};
pub use warp::Picture;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

const DOWN_MS: f32 = 320.0;
const UP_MS: f32 = 260.0;
const ZOOM_MS: f32 = 300.0;

/// The window the pictures are shown in, gone when dropped.
struct Stage {
    h: HWND,
    at: RECT,
    thumb: isize,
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
    fn new(of: HWND, at: RECT, below: HWND) -> Option<Stage> {
        unsafe {
            let h = layer(at, WS_EX_NOREDIRECTIONBITMAP);
            if h.is_null() {
                return None;
            }
            SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
            let mut s = Stage { h, at, thumb: 0, size: SIZE { cx: 0, cy: 0 } };
            if DwmRegisterThumbnail(h, of, &mut s.thumb) != 0 {
                return None;
            }
            if DwmQueryThumbnailSourceSize(s.thumb, &mut s.size) != 0 || s.size.cx < 8 || s.size.cy < 8 {
                return None;
            }
            SetWindowPos(h, if below.is_null() { HWND_TOPMOST } else { below }, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            Some(s)
        }
    }

    /// The whole picture at `to` on the screen.
    fn show(&self, to: RECT, opacity: f32) {
        let mut p: DWM_THUMBNAIL_PROPERTIES = unsafe { std::mem::zeroed() };
        p.dwFlags = DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_OPACITY;
        p.fVisible = (to.right > to.left && to.bottom > to.top) as i32;
        p.opacity = (opacity.clamp(0.0, 1.0) * 255.0) as u8;
        let (x, y) = (self.at.left, self.at.top);
        p.rcDestination = RECT { left: to.left - x, top: to.top - y, right: to.right - x, bottom: to.bottom - y };
        unsafe { DwmUpdateThumbnailProperties(self.thumb, &p) };
    }

    /// Takes just the room `r`, and is there.
    fn appear(&mut self, r: RECT, first: RECT, opacity: f32) {
        self.at = r;
        unsafe { SetWindowPos(self.h, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE) };
        self.show(first, opacity);
        unsafe { ShowWindow(self.h, SW_SHOWNOACTIVATE) };
        flush(1);
    }
}

/// Waits for `n` pictures of the screen.
fn flush(n: usize) {
    for _ in 0..n {
        if unsafe { DwmFlush() } != 0 {
            std::thread::sleep(Duration::from_millis(8));
        }
    }
}

/// Waits `ms`, whatever the screen's rate: two pictures of a fast one are too short for a window to be painted.
fn rest(ms: u64) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(ms) {
        flush(1);
    }
}

/// Calls `frame` with 0..1 once per screen refresh until `ms` are over or `go` says no.
fn frames<T>(ms: f32, go: impl Fn() -> bool, mut frame: impl FnMut(f32) -> T) {
    let start = Instant::now();
    loop {
        let t = (start.elapsed().as_secs_f32() * 1000.0 / ms).min(1.0);
        frame(t);
        flush(1);
        if t >= 1.0 || !go() {
            return;
        }
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        unsafe {
            // gone from the screen first: without its picture it would be a black area for a moment
            if IsWindowVisible(self.h) != 0 {
                ShowWindow(self.h, SW_HIDE);
                flush(1);
            }
            if self.thumb != 0 {
                DwmUnregisterThumbnail(self.thumb);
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
    kept().retain(|k| unsafe { IsIconic(k.window as HWND) } != 0);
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

/// `r`, or where the window was last seen when only that has the size of its picture. None: nobody knows.
fn placed(w: HWND, r: RECT, size: SIZE) -> Option<RECT> {
    let like = |r: &RECT| (r.right - r.left - size.cx).abs() <= 40 && (r.bottom - r.top - size.cy).abs() <= 40;
    if like(&r) {
        return Some(r);
    }
    SEEN.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|x| x.0 == w as usize).map(|x| x.1).filter(like)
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

fn same(a: &RECT, b: &RECT) -> bool {
    (a.left, a.top, a.right, a.bottom) == (b.left, b.top, b.right, b.bottom)
}

fn overlap(a: &RECT, b: &RECT) -> RECT {
    RECT { left: a.left.max(b.left), top: a.top.max(b.top), right: a.right.min(b.right), bottom: a.bottom.min(b.bottom) }
}

/// Whether another program's window lies over `r`: what is on the screen there is not all `w`.
unsafe fn covered(w: HWND, r: &RECT) -> bool {
    unsafe {
        let mut h = GetWindow(w, GW_HWNDPREV);
        while !h.is_null() {
            let (mut o, mut hidden): (RECT, u32) = std::mem::zeroed();
            // tool windows are the bar's own parts, tips and the like
            let plain = IsWindowVisible(h) != 0 && IsIconic(h) == 0 && GetWindowLongW(h, GWL_EXSTYLE) as u32 & (WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE) == 0;
            if plain && GetWindowRect(h, &mut o) != 0 {
                DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, (&raw mut hidden).cast(), 4);
                let c = overlap(&o, r);
                if hidden == 0 && c.right - c.left > 24 && c.bottom - c.top > 24 {
                    return true;
                }
            }
            h = GetWindow(h, GW_HWNDPREV);
        }
        false
    }
}

/// The part of the screen with the window's picture and what is on it; None when the screen does not show it (whole).
unsafe fn photo(w: HWND, from: RECT) -> Option<(RECT, Picture)> {
    unsafe {
        let mut p: WINDOWPLACEMENT = std::mem::zeroed();
        p.length = size_of::<WINDOWPLACEMENT>() as u32;
        let large = IsZoomed(w) != 0 || GetWindowPlacement(w, &mut p) != 0 && p.flags & WPF_RESTORETOMAXIMIZED != 0;
        let mi = monitor(&from);
        let at = overlap(&from, if large { &mi.rcWork } else { &mi.rcMonitor });
        // a part on another screen would be cut off
        if !large && (at.right - at.left < from.right - from.left - 16 || at.bottom - at.top < from.bottom - from.top - 16) {
            return None;
        }
        let mut hide = 0;
        GetWindowDisplayAffinity(w, &mut hide);
        if hide != 0 || covered(w, &at) {
            return None;
        }
        let px = grab(at, GetWindowLongW(w, GWL_EXSTYLE) as u32 & WS_EX_LAYERED != 0)?;
        let round = if large { 0.0 } else { crate::style::RADIUS as f32 * windows_sys::Win32::UI::HiDpi::GetDpiForWindow(w).max(96) as f32 / 96.0 };
        Some((at, Picture::new((at.right - at.left) as usize, (at.bottom - at.top) as usize, px, round)))
    }
}

/// `w` was just minimized but is still on the screen (Windows asks the bar for the place of its button): lets its picture run
/// into `icon`, on a thread of its own. Returns when the picture stands over the window, which may go then. False: nothing
/// will be shown.
pub fn minimize(w: HWND, icon: RECT, dock: HWND) -> bool {
    if roads().iter().any(|x| x.0 == w as usize && !x.2) {
        return true; // `send_down` has it
    }
    let Some(r) = home(w).filter(|_| motion::enabled()) else { return false };
    let Some(road) = Road::new(w, false) else { return false };
    let (w, dock) = (w as usize, dock as usize);
    let (ready, wait) = std::sync::mpsc::sync_channel(1);
    let run = move || {
        let (w, dock) = (w as HWND, dock as HWND);
        let Some(mut live) = Stage::new(w, r, dock) else { return };
        // the window goes at once, not in a fade of Windows' own behind the picture
        let _still = crate::fg::NoTransitions::new(w);
        let away = |t: f32| ((1.0 - t) * 6.0).min(1.0);
        let place = placed(w, r, live.size).map(|p| seen(p, live.size));
        if let Some((at, picture)) = place.and_then(|p| unsafe { photo(w, p) })
            && let Some(mut sheet) = Sheet::new(union(at, icon), dock)
        {
            drop(live);
            sheet.draw(&picture, &genie(at, icon, 0.0), 1.0);
            sheet.appear();
            _ = ready.send(true);
            frames(DOWN_MS, || road.open(), |t| sheet.draw(&picture, &genie(at, icon, t), away(t)));
            drop(sheet);
            keep(Kept { window: w as usize, home: r, at, picture });
            return;
        }
        let from = place.unwrap_or(r);
        live.appear(union(from, icon), from, 1.0);
        _ = ready.send(true);
        frames(DOWN_MS, || road.open(), |t| live.show(shrunk(from, icon, t), away(t)));
    };
    std::thread::Builder::new().name("minimize".into()).spawn(run).is_ok() && !matches!(wait.recv_timeout(Duration::from_millis(150)), Err(std::sync::mpsc::RecvTimeoutError::Disconnected))
}

/// For the bar's own buttons: puts the picture of the window `w`, which is still there, over it, asks it to minimize with
/// `go` and lets the picture run into `icon` when it did. Not left to Windows, which does not ask for the button's place each
/// time. False: `go` was not called. Where no picture can be had, `go` alone is called, and `minimize` may still follow.
pub fn send_down(w: HWND, icon: RECT, dock: HWND, go: impl FnOnce() + Send + 'static) -> bool {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    if !motion::enabled() || unsafe { IsIconic(w) != 0 || IsWindowVisible(w) == 0 || GetWindowRect(w, &mut r) == 0 } || (unsafe { IsZoomed(w) } == 0 && !fits(&r)) {
        return false;
    }
    let Some(road) = Road::new(w, false) else { return false };
    let (w, dock) = (w as usize, dock as usize);
    let run = move || {
        let (w, dock) = (w as HWND, dock as HWND);
        // only for the size of the picture, which lacks the invisible borders
        let size = Stage::new(w, r, dock).map(|s| s.size);
        let taken = size.and_then(|s| unsafe { photo(w, seen(r, s)) });
        let Some(((at, picture), mut sheet)) = taken.and_then(|p| Some((Sheet::new(union(p.0, icon), dock)?, p))).map(|(s, p)| (p, s)) else {
            drop(road);
            return go();
        };
        let _still = crate::fg::NoTransitions::new(w);
        sheet.draw(&picture, &genie(at, icon, 0.0), 1.0);
        sheet.appear();
        go();
        // a program may ask something first, or go to the tray instead
        let start = Instant::now();
        while unsafe { IsIconic(w) == 0 && IsWindowVisible(w) != 0 } {
            if start.elapsed() > Duration::from_millis(400) || !road.open() {
                return;
            }
            flush(1);
        }
        frames(DOWN_MS, || road.open(), |t| sheet.draw(&picture, &genie(at, icon, t), ((1.0 - t) * 6.0).min(1.0)));
        drop(sheet);
        if let Some(home) = home(w) {
            keep(Kept { window: w as usize, home, at, picture });
        }
    };
    std::thread::Builder::new().name("minimize".into()).spawn(run).is_ok()
}

/// Whether an animation of any of our programs is on the screen now: a copy of the screen would have it in it.
pub fn playing() -> bool {
    let class = wide("winrapple_stage");
    let mut h = null_mut();
    loop {
        h = unsafe { FindWindowExW(null_mut(), h, class.as_ptr(), null()) };
        if h.is_null() || unsafe { IsWindowVisible(h) } != 0 {
            return !h.is_null();
        }
    }
}

/// The plain way: the whole window gets small.
fn shrunk(w: RECT, icon: RECT, t: f32) -> RECT {
    scaled(w, icon, t * t * (3.0 - 2.0 * t))
}

/// Brings the picture of the minimized `w` out of `icon`, calls `show` to restore the window itself and leaves when it is
/// there. Takes the time of the animation: not for a thread with windows. False: nothing was shown and `show` not called.
pub fn restore(w: HWND, icon: RECT, dock: HWND, show: impl FnOnce()) -> bool {
    let Some(r) = home(w).filter(|_| motion::enabled()) else { return false };
    let Some(road) = Road::new(w, true) else { return false };
    let old = {
        let mut v = kept();
        v.iter().position(|k| k.window == w as usize && same(&k.home, &r)).map(|i| v.remove(i))
    };
    if let Some(k) = old
        && let Some(mut sheet) = Sheet::new(union(k.at, icon), dock)
    {
        sheet.draw(&k.picture, &genie(k.at, icon, 1.0), 0.0);
        sheet.appear();
        frames(UP_MS, || road.open(), |t| sheet.draw(&k.picture, &genie(k.at, icon, 1.0 - t), (t * 6.0).min(1.0)));
        let _still = crate::fg::NoTransitions::new(w); // ours instead of Windows' own
        show();
        sheet.leave();
        return true;
    }
    let Some(mut s) = Stage::new(w, r, dock) else { return false };
    let to = seen(placed(w, r, s.size).unwrap_or(r), s.size);
    s.appear(union(to, icon), icon, 0.0);
    frames(UP_MS, || road.open(), |t| s.show(shrunk(to, icon, 1.0 - t), (t * 6.0).min(1.0)));
    let _still = crate::fg::NoTransitions::new(w);
    show();
    rest(50);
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

/// Runs `change`, which maximizes (`up`) or restores our own window `h`, and lets it grow or shrink to its new place. The
/// change comes first, behind a still picture of the screen: what moves is the window as it will be, which ends exactly on
/// itself, and the old look fades into it on the way.
pub fn zoom(h: HWND, up: bool, change: impl FnOnce()) {
    let bounds = || unsafe {
        let (mut win, mut part): (RECT, RECT) = std::mem::zeroed();
        GetWindowRect(h, &mut win);
        DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS as u32, (&raw mut part).cast(), size_of::<RECT>() as u32);
        (win, part)
    };
    if !motion::enabled() || unsafe { IsIconic(h) != 0 || IsWindowVisible(h) == 0 || (IsZoomed(h) != 0) == up } {
        return change();
    }
    let (win, before) = bounds();
    let area = monitor(&win).rcWork;
    let _still = crate::fg::NoTransitions::new(h);
    // without the still picture the change is seen for a moment, but the way is still shown
    let ice = Still::new(area);
    change();
    unsafe { RedrawWindow(h, null(), null_mut(), RDW_ALLCHILDREN | RDW_UPDATENOW) };
    rest(16);
    // growing it comes over the old look; shrinking, the old look goes from above it
    let over = ice.as_ref().filter(|_| !up).map_or(null_mut(), |i| i.window());
    let Some(mut s) = Stage::new(h, area, over) else { return };
    let (win, after) = bounds();
    let (from, to) = (filling(win, after, overlap(&before, &area)), seen(win, s.size));
    s.appear(area, from, if up && ice.is_some() { 0.0 } else { 1.0 });
    frames(ZOOM_MS, || true, |t| {
        let (moved, old) = zoomed(t);
        s.show(scaled(from, to, moved), if up { 1.0 - old } else { 1.0 });
        if let Some(i) = ice.as_ref().filter(|_| !up) {
            i.fade(old);
        }
    });
    drop(ice);
    flush(1);
}

/// How far the window has moved at `t`, and how much of its old look is left: that is gone before the way really starts, or
/// it would hide it.
fn zoomed(t: f32) -> (f32, f32) {
    (t * t * (3.0 - 2.0 * t), (1.0 - t * 5.0).max(0.0))
}

#[cfg(test)]
mod tests;
