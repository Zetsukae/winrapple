//! Backdrop screen capture, surface cache tracking, tracing, and rounded-corner masking.

use super::*;
use super::fade::{Cache, stop_if_idle};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) struct Area {
    pub(super) left: i32,
    pub(super) top: i32,
    pub(super) right: i32,
    pub(super) bottom: i32,
}

/// Backdrop capture rectangle for a surface: the main bar spans its own monitor horizontally (so width changes do not
/// trigger a fresh `BitBlt`), never unrelated monitors on the virtual screen.
pub(super) fn bar_capture_area(need: Area, is_main_bar: bool, monitor: [i32; 4]) -> Area {
    if !is_main_bar || monitor[2] <= monitor[0] {
        return need;
    }
    Area { left: need.left.min(monitor[0]), right: need.right.max(monitor[2]), ..need }
}

thread_local! {
    pub(super) static CACHE: RefCell<HashMap<isize, Cache>> = RefCell::new(HashMap::new());
}
pub(super) static SERIAL: AtomicU64 = AtomicU64::new(1);

/// The screen behind `hwnd` changed: its next frame copies it again.
pub(crate) fn refresh(hwnd: HWND) {
    CACHE.with_borrow_mut(|c| {
        if let Some(e) = c.get_mut(&(hwnd as isize)) {
            e.stale = true;
        }
    });
}

thread_local! { pub(super) static HOME: std::cell::Cell<Option<(i32, i32)>> = const { std::cell::Cell::new(None) }; }

/// Where the window stands when it is not sliding in or out: the next `base` makes its glass for that place
/// instead of where the window is right now.
pub(crate) fn home(at: Option<(i32, i32)>) {
    HOME.set(at);
}

/// Forgets a window that closed.
pub(crate) fn forget(hwnd: HWND) {
    CACHE.with_borrow_mut(|c| c.remove(&(hwnd as isize)));
    aside(hwnd, false);
    super::tilt_fill::forget_tilt(hwnd);
    super::veil::lift(hwnd);
    unsafe { stop_if_idle() };
}

/// None when Windows gives no copy (the secure desktop, a display that changes).
unsafe fn grab(r: Area) -> Option<Vec<u32>> {
    let (w, h) = ((r.right - r.left).max(1), (r.bottom - r.top).max(1));
    let sdc = GetDC(null_mut());
    if sdc.is_null() {
        return None;
    }
    let dc = CreateCompatibleDC(sdc);
    let mut bi: BITMAPINFO = std::mem::zeroed();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: 0, ..std::mem::zeroed() };
    let mut bits = null_mut();
    let bmp = CreateDIBSection(sdc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    let px = if !dc.is_null() && !bmp.is_null() && !bits.is_null() {
        let old = SelectObject(dc, bmp);
        let done = BitBlt(dc, 0, 0, w, h, sdc, r.left, r.top, SRCCOPY) != 0;
        GdiFlush();
        let px = std::slice::from_raw_parts(bits as *const u32, (w * h) as usize).to_vec();
        SelectObject(dc, old);
        done.then_some(px)
    } else {
        None
    };
    if !bmp.is_null() {
        DeleteObject(bmp);
    }
    if !dc.is_null() {
        DeleteDC(dc);
    }
    ReleaseDC(null_mut(), sdc);
    px
}

/// Set of windows excluded from backdrop glass captures (notches, docks) so multiple surfaces never bake
/// into each other's glass.
#[derive(Default)]
pub(super) struct AsideSet(Vec<isize>);

impl AsideSet {
    pub(super) const fn new() -> Self {
        Self(Vec::new())
    }

    pub(super) fn set(&mut self, id: isize, on: bool) -> bool {
        if id == 0 {
            return false;
        }
        if on {
            if self.0.contains(&id) {
                return false;
            }
            self.0.push(id);
            true
        } else {
            let before = self.0.len();
            self.0.retain(|&x| x != id);
            self.0.len() != before
        }
    }

    /// Excluded windows for a capture belonging to `owner` (never includes `owner` itself).
    pub(super) fn for_capture(&self, owner: isize) -> Vec<isize> {
        self.0.iter().copied().filter(|&id| id != 0 && id != owner).collect()
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.0.len()
    }

    #[cfg(test)]
    pub(super) fn contains(&self, id: isize) -> bool {
        self.0.contains(&id)
    }
}

pub(super) static ASIDE: Mutex<AsideSet> = Mutex::new(AsideSet::new());

/// Adds or removes a window no glass sees behind itself (notches, docks: one dock or shelf must not smudge another's
/// glass).
pub(crate) fn aside(hwnd: HWND, on: bool) {
    ASIDE.lock().unwrap_or_else(|e| e.into_inner()).set(hwnd as isize, on);
}

