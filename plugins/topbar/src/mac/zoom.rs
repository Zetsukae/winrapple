//! The dock's app icons grow under the pointer and rise out of the dock, as a Mac's do. The dock itself keeps its size: the
//! neighbours grow a little less and move aside, and the air between the icons is all they need. What stands above the glass
//! is painted into a window of its own over the dock, which lets every click through.
use super::*;
use windows_sys::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, GdiFlush};

const KEY: i32 = -7_042; // the fade of the whole effect, in the dock's own `hv`
const REACH: f32 = 3.0; // cells to each side that take part
const PUSH: f32 = 0.34;
const GUARD: usize = 1;

/// The growth in percent of who never chose one.
pub(crate) const ZOOM: u32 = 30;

/// How much the icon under the pointer grows, in percent; 0: not at all.
pub(crate) fn zoom_percent() -> u32 {
    match opt(Opt::DockZoom) {
        0 => ZOOM,
        1 => 0,
        v => v.min(60),
    }
}

/// How much an icon may grow so that no two ever touch, `most` at most.
fn gain(icon: f32, cell: f32, most: f32) -> f32 {
    ((cell - icon - 2.0) / (0.6 * icon.max(1.0))).clamp(0.0, most)
}

/// An icon whose cell is `u` cells right of the pointer: how much of the growth it takes, and how far it moves aside (-1..1).
fn wave(u: f32) -> (f32, f32) {
    if u.abs() >= REACH {
        return (0.0, 0.0);
    }
    let a = std::f32::consts::PI * u / REACH;
    ((a / 2.0).cos().powi(2), a.sin())
}

#[derive(Clone, Copy)]
pub(super) struct Zoom {
    x: f32,
    cell: f32,
    icon: f32,
    /// The growth right under the pointer, faded in and out.
    now: f32,
    full: f32,
}

impl Zoom {
    /// The middle and the size of the icon whose cell has its middle at `cx`.
    pub(super) fn of(&self, cx: f32) -> (f32, f32) {
        let (grow, push) = wave((cx - self.x) / self.cell);
        (cx + push * PUSH * self.icon * self.now, 1.0 + grow * self.now)
    }

    /// The soft shadow of an icon `s` px wide at (x, y) that has grown `grow` times: it keeps its edge over a white page.
    pub(super) unsafe fn shadow(&self, dc: HDC, x: f32, y: f32, s: f32, grow: f32) {
        for i in 1..=4 {
            let d = i as f32 * s * 0.012;
            fill_round(dc, x - d, y - d + s * 0.02, s + 2.0 * d, s + 2.0 * d, s * 0.24 + d, 0, 0.07 * (grow - 1.0) / self.full);
        }
    }

    /// The size its tiles are made at.
    pub(super) fn tile(&self) -> f32 {
        (self.icon * (1.0 + self.full)).round()
    }
}

#[derive(Clone, Copy)]
struct Over {
    wnd: HWND,
    x: i32,
}

thread_local! {
    static OVER: RefCell<HashMap<isize, Over>> = RefCell::new(HashMap::new()); // by dock
}

fn on() -> bool {
    mac_dock() && zoom_percent() > 0 && winrust_common::motion::enabled()
}

/// The pointer is at `x` on the dock `hwnd`, `over` one of its apps or not. True: the icons have to move.
pub(crate) fn pointed(hwnd: HWND, x: i32, over: bool) -> bool {
    over && on() && OVER.with_borrow_mut(|m| std::mem::replace(&mut m.entry(hwnd as isize).or_insert(Over { wnd: null_mut(), x }).x, x) != x)
}

/// How far the largest icon stands above the dock, for what is shown over it.
pub(crate) fn rise() -> i32 {
    if !on() { return 0; }
    let icon = icon_rest() * AIR;
    above(icon, gain(icon, cell() as f32, zoom_percent() as f32 / 100.0), bar_height())
}

fn above(icon: f32, gain: f32, h: i32) -> i32 {
    (icon * gain - (h as f32 - icon) / 2.0 + sc(1) as f32).ceil().max(0.0) as i32
}

fn sliding(hwnd: HWND) -> bool {
    crate::second::dock_sliding(hwnd) || (hwnd as isize == BAR.load(Relaxed) && !hwnd.is_null() && crate::bar_sliding())
}

