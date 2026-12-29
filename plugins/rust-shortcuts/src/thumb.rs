//! The thin scroll thumb at the right of the list: a window with round corners has no modern scroll bar of Windows' own.
use crate::state::*;
use windows_sys::Win32::Foundation::RECT;

/// Width of the strip that answers the pointer, logical px.
const STRIP: i32 = 13;

/// The thumb (device px) of a list scrolled by `scroll` of `limit`, with `page` in view (logical px); None when all fits.
fn thumb(scroll: i32, (page, limit): (i32, i32), cw: i32, ch: i32, dpi: i32) -> Option<RECT> {
    let p = |v: i32| v * dpi / 96;
    let (top, len) = (p(HEAD_H + 6), ch - p(HEAD_H + FOOT_H + 12));
    if limit <= 0 || len <= p(40) {
        return None;
    }
    let h = ((len as i64 * page.max(1) as i64 / (page.max(1) + limit) as i64) as i32).max(p(36));
    let y = top + ((len - h) as i64 * scroll.clamp(0, limit) as i64 / limit as i64) as i32;
    Some(RECT { left: cw - p(9), top: y, right: cw - p(4), bottom: y + h })
}

fn bounds(a: &App, ch: i32) -> (i32, i32) {
    scroll_bounds(&visible_items(a), (ch as f64 * 96.0 / a.dpi as f64).round() as i32)
}

pub(crate) fn rect(a: &App, cw: i32, ch: i32) -> Option<RECT> {
    thumb(a.scroll, bounds(a, ch), cw, ch, a.dpi)
}

/// A press at the client point: takes the thumb, or turns a page towards the pointer. False when it is not on the strip.
pub(crate) fn press(a: &mut App, cw: i32, ch: i32, x: i32, y: i32) -> bool {
    let Some(r) = rect(a, cw, ch) else { return false };
    let p = |v: i32| v * a.dpi / 96;
    if x < cw - p(STRIP) || y < p(HEAD_H) || y >= ch - p(FOOT_H) {
        return false;
    }
    if y >= r.top && y < r.bottom {
        a.thumb = Some(y - r.top);
    } else {
        let (page, limit) = bounds(a, ch);
        a.scroll = (a.scroll + if y < r.top { -page } else { page }).clamp(0, limit);
    }
    true
}

/// The held thumb follows the pointer; false when none is held.
pub(crate) fn drag(a: &mut App, cw: i32, ch: i32, y: i32) -> bool {
    let Some(grab) = a.thumb else { return false };
    let all = bounds(a, ch);
    let Some(r) = thumb(0, all, cw, ch, a.dpi) else { return false };
    let run = (ch - (HEAD_H + FOOT_H + 12) * a.dpi / 96 - (r.bottom - r.top)).max(1);
    a.scroll = ((y - grab - r.top) as i64 * all.1 as i64 / run as i64).clamp(0, all.1 as i64) as i32;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thumb_runs_from_the_first_row_to_the_last() {
        for dpi in [96, 144, 192] {
            let mut a = App { dpi, show_all: true, ..App::default() };
            let (cw, ch) = (940 * dpi / 96, 620 * dpi / 96);
            let limit = bounds(&a, ch).1;
            let first = rect(&a, cw, ch).unwrap();
            assert!(!press(&mut a, cw, ch, cw / 2, first.top + 2));
            assert!(press(&mut a, cw, ch, cw - 5, first.top + 2) && drag(&mut a, cw, ch, ch * 2));
            assert_eq!(a.scroll, limit);
            assert!(rect(&a, cw, ch).unwrap().bottom <= ch - FOOT_H * dpi / 96);
            assert!(drag(&mut a, cw, ch, -50));
            assert_eq!(a.scroll, 0);
            a.thumb = None;
            assert!(press(&mut a, cw, ch, cw - 5, first.bottom + 5) && a.scroll > 0 && a.thumb.is_none());
        }
    }
}
