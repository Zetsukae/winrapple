//! App icons on the desktop with one rounded shape, as on a Mac: a square icon loses its corners, an icon of any other shape
//! stands on a tile. Folders, files and the system icons keep their own shape.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use winrust_common::{desk_look::{Look, on}, style};

static ON: AtomicBool = AtomicBool::new(true);
/// Marks a system icon index whose picture is to be rounded: such a picture is kept beside the plain one.
const ROUNDED: i32 = 1 << 30;

/// Reads the choice again; true when it changed.
pub(crate) fn reload() -> bool {
    let now = on(Look::Rounded);
    ON.swap(now, Relaxed) != now
}

/// The picture for a desktop item called `name`: `icon`, marked when it is an app's.
pub(crate) fn index(name: &str, icon: i32) -> i32 {
    let app = crate::desk_arrow::is_shortcut_name(name) || name.to_ascii_lowercase().ends_with(".exe");
    if app && icon >= 0 && ON.load(Relaxed) && style::apple() && icon != crate::ui::finder::plain_folder() { icon | ROUNDED } else { icon }
}

/// The system's own index, and whether its picture is to be rounded.
pub(crate) fn split(icon: i32) -> (i32, bool) {
    if icon >= 0 { (icon & !ROUNDED, icon & ROUNDED != 0) } else { (icon, false) }
}

const SIDE: i32 = 256; // of the picture made here; it is scaled down afterwards
const EDGE: f32 = 14.0; // free space around the tile
const TILE: f32 = SIDE as f32 - 2.0 * EDGE;

/// How much of the pixel around (x, y) the shape covers, 0 to 1. `u` and `v` run from 0 to 1 over the tile.
fn cover(u: f32, v: f32) -> f32 {
    let r = 0.23;
    let d = |t: f32| ((t - 0.5).abs() - (0.5 - r)).max(0.0);
    (((r - d(u).hypot(d(v))) * TILE) + 0.5).clamp(0.0, 1.0)
}

/// The smallest rectangle around what can be seen (not a soft shadow): left, top, right, bottom.
fn bounds(w: i32, h: i32, px: &[u32]) -> Option<[i32; 4]> {
    let mut b = [w, h, 0, 0];
    for (i, _) in px.iter().enumerate().filter(|(_, p)| **p >> 24 > 96) {
        let (x, y) = (i as i32 % w, i as i32 / w);
        b = [b[0].min(x), b[1].min(y), b[2].max(x + 1), b[3].max(y + 1)];
    }
    (b[2] > b[0]).then_some(b)
}

/// The colour (alpha, red, green, blue; not premultiplied) between the pixels around (x, y).
fn sample(w: i32, h: i32, px: &[u32], x: f32, y: f32) -> [f32; 4] {
    let (x0, y0) = ((x - 0.5).floor(), (y - 0.5).floor());
    let (fx, fy) = (x - 0.5 - x0, y - 0.5 - y0);
    let mut c = [0.0; 4];
    for (dx, dy, k) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
        let p = px[((y0 as i32 + dy).clamp(0, h - 1) * w + (x0 as i32 + dx).clamp(0, w - 1)) as usize];
        let a = (p >> 24) as f32 * k;
        c[0] += a;
        for i in 1..4 {
            c[i] += (p >> (24 - 8 * i) & 255) as f32 * a;
        }
    }
    if c[0] > 0.0 {
        (1..4).for_each(|i| c[i] /= c[0]);
    }
    c
}

