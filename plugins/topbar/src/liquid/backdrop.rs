//! The picture the glass bends: cut from the screen copy, with the screen's last pixels repeated where it runs past the
//! monitor's edge. The dock stands a few pixels above that edge: black there shone through its lower rim.

use super::capture::Area;

/// The part of `scene` that lies on the monitor (all of it when it lies on none).
pub(super) fn on_monitor(scene: Area, [l, t, r, b]: [i32; 4]) -> Area {
    let on = Area { left: scene.left.max(l), top: scene.top.max(t), right: scene.right.min(r), bottom: scene.bottom.min(b) };
    if on.left < on.right && on.top < on.bottom { on } else { scene }
}

/// `scene` as RGBA, averaged down by `f` to `lw` x `lh`. `px` is the copy of `cap`; only its part `on` is read, and what lies
/// past that shows its nearest pixel. A copy that is not there gives the plain `none` (0x00RRGGBB).
pub(super) fn cut(px: &[u32], cap: Area, scene: Area, on: Area, (lw, lh, f): (i32, i32, i32), none: u32) -> Vec<u8> {
    let cw = cap.right - cap.left;
    let (x0, x1) = (on.left.max(cap.left), on.right.min(cap.right) - 1);
    let (y0, y1) = (on.top.max(cap.top), on.bottom.min(cap.bottom) - 1);
    if x1 < x0 || y1 < y0 || px.len() != (cw * (cap.bottom - cap.top)) as usize {
        return [(none >> 16) as u8, (none >> 8) as u8, none as u8, 255].repeat((lw * lh) as usize);
    }
    let column: Vec<usize> = (0..lw * f).map(|x| ((scene.left + x).clamp(x0, x1) - cap.left) as usize).collect();
    let mut out = Vec::with_capacity((lw * lh * 4) as usize);
    let n = (f * f) as u32;
    for ly in 0..lh {
        let rows: Vec<&[u32]> = (0..f).map(|d| &px[(((scene.top + ly * f + d).clamp(y0, y1) - cap.top) * cw) as usize..][..cw as usize]).collect();
        for cell in column.chunks_exact(f as usize) {
            let (mut r, mut g, mut b) = (0, 0, 0);
            for p in rows.iter().flat_map(|row| cell.iter().map(|&x| row[x])) {
                r += p >> 16 & 255;
                g += p >> 8 & 255;
                b += p & 255;
            }
            out.extend([(r / n) as u8, (g / n) as u8, (b / n) as u8, 255]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAP: Area = Area { left: 10, top: 20, right: 14, bottom: 23 };

    fn copy() -> Vec<u32> { (0..12).map(|i| i * 0x01_0101 + 0x20_2020).collect() }

    #[test]
    fn past_the_screen_its_last_pixels_go_on() {
        let scene = Area { left: 8, top: 18, right: 16, bottom: 26 };
        let out = cut(&copy(), CAP, scene, CAP, (8, 8, 1), 0);
        let at = |x: i32, y: i32| out[((y * 8 + x) * 4) as usize] as u32 - 0x20;
        assert_eq!((at(0, 0), at(2, 2), at(5, 4), at(7, 7)), (0, 0, 11, 11));
        assert_eq!((at(3, 7), at(3, 4)), (9, 9), "the lowest row goes on below it");
        assert!(out.chunks(4).all(|p| p[0] >= 0x20 && p[3] == 255), "nothing black");
    }

    #[test]
    fn what_the_copy_has_of_another_monitor_stays_out() {
        let on = Area { right: 12, ..CAP };
        let out = cut(&copy(), CAP, CAP, on, (4, 3, 1), 0);
        assert_eq!([out[0], out[4], out[8], out[12]], [0x20, 0x21, 0x21, 0x21]);
        assert_eq!(on_monitor(CAP, [0, 0, 12, 100]), on);
        assert_eq!(on_monitor(CAP, [100, 100, 200, 200]), CAP);
    }

    #[test]
    fn halves_are_averaged_and_a_missing_copy_is_plain() {
        assert_eq!(cut(&copy(), CAP, CAP, CAP, (2, 1, 2), 0), [0x22, 0x22, 0x22, 255, 0x24, 0x24, 0x24, 255]);
        assert_eq!(cut(&[], CAP, CAP, CAP, (1, 1, 1), 0x1E1E22), [0x1E, 0x1E, 0x22, 255]);
    }
}
