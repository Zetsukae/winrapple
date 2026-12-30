//! The card of Quick Look, in units of 1/96 inch from its corner.
#![allow(unsafe_op_in_unsafe_fn)]
use super::load::{Body, COLUMNS, Found};
use crate::desk_widgets::canvas::Canvas;
use windows_sys::Win32::Graphics::Gdi::{DT_CENTER, DT_LEFT, DT_RIGHT};

/// The strip with the name.
pub(super) const HEAD: i32 = 42;
/// Around a picture.
const PAD: i32 = 10;
/// Under a video, for the line with its time.
pub(super) const FOOT: i32 = 34;
/// Around a text, and the height of its lines.
const SIDE: i32 = 22;
const LINE: i32 = 18;
/// Consolas is 0.55 of its height wide.
const FONT: i32 = 13;
pub(super) const ICON: i32 = 128;
const RADIUS: f32 = 18.0;

pub(super) struct Card {
    pub(super) size: (i32, i32),
    /// The picture's own size on the card.
    picture: (i32, i32),
    /// Lines of a text that fit.
    pub(super) rows: usize,
}

/// `max`: the room on the screen; `scale`: pixels of a unit, a picture is never drawn bigger than it is.
pub(super) fn measure(body: &Body, video: bool, max: (i32, i32), scale: f32) -> Card {
    match body {
        Body::Picture(w, h, _) => {
            let (w, h, foot) = (*w as f32 / scale, *h as f32 / scale, if video { FOOT } else { PAD });
            let k = ((max.0 - 2 * PAD) as f32 / w).min((max.1 - HEAD - foot) as f32 / h).min(1.0);
            let picture = ((w * k).round().max(1.0) as i32, (h * k).round().max(1.0) as i32);
            Card { size: ((picture.0 + 2 * PAD).max(300), (picture.1 + HEAD + foot).max(160)), picture, rows: 0 }
        }
        Body::Text(lines) => {
            let rows = lines.len().clamp(8, ((max.1.min(820) - HEAD - SIDE) / LINE).max(8) as usize);
            Card { size: (COLUMNS as i32 * FONT * 55 / 100 + 2 * SIDE + 6, HEAD + rows as i32 * LINE + SIDE), picture: (0, 0), rows }
        }
        Body::Icon(..) => Card { size: (460, HEAD + ICON + 34), picture: (ICON, ICON), rows: 0 },
    }
}

/// Where a picture is: x, y, width, height.
pub(super) fn picture_at(card: &Card, video: bool) -> (i32, i32, i32, i32) {
    let foot = if video { FOOT } else { PAD };
    ((card.size.0 - card.picture.0) / 2, HEAD + (card.size.1 - HEAD - foot - card.picture.1) / 2, card.picture.0, card.picture.1)
}

/// The line of a video: from and to which x.
pub(super) fn line_at(w: i32) -> (i32, i32) { (62, w - 62) }

/// The middle of the round button that closes the card.
pub(super) fn close_at(w: i32) -> (i32, i32) {
    (w - 23, HEAD / 2)
}

pub(super) struct Texts { pub(super) name: String, pub(super) kind: String, pub(super) size: String, pub(super) date: String, pub(super) time: Option<(i64, i64)> }