/// The rounded picture (0xAARRGGBB, not premultiplied) of an icon. None when there is nothing to see in it.
pub(crate) fn round(w: i32, h: i32, px: &[u32]) -> Option<(i32, i32, Vec<u32>)> {
    let [l, t, r, b] = bounds(w, h, px)?.map(|v| v as f32);
    let (bw, bh) = (r - l, b - t);
    // does the icon fill the shape by itself?
    let (mut inside, mut full, mut seen, mut light) = (0.0, 0.0, 0.0, 0.0);
    for i in 0..64 * 64 {
        let (u, v) = (((i % 64) as f32 + 0.5) / 64.0, ((i / 64) as f32 + 0.5) / 64.0);
        let c = sample(w, h, px, l + u * bw, t + v * bh);
        if cover(u, v) > 0.5 {
            inside += 1.0;
            full += f32::from(c[0] > 128.0);
        }
        seen += c[0];
        light += c[0] * (c[1] * 0.3 + c[2] * 0.59 + c[3] * 0.11);
    }
    let square = (bw / bh - 1.0).abs() < 0.06 && full / inside > 0.88; // a circle reaches 0.82
    // a white sign cannot be seen on a white tile
    let ground = |v: f32| if light / seen > 200.0 { [58.0 - 22.0 * v, 58.0 - 22.0 * v, 62.0 - 22.0 * v] } else { [255.0 - 14.0 * v, 255.0 - 14.0 * v, 255.0 - 11.0 * v] };
    let zoom = TILE * if square { 1.0 } else { 0.72 } / bw.max(bh);
    let mut out = vec![0u32; (SIDE * SIDE) as usize];
    for (i, o) in out.iter_mut().enumerate() {
        let (x, y) = ((i as i32 % SIDE) as f32 + 0.5, (i as i32 / SIDE) as f32 + 0.5);
        let (u, v) = ((x - EDGE) / TILE, (y - EDGE) / TILE);
        let shape = cover(u, v);
        if shape <= 0.0 {
            continue;
        }
        let (mut sx, mut sy) = ((x - SIDE as f32 / 2.0) / zoom + (l + r) / 2.0, (y - SIDE as f32 / 2.0) / zoom + (t + b) / 2.0);
        if square {
            (sx, sy) = (l + u.clamp(0.0, 1.0) * bw, t + v.clamp(0.0, 1.0) * bh);
        }
        let mut c = if sx < l || sy < t || sx > r || sy > b { [0.0; 4] } else { sample(w, h, px, sx, sy) };
        if !square {
            let (g, a) = (ground(v), c[0] / 255.0);
            c = [255.0, c[1] * a + g[0] * (1.0 - a), c[2] * a + g[1] * (1.0 - a), c[3] * a + g[2] * (1.0 - a)];
        }
        *o = ((c[0] * shape).round() as u32) << 24 | (c[1].round() as u32) << 16 | (c[2].round() as u32) << 8 | c[3].round() as u32;
    }
    Some((SIDE, SIDE, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(seen: impl Fn(i32, i32) -> bool, colour: u32) -> Vec<u32> {
        (0..64 * 64).map(|i| if seen(i % 64, i / 64) { 0xFF00_0000 | colour } else { 0 }).collect()
    }
    fn at(p: &[u32], x: i32, y: i32) -> u32 {
        p[(y * SIDE + x) as usize]
    }

    #[test]
    fn a_square_icon_fills_the_shape_and_loses_its_corners() {
        let out = round(64, 64, &picture(|x, y| x >= 8 && y >= 8 && x < 56 && y < 56, 0x0033_66CC)).unwrap().2;
        assert_eq!(at(&out, 128, 18), 0xFF33_66CC); // up to the edge, without the icon's own margin
        assert_eq!(at(&out, 18, 18) >> 24, 0);
        assert_eq!(at(&out, 4, 128) >> 24, 0);
    }

    #[test]
    fn any_other_shape_stands_on_a_tile_it_can_be_seen_on() {
        let round_sign = |x: i32, y: i32| (x - 32).pow(2) + (y - 32).pow(2) < 900;
        let out = round(64, 64, &picture(round_sign, 0x0020_2020)).unwrap().2;
        assert_eq!(at(&out, 128, 128), 0xFF20_2020);
        assert!(at(&out, 128, 20) & 0xFF > 240 && at(&out, 128, 20) >> 24 == 255); // a light tile
        assert_eq!(at(&out, 18, 18) >> 24, 0);
        let out = round(64, 64, &picture(round_sign, 0x00FF_FFFF)).unwrap().2;
        assert!(at(&out, 128, 20) & 0xFF < 80); // white on a dark one
        assert!(round(64, 64, &[0; 64 * 64]).is_none());
    }

    #[test]
    fn only_apps_are_marked() {
        assert_eq!(split(7), (7, false));
        assert_eq!(split(7 | ROUNDED), (7, true));
        assert_eq!(split(-1), (-1, false));
        assert_eq!(index("notes.txt", 7), 7);
        assert_eq!(index("App.lnk", -1), -1);
    }
}
