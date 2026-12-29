//! Draws a window's picture bent on its way to the dock: every pixel from its true place, with soft edges and smaller copies
//! of the picture where it gets small. Pure, for the tests.
use super::shape::Bend;

struct Level {
    w: usize,
    h: usize,
    px: Vec<u32>,
}

/// A picture with halves of itself, premultiplied BGRA.
pub struct Picture(Vec<Level>);

/// Both colour pairs of a pixel times `f` (0..=256).
fn times(c: u32, f: u32) -> u32 {
    let low = (((c & 0x00FF_00FF) * f) >> 8) & 0x00FF_00FF;
    let high = (((c >> 8) & 0x00FF_00FF) * f) & 0xFF00_FF00;
    low | high
}

/// `a` to `b`, `f` of 256.
fn blend(a: u32, b: u32, f: u32) -> u32 {
    let (g, half) = (256 - f, 0x0080_0080);
    let low = (((a & 0x00FF_00FF) * g + (b & 0x00FF_00FF) * f + half) >> 8) & 0x00FF_00FF;
    let high = ((a >> 8) & 0x00FF_00FF) * g + ((b >> 8) & 0x00FF_00FF) * f + half;
    low | (high & 0xFF00_FF00)
}

impl Level {
    fn half(&self) -> Level {
        let (w, h) = ((self.w / 2).max(1), (self.h / 2).max(1));
        let mut px = Vec::with_capacity(w * h);
        for y in 0..h {
            let (a, b) = (y * 2 * self.w, (y * 2 + 1).min(self.h - 1) * self.w);
            for x in 0..w {
                let (l, r) = (x * 2, (x * 2 + 1).min(self.w - 1));
                px.push(blend(blend(self.px[a + l], self.px[a + r], 128), blend(self.px[b + l], self.px[b + r], 128), 128));
            }
        }
        Level { w, h, px }
    }

    /// The two rows around `v` (0..1) and the share of the second.
    fn rows(&self, v: f32) -> (&[u32], &[u32], u32) {
        let y = (v * self.h as f32 - 0.5).clamp(0.0, (self.h - 1) as f32);
        let y = (y * 256.0 + 0.5) as usize; // to the nearest share: a picture in its place stays as it is
        let (i, f) = (y >> 8, (y & 255) as u32);
        let j = (i + 1).min(self.h - 1);
        (&self.px[i * self.w..][..self.w], &self.px[j * self.w..][..self.w], f)
    }
}

fn pick((a, b, f): (&[u32], &[u32], u32), u: f32) -> u32 {
    let x = (u * a.len() as f32 - 0.5).clamp(0.0, (a.len() - 1) as f32);
    let x = (x * 256.0 + 0.5) as usize;
    let (i, g) = (x >> 8, (x & 255) as u32);
    let j = (i + 1).min(a.len() - 1);
    let (p, q) = (a[i], b[i]);
    if f | g == 0 {
        return p;
    }
    blend(blend(p, a[j], g), blend(q, b[j], g), f)
}

impl Picture {
    /// `px` without alpha; its corners get round by `radius`.
    pub fn new(w: usize, h: usize, mut px: Vec<u32>, radius: f32) -> Picture {
        for p in &mut px {
            *p |= 0xFF00_0000;
        }
        let n = (radius.ceil() as usize).min(w / 2).min(h / 2);
        for y in 0..n {
            for x in 0..n {
                let (dx, dy) = (radius - x as f32 - 0.5, radius - y as f32 - 0.5);
                let keep = ((radius + 0.5 - dx.hypot(dy)).clamp(0.0, 1.0) * 256.0) as u32;
                for i in [y * w + x, y * w + w - 1 - x, (h - 1 - y) * w + x, (h - 1 - y) * w + w - 1 - x] {
                    px[i] = times(px[i], keep);
                }
            }
        }
        let mut all = vec![Level { w, h, px }];
        while all.len() < 7 && all.last().is_some_and(|l| l.w.min(l.h) > 3) {
            all.push(all[all.len() - 1].half());
        }
        Picture(all)
    }

    pub fn pixels(&self) -> usize {
        self.0[0].px.len()
    }

    /// One row of the sheet, `y` its middle on the screen, `left` the screen's place of its first pixel.
    fn row(&self, b: &Bend, y: f32, left: f32, opacity: f32, out: &mut [u32]) {
        let (top, bottom) = b.ends();
        let inside = (y + 0.5).min(bottom) - (y - 0.5).max(top);
        if inside <= 0.0 {
            return;
        }
        let (l, r, v) = b.row(y.clamp(top, bottom));
        let (l, r) = (l - left, r - left);
        if r - l < 0.5 {
            return;
        }
        let small = (self.0[0].w as f32 / (r - l)).max(self.0[0].h as f32 / (bottom - top).max(1.0));
        let lod = (small.max(1.0).log2() - 0.25).clamp(0.0, (self.0.len() - 1) as f32);
        let (i, f) = (lod as usize, (lod.fract() * 256.0) as u32);
        let (near, far) = (self.0[i].rows(v), self.0[(i + 1).min(self.0.len() - 1)].rows(v));
        let whole = inside.min(1.0) * opacity * 256.0;
        let end = (r.ceil().max(0.0) as usize).min(out.len());
        let step = 1.0 / (r - l);
        for (x, to) in out.iter_mut().enumerate().take(end).skip(l.max(0.0) as usize) {
            let u = (x as f32 + 0.5 - l) * step;
            let mut c = pick(near, u);
            if f > 5 {
                c = blend(c, pick(far, u), f);
            }
            let edge = ((x + 1) as f32).min(r) - (x as f32).max(l);
            let keep = (whole * edge.clamp(0.0, 1.0) + 0.5) as u32;
            *to = if keep >= 256 { c } else { times(c, keep) };
        }
    }

    /// Fills the rows of `out` (`w` wide, its corner at `at` on the screen) that start with `first`.
    pub fn draw(&self, b: &Bend, opacity: f32, at: (i32, i32), w: usize, first: usize, out: &mut [u32]) {
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 8);
        let part = (out.len() / w).div_ceil(threads).max(16);
        std::thread::scope(|s| {
            for (i, rows) in out.chunks_mut(part * w).enumerate() {
                let work = move || {
                    for (y, row) in rows.chunks_exact_mut(w).enumerate() {
                        row.fill(0);
                        self.row(b, (at.1 + (first + i * part + y) as i32) as f32 + 0.5, at.0 as f32, opacity, row);
                    }
                };
                s.spawn(work);
            }
        });
    }
}
