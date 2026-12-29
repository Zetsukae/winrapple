//! The frosted screen behind the cards of the Apple look: a small blurred copy, taken when the first card appears and
//! again while cards stay, sampled per pixel by the compositor.

use super::*;
use std::sync::atomic::AtomicBool;

/// Screen pixels per pixel of the copy.
const STEP: i32 = 8;
/// While cards are up the copy is made again this often, ms.
pub(super) const EVERY_MS: u32 = 600;

pub(super) struct Frost {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    px: Vec<[f32; 3]>,
}

static NOW: Mutex<Option<Frost>> = Mutex::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);

impl Frost {
    /// `px`: the screen at `area` (left, top, right, bottom), 0x00RRGGBB.
    pub(super) fn new(area: [i32; 4], px: &[u32]) -> Option<Self> {
        let (sw, sh) = (area[2] - area[0], area[3] - area[1]);
        let (w, h) = (sw / STEP, sh / STEP);
        if w < 2 || h < 2 || px.len() < (sw * sh) as usize {
            return None;
        }
        let mut small = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            for x in 0..w {
                let mut sum = [0u32; 3];
                for sy in 0..STEP / 2 {
                    for sx in 0..STEP / 2 {
                        let p = px[((y * STEP + sy * 2) * sw + x * STEP + sx * 2) as usize];
                        for (s, k) in sum.iter_mut().zip([16, 8, 0]) {
                            *s += p >> k & 255;
                        }
                    }
                }
                small.push(sum.map(|v| v as f32 / (STEP * STEP / 4) as f32));
            }
        }
        for _ in 0..3 {
            small = smooth(&small, w, h, true);
            small = smooth(&small, w, h, false);
        }
        Some(Self { x: area[0], y: area[1], w, h, px: small })
    }

    /// The colour behind the screen pixel (x, y), 0x00RRGGBB.
    pub(super) fn at(&self, x: i32, y: i32) -> u32 {
        let f = |v: i32, from: i32, n: i32| (((v - from) as f32 + 0.5) / STEP as f32 - 0.5).clamp(0.0, (n - 1) as f32 - 0.001);
        let (fx, fy) = (f(x, self.x, self.w), f(y, self.y, self.h));
        let (ix, iy) = (fx as usize, fy as usize);
        let (kx, ky) = (fx - ix as f32, fy - iy as f32);
        let o = iy * self.w as usize + ix;
        let (a, b, c, d) = (self.px[o], self.px[o + 1], self.px[o + self.w as usize], self.px[o + self.w as usize + 1]);
        (0..3).fold(0, |out, i| {
            let (up, low) = (a[i] + (b[i] - a[i]) * kx, c[i] + (d[i] - c[i]) * kx);
            out << 8 | (up + (low - up) * ky) as u32
        })
    }
}

/// A box blur of 5 px along rows or columns.
fn smooth(px: &[[f32; 3]], w: i32, h: i32, along_row: bool) -> Vec<[f32; 3]> {
    let last = if along_row { w - 1 } else { h - 1 };
    (0..w * h).map(|i| {
        let (x, y) = (i % w, i / w);
        let mut sum = [0.0f32; 3];
        for d in -2..=2 {
            let v = (if along_row { x } else { y } + d).clamp(0, last);
            let p = px[(if along_row { y * w + v } else { v * w + x }) as usize];
            for k in 0..3 {
                sum[k] += p[k] / 5.0;
            }
        }
        sum
    }).collect()
}

pub(super) fn with<R>(f: impl FnOnce(Option<&Frost>) -> R) -> R {
    f(NOW.lock().unwrap_or_else(|e| e.into_inner()).as_ref())
}

pub(super) fn set(f: Option<Frost>) {
    *NOW.lock().unwrap_or_else(|e| e.into_inner()) = f;
}

/// Copies the screen before the first card shows: nothing of ours is in the way.
pub(super) unsafe fn begin(hwnd: HWND, area: [i32; 4]) {
    set(Frost::new(area, &crate::liquid::behind(hwnd, false, area)));
}

/// Copies it again on a thread of its own, without the cards themselves, and paints them once more.
pub(super) fn again(hwnd: HWND, area: [i32; 4]) {
    let id = hwnd as isize;
    crate::shared::spawn_one(&BUSY, move || unsafe {
        let px = crate::liquid::behind(id as HWND, true, area);
        if IsWindowVisible(id as HWND) != 0 {
            set(Frost::new(area, &px));
            PostMessageW(id as HWND, WM_TIMER, super::wnd::FRAME_TIMER, 0);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_colour_stays_and_an_edge_becomes_soft() {
        let area = [100, 50, 420, 210];
        let flat = Frost::new(area, &vec![0x204060; 320 * 160]).unwrap();
        for (x, y) in [(100, 50), (419, 209), (250, 100), (0, 0), (900, 900)] {
            let c = flat.at(x, y);
            assert!([16, 8, 0].iter().all(|&k| (c >> k & 255).abs_diff(0x204060 >> k & 255) <= 1), "{c:06x}");
        }
        let half: Vec<u32> = (0..320 * 160).map(|i| if i % 320 < 160 { 0 } else { 0xFFFFFF }).collect();
        let soft = Frost::new(area, &half).unwrap();
        let line: Vec<u32> = (100..420).map(|x| soft.at(x, 120) & 255).collect();
        assert!(line.windows(2).all(|p| p[0] <= p[1] && p[1] - p[0] < 20));
        assert!(line[0] < 4 && line[319] > 250);
        assert!(Frost::new([0, 0, 4, 4], &[0; 16]).is_none());
    }
}
