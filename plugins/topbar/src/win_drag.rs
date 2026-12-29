//! Win + the left button takes hold of a window anywhere, not just by its title, and moves it.
//!
//! The `WH_MOUSE_LL` hook lives on a thread of its own and only while Win is down or a window is held: the rest of the time
//! the mouse does not pass through here at all. The press and its release are taken away, so the program under the pointer
//! sees no click. The window is moved outside of the hook, always to the newest place of the pointer.
use super::*;
use std::sync::atomic::AtomicU32;
use windows_sys::Win32::{
    System::Threading::{GetCurrentProcessId, GetCurrentThread, GetCurrentThreadId, SetThreadPriority},
    UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
};

const WIN: u32 = WM_APP + 1; // wParam: whether Win went down
const STEP: u32 = WM_APP + 2; // the pointer moved
const DROP: u32 = WM_APP + 3; // the button came up
const SWEEP_MS: u32 = 1000;

static THREAD: AtomicU32 = AtomicU32::new(0);

/// A window held at a share of its width and height: the pointer stays there when the window changes size on its way.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Hold {
    window: isize,
    share: (f64, f64),
    from: (i32, i32),
    moving: bool,
    size: Option<(i32, i32)>, // to go back to: the window was snapped
}

thread_local! {
    static HOOK: Cell<HHOOK> = const { Cell::new(null_mut()) };
    static HELD: Cell<Option<Hold>> = const { Cell::new(None) };
    static TAKEN: Cell<bool> = const { Cell::new(false) }; // a press was taken away: so must be its release
    static AT: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
    static WAITING: Cell<bool> = const { Cell::new(false) }; // a STEP is on its way
}

/// Whether a window is one to move: a program's own, with a frame.
fn movable(ours: bool, class: &str, style: u32, fullscreen: bool) -> bool {
    let shell = matches!(class, "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd");
    !ours && !shell && !fullscreen && style & WS_MINIMIZE == 0 && (style & WS_CAPTION == WS_CAPTION || style & WS_THICKFRAME != 0)
}

fn share(p: (i32, i32), r: &RECT) -> (f64, f64) {
    let of = |v: i32, a: i32, b: i32| f64::from(v - a) / f64::from((b - a).max(1));
    (of(p.0, r.left, r.right), of(p.1, r.top, r.bottom))
}

/// The corner of a window of this size held there.
fn corner(p: (i32, i32), share: (f64, f64), size: (i32, i32)) -> (i32, i32) {
    let at = |p: i32, share: f64, size: i32| p - (share * f64::from(size)).round() as i32;
    (at(p.0, share.0, size.0), at(p.1, share.1, size.1))
}

/// A hand is never quite still: the first few pixels move nothing.
fn started(from: (i32, i32), p: (i32, i32), slack: i32) -> bool {
    (p.0 - from.0).abs() > slack || (p.1 - from.1).abs() > slack
}

unsafe fn rect(w: HWND) -> RECT {
    let mut r: RECT = zeroed();
    GetWindowRect(w, &mut r);
    r
}

/// The window under the pointer, if it is one to move.
unsafe fn window_at(p: POINT) -> Option<HWND> {
    let w = GetAncestor(WindowFromPoint(p), GA_ROOT);
    if w.is_null() {
        return None;
    }
    let (mut pid, mut class) = (0, [0u16; 64]);
    GetWindowThreadProcessId(w, &mut pid);
    let n = GetClassNameW(w, class.as_mut_ptr(), 64).max(0) as usize;
    let style = GetWindowLongW(w, GWL_STYLE) as u32;
    movable(pid == GetCurrentProcessId(), &String::from_utf16_lossy(&class[..n]), style, fullscreen::covers_own_monitor(w)).then_some(w)
}

/// Win and no other modifier.
unsafe fn win_alone_down() -> bool {
    let down = |v: u16| GetAsyncKeyState(v as i32) < 0;
    (down(VK_LWIN) || down(VK_RWIN)) && !down(VK_CONTROL) && !down(VK_MENU) && !down(VK_SHIFT)
}

fn tell(msg: u32) {
    unsafe { PostThreadMessageW(GetCurrentThreadId(), msg, 0, 0) };
}

