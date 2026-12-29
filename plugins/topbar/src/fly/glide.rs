//! How a flyout comes and goes: it rises out of the bar while it fades in, and fades away faster than it came.

use super::*;

thread_local! {
    /// The open flyout comes in; false: it is simply there.
    pub(super) static COMES_IN: Cell<bool> = const { Cell::new(false) };
    /// The opacity the closing flyout had when it was closed.
    static GONE_FROM: Cell<f32> = const { Cell::new(1.0) };
}

/// (coming in, going out) in ms, and how far it moves, logical px.
const fn pace(glass: bool) -> (u64, u64, i32) {
    if glass { (200, 130, 10) } else { (220, 150, 14) }
}

/// Glass menus are there at once, as Apple's are, and so is a panel that takes another one's place.
pub(super) fn comes_in(k: Kind, glass: bool, replaces: bool) -> bool {
    winrust_common::motion::enabled() && !(glass && (k == Kind::Menu || replaces))
}

fn opening_opacity(now: u64, ms: u64) -> f32 {
    if !COMES_IN.get() || !winrust_common::motion::enabled() {
        return 1.0; // there at once with Windows' animation effects off
    }
    let t = (now.saturating_sub(T0.get()) as f32 / ms as f32).min(1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Where the coming in is now: the distance from the final place. Glass comes from its bar, also from one at the top.
pub(super) unsafe fn rise(glass: bool) -> i32 {
    let (ms, _, far) = pace(glass);
    let d = ((1.0 - opening_opacity(now_ms(), ms)) * sc(far) as f32) as i32;
    if glass && FIN_TOP.get() { -d } else { d }
}

fn is_glass(hw: HWND) -> bool {
    unsafe { !GetPropW(hw, windows_sys::w!("liquid")).is_null() }
}

/// The closed flyout `h` becomes the ghost that fades away.
pub(super) unsafe fn go(h: HWND) {
    GONE_FROM.set(if is_glass(h) { crate::liquid::opacity(h) } else { 1.0 });
    GHOST.set((h, now_ms(), FIN.get()));
    for t in [1, 2, 6, RECLAIM_TIMER] { KillTimer(h, t); }
    // clicks are for what is under it
    SetWindowLongPtrW(h, GWL_EXSTYLE, GetWindowLongPtrW(h, GWL_EXSTYLE) | WS_EX_TRANSPARENT as isize);
    winrust_common::frames::next(h, 3);
}

unsafe fn show(hw: HWND, glass: bool, opacity: f32, x: i32, y: i32) {
    if glass {
        crate::liquid::veil(hw, opacity, x, y);
    } else {
        SetLayeredWindowAttributes(hw, 0, crate::paint::atmosphere::fade(opacity), LWA_ALPHA);
        SetWindowPos(hw, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

/// One frame of a flyout on its way in or out.
pub(super) unsafe fn step(hw: HWND) {
    let now = now_ms();
    let (g, gt0, gpos) = GHOST.get();
    let glass = is_glass(hw);
    let (ms_in, ms_out, far) = pace(glass);
    let layered = GetWindowLongPtrW(hw, GWL_EXSTYLE) & WS_EX_LAYERED as isize != 0;
    if hw == g {
        let t = (now.saturating_sub(gt0) as f32 / ms_out as f32).min(1.0);
        if t >= 1.0 || !layered || !winrust_common::motion::enabled() {
            return kill_ghost();
        }
        let q = if glass { t } else { t * t };
        let sink = if glass { 0 } else { (q * sc(far - 4) as f32) as i32 };
        if glass {
            // it fades where it is, also when it was still on its way in
            let mut r: RECT = zeroed();
            GetWindowRect(hw, &mut r);
            show(hw, true, GONE_FROM.get() * (1.0 - q), r.left, r.top);
        } else {
            show(hw, false, 1.0 - q, gpos.0, gpos.1 + sink);
        }
        winrust_common::frames::next(hw, 3);
    } else if hw == FH.get() && layered {
        let p = opening_opacity(now, ms_in);
        let (x, y) = FIN.get();
        show(hw, glass, p, x, y + rise(glass));
        if p >= 1.0 {
            if is_open(Kind::Cal) { hover_calendar(hw); }
            KillTimer(hw, 3);
        } else {
            winrust_common::frames::next(hw, 3);
        }
    } else {
        KillTimer(hw, 3);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_menus_and_replacing_panels_are_there_at_once() {
        if winrust_common::motion::enabled() {
            assert!(comes_in(Kind::Start, true, false) && comes_in(Kind::Menu, false, false) && comes_in(Kind::Start, false, true));
        }
        assert!(!comes_in(Kind::Menu, true, false) && !comes_in(Kind::Quick, true, true));
    }

    #[test]
    fn a_glass_window_comes_in_to_its_place_and_fades_away() {
        if !winrust_common::motion::enabled() { return; }
        unsafe {
            init(GetModuleHandleW(null()));
            let cls = wide("topbar_fly");
            let hw = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, cls.as_ptr(), null(), WS_POPUP, 40, 50, 60, 60, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            crate::liquid::adopt(hw);
            let top = || { let mut r: RECT = zeroed(); GetWindowRect(hw, &mut r); r.top };
            FH.set(hw);
            FIN.set((40, 50));
            FIN_TOP.set(false);
            COMES_IN.set(true);
            T0.set(now_ms());
            step(hw);
            assert!(top() > 50 && crate::liquid::opacity(hw) < 0.5);
            T0.set(now_ms() - 60);
            step(hw);
            assert!((0.4..0.9).contains(&crate::liquid::opacity(hw)));
            T0.set(now_ms() - 300);
            step(hw);
            assert_eq!((top(), crate::liquid::opacity(hw)), (50, 1.0));
            FH.set(null_mut());
            go(hw);
            GHOST.set((hw, now_ms() - 70, (40, 50)));
            step(hw);
            assert!((0.2..0.7).contains(&crate::liquid::opacity(hw)) && top() == 50);
            GHOST.set((hw, now_ms() - 200, (40, 50)));
            step(hw);
            assert_eq!((IsWindow(hw), GHOST.get().0.is_null()), (0, true));
            COMES_IN.set(false);
        }
    }
}