/// The zoom of the frame being painted; None while every icon rests.
pub(super) unsafe fn frame(hwnd: HWND, hot_app: bool, icon: f32, cell: i32) -> Option<Zoom> {
    if !on() || sliding(hwnd) {
        return None;
    }
    let full = gain(icon, cell as f32, zoom_percent() as f32 / 100.0);
    let dragging = crate::BUTTON_DRAG.with_borrow(|d| d.as_ref().is_some_and(|d| d.moved)) || crate::second::button_moving();
    let t = hv(KEY, hot_app && !dragging);
    let x = OVER.with_borrow(|m| m.get(&(hwnd as isize)).map(|o| o.x))? as f32;
    (t > 0.0 && full > 0.02).then_some(Zoom { x, cell: cell as f32, icon, now: full * t, full })
}

/// The picture over the dock: a little more than the apps' strip to the sides and above.
pub(super) struct Layer {
    pub(super) dc: HDC,
    /// What to add to a place on the dock.
    pub(super) dx: f32,
    pub(super) dy: f32,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    w: i32,
    h: i32,
}

impl Layer {
    /// For the apps between `from` and `to` on a dock `h` px high.
    pub(super) unsafe fn new(z: &Zoom, from: i32, to: i32, h: i32) -> Layer {
        let (side, top) = (sc(12), above(z.icon, z.full, h) + sc(5)); // a hop goes up to 4 px higher
        let (w, h) = ((to - from + 2 * side).max(1), h + top);
        let scr = GetDC(null_mut());
        let dc = CreateCompatibleDC(scr);
        let (bmp, bits) = dib(scr, w, h); // starts all clear
        ReleaseDC(null_mut(), scr);
        Layer { dc, dx: (side - from) as f32, dy: top as f32, old: SelectObject(dc, bmp), bmp, bits, w, h }
    }

    /// Shows it over the dock `hwnd`.
    pub(super) unsafe fn show(self, hwnd: HWND) {
        GdiFlush();
        #[cfg(test)]
        if !self.bits.is_null() {
            tests::LAST.set((self.w, (-self.dx) as i32, (-self.dy) as i32, std::slice::from_raw_parts(self.bits, (self.w * self.h) as usize).to_vec()));
        }
        let wnd = if hwnd.is_null() || self.bits.is_null() { null_mut() } else { window(hwnd) };
        if !wnd.is_null() {
            let mut r: RECT = zeroed();
            GetWindowRect(hwnd, &mut r);
            let at = POINT { x: r.left - self.dx as i32, y: r.top - self.dy as i32 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(wnd, null_mut(), &at, &SIZE { cx: self.w, cy: self.h }, self.dc, &POINT { x: 0, y: 0 }, 0, &blend, ULW_ALPHA);
            if IsWindowVisible(wnd) == 0 {
                ShowWindow(wnd, SW_SHOWNOACTIVATE);
                SetTimer(wnd, GUARD, 100, None);
            }
        }
        SelectObject(self.dc, self.old);
        DeleteObject(self.bmp);
        DeleteDC(self.dc);
    }
}

/// The dock `hwnd` shows its icons itself again: called once that frame is on screen, so that nothing blinks.
pub(crate) unsafe fn settled(hwnd: HWND, zoomed: bool) {
    let wnd = OVER.with_borrow(|m| m.get(&(hwnd as isize)).map_or(null_mut(), |o| o.wnd));
    if !zoomed && !wnd.is_null() && IsWindowVisible(wnd) != 0 {
        hide(wnd);
    }
}

unsafe fn hide(wnd: HWND) {
    KillTimer(wnd, GUARD);
    ShowWindow(wnd, SW_HIDE);
}

/// The window over the dock `hwnd`, which owns it: it goes with the dock and stays right above it.
unsafe fn window(hwnd: HWND) -> HWND {
    let had = OVER.with_borrow(|m| m.get(&(hwnd as isize)).map_or(null_mut(), |o| o.wnd));
    if !had.is_null() && IsWindow(had) != 0 {
        return had;
    }
    let class = wide("winrust_dock_zoom");
    let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: GetModuleHandleW(null()), lpszClassName: class.as_ptr(), ..zeroed() };
    RegisterClassW(&wc); // fails harmlessly when already registered
    let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | (GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST);
    let wnd = CreateWindowExW(ex, class.as_ptr(), null(), WS_POPUP, 0, 0, 0, 0, hwnd, null_mut(), wc.hInstance, null());
    crate::liquid::aside(wnd, true); // part of the dock: in no picture of what is behind it
    OVER.with_borrow_mut(|m| {
        m.retain(|&d, _| IsWindow(d as HWND) != 0);
        if let Some(o) = m.get_mut(&(hwnd as isize)) { o.wnd = wnd; }
    });
    wnd
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        // the dock hid or changed its look without another frame
        WM_TIMER => {
            let dock = GetWindow(h, GW_OWNER);
            if !on() || IsWindowVisible(dock) == 0 || sliding(dock) {
                hide(h);
                InvalidateRect(dock, null(), 0);
            }
            0
        }
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    thread_local! {
        /// The last picture: its width, its place on the dock and its pixels.
        pub(in crate::mac) static LAST: Cell<(i32, i32, i32, Vec<u32>)> = const { Cell::new((0, 0, 0, Vec::new())) };
    }