unsafe extern "system" fn hook(n: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if n >= 0 {
        let p = (*(l as *const MSLLHOOKSTRUCT)).pt;
        match w as u32 {
            WM_LBUTTONDOWN => {
                HELD.set(None); // a release that got lost
                TAKEN.set(false);
                if let Some(h) = win_alone_down().then(|| window_at(p)).flatten() {
                    HELD.set(Some(Hold { window: h as isize, share: share((p.x, p.y), &rect(h)), from: (p.x, p.y), moving: false, size: None }));
                    TAKEN.set(true);
                    run::win_used(); // letting Win go opens no Start
                    return 1;
                }
            }
            WM_MOUSEMOVE if HELD.get().is_some() => {
                AT.set((p.x, p.y));
                if !WAITING.replace(true) {
                    tell(STEP);
                }
            }
            WM_LBUTTONUP if TAKEN.replace(false) => {
                AT.set((p.x, p.y));
                tell(DROP);
                return 1;
            }
            _ => {}
        }
    }
    CallNextHookEx(null_mut(), n, w, l)
}

/// Brings the window to the pointer.
unsafe fn step() {
    let Some(mut hold) = HELD.get() else { return };
    let (h, p) = (hold.window as HWND, AT.get());
    if IsWindow(h) == 0 {
        return HELD.set(None);
    }
    if !hold.moving {
        if !started(hold.from, p, GetSystemMetrics(SM_CXDRAG)) {
            return;
        }
        hold.moving = true;
        if IsZoomed(h) != 0 {
            ShowWindowAsync(h, SW_RESTORE);
        } else if IsWindowArranged(h) != 0 {
            let mut place: WINDOWPLACEMENT = zeroed();
            place.length = size_of::<WINDOWPLACEMENT>() as u32;
            if GetWindowPlacement(h, &mut place) != 0 {
                let r = place.rcNormalPosition;
                hold.size = Some((r.right - r.left, r.bottom - r.top));
            }
        }
        HELD.set(Some(hold));
        let to = hold.window;
        if !cfg!(test) {
            shared::spawn(move || winrust_common::fg::force(to as HWND)); // in front, as when it is held by its title
        }
    }
    if IsZoomed(h) != 0 {
        return; // still on its way back to its size
    }
    let r = rect(h);
    let size = hold.size.unwrap_or((r.right - r.left, r.bottom - r.top));
    let (x, y) = corner(p, hold.share, size);
    let keep = if hold.size.is_some() { 0 } else { SWP_NOSIZE };
    // never waits for the program, which may be busy
    SetWindowPos(h, null_mut(), x, y, size.0, size.1, keep | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS);
}

unsafe fn watch(on: bool) {
    let old = HOOK.get();
    if on && old.is_null() {
        HOOK.set(SetWindowsHookExW(WH_MOUSE_LL, Some(hook), GetModuleHandleW(null()), 0));
    } else if !on && !old.is_null() && HELD.get().is_none() && !TAKEN.get() {
        UnhookWindowsHookEx(old);
        HOOK.set(null_mut());
    }
}

unsafe fn main_loop() {
    SetThreadPriority(GetCurrentThread(), 15); // THREAD_PRIORITY_TIME_CRITICAL: the pointer waits for this thread
    SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let mut m: MSG = zeroed();
    PeekMessageW(&mut m, null_mut(), 0, 0, PM_NOREMOVE); // makes the queue
    THREAD.store(GetCurrentThreadId(), Relaxed);
    let win = || GetAsyncKeyState(VK_LWIN as i32) < 0 || GetAsyncKeyState(VK_RWIN as i32) < 0;
    let mut timer = 0;
    while winrust_common::msg::next(&mut m) {
        match m.message {
            WIN => watch(m.wParam != 0),
            STEP => {
                WAITING.set(false);
                step();
            }
            DROP => {
                step();
                HELD.set(None);
                watch(win());
            }
            // Win+L and the like swallow the release of Win
            WM_TIMER => watch(win()),
            _ => {}
        }
        if HOOK.get().is_null() != (timer == 0) {
            if timer == 0 {
                timer = SetTimer(null_mut(), 0, SWEEP_MS, None);
            } else {
                KillTimer(null_mut(), timer);
                timer = 0;
            }
        }
    }
}

pub(crate) fn start() {
    let _ = thread::Builder::new().name("win-drag".into()).spawn(|| unsafe { main_loop() });
}

