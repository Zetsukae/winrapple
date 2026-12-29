//! One shape for every app icon of the dock: icons that are a square tile already are cut to the same rounded tile, any
//! other shape (a folder, a circle, a sheet) stands on a plain one, as on a Mac. Pixels only, free of Windows calls.

/// Corner radius and the longest side of a shape on a plain tile, parts of the tile's side.
const ROUND: f32 = 0.225;
const GLYPH: f32 = 0.74;

/// Straight-alpha BGRA pixels, `w` by `h`.
pub(crate) struct Px<'a> {
    pub(crate) px: &'a [u8],
    pub(crate) w: i32,
    pub(crate) h: i32,
}

/// What of the picture can be seen: left, top, right, bottom.
type Bounds = (i32, i32, i32, i32);

impl Px<'_> {
    fn at(&self, x: i32, y: i32) -> [f32; 4] {
        let o = ((y * self.w + x) * 4) as usize;
        [0, 1, 2, 3].map(|i| self.px[o + i] as f32)
    }

    /// Shadows and glows around a shape do not count.
    fn bounds(&self) -> Option<Bounds> {
        let mut b = (self.w, self.h, 0, 0);
        for y in 0..self.h {
            for x in 0..self.w {
                if self.at(x, y)[3] > 110.0 {
                    b = (b.0.min(x), b.1.min(y), b.2.max(x + 1), b.3.max(y + 1));
                }
            }
        }
        (b.2 > b.0 && b.3 > b.1).then_some(b)
    }

    /// The mean of a rectangle given in fractions of pixels: colour with alpha multiplied in, and alpha (0..255).
    fn mean(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> [f32; 4] {
        let (mut sum, mut area) = ([0.0f32; 4], 0.0f32);
        for y in y0.floor() as i32..y1.ceil() as i32 {
            let ky = (y1.min(y as f32 + 1.0) - y0.max(y as f32)).max(0.0);
            for x in x0.floor() as i32..x1.ceil() as i32 {
                let k = ky * (x1.min(x as f32 + 1.0) - x0.max(x as f32)).max(0.0);
                area += k;
                if x < 0 || y < 0 || x >= self.w || y >= self.h {
                    continue;
                }
                let c = self.at(x, y);
                for i in 0..3 {
                    sum[i] += k * c[i] * c[3] / 255.0;
                }
                sum[3] += k * c[3];
            }
        }
        sum.map(|v| v / area.max(1e-6))
    }

    /// The first solid colour on the way from a corner of `b` to its middle.
    fn corner(&self, b: Bounds, right: bool, bottom: bool) -> [f32; 3] {
        let side = (b.2 - b.0).min(b.3 - b.1);
        for i in side / 16..side / 2 {
            let c = self.at(if right { b.2 - 1 - i } else { b.0 + i }, if bottom { b.3 - 1 - i } else { b.1 + i });
            if c[3] > 250.0 {
                return [c[0], c[1], c[2]];
            }
        }
        [255.0; 3]
    }
}

/// Whether the picture is a tile of its own: as wide as high and filled up to its corners.
fn is_tile(p: &Px, b: Bounds) -> bool {
    let (w, h) = (b.2 - b.0, b.3 - b.1);
    if (w - h).abs() * 12 > w.max(h) {
        return false;
    }
    let solid = (b.1..b.3).flat_map(|y| (b.0..b.2).map(move |x| (x, y))).filter(|&(x, y)| p.at(x, y)[3] > 110.0).count();
    solid as f32 >= 0.88 * (w * h) as f32
}

/// How much of the pixel belongs to the rounded tile, 0..1.
fn cover(x: i32, y: i32, n: i32) -> f32 {
    let (half, r) = (n as f32 / 2.0, n as f32 * ROUND);
    let q = |v: i32| (v as f32 + 0.5 - half).abs() - half + r;
    let (qx, qy) = (q(x), q(y));
    let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
    (0.5 - d).clamp(0.0, 1.0)
}

