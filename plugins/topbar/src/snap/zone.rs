//! A window put into a part of its screen that was picked in the layouts panel (Win+Z, fly/layouts.rs).
use super::arrow::{app_windows, arr, place_frame, remember, tell_drag, work_areas_of};
use super::*;

/// The window the layouts are for, with the work area and the bounds of its screen: the one in front, else the first
/// under it. Only one that can be sized.
pub(crate) unsafe fn window_to_arrange() -> Option<(HWND, [i32; 4], [i32; 4])> {
    in_pixels(|| {
        let (front, all) = (GetForegroundWindow(), app_windows());
        let w = if all.contains(&front) { front } else { all.into_iter().find(|&w| IsIconic(w) == 0)? };
        if IsIconic(w) != 0 || IsHungAppWindow(w) != 0 || GetWindowLongW(w, GWL_STYLE) as u32 & WS_THICKFRAME == 0 {
            return None;
        }
        work_areas_of(w).map(|(work, monitor, _)| (w, work, monitor))
    })
}

/// Puts `w` at `place`, as Win+arrow does: its size from before comes back when it is pulled off again.
pub(crate) unsafe fn to_zone(w: HWND, place: [i32; 4]) {
    if IsWindow(w) == 0 || IsHungAppWindow(w) != 0 {
        return;
    }
    put(w, place);
    snap_group::refresh();
}

unsafe fn put(w: HWND, place: [i32; 4]) {
    use crate::winkeys::{State, state_of};
    in_pixels(|| {
        let Some((work, ..)) = work_areas_of(w) else { return };
        let dpi = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(w).max(96) as i32;
        let known = BEFORE_SNAP.with_borrow(|v| v.iter().any(|&(x, _)| x == w));
        match state_of(IsZoomed(w) != 0, arr(frame(w)), work, 16 * dpi / 96) {
            State::Maximized => {
                ShowWindow(w, SW_RESTORE);
                if !known { remember(w); }
            }
            State::Normal if !in_a_zone(w) => remember(w),
            _ => {}
        }
        place_frame(w, place);
        PLACED.with_borrow_mut(|v| {
            v.retain(|&(x, _)| IsWindow(x) != 0 && x != w);
            v.push((w, outer(w)));
        });
        tell_drag(w);
    });
}

thread_local! {
    /// Where the picked windows were put: a third is no slot `state_of` knows, and must not become the size to go back to.
    static PLACED: RefCell<Vec<(HWND, [i32; 4])>> = const { RefCell::new(Vec::new()) };
}

/// Its rectangle as it is now: the visible frame DWM tells of can still be the one from before a move.
unsafe fn outer(w: HWND) -> [i32; 4] {
    let mut r: RECT = zeroed();
    GetWindowRect(w, &mut r);
    arr(r)
}

unsafe fn in_a_zone(w: HWND) -> bool {
    PLACED.with_borrow(|v| v.iter().any(|&(x, r)| x == w && r == outer(w)))
}

/// `f` with the real pixels of every screen (see `win_arrow`).
unsafe fn in_pixels<T>(f: impl FnOnce() -> T) -> T {
    let ctx = windows_sys::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(-4isize as _); // PER_MONITOR_AWARE_V2
    let out = f();
    windows_sys::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(ctx);
    out
}

#[test]
fn a_window_goes_to_its_part_and_remembers_the_size_from_before_once() {
    unsafe {
        let class = wide("STATIC");
        let w = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, class.as_ptr(), null(), WS_POPUP | WS_THICKFRAME, -30000, -30000, 500, 400, null_mut(), null_mut(), null_mut(), null());
        let before = || BEFORE_SNAP.with_borrow(|v| v.iter().find(|x| x.0 == w).map(|x| arr(x.1)));
        let first = [-30000, -30000, -29500, -29600];
        put(w, [-29000, -30000, -28700, -29000]);
        let near = outer(w).iter().zip([-29000, -30000, -28700, -29000]).all(|(a, b)| (a - b).abs() <= 20); // the unseen border around it
        assert!(near, "{:?}", outer(w));
        assert_eq!(before(), Some(first));
        put(w, [-28700, -30000, -28400, -29000]);
        assert_eq!(before(), Some(first), "from one third to another: still the size from before");
        SetWindowPos(w, null_mut(), -30000, -30000, 640, 480, SWP_NOZORDER | SWP_NOACTIVATE);
        put(w, [-29000, -30000, -28700, -29000]);
        assert_eq!(before(), Some([-30000, -30000, -29360, -29520]), "moved by hand in between: that is the size now");
        DestroyWindow(w);
    }
}