pub(super) unsafe fn paint(c: &Canvas, card: &Card, found: &Found, t: &Texts, first: usize, light: bool, hot: bool) {
    let (w, h) = (card.size.0 as f32, card.size.1 as f32);
    let [ground, ink, dim, button] = if light { [0xFCF6_F6F8, 0xFF1C_1C1E, 0xFF6E_6E73, 0x1400_0000] } else { [0xFC24_2426, 0xFFF5_F5F7, 0xFF98_989F, 0x24FF_FFFF] };
    c.card(w, h, RADIUS, ground);
    let (x, y) = close_at(card.size.0);
    let (x, y) = (x as f32, y as f32);
    c.dot(x, y, 11.0, if hot { button.saturating_add(0x1400_0000) } else { button });
    c.line((x - 3.6, y - 3.6), (x + 3.6, y + 3.6), 1.4, ink);
    c.line((x - 3.6, y + 3.6), (x + 3.6, y - 3.6), 1.4, ink);
    let head = |s: &str| c.text(s, [44.0, 0.0, w - 88.0, HEAD as f32], (13, 600), ink, DT_CENTER);
    match &found.body {
        Body::Picture(pw, ph, px) => {
            head(&t.name);
            let (ix, iy, iw, ih) = picture_at(card, found.video);
            let [ix, iy, iw, ih] = [ix, iy, iw, ih].map(|v| v as f32);
            c.picture((*pw, *ph, px), [ix, iy, iw, ih], if iw > 60.0 && ih > 60.0 { 9.0 } else { 0.0 });
            if let Some((at, all)) = t.time.filter(|_| found.video) {
                let ((from, to), y) = (line_at(card.size.0), h - FOOT as f32 / 2.0);
                let (from, long) = (from as f32, (to - from) as f32);
                let part = long * (at as f32 / all as f32).clamp(0.0, 1.0);
                c.round(from, y - 2.0, long, 4.0, 2.0, dim & 0x00FF_FFFF | 0x5000_0000);
                c.round(from, y - 2.0, part.max(4.0), 4.0, 2.0, ink);
                c.dot(from + part, y, 6.0, ink);
                c.text(&winrust_common::media::clock(at), [8.0, y - 10.0, from - 18.0, 20.0], (11, 400), dim, DT_RIGHT);
                c.text(&winrust_common::media::clock(all), [from + long + 10.0, y - 10.0, 46.0, 20.0], (11, 400), dim, DT_LEFT);
            }
        }
        Body::Text(lines) => {
            head(&t.name);
            for (i, line) in lines.iter().skip(first).take(card.rows).enumerate() {
                c.mono(line, [SIDE as f32, (HEAD + i as i32 * LINE) as f32, w - 2.0 * SIDE as f32 + 10.0, LINE as f32], FONT, ink);
            }
            if lines.len() > card.rows {
                let (room, all) = ((card.rows as i32 * LINE) as f32, lines.len() as f32);
                let bar = (room * card.rows as f32 / all).max(28.0);
                let at = (room - bar) * first as f32 / (all - card.rows as f32);
                c.round(w - 9.0, HEAD as f32 + at, 4.0, bar, 2.0, dim & 0x00FF_FFFF | 0x8000_0000);
            }
        }
        Body::Icon(px, icon) => {
            c.picture((*px, *px, icon), [24.0, HEAD as f32 - 2.0, ICON as f32, ICON as f32], 0.0);
            let x = 24.0 + ICON as f32 + 22.0;
            let at = |y: f32, high: f32| [x, HEAD as f32 + y, w - x - 22.0, high];
            c.text(&t.name, at(14.0, 28.0), (19, 600), ink, DT_LEFT);
            let mut y = 46.0;
            for s in [&t.kind, &t.size, &t.date].into_iter().filter(|s| !s.is_empty()) {
                c.text(s, at(y, 20.0), (13, 400), dim, DT_LEFT);
                y += 21.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_fits_the_screen_and_never_blows_a_picture_up() {
        let max = (1300, 760);
        for (w, h) in [(4000, 3000), (200, 5000), (9000, 40), (1, 1), (16, 16)] {
            for video in [false, true] {
                let c = measure(&Body::Picture(w, h, vec![]), video, max, 2.0);
                assert!(c.size.0 <= max.0 && c.size.1 <= max.1, "{w}x{h}: {:?}", c.size);
                let (x, y, wide, high) = picture_at(&c, video);
                assert!(x >= 0 && y >= HEAD && x + wide <= c.size.0 && y + high <= c.size.1, "{w}x{h}: {x} {y}");
            }
            let c = measure(&Body::Picture(w, h, vec![]), false, max, 2.0);
            assert!(c.picture.0 <= (w / 2).max(1) && c.picture.1 <= (h / 2).max(1) + 1, "{w}x{h}: {:?}", c.picture);
        }
        assert_eq!(measure(&Body::Text(vec![String::new(); 3]), false, max, 1.0).rows, 8);
        let long = measure(&Body::Text(vec![String::new(); 3000]), false, max, 1.0);
        assert!(long.size.1 <= max.1 && long.rows > 30);
    }
}
