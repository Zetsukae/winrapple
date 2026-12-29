//! topbar: virtual desktops of our own, for the Apple look without Explorer (Windows' belong to its taskbar). A desktop
//! is the set of windows on it: those of the others are hidden. What is hidden carries its desktop as a window property,
//! so nothing is kept anywhere else: it lives as long as the window, and after a crash whoever starts next (the bar, or
//! `topbar --restore`) finds every such window and shows it again. A window that takes no property (a program above our
//! rights) or does not answer is not hidden at all. Only windows of the Alt+Tab list and what belongs to them are touched:
//! never the desktop, a live wallpaper or a widget.
use super::*;
use std::collections::HashSet;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetPropW, RemovePropW, SWP_ASYNCWINDOWPOS, SWP_HIDEWINDOW, SetPropW};

const MARK: &str = "winrapple.desktop"; // the desktop a window waits on, counted from 1
const SETTLE_MS: u64 = 1500; // programs hide and show their windows themselves, a little after they are told
const MOST: usize = 16;

/// More than one desktop: Win + the wheel is ours (read by the mouse hook).
pub(crate) static SEVERAL: AtomicBool = AtomicBool::new(false);

thread_local! {
    static AT: Cell<(usize, usize)> = const { Cell::new((0, 1)) }; // the desktop shown, how many there are
    static MOVED: Cell<u64> = const { Cell::new(0) }; // when windows were last hidden or shown
    static COMING: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) }; // told to show, maybe not there yet
}

/// Ours, not Windows': also for as long as more than one is left after Explorer came back.
pub(crate) fn ours() -> bool {
    mac() && (AT.get().1 > 1 || unsafe { find_other("Shell_TrayWnd").is_null() })
}

pub(crate) fn at() -> (usize, usize) { AT.get() }

fn set_at(at: (usize, usize)) {
    AT.set(at);
    SEVERAL.store(at.1 > 1, Relaxed);
}

fn settling() -> bool { unsafe { now_ms() }.saturating_sub(MOVED.get()) < SETTLE_MS }

unsafe fn mark(w: HWND) -> Option<usize> { (GetPropW(w, wide(MARK).as_ptr()) as usize).checked_sub(1) }

unsafe fn set_mark(w: HWND, desk: usize) -> bool { SetPropW(w, wide(MARK).as_ptr(), (desk + 1) as HANDLE) != 0 }

/// Every top-level window, front to back.
unsafe fn windows() -> Vec<HWND> {
    unsafe extern "system" fn every(h: HWND, lp: LPARAM) -> i32 {
        (*(lp as *mut Vec<HWND>)).push(h);
        1
    }
    let mut v = Vec::new();
    EnumWindows(Some(every), &mut v as *mut _ as LPARAM);
    v
}

/// The window that `w` belongs to in the end. (GA_ROOTOWNER knows no owner of a window that is not WS_POPUP.)
unsafe fn root(mut w: HWND) -> HWND {
    for _ in 0..16 {
        let owner = GetWindow(w, GW_OWNER);
        if owner.is_null() { break; }
        w = owner;
    }
    w
}

unsafe fn place(w: HWND, how: u32) -> bool {
    SetWindowPos(w, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS | how) != 0
}

unsafe fn show(w: HWND) {
    RemovePropW(w, wide(MARK).as_ptr());
    place(w, SWP_SHOWWINDOW | SWP_NOACTIVATE);
}

unsafe fn hide(w: HWND, desk: usize) {
    if IsHungAppWindow(w) == 0 && set_mark(w, desk) && !place(w, SWP_HIDEWINDOW) {
        RemovePropW(w, wide(MARK).as_ptr());
    }
}

/// The hidden windows and their desktops. One that its program showed in the meantime is on this desktop now.
unsafe fn away(all: &[HWND]) -> Vec<(HWND, usize)> {
    all.iter().filter_map(|&w| Some((w, mark(w)?))).filter(|&(w, _)| {
        let back = IsWindowVisible(w) != 0 && !settling();
        if back { show(w); } // `show` also outruns a hide its program only gets to now
        !back
    }).collect()
}

/// The windows of this desktop: those Alt+Tab lists, with the dialogs and palettes that belong to them.
unsafe fn here(all: &[HWND]) -> Vec<HWND> {
    let coming: Vec<HWND> = if settling() { COMING.with_borrow(|c| c.clone()) } else { Vec::new() };
    let there = |w: HWND| mark(w).is_none() && (IsWindowVisible(w) != 0 || coming.contains(&w));
    let roots: HashSet<usize> = all.iter().filter(|&&w| there(w) && (coming.contains(&w) || apps::listed(w)))
        .map(|&w| root(w) as usize).collect();
    all.iter().copied().filter(|&w| there(w) && roots.contains(&(root(w) as usize))).collect()
}

unsafe fn moved(at: (usize, usize), coming: Vec<HWND>) {
    set_at(at);
    MOVED.set(now_ms());
    COMING.set(coming);
}

