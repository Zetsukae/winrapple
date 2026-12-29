//! Which windows are on their way, and the pictures kept for the way back.
use super::*;

/// The windows on their way: (window, number, upwards). A new way of the same window ends the one before.
static ROADS: Mutex<Vec<(usize, u32, bool)>> = Mutex::new(Vec::new());
/// "Show desktop" minimizes everything at once: more pictures than these would only stutter.
pub(super) const MOST: usize = 4;

static COUNT: AtomicU32 = AtomicU32::new(0);

pub(super) struct Road(usize, u32);

pub(super) fn roads() -> MutexGuard<'static, Vec<(usize, u32, bool)>> {
    ROADS.lock().unwrap_or_else(|e| e.into_inner())
}

impl Road {
    pub(super) fn new(w: HWND, up: bool) -> Option<Road> {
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

    pub(super) fn open(&self) -> bool {
        roads().iter().any(|x| (x.0, x.1) == (self.0, self.1))
    }
}

impl Drop for Road {
    fn drop(&mut self) {
        roads().retain(|x| (x.0, x.1) != (self.0, self.1));
    }
}

/// The picture of a minimized window, for its way back.
pub(super) struct Kept {
    pub(super) window: usize,
    pub(super) home: RECT, // as `home` tells it
    pub(super) at: RECT,
    pub(super) picture: Picture,
}

static KEPT: Mutex<Vec<Kept>> = Mutex::new(Vec::new());
/// Pixels in all: two windows as large as a 2560 x 1440 screen.
pub(super) const KEEP: usize = 8_000_000;

pub(super) fn kept() -> MutexGuard<'static, Vec<Kept>> {
    KEPT.lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn keep(new: Kept) {
    let mut v = kept();
    v.retain(|k| k.window != new.window);
    v.push(new);
    while v.iter().map(|k| k.picture.pixels()).sum::<usize>() > KEEP {
        v.remove(0);
    }
}
