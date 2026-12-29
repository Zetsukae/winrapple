//! topbar: macOS dock periodic tick and bounce animations.

use super::*;

thread_local! {
    static BOUNCE: RefCell<HashMap<isize, (u64, bool)>> = RefCell::new(HashMap::new()); // button key -> (since, attention)
    static UNDER: Cell<Under> = const { Cell::new(Under { front: false, seen: 0, again: 0 }) };
}

/// Releases Oxid-only GDI+ icon caches, bounce/seen maps, and hot-corner window when switching away from Oxid.
pub(crate) unsafe fn release_unused() {
    forget_icons();
    forget_tray_icons();
    corner::corner_destroy();
    BOUNCE.with_borrow_mut(|m| { m.clear(); m.shrink_to_fit(); });
    SEEN.with_borrow_mut(|m| { m.clear(); m.shrink_to_fit(); });
    UNDER.set(Under::default());
}

/// What the glass of a dock looked at last.
#[derive(Clone, Copy, Default)]
pub(crate) struct Under {
    /// The window in front lies under the dock.
    pub(crate) front: bool,
    /// All the windows under it, where and in which order, as one number.
    seen: u64,
    /// How often it looks once more: a window that just came, went or moved may still be on its way.
    again: u8,
}

impl Under {
    /// A second later there is `front` and `seen` under the dock: whether the glass looks again.
    fn step(&mut self, front: bool, seen: u64) -> bool {
        let new = self.seen != seen || self.front != front;
        let look = new || self.again > 0;
        *self = Under { front, seen, again: if new { 2 } else { self.again.saturating_sub(1) } };
        look
    }

    pub(crate) unsafe fn look(&mut self, dock: HWND) -> bool {
        self.step(under(GetForegroundWindow(), dock), beneath(dock))
    }
}

/// The windows of other programs that reach under the dock `hwnd`, front to back.
unsafe fn beneath(hwnd: HWND) -> u64 {
    use std::hash::{Hash, Hasher};
    struct Find { bar: RECT, ours: u32, sum: std::collections::hash_map::DefaultHasher }
    unsafe extern "system" fn each(w: HWND, lp: LPARAM) -> i32 {
        let f = &mut *(lp as *mut Find);
        let (mut r, mut both, mut pid, mut cloaked): (RECT, RECT, u32, u32) = (zeroed(), zeroed(), 0, 0);
        if IsWindowVisible(w) == 0 || IsIconic(w) != 0 || GetWindowRect(w, &mut r) == 0 || IntersectRect(&mut both, &r, &f.bar) == 0 {
            return 1;
        }
        GetWindowThreadProcessId(w, &mut pid);
        windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute(w, windows_sys::Win32::Graphics::Dwm::DWMWA_CLOAKED as u32, &mut cloaked as *mut _ as *mut _, 4);
        if pid != f.ours && cloaked == 0 {
            (w as isize, r.left, r.top, r.right, r.bottom).hash(&mut f.sum);
        }
        1
    }
    let mut f = Find { bar: zeroed(), ours: std::process::id(), sum: Default::default() };
    GetWindowRect(hwnd, &mut f.bar);
    EnumWindows(Some(each), &mut f as *mut _ as LPARAM);
    f.sum.finish()
}

/// The apps on the dock, written down for Oxid's settings app when they change (it lists them for the exceptions).
unsafe fn seen_apps() {
    thread_local! { static LAST: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) }; }
    let n = BTNS.with_borrow(|b| b.len());
    let mut v: Vec<(String, String)> = vec![];
    for i in 1..n {
        let Some((p, w, pin_id, stem)) = button_app(i) else { continue };
        let file = p.rsplit('\\').next().unwrap_or("").to_lowercase();
        if file.ends_with(".exe") && !is_host(&p) && !v.iter().any(|x| x.0 == file) {
            let name = real_name(&p, w, &pin_id);
            v.push((file, if name.is_empty() { stem } else { name }));
        }
    }
    if LAST.with_borrow(|l| *l != v) {
        i18n::style::set_dock_seen(&v);
        LAST.set(v);
    }
}

/// Whether the window in front `fg` reaches under the dock `hwnd`.
unsafe fn under(fg: HWND, hwnd: HWND) -> bool {
    let mut over = false;
    if !fg.is_null() && fg != hwnd && IsIconic(fg) == 0 && IsWindowVisible(fg) != 0 && IsWindowVisible(hwnd) != 0 {
        let (mut r, mut b): (RECT, RECT) = (zeroed(), zeroed());
        GetWindowRect(fg, &mut r);
        GetWindowRect(hwnd, &mut b);
        // a maximized window hangs over its edges by its (invisible) frame: that part does not count
        let frame = if IsZoomed(fg) != 0 {
            let mut mi: MONITORINFO = zeroed();
            mi.cbSize = size_of::<MONITORINFO>() as u32;
            let mon_left = if GetMonitorInfoW(MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST), &mut mi) != 0 { mi.rcMonitor.left } else { 0 };
            (mon_left - r.left).clamp(0, sc(16))
        } else {
            0
        };
        over = r.bottom - frame > b.top && r.top < b.bottom && r.right > b.left && r.left < b.right;
    }
    over
}