/// `p` as a rounded tile `n` px wide, straight-alpha BGRA. None for a picture with nothing on it.
pub(crate) fn tile(p: &Px, n: i32) -> Option<Vec<u8>> {
    let b = p.bounds()?;
    let (bw, bh) = ((b.2 - b.0) as f32, (b.3 - b.1) as f32);
    let full = is_tile(p, b);
    let nf = n as f32;
    // px of the picture per px of the tile; a small picture is not blown up to more than twice its size
    let (kx, ky) = if full { (bw / nf, bh / nf) } else { let k = (bw.max(bh) / (nf * GLYPH)).max(0.5); (k, k) };
    let (mx, my) = ((b.0 + b.2) as f32 / 2.0, (b.1 + b.3) as f32 / 2.0);
    let corners = [(false, false), (true, false), (false, true), (true, true)].map(|(r, d)| p.corner(b, r, d));
    // a shape that is nearly white stands on a dark tile
    let ink = p.mean(b.0 as f32, b.1 as f32, b.2 as f32, b.3 as f32);
    let pale = (ink[0] * 0.114 + ink[1] * 0.587 + ink[2] * 0.299) > 0.84 * ink[3];
    let (top, low) = if pale { ([72.0, 66.0, 66.0], [44.0, 40.0, 40.0]) } else { ([255.0; 3], [238.0, 233.0, 232.0]) };
    let mut out = vec![0u8; (n * n * 4) as usize];
    for y in 0..n {
        for x in 0..n {
            let a = cover(x, y, n);
            if a <= 0.0 {
                continue;
            }
            let (sx, sy) = (mx + (x as f32 - nf / 2.0) * kx, my + (y as f32 - nf / 2.0) * ky);
            let c = p.mean(sx, sy, sx + kx, sy + ky);
            let ground = if full {
                corners[(x >= n / 2) as usize + 2 * (y >= n / 2) as usize]
            } else {
                let t = y as f32 / nf;
                [0, 1, 2].map(|i| top[i] + (low[i] - top[i]) * t)
            };
            let o = ((y * n + x) * 4) as usize;
            for i in 0..3 {
                out[o + i] = (c[i] + ground[i] * (1.0 - c[3] / 255.0)).round().clamp(0.0, 255.0) as u8;
            }
            out[o + 3] = (a * 255.0).round() as u8;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(n: i32, f: impl Fn(i32, i32) -> [u8; 4]) -> Vec<u8> {
        (0..n * n).flat_map(|i| f(i % n, i / n)).collect()
    }

    fn at(t: &[u8], n: i32, x: i32, y: i32) -> [u8; 4] {
        let o = ((y * n + x) * 4) as usize;
        [t[o], t[o + 1], t[o + 2], t[o + 3]]
    }

    #[test]
    fn a_square_with_air_around_it_fills_the_tile() {
        let red = [10, 20, 200, 255];
        let px = picture(64, |x, y| if (8..56).contains(&x) && (8..56).contains(&y) { red } else { [0; 4] });
        let t = tile(&Px { px: &px, w: 64, h: 64 }, 40).unwrap();
        for (x, y) in [(20, 0), (0, 20), (39, 20), (20, 39), (20, 20)] {
            assert_eq!(at(&t, 40, x, y), red, "{x} {y}");
        }
        assert_eq!(at(&t, 40, 0, 0)[3], 0, "round corners");
    }

    #[test]
    fn a_rounder_tile_has_its_corners_filled_with_its_own_colour() {
        let px = picture(64, |x, y| { let q = |v: i32| (v - 31).abs() - 11; let (a, b) = (q(x).max(0), q(y).max(0)); if a * a + b * b <= 400 { [90, 90, 90, 255] } else { [0; 4] } });
        let t = tile(&Px { px: &px, w: 64, h: 64 }, 40).unwrap();
        assert!(t.chunks_exact(4).all(|p| p[3] == 0 || p[..3].iter().all(|&v| v.abs_diff(90) < 2)));
    }

    #[test]
    fn other_shapes_stand_in_the_middle_of_a_plain_tile() {
        let blue = [200, 60, 10, 255];
        // a wide sheet and a circle
        let sheet = picture(64, |_, y| if (20..44).contains(&y) { blue } else { [0; 4] });
        let circle = picture(64, |x, y| if (x - 32) * (x - 32) + (y - 32) * (y - 32) < 900 { blue } else { [0; 4] });
        for px in [sheet, circle] {
            let t = tile(&Px { px: &px, w: 64, h: 64 }, 50).unwrap();
            assert_eq!(at(&t, 50, 25, 25), blue);
            for (x, y) in [(25, 1), (1, 25), (48, 25), (25, 48)] {
                let c = at(&t, 50, x, y);
                assert!(c[..3].iter().all(|&v| v > 225) && c[3] == 255, "{c:?}");
            }
        }
    }

    #[test]
    fn a_white_shape_gets_a_dark_tile_and_an_empty_picture_none() {
        let px = picture(32, |x, _| if (12..20).contains(&x) { [255; 4] } else { [0; 4] });
        let t = tile(&Px { px: &px, w: 32, h: 32 }, 32).unwrap();
        assert!(at(&t, 32, 2, 16)[0] < 90);
        assert!(tile(&Px { px: &[0; 64], w: 4, h: 4 }, 32).is_none());
    }
}
