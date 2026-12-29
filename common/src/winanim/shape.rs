//! Where the strips of a window's picture are at each moment. Pure, for the tests.
use windows_sys::Win32::Foundation::RECT;

/// A band of the picture, its rows `from`, and where it is shown.
#[derive(Clone, Copy)]
pub struct Strip {
    pub from: (i32, i32),
    pub to: RECT,
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Slow, fast, slow.
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `a` on its way to `b`.
pub fn scaled(a: RECT, b: RECT, t: f32) -> RECT {
    let m = |a: i32, b: i32| mix(a as f32, b as f32, t).round() as i32;
    RECT { left: m(a.left, b.left), top: m(a.top, b.top), right: m(a.right, b.right), bottom: m(a.bottom, b.bottom) }
}

/// The window `w`, whose picture has `rows` rows, on its way into `icon`: at 0 in its place, at 1 gone. First the side next to
/// the dock is drawn to the icon, then the rest slides after it along two curves. Beside a dock at the left or right it shrinks.
pub fn genie(w: RECT, icon: RECT, t: f32, n: usize, rows: i32) -> Vec<Strip> {
    let row = |i: usize| (i as i64 * rows as i64 / n as i64) as i32;
    let down = icon.top >= w.bottom - (w.bottom - w.top) / 4;
    let up = icon.bottom <= w.top + (w.bottom - w.top) / 4;
    if !down && !up {
        let r = scaled(w, icon, smooth(t));
        let at = |i: usize| r.top + ((r.bottom - r.top) as i64 * i as i64 / n as i64) as i32;
        return (0..n).map(|i| Strip { from: (row(i), row(i + 1)), to: RECT { top: at(i), bottom: at(i + 1), ..r } }).collect();
    }
    // counted from the far side of the window (0) to the far side of the icon
    let far = if down { w.top } else { w.bottom } as f32;
    let sign = if down { 1.0 } else { -1.0 };
    let high = (w.bottom - w.top) as f32;
    let goal = (if down { icon.top } else { icon.bottom } as f32 - far) * sign; // the icon's near side
    let end = goal + (icon.bottom - icon.top) as f32;
    let bend = smooth(t / 0.5);
    let head = mix(high, end, smooth(t / 0.55)); // the side next to the dock
    let tail = mix(0.0, goal, smooth((t - 0.22) / 0.78).powf(1.25));
    let side = |y: f32, a: i32, b: i32| mix(a as f32, b as f32, smooth(y / goal.max(1.0)) * bend);
    let line = |i: usize| mix(tail, head.max(tail), i as f32 / n as f32);
    (0..n)
        .map(|i| {
            let (a, b) = (line(i), line(i + 1));
            let mid = (a + b) / 2.0;
            let (ya, yb) = ((far + a * sign).round() as i32, (far + b * sign).round() as i32);
            let from = if down { (row(i), row(i + 1)) } else { (rows - row(i + 1), rows - row(i)) };
            let to = RECT { left: side(mid, w.left, icon.left).round() as i32, top: ya.min(yb), right: side(mid, w.right, icon.right).round() as i32, bottom: ya.max(yb) };
            Strip { from, to }
        })
        .collect()
}