/// Once a second: when what lies under the bar changed, the glass copies the screen again.
/// A maximized window never does: the bar keeps its own strip.
pub(crate) unsafe fn tick(hwnd: HWND) {
    let fg = GetForegroundWindow();
    let over = under(fg, hwnd);
    // "fill the screen" switched, or the list of exceptions changed: the strip comes or goes, the windows follow
    thread_local! { static FIT: RefCell<Option<(bool, Vec<String>)>> = const { RefCell::new(None) }; }
    fit_app(fg);
    let now = (i18n::style::glass_cfg().fill, i18n::style::dock_apps());
    if FIT.with_borrow(|f| f.as_ref() != Some(&now)) {
        let first = FIT.replace(Some(now)).is_none();
        if !first {
            place(hwnd);
        }
        BTNS.with_borrow(|b| b.iter().flat_map(|b| &b.wins).for_each(|&w| fit_app(w)));
    }
    seen_apps();
    super::music::music_tick();
    // what lies under the glass moves (a page scrolls): looked at again every other second (the setting: every one
    // to ten, or never), not while the bar is in use. The new look is blended in, not swapped (fade.rs).
    thread_local! { static AGE: Cell<u32> = const { Cell::new(0) }; }
    let age = AGE.get() + 1;
    AGE.set(age);
    let every = i18n::style::glass_cfg().look as u32;
    if over && every > 0 && age.is_multiple_of(every) && HOT.get() == NONE && !fly::any_open() {
        liquid::refresh(hwnd);
        InvalidateRect(hwnd, null(), 0);
    }
    corner_place(hwnd);
    // the bell's number: notif::poll asks Windows now and then (in a thread), the answer is counted here
    if i18n::style::glass_cfg().bell || second::any_bell() {
        let count = notif::LIST.lock().map(|l| l.as_ref().map_or(0, |v| v.len())).unwrap_or(0);
        if NOTES.replace(count) != count {
            InvalidateRect(hwnd, null(), 0);
            second::invalidate();
        }
    }
    if IsWindowVisible(hwnd) == 0 {
        return; // away, not moved off the window: bar_step has the glass look again when the dock comes back
    }
    look_under(hwnd);
}

pub(crate) const LOOK_TIMER: usize = 63;

/// A window came to the front, went or minimizes: the glass does not wait for the next second.
pub(crate) unsafe fn look_soon(hwnd: HWND) {
    if i18n::style::apple() {
        SetTimer(hwnd, LOOK_TIMER, 120, None);
    }
}

/// The glass of the main dock `hwnd` looks again if something under it changed.
pub(crate) unsafe fn look_under(hwnd: HWND) {
    KillTimer(hwnd, LOOK_TIMER);
    if IsWindowVisible(hwnd) == 0 {
        return;
    }
    let mut now = UNDER.get();
    let look = now.look(hwnd);
    UNDER.set(now);
    if look {
        liquid::refresh(hwnd);
        InvalidateRect(hwnd, null(), 0);
    }
}

/// An app starts (or asks for attention): its icon bounces until a window shows up (at most a few seconds).
pub(crate) unsafe fn bounce(key: isize, attention: bool) {
    BOUNCE.with_borrow_mut(|m| {
        m.entry(key).or_insert((now_ms(), attention));
    });
    let bar = BAR.load(Relaxed) as HWND;
    InvalidateRect(bar, null(), 0);
}

/// How high the icon of `key` is in its bounce now (0 = resting). `running`: its window is up, the launch bounce ends
/// with the hop it is in. With Windows' animation effects off the icon rests, bounce asked for or not.
pub(super) unsafe fn hop(key: isize, running: bool, attention: bool) -> f32 {
    const PERIOD: f32 = 420.0;
    if !winrust_common::motion::enabled() {
        BOUNCE.with_borrow_mut(|m| {
            m.remove(&key);
        });
        return 0.0;
    }
    let now = now_ms();
    if attention {
        BOUNCE.with_borrow_mut(|m| {
            m.entry(key).or_insert((now, true));
        });
    }
    let Some((t0, att)) = BOUNCE.with_borrow(|m| m.get(&key).copied()) else { return 0.0 };
    let t = now.saturating_sub(t0) as f32;
    let n = (t / PERIOD).floor();
    // a launch hops until the window shows (12 s at most); attention hops three times and rests, again while it flashes
    let over = if att { !attention && n >= 1.0 || n >= 3.0 } else { running && n >= 1.0 || t > 12_000.0 };
    if over {
        BOUNCE.with_borrow_mut(|m| m.remove(&key));
        if att && attention {
            // still flashing: a pause, then three more hops
            BOUNCE.with_borrow_mut(|m| m.insert(key, (now + 1600, true)));
        }
        return 0.0;
    }
    if t < 0.0 || now < t0 {
        return 0.0;
    }
    BUSY.set(true);
    let p = (t % PERIOD) / PERIOD;
    (std::f32::consts::PI * p).sin() * if att { 0.7 } else { 1.0 }
}

#[test]
fn the_glass_looks_again_until_a_window_has_settled() {
    let mut u = Under::default();
    assert!(!u.step(false, 0));
    assert!(u.step(true, 7), "a window came");
    assert!(u.step(true, 7) && u.step(true, 7), "it may still have been on its way");
    assert!(!u.step(true, 7));
    assert!(u.step(true, 8), "another one moved behind it");
    assert!(u.step(false, 0) && u.step(false, 0) && u.step(false, 0) && !u.step(false, 0), "gone: no ghost stays");
}