    #[test]
    fn icons_never_touch_and_keep_their_order_wherever_the_pointer_is() {
        for (icon, cell) in [(34.4f32, 49.0f32), (41.9, 57.0), (26.0, 40.0), (68.8, 98.0), (30.0, 34.0)] {
            for (step, most) in (0..600).flat_map(|s| [0.15, 0.3, 0.45, 0.6].map(|m| (s, m))) {
                let full = gain(icon, cell, most);
                let z = Zoom { x: step as f32 * cell / 60.0, cell, icon, now: full, full };
                let row: Vec<_> = (0..10).map(|i| z.of((i as f32 + 0.5) * cell)).collect();
                for p in row.windows(2) {
                    let gap = (p[1].0 - p[1].1 * icon / 2.0) - (p[0].0 + p[0].1 * icon / 2.0);
                    assert!(gap >= 1.0, "{gap} px at {step} for {icon} in {cell}");
                }
                assert!((row[0].0 - row[0].1 * icon / 2.0) > -12.0 * cell / 49.0, "stays on the dock");
            }
        }
        assert_eq!(gain(34.0, 60.0, 0.3), 0.3);
        assert_eq!(gain(40.0, 40.0, 0.6), 0.0, "a crowded dock keeps its icons small");
    }

    #[test]
    fn the_layer_lets_clicks_through_and_goes_when_the_dock_paints_its_icons_again() {
        unsafe {
            let class = wide("STATIC");
            let dock = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class.as_ptr(), null(), WS_POPUP, -30000, -30000, 400, 50, null_mut(), null_mut(), null_mut(), null());
            OVER.with_borrow_mut(|m| m.insert(dock as isize, Over { wnd: null_mut(), x: 60 }));
            let z = Zoom { x: 60.0, cell: 49.0, icon: 34.0, now: 0.6, full: 0.6 };
            Layer::new(&z, 80, 300, 50).show(dock);
            let wnd = OVER.with_borrow(|m| m[&(dock as isize)].wnd);
            assert!(IsWindowVisible(wnd) != 0 && GetWindow(wnd, GW_OWNER) == dock);
            assert_ne!(GetWindowLongW(wnd, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT, 0);
            let mut r: RECT = zeroed();
            GetWindowRect(wnd, &mut r);
            assert_eq!((r.left, r.bottom), (-30000 + 80 - sc(12), -30000 + 50));
            assert!(r.top < -30000);
            settled(dock, true);
            assert_ne!(IsWindowVisible(wnd), 0);
            settled(dock, false);
            assert_eq!(IsWindowVisible(wnd), 0);
            DestroyWindow(dock);
            assert_eq!(IsWindow(wnd), 0, "goes with its dock");
        }
    }

    #[test]
    fn the_icon_under_the_pointer_is_the_largest_and_far_ones_rest() {
        let z = Zoom { x: 220.0, cell: 49.0, icon: 34.0, now: 0.6, full: 0.6 };
        assert_eq!(z.of(220.0), (220.0, 1.6));
        assert_eq!(z.of(220.0 + 3.0 * 49.0), (220.0 + 147.0, 1.0));
        let (l, r) = (z.of(171.0), z.of(269.0));
        assert!((l.1 - r.1).abs() < 0.001 && l.1 > 1.4 && l.0 < 171.0 && r.0 > 269.0);
        assert_eq!(z.tile(), 54.0);
    }
}