/// The screens slide to the desktop with this number, the next or one before, while these windows go and come; false when
/// nothing moves.
unsafe fn slide(to: usize, next: bool, closes: bool, leave: &[HWND], come: &[HWND]) -> bool {
    if cfg!(test) { return false; } // the tests' windows live where nothing can be copied
    ShowWindow(TIPWND.get(), SW_HIDE); // the name of the last one stays out of the picture
    let ids = |v: &[HWND]| v.iter().map(|&w| w as usize).collect();
    let bars = second::bars();
    let mut screens = vec![(second::rect(barmon::rect()), BAR.load(Relaxed) as usize)];
    screens.extend(second::others().into_iter().map(|m| (second::rect(m), bars.iter().find(|b| b.1 == m).map_or(0, |b| b.0 as usize))));
    winrust_common::winanim::slide(screens, winrust_common::winanim::Change { next, closes, leave: ids(leave), come: ids(come) }, |r| liquid::screen(r),
        move || popups::say_desktop(run::default_desktop_name(to)))
}

/// Shows desktop `to`.
pub(crate) unsafe fn go(to: usize) {
    let (cur, n) = AT.get();
    if to == cur || to >= n { return; }
    if IsWindowVisible(SWWND.get()) != 0 {
        SWITCHING.store(false, Relaxed);
        alt_done(true);
    }
    let all = windows();
    let leave = here(&all);
    let come: Vec<HWND> = away(&all).into_iter().filter(|&(_, d)| d == to).map(|(w, _)| w).collect();
    let slides = slide(to, to > cur, false, &leave, &come);
    moved((to, n), come.clone());
    // the desktop in front first: else Windows hands the focus to one window after another while they are hidden
    let desk = FindWindowW(wide("Progman").as_ptr(), null());
    if !desk.is_null() { SetForegroundWindow(desk); }
    come.iter().for_each(|&w| show(w));
    leave.iter().for_each(|&w| hide(w, cur));
    if let Some(&w) = come.iter().find(|&&w| IsIconic(w) == 0 && root(w) == w) { focus_when_there(w); }
    if !slides { popups::say_desktop(run::default_desktop_name(to)); }
}

/// Its program shows the window in its own time: only then can it take the focus.
unsafe fn focus_when_there(w: HWND) {
    let (w, bar) = (w as usize, BAR.load(Relaxed) as usize);
    crate::shared::spawn(move || unsafe {
        for _ in 0..40 {
            if IsWindowVisible(w as HWND) != 0 {
                PostMessageW(bar as HWND, FOCUS_WIN, w, 0);
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
    });
}

/// A new desktop after the last one; its number.
pub(crate) fn add() -> usize {
    let (cur, n) = AT.get();
    if n >= MOST { return n - 1; }
    set_at((cur, n + 1));
    n
}

/// The number of desktop `d` once `gone` is closed: its own windows go to the one before it, the first one's to the next.
fn after_close(gone: usize, d: usize) -> usize { if d > gone || d == gone && gone > 0 { d - 1 } else { d } }

/// Closes a desktop, never the last one. No window is closed: they move next door.
pub(crate) unsafe fn close(gone: usize) {
    let (cur, n) = AT.get();
    if n < 2 || gone >= n { return; }
    let (seen, cur) = (gone == cur, after_close(gone, cur));
    let mut come = Vec::new();
    for (w, d) in away(&windows()) {
        let d = after_close(gone, d);
        if d == cur { come.push(w); } else { set_mark(w, d); }
    }
    if settling() { COMING.with_borrow(|c| come.extend(c)); }
    if seen { slide(cur, gone == 0, true, &[], &come); }
    moved((cur, n - 1), come.clone());
    come.iter().for_each(|&w| if mark(w).is_some() { show(w) });
}

/// Puts a window of this desktop, with its dialogs, on another one.
pub(crate) unsafe fn send(w: HWND, to: usize) {
    let (cur, n) = AT.get();
    if to == cur || to >= n { return; }
    let whole = root(w);
    MOVED.set(now_ms());
    for h in windows() {
        if IsWindowVisible(h) != 0 && root(h) == whole { hide(h, to); }
    }
}

/// A program brought up a window of its own that waits elsewhere (a link, a notification): go there.
pub(crate) unsafe fn foreground(w: HWND) {
    if AT.get().1 > 1 && !settling() && IsWindowVisible(w) == 0 { visit(w); }
}

/// Goes to the desktop window `w` waits on; false when it waits on none.
pub(crate) unsafe fn visit(w: HWND) -> bool {
    let Some(d) = mark(w) else { return false };
    go(d);
    true
}

/// Brings every hidden window back: when the bar closes, and at its start for one that never got to it.
pub(crate) unsafe fn release() {
    windows().into_iter().filter(|&w| mark(w).is_some()).for_each(|w| show(w));
    set_at((0, 1));
}

#[cfg(test)]
#[path = "spaces_tests.rs"]
mod tests;