/// Copies the screen for the glass of `hwnd` (`shown`: it is on screen, and is left out), without the windows set aside.
pub(super) unsafe fn grab_for(hwnd: HWND, shown: bool, r: Area) -> Option<Vec<u32>> {
    static ONE: Mutex<()> = Mutex::new(()); // two at once would put each other's windows back into the picture
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let excluded: Vec<HWND> = ASIDE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .for_capture(hwnd as isize)
        .into_iter()
        .map(|id| id as HWND)
        .filter(|&w| !w.is_null() && IsWindowVisible(w) != 0)
        .collect();
    for &w in &excluded {
        SetWindowDisplayAffinity(w, 0x11);
    }
    if !excluded.is_empty() && !shown {
        settle();
    }
    let px = if shown { grab_behind(hwnd, r) } else { grab(r) };
    for &w in &excluded {
        SetWindowDisplayAffinity(w, 0);
    }
    px
}

/// The screen at `r` (left, top, right, bottom) without `hwnd`, for glass that is not made here (see notify_ui/frost.rs).
pub(crate) unsafe fn behind(hwnd: HWND, shown: bool, r: [i32; 4]) -> Vec<u32> {
    grab_for(hwnd, shown, Area { left: r[0], top: r[1], right: r[2], bottom: r[3] }).unwrap_or_else(|| vec![0; ((r[2] - r[0]).max(1) * (r[3] - r[1]).max(1)) as usize])
}

/// The screen at `r` without the docks. None when Windows gives no copy.
pub(crate) unsafe fn screen(r: RECT) -> Option<Vec<u32>> {
    grab_for(null_mut(), false, Area { left: r.left, top: r.top, right: r.right, bottom: r.bottom })
}

/// Waits until a window just taken out of screen copies is out of them. One frame is not enough: a fast screen shows several
/// before the slowest one has shown any, and the dock's own icons were then in its glass.
unsafe fn settle() {
    let t0 = std::time::Instant::now();
    for _ in 0..8 {
        windows_sys::Win32::Graphics::Dwm::DwmFlush();
        if t0.elapsed() >= Duration::from_millis(17) {
            break;
        }
    }
}

/// Copies the screen behind a window that is on screen: the window is left out of screen copies
/// (WDA_EXCLUDEFROMCAPTURE) for just this copy, so screenshots and screen sharing still show it.
unsafe fn grab_behind(hwnd: HWND, r: Area) -> Option<Vec<u32>> {
    SetWindowDisplayAffinity(hwnd, 0x11);
    settle();
    let px = grab(r);
    SetWindowDisplayAffinity(hwnd, 0);
    px
}

/// Keeps a new copy. The same picture as before (nothing moved behind the glass): the glass made from it stands.
pub(super) fn keep(e: &mut Cache, at: Area, px: Vec<u32>) {
    if e.cap != at || e.cap_px != px {
        e.cap = at;
        e.cap_px = px;
        e.serial = SERIAL.fetch_add(1, Relaxed);
    }
}

/// The copy asked for by `look_again`, once it is there.
pub(super) fn take_look(e: &mut Cache) {
    let Some((at, got)) = e.look.take() else { return };
    match got.try_recv() {
        Ok(px) => keep(e, at, px),
        Err(TryRecvError::Empty) => e.look = Some((at, got)),
        Err(TryRecvError::Disconnected) => {}
    }
}

/// Copies the screen behind a surface that is on screen on a thread of its own: the copy waits for the compositor and
/// takes 10 to 20 ms, frames the bar would drop. The old glass stays meanwhile; the surface is painted again when the
/// copy is there. False when Windows refuses the thread.
pub(super) fn look_again(e: &mut Cache, hwnd: HWND, at: Area) -> bool {
    let (tx, got) = sync_channel(1);
    let id = hwnd as isize;
    let started = crate::shared::spawn(move || unsafe {
        // a window on its way into the dock would stay in the glass as a ghost
        for _ in 0..60 {
            if !winrust_common::winanim::playing() { break; }
            std::thread::sleep(Duration::from_millis(30));
        }
        let t0 = std::time::Instant::now();
        let Some(px) = grab_for(id as HWND, true, at) else { return }; // the old glass stays
        trace("look", t0, at.right - at.left, at.bottom - at.top);
        if tx.send(px).is_ok() {
            super::gpu::invalidate_if_visible(id as HWND);
        }
    });
    if started {
        e.look = Some((at, got));
    }
    started
}

