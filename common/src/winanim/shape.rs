//! Where a window's picture is at each moment. Pure, for the tests.
use windows_sys::Win32::Foundation::RECT;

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

/// The shape of a window on its way into its icon.
#[derive(Clone, Copy)]
pub enum Bend {
    /// Left, top, right, bottom.
    Flat([f32; 4]),
    /// Counted from the far side of the window (0) towards the icon, whose near side is at `goal`.
    Fold { far: f32, sign: f32, goal: f32, tail: f32, head: f32, bend: f32, window: (f32, f32), icon: (f32, f32) },
}

/// The window `w` on its way into `icon`: at 0 in its place, at 1 gone. First the side next to the dock is drawn to the icon,
/// then the rest slides after it along two curves. Beside a dock at the left or right it shrinks.
pub fn genie(w: RECT, icon: RECT, t: f32) -> Bend {
    let quarter = (w.bottom - w.top) / 4;
    let down = icon.top >= w.bottom - quarter;
    if !down && icon.bottom > w.top + quarter {
        let m = |a: i32, b: i32| mix(a as f32, b as f32, smooth(t));
        return Bend::Flat([m(w.left, icon.left), m(w.top, icon.top), m(w.right, icon.right), m(w.bottom, icon.bottom)]);
    }
    let far = if down { w.top } else { w.bottom } as f32;
    let sign = if down { 1.0 } else { -1.0 };
    let goal = (if down { icon.top } else { icon.bottom } as f32 - far) * sign;
    let head = mix((w.bottom - w.top) as f32, goal + (icon.bottom - icon.top) as f32, smooth(t / 0.55)); // the side next to the dock
    let tail = mix(0.0, goal, smooth((t - 0.22) / 0.78).powf(1.25));
    let bend = smooth(t / 0.5);
    Bend::Fold { far, sign, goal, tail, head: head.max(tail), bend, window: (w.left as f32, w.right as f32), icon: (icon.left as f32, icon.right as f32) }
}

impl Bend {
    /// Its first and last row.
    pub fn ends(&self) -> (f32, f32) {
        match *self {
            Bend::Flat([_, top, _, bottom]) => (top, bottom),
            Bend::Fold { far, sign, tail, head, .. } => {
                let (a, b) = (far + tail * sign, far + head * sign);
                (a.min(b), a.max(b))
            }
        }
    }

    /// Left and right side at `y`, and which part of the picture's height (0..1) is there.
    pub fn row(&self, y: f32) -> (f32, f32, f32) {
        match *self {
            Bend::Flat([left, top, right, bottom]) => (left, right, (y - top) / (bottom - top).max(0.01)),
            Bend::Fold { far, sign, goal, tail, head, bend, window, icon } => {
                let d = (y - far) * sign;
                let k = smooth(d / goal.max(1.0)) * bend;
                let v = (d - tail) / (head - tail).max(0.01);
                (mix(window.0, icon.0, k), mix(window.1, icon.1, k), if sign > 0.0 { v } else { 1.0 - v })
            }
        }
    }
}