/// A Win key went down or up. Called by the keyboard hook: only leaves a note.
pub(crate) fn win_key(down: bool) {
    let t = THREAD.load(Relaxed);
    if t != 0 {
        unsafe { PostThreadMessageW(t, WIN, down as usize, 0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_programs_framed_window_moves() {
        let full = WS_OVERLAPPEDWINDOW;
        assert!(movable(false, "Notepad", full, false));
        assert!(movable(false, "Borderless", WS_POPUP | WS_THICKFRAME, false));
        assert!(!movable(true, "Bar", full, false) && !movable(false, "Game", full, true));
        assert!(!movable(false, "Progman", full, false) && !movable(false, "Shell_TrayWnd", full, false));
        assert!(!movable(false, "Menu", WS_POPUP | WS_BORDER, false) && !movable(false, "Gone", full | WS_MINIMIZE, false));
    }

    #[test]
    fn the_pointer_keeps_its_place_in_the_window() {
        let r = RECT { left: 100, top: 50, right: 903, bottom: 651 };
        for p in [(100, 50), (333, 217), (902, 650)] {
            let s = share(p, &r);
            assert_eq!(corner(p, s, (803, 601)), (100, 50)); // not a pixel off when nothing moved
            assert_eq!(corner((p.0 + 40, p.1 - 7), s, (803, 601)), (140, 43));
        }
        // a maximized window becomes small under the pointer
        let s = share((960, 540), &RECT { left: 0, top: 0, right: 1920, bottom: 1080 });
        assert_eq!(corner((960, 540), s, (800, 600)), (560, 240));
    }

    #[test]
    fn a_trembling_hand_moves_nothing() {
        assert!(!started((10, 10), (13, 8), 4) && started((10, 10), (15, 10), 4) && started((10, 10), (10, 4), 4));
    }

    unsafe fn mouse(msg: u32, p: (i32, i32)) -> LRESULT {
        let mut m: MSLLHOOKSTRUCT = zeroed();
        m.pt = POINT { x: p.0, y: p.1 };
        hook(0, msg as WPARAM, &m as *const _ as LPARAM)
    }

    /// Does what the hook asked for, as `main_loop` would, and lets the window follow.
    unsafe fn pump() {
        for _ in 0..20 {
            let mut m: MSG = zeroed();
            while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
                match m.message {
                    STEP if m.hwnd.is_null() => {
                        WAITING.set(false);
                        step();
                    }
                    DROP if m.hwnd.is_null() => {
                        step();
                        HELD.set(None);
                    }
                    _ => {
                        DispatchMessageW(&m);
                    }
                }
            }
            thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    unsafe fn held(style: u32, grab: (i32, i32)) -> HWND {
        let w = CreateWindowExW(0, wide("STATIC").as_ptr(), null(), style, 100, 100, 600, 400, null_mut(), null_mut(), null_mut(), null());
        HELD.set(Some(Hold { window: w as isize, share: share(grab, &rect(w)), from: grab, moving: false, size: None }));
        TAKEN.set(true);
        w
    }

    #[test]
    fn a_held_window_follows_the_pointer_until_the_button_is_let_go() {
        unsafe {
            let w = held(WS_OVERLAPPEDWINDOW, (300, 250));
            let corner = || (rect(w).left, rect(w).top);
            assert_eq!(mouse(WM_MOUSEMOVE, (301, 250)), 0); // the pointer itself is never held up
            pump();
            assert_eq!(corner(), (100, 100));
            for i in 1..=30 {
                mouse(WM_MOUSEMOVE, (300 + i * 5, 250 + i * 2));
            }
            pump();
            assert_eq!(corner(), (250, 160));
            assert_eq!(mouse(WM_LBUTTONUP, (440, 300)), 1); // its press never arrived either
            pump();
            assert_eq!((corner(), rect(w).right - rect(w).left), ((240, 150), 600));
            mouse(WM_MOUSEMOVE, (700, 700));
            assert_eq!(mouse(WM_LBUTTONUP, (700, 700)), 0);
            pump();
            assert_eq!(corner(), (240, 150));
            DestroyWindow(w);
        }
    }

    #[test]
    #[ignore = "shows a maximized window; run it on a desktop of its own"]
    fn a_maximized_window_gets_small_under_the_pointer() {
        unsafe {
            let w = held(WS_OVERLAPPEDWINDOW | WS_VISIBLE, (300, 250));
            ShowWindow(w, SW_MAXIMIZE);
            let big = rect(w);
            let grab = ((big.left + big.right) / 2, (big.top + big.bottom) / 2);
            HELD.set(Some(Hold { window: w as isize, share: share(grab, &big), from: grab, moving: false, size: None }));
            mouse(WM_MOUSEMOVE, (grab.0 + 20, grab.1));
            pump();
            mouse(WM_LBUTTONUP, (grab.0 + 50, grab.1 + 30));
            pump();
            let r = rect(w);
            assert_eq!((IsZoomed(w), r.right - r.left, r.bottom - r.top), (0, 600, 400));
            assert!(((r.left + r.right) / 2 - grab.0 - 50).abs() <= 1 && ((r.top + r.bottom) / 2 - grab.1 - 30).abs() <= 1);
            DestroyWindow(w);
        }
    }
}