/// Timings for tuning: set WINRUST_GLASS_TRACE to a file name and every capture and render is written there.
pub(super) fn trace(what: &str, t0: std::time::Instant, w: i32, h: i32) {
    static F: OnceLock<Option<String>> = OnceLock::new();
    if let Some(f) = F.get_or_init(|| std::env::var("WINRUST_GLASS_TRACE").ok()) {
        use std::io::Write;
        if let Ok(mut o) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
            let _ = writeln!(o, "[{:>7.1}] {what} {w}x{h} {:.1} ms", since_start(), t0.elapsed().as_secs_f32() * 1000.0);
        }
    }
}

/// Milliseconds since the first trace line: where the time between two steps went.
fn since_start() -> f32 {
    static T0: OnceLock<std::time::Instant> = OnceLock::new();
    T0.get_or_init(std::time::Instant::now).elapsed().as_secs_f32() * 1000.0
}

/// A line in the trace (see `trace`).
pub(crate) fn note(what: &str) {
    static F: OnceLock<Option<String>> = OnceLock::new();
    if let Some(f) = F.get_or_init(|| std::env::var("WINRUST_GLASS_TRACE").ok()) {
        use std::io::Write;
        if let Ok(mut o) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
            let _ = writeln!(o, "[{:>7.1}] {what}", since_start());
        }
    }
}

/// The plain colour of a surface without glass, 0x00RRGGBB.
pub(super) fn flat(mat: Mat, light: bool) -> u32 {
    match (mat, light) {
        (Mat::Bar, true) => 0xECEEF2,
        (Mat::Bar, false) => 0x1E1E22,
        (Mat::Panel, true) => 0xF2F3F6,
        (Mat::Panel, false) => 0x1C1C1F,
        (Mat::Label, true) => 0xFBFBFC,
        (Mat::Label, false) => 0x2C2C30,
    }
}

/// Light glass over something dark: `c` lifted to at least a light grey, so that the dark text on it stays readable.
pub(super) fn lift(c: u32) -> u32 {
    const FLOOR: u32 = 216;
    let [b, g, r, _] = c.to_le_bytes().map(u32::from);
    let l = (r * 299 + g * 587 + b * 114) / 1000;
    if l >= FLOOR {
        return c;
    }
    let (up, span) = (FLOOR - 8 + l * 8 / FLOOR - l, 245 - l); // what is behind stays just visible
    let ch = |v: u32, to: u32| (v * (span - up) + to * up) / span;
    c & 0xFF00_0000 | ch(r, 0xF5) << 16 | ch(g, 0xF5) << 8 | ch(b, 0xF7)
}

/// Cuts the rounded corners into an opaque picture: soft edges, alpha premultiplied. Returns the solid span of each row.
pub(super) fn cut(px: &mut [u32], w: i32, h: i32, radius: i32, gap: (i32, i32)) -> Vec<Solid> {
    if gap.1 <= gap.0 {
        return cut_piece(px, w, (0, w), h, radius).into_iter().map(|s| [s, (w, w)]).collect();
    }
    for row in px.chunks_exact_mut(w as usize) {
        row[gap.0 as usize..gap.1 as usize].fill(0);
    }
    let first = cut_piece(px, w, (0, gap.0), h, radius);
    first.into_iter().zip(cut_piece(px, w, (gap.1, w), h, radius)).map(|(a, b)| [a, b]).collect()
}

/// `cut` for the piece between the columns `x0` and `x1` of a frame `stride` px wide.
fn cut_piece(px: &mut [u32], stride: i32, (x0, x1): (i32, i32), h: i32, radius: i32) -> Vec<(i32, i32)> {
    let w = x1 - x0;
    let r = radius.clamp(0, w.min(h) / 2);
    let mut spans = vec![(x0, x1); h as usize];
    if r == 0 {
        return spans;
    }
    let rf = r as f32;
    for y in 0..h {
        let cy = if y < r { rf } else if y >= h - r { h as f32 - rf } else { continue };
        let py = y as f32 + 0.5;
        let mut first = r;
        for x in 0..r {
            // the same on both sides: the left corner's pixel x mirrors to w - 1 - x
            let fx = x as f32 + 0.5;
            let d = ((fx - rf).powi(2) + (py - cy).powi(2)).sqrt() - rf;
            let a = (0.5 - d).clamp(0.0, 1.0);
            if a >= 1.0 {
                first = first.min(x);
                continue;
            }
            for i in [(y * stride + x0 + x) as usize, (y * stride + x1 - 1 - x) as usize] {
                let p = px[i];
                let k = |c: u32| ((c & 255) as f32 * a) as u32;
                px[i] = ((a * 255.0) as u32) << 24 | k(p >> 16) << 16 | k(p >> 8) << 8 | k(p);
            }
        }
        spans[y as usize] = (x0 + first, x1 - first);
    }
    spans
}

