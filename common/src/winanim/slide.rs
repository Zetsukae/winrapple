//! From one virtual desktop to the next, as on a Mac: the screen moves out sideways and the other desktop comes in with it.
//! Two pictures side by side in one window, of which another part is shown each frame: nothing is drawn on the way.
use super::{sheet::{Canvas, Sheet, fade}, *};
use crate::motion::ease_out;
use std::sync::{Arc, mpsc::{Sender, channel}};
use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE};

const SLIDE_MS: f32 = 420.0;
const GAP: i32 = 24; // dark, between the two desktops

/// The slide that counts; one before it goes away.
static LAST: AtomicU32 = AtomicU32::new(0);

/// Where the old picture and the new one begin in the strip.
fn halves(w: i32, next: bool) -> (i32, i32) {
    if next { (0, w + GAP) } else { (w + GAP, 0) }
}

/// The left side of the part shown at `t`.
fn shown_at(t: f32, w: i32, next: bool) -> i32 {
    let (old, new) = halves(w, next);
    old + ((new - old) as f32 * ease_out(t)).round() as i32
}

/// Puts the part `from` of the picture `px`, which shows `all`, into a strip `wide` pixels wide, from `x` on.
fn lay(px: &[u32], all: &RECT, from: &RECT, strip: &mut [u32], wide: usize, x: usize) {
    let (w, stride) = ((from.right - from.left) as usize, (all.right - all.left) as usize);
    for y in 0..(from.bottom - from.top) as usize {
        let at = (y + (from.top - all.top) as usize) * stride + (from.left - all.left) as usize;
        for (d, s) in strip[y * wide + x..][..w].iter_mut().zip(&px[at..at + w]) {
            *d = s | 0xFF00_0000;
        }
    }
}

struct Strip {
    sheet: Sheet,
    next: bool,
}

impl Strip {
    fn new(at: RECT, dock: HWND, next: bool) -> Option<Strip> {
        let (w, h) = (at.right - at.left, at.bottom - at.top);
        let canvas = Canvas::new(2 * w + GAP, h)?;
        let mut s = Strip { sheet: Sheet::with(at, dock, canvas)?, next };
        s.pixels().fill(0xFF00_0000);
        // a copy of the screen shows what is behind it: the second picture is taken that way
        unsafe { SetWindowDisplayAffinity(s.sheet.h, WDA_EXCLUDEFROMCAPTURE) };
        Some(s)
    }

    fn size(&self) -> SIZE {
        SIZE { cx: self.sheet.at.right - self.sheet.at.left, cy: self.sheet.at.bottom - self.sheet.at.top }
    }

    fn pixels(&mut self) -> &mut [u32] {
        let s = self.size();
        unsafe { std::slice::from_raw_parts_mut(self.sheet.canvas.bits, ((2 * s.cx + GAP) * s.cy) as usize) }
    }

    fn picture(&mut self, px: &[u32], all: &RECT, new: bool) {
        let (at, w) = (self.sheet.at, self.size().cx);
        let (a, b) = halves(w, self.next);
        lay(px, all, &at, self.pixels(), (2 * w + GAP) as usize, if new { b } else { a } as usize);
    }

    fn show(&self, t: f32) {
        let (at, size) = (POINT { x: self.sheet.at.left, y: self.sheet.at.top }, self.size());
        let from = POINT { x: shown_at(t, size.cx, self.next), y: 0 };
        let how = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        unsafe { UpdateLayeredWindow(self.sheet.h, null_mut(), &at, &size, self.sheet.canvas.dc, &from, 0, &how, ULW_ALPHA) };
    }
}

type Pixels = Arc<Vec<u32>>;

/// A desktop as it looked when it was left. Known by its windows: when one came or went meanwhile, it is of no use.
struct Shot {
    windows: Vec<usize>,
    all: RECT,
    px: Pixels,
}

/// shortcut: the last four desktops, some 30 MB each on two big screens; pack them if that is too much for someone.
static SHOTS: Mutex<Vec<Shot>> = Mutex::new(Vec::new());
const SHOTS_KEPT: usize = 4;

/// A slide whose desktop is not all there yet, with the picture of it: the screen itself would show half of it.
static UNDERWAY: Mutex<Option<Option<Pixels>>> = Mutex::new(None);

fn lock<T>(m: &'static Mutex<T>) -> MutexGuard<'static, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn sorted(v: &[usize]) -> Vec<usize> {
    let mut v = v.to_vec();
    v.sort_unstable();
    v
}

fn remember(windows: &[usize], all: RECT, px: Pixels) {
    let (mut v, windows) = (lock(&SHOTS), sorted(windows));
    v.retain(|s| s.windows != windows && same(&s.all, &all)); // other screens: all are out of date
    v.push(Shot { windows, all, px });
    let extra = v.len().saturating_sub(SHOTS_KEPT);
    v.drain(..extra);
}

fn remembered(windows: &[usize], all: &RECT) -> Option<Pixels> {
    let windows = sorted(windows);
    lock(&SHOTS).iter().find(|s| s.windows == windows && same(&s.all, all)).map(|s| s.px.clone())
}

/// Whether most of each part looks the same in two pictures of `all`. Not every pixel: a cursor blinks, a video plays.
fn alike(a: &[u32], b: &[u32], all: &RECT, parts: &[RECT]) -> bool {
    const N: i32 = 24;
    let near = |x: u32, y: u32| [0, 8, 16].iter().all(|s| (x >> s & 255).abs_diff(y >> s & 255) <= 40);
    parts.iter().map(|p| overlap(p, all)).filter(|p| p.right > p.left && p.bottom > p.top).all(|p| {
        let same = (0..N * N).filter(|i| {
            let (x, y) = (p.left + (p.right - p.left) * (i % N) / N, p.top + (p.bottom - p.top) * (i / N) / N);
            let k = ((y - all.top) * (all.right - all.left) + x - all.left) as usize;
            near(a[k], b[k])
        }).count() as i32;
        same * 10 >= N * N * 6
    })
}

/// A change of desktops: the windows that go and those that come.
pub struct Change {
    pub next: bool,
    pub closes: bool, // the windows of a closed desktop move along: no picture of either is right any more
    pub leave: Vec<usize>,
    pub come: Vec<usize>,
}

impl Change {
    /// Whether every program has done what it was told: it does so in its own time.
    fn done(&self) -> bool {
        let seen = |w: &usize| unsafe { IsWindowVisible(*w as HWND) } != 0;
        !self.leave.iter().any(seen) && self.come.iter().all(seen)
    }

    /// The places of the windows that come.
    fn parts(&self) -> Vec<RECT> {
        self.come.iter().filter_map(|&w| unsafe {
            let mut r: RECT = std::mem::zeroed();
            (IsIconic(w as HWND) == 0 && GetWindowRect(w as HWND, &mut r) != 0).then_some(r)
        }).collect()
    }
}

/// Covers the screens, each with the dock that stays above, and returns: then the windows are to be changed at once. The
/// other desktop slides in, as it looked when it was left, and is shown itself once its windows are painted. `copy` takes a
/// picture of the screen without the docks, `end` is called when the way is over, but not when another slide cut it short.
/// False: nothing is shown and `end` is not called.
pub fn slide(screens: Vec<(RECT, usize)>, change: Change, copy: impl Fn(RECT) -> Option<Vec<u32>> + Send + 'static, end: impl FnOnce() + Send + 'static) -> bool {
    if !motion::enabled() || screens.is_empty() {
        return false;
    }
    let me = LAST.fetch_add(1, Relaxed) + 1;
    let (tx, covered) = channel();
    // Windows would fade each window in and out, and that would be in the pictures. Here and not in the thread: a window of
    // the caller's own answers only to the caller, who waits.
    let still: Vec<_> = change.leave.iter().chain(&change.come).map(|&w| crate::fg::NoTransitions::new(w as HWND)).collect();
    let run = move || {
        let _still = still;
        let open = || LAST.load(Relaxed) == me;
        let shown = play(screens, change, |r| copy(r).map(Arc::new), tx, open).is_some();
        let mut underway = lock(&UNDERWAY);
        if open() {
            *underway = None;
            drop(underway);
            if shown {
                end();
            }
        }
    };
    let begun = std::thread::Builder::new().name("slide".into()).spawn(run).is_ok();
    // a screen that takes longer than this to be copied changes without a slide
    begun && covered.recv_timeout(Duration::from_millis(250)).is_ok()
}

fn play(screens: Vec<(RECT, usize)>, change: Change, copy: impl Fn(RECT) -> Option<Pixels>, covered: Sender<()>, open: impl Fn() -> bool) -> Option<()> {
    let all = screens.iter().map(|s| s.0).reduce(union)?;
    let mut strips = screens.iter().map(|&(at, dock)| Strip::new(at, dock as HWND, change.next)).collect::<Option<Vec<_>>>()?;
    let before = lock(&UNDERWAY).replace(None);
    let settled = before.is_none();
    let old = match before.flatten().filter(|p| p.len() as i32 == (all.right - all.left) * (all.bottom - all.top)) {
        Some(px) => px,
        None => copy(all)?,
    };
    strips.iter_mut().for_each(|s| s.picture(&old, &all, false));
    if settled && !change.closes {
        remember(&change.leave, all, old);
    }
    let new = remembered(&change.come, &all).filter(|_| !change.closes);
    for s in &strips {
        s.show(0.0);
        unsafe { ShowWindow(s.sheet.h, SW_SHOWNOACTIVATE) };
    }
    // no wait for the screen: whatever picture shows the windows changed has this one over them already
    covered.send(()).ok()?;
    let start = Instant::now();
    let parts = change.parts();
    let wait = |most: u64, ready: &mut dyn FnMut() -> bool| {
        while open() && start.elapsed() < Duration::from_millis(most) && !(change.done() && ready()) {
            rest(30);
        }
    };
    let known = new.is_some();
    let new = new.or_else(|| {
        // never seen like this: once its windows look the same twice, they are painted
        let mut last: Option<Pixels> = None;
        wait(700, &mut || {
            if parts.is_empty() { return true; }
            rest(60);
            let now = copy(all);
            let still = matches!((&last, &now), (Some(a), Some(b)) if alike(a, b, &all, &parts));
            last = now;
            still
        });
        rest(40);
        copy(all)
    });
    // without a picture the other desktop is simply there
    if let Some(new) = new {
        strips.iter_mut().for_each(|s| s.picture(&new, &all, true));
        {
            let mut underway = lock(&UNDERWAY);
            if open() {
                *underway = Some(Some(new.clone()));
            }
        }
        frames(SLIDE_MS, &open, |t| strips.iter().for_each(|s| s.show(t)));
        if known {
            wait(1500, &mut || copy(all).is_none_or(|now| alike(&now, &new, &all, &parts)));
        }
        frames(70.0, &open, |t| strips.iter().for_each(|s| _ = fade(s.sheet.h, 1.0 - t)));
    }
    if !open() {
        rest(200); // until the next slide covers this one
        return None;
    }
    Some(())
}

#[cfg(test)]
#[path = "slide_tests.rs"]
mod tests;
