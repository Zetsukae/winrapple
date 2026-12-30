//! The player in the round Apple look: the menus stand in the title bar, and one card under the picture holds the controls,
//! drawn like the bar's music panel. The other looks keep `layout` and `paint` as they are.
use super::gdip as g;
use super::paint::{inset, label};
use super::playlist::clock;
use super::state::*;
use crate::{draw, gui::*, theme};
use std::cell::Cell;
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::{
    style::{self, card, mix, pal},
    t,
};

const CARD: (i32, i32) = (640, 92); // at most this wide
const IN: i32 = 16; // from the card's edge to what is in it
const CLOCK: i32 = 58;

thread_local!(static BAR: Cell<isize> = const { Cell::new(0) }); // the menu bar, also while it is off the window

pub(super) fn on() -> bool {
    style::apple() && !style::style().square()
}

/// The menus go into the title bar where there is one, and off it for a full screen or another look. True when they are there.
pub(super) fn sync_menu(h: HWND) -> bool {
    let want = theme::one_bar() && FULL.get().is_none();
    unsafe {
        if want == GetMenu(h).is_null() {
            theme::hook(h);
            if BAR.get() == 0 {
                let bar = CreateMenu();
                let titles = TITLES.with_borrow(Clone::clone);
                MENUS.with_borrow(|menus| for (m, title) in menus.iter().zip(&titles) {
                    AppendMenuW(bar, MF_POPUP | MF_OWNERDRAW, *m as usize, theme::add_menu_label(title) as *const u16);
                });
                BAR.set(bar as isize);
                style::title_menu(h, &titles.iter().map(String::as_str).collect::<Vec<_>>());
            }
            SetMenu(h, if want { BAR.get() as HMENU } else { std::ptr::null_mut() });
        }
    }
    want
}

/// Puts the controls into their card at the bottom of the window; returns where the picture has to end.
pub(super) fn place(g: &mut Geom, cx: i32, cy: i32, pad: i32) -> i32 {
    let w = px(CARD.0).min(cx - 2 * pad);
    let (left, top) = ((cx - w) / 2, cy - pad - px(CARD.1));
    let c = r(left, top, left + w, cy - pad);
    let (row, line) = (top + px(32), top + px(70));
    let around = |x: i32, half: i32| r(x - half, row - half, x + half, row + half);
    let mid = cx / 2;
    g.card = c;
    g.play_btn = around(mid, px(22));
    g.prev_btn = around(mid - px(50), px(18));
    g.next_btn = around(mid + px(50), px(18));
    g.vol_icon = around(c.left + px(IN + 14), px(14));
    g.vol = r(g.vol_icon.right + px(6), row - px(12), g.vol_icon.right + px(6 + 84), row + px(12));
    g.trash_btn = around(c.right - px(IN + 14), px(14));
    g.open_btn = around(c.right - px(IN + 14 + 34), px(14));
    g.list_btn = around(c.right - px(IN + 14 + 68), px(14));
    g.seek = r(c.left + px(IN + CLOCK), line - px(12), c.right - px(IN + CLOCK), line + px(12));
    top - px(12)
}

/// A line that fills up, thicker under the pointer.
fn level(dc: HDC, rc: RECT, part: f32, hot: bool, back: u32) {
    let text = pal().text;
    let d = px(if hot { 7 } else { 5 });
    let y = (rc.top + rc.bottom - d) / 2;
    g::round_fill(dc, r(rc.left, y, rc.right, y + d), mix(back, text, 0.2), d);
    let end = rc.left + ((rc.right - rc.left) as f32 * part).round() as i32;
    if end > rc.left {
        g::round_fill(dc, r(rc.left, y, end.max(rc.left + d), y + d), mix(back, text, 0.85), d);
    }
}

/// The signs of the music panel: two heads back, play or pause, two heads on.
fn transport(dc: HDC, rc: RECT, part: Part, ink: u32) {
    let (x, y, s) = ((rc.left + rc.right) as f32 / 2.0, (rc.top + rc.bottom) as f32 / 2.0, px(120) as f32 / 100.0);
    if part == Part::Play && PLAYING.get() {
        for left in [-7.0, 2.0] {
            let at = (x + left * s).round() as i32;
            g::round_fill(dc, r(at, (y - 8.0 * s).round() as i32, at + (5.0 * s).round() as i32, (y + 8.0 * s).round() as i32), ink, (3.2 * s) as i32);
        }
        return;
    }
    // from its flat side to its tip
    let heads: &[(f32, f32, f32)] = match part {
        Part::Prev => &[(-0.5, -9.5, 5.5), (10.5, 1.5, 5.5)],
        Part::Next => &[(-10.5, -1.5, 5.5), (0.5, 9.5, 5.5)],
        _ => &[(-5.0, 7.5, 7.5)],
    };
    for &(flat, tip, half) in heads {
        g::poly(dc, &[(x + flat * s, y - half * s), (x + tip * s, y), (x + flat * s, y + half * s)], ink, s);
    }
}

pub(super) fn paint_controls(dc: HDC, geom: &Geom) {
    let c = pal();
    let back = card();
    g::round_fill(dc, geom.card, back, px(36));
    let (hot, pressed, drag) = UI.with_borrow(|u| (u.hot, u.pressed, u.drag));
    let ground = |part: Part, rc: RECT| {
        let on = if pressed == Some(part) { 0.2 } else if hot == part { 0.12 } else { return };
        g::circle(dc, (rc.left + rc.right) as f32 / 2.0, (rc.top + rc.bottom) as f32 / 2.0, (rc.right - rc.left) as f32, mix(back, c.text, on));
    };
    let file = current_file().is_some();
    for (part, rc) in [(Part::Prev, geom.prev_btn), (Part::Play, geom.play_btn), (Part::Next, geom.next_btn)] {
        ground(part, rc);
        transport(dc, rc, part, if file { c.text } else { mix(back, c.text, 0.35) });
    }
    let (vol, len) = (volume(), DUR.get());
    for (part, rc, sign, lit) in [
        (Part::Speaker, geom.vol_icon, if vol > 0.0 { "\u{E767}" } else { "\u{E74F}" }, true),
        (Part::List, geom.list_btn, "\u{E8FD}", true),
        (Part::Open, geom.open_btn, "\u{ED25}", true),
        (Part::Trash, geom.trash_btn, "\u{E74D}", file),
    ] {
        ground(part, rc);
        let ink = if part == Part::List && geom.list_shown { c.accent } else { mix(back, c.text, if lit { 0.85 } else { 0.35 }) };
        draw::glyph(dc, sign, rc, ink, 11);
    }
    level(dc, geom.vol, vol, hot == Part::Volume || drag == Some(Part::Volume), back);
    level(dc, geom.seek, PROG.get().clamp(0.0, 1.0), len > 0 && (hot == Part::Seek || drag == Some(Part::Seek)), back);
    // whole seconds, so that both clocks move at once
    let left = (len / TICKS - POS.get() / TICKS).max(0) * TICKS;
    let side = |from: i32, to: i32| r(from, geom.seek.top, to, geom.seek.bottom);
    let small = DT_VCENTER | DT_SINGLELINE;
    label(dc, &clock(POS.get()), side(geom.card.left + px(IN + 4), geom.seek.left), c.dim, 9, 400, DT_LEFT | small);
    label(dc, &format!("-{}", clock(left)), side(geom.seek.right, geom.card.right - px(IN + 4)), c.dim, 9, 400, DT_RIGHT | small);
}

/// The button of the empty window.
fn open_pill(rc: RECT) -> RECT {
    let (x, y) = (rc.right / 2, rc.bottom / 2 + px(86));
    r(x - px(62), y - px(16), x + px(62), y + px(16))
}

pub(super) fn on_open_pill(rc: RECT, at: (i32, i32)) -> bool {
    on() && SCREEN.with_borrow(|s| *s == ScreenKind::Empty) && draw::inside(&open_pill(rc), at)
}

/// Nothing open yet, or the piece of music that plays. The film paints itself.
pub(super) fn paint_stage(dc: HDC, rc: RECT, kind: &ScreenKind) {
    let c = pal();
    draw::fill(dc, &rc, c.bg);
    let (x, y) = (rc.right / 2, rc.bottom / 2);
    let line = |s: &str, top: i32, ink: u32, pt: i32, weight: i32| {
        label(dc, s, r(rc.left + px(20), top, rc.right - px(20), top + px(24)), ink, pt, weight, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    };
    match kind {
        ScreenKind::Empty => {
            let size = px(96);
            if rc.bottom >= px(210) {
                draw::icon(dc, x - size / 2, y - px(104), size);
            }
            line(t!("Откройте медиафайл", "Open a media file", ar: "افتح ملف وسائط", ja: "メディアファイルを開く", pt: "Abra um arquivo de mídia", zh: "打开媒体文件", es: "Abre un archivo multimedia", de: "Mediendatei öffnen", fr: "Ouvrir un fichier multimédia", tr: "Bir medya dosyası aç", tw: "開啟媒體檔案", uk: "Відкрийте медіафайл", pl: "Otwórz plik multimedialny"), y + px(6), c.text, 12, 600);
            line(t!("…или перетащите его сюда", "or drop it here", ar: "أو أفلته هنا", ja: "またはここへドロップ", pt: "ou solte-o aqui", zh: "或将其拖放到这里", es: "o suéltalo aquí", de: "oder hierher ziehen", fr: "ou déposez-le ici", tr: "veya buraya bırakın", tw: "或將它拖放到這裡", uk: "…або перетягніть його сюди", pl: "lub upuść go tutaj"), y + px(32), c.dim, 9, 400);
            let pill = open_pill(rc);
            g::round_fill(dc, pill, c.accent, pill.bottom - pill.top);
            label(dc, t!("Открыть…", "Open…", ar: "فتح…", ja: "開く…", pt: "Abrir…", zh: "打开…", es: "Abrir…", de: "Öffnen…", fr: "Ouvrir…", tr: "Aç…", tw: "開啟…", uk: "Відкрити…", pl: "Otwórz…"), pill, draw::on(c.accent), 9, 600, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
        ScreenKind::Audio(name, under) => {
            let side = px(200).min(rc.bottom - px(96)).max(px(72));
            let top = y - (side + px(64)) / 2;
            let art = r(x - side / 2, top, x - side / 2 + side, top + side);
            g::round_gradient(dc, art, 0x9A5CFF, 0x5A2BE0, px(32)); // the pink of the player's icon
            draw::glyph(dc, "\u{EC4F}", inset(art, 0, 0), 0xFF_FFFF, 40 * side / px(200).max(1));
            line(name, art.bottom + px(16), c.text, 12, 600);
            line(under, art.bottom + px(40), c.dim, 9, 400);
        }
        ScreenKind::Video => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_controls_lie_in_their_card_and_apart() {
        for (w, h) in [(px(700), px(380)), (px(900), px(540)), (px(2560), px(1400))] {
            let mut g = EMPTY_GEOM;
            let end = place(&mut g, w, h, px(14));
            let all = [g.vol_icon, g.vol, g.prev_btn, g.play_btn, g.next_btn, g.list_btn, g.open_btn, g.trash_btn, g.seek];
            assert!(end < g.card.top && g.card.bottom == h - px(14));
            for (i, a) in all.iter().enumerate() {
                assert!(a.left > g.card.left && a.right < g.card.right && a.top > g.card.top && a.bottom < g.card.bottom, "{i}");
                assert!(all[i + 1..].iter().all(|b| a.right <= b.left || b.right <= a.left || a.bottom <= b.top || b.bottom <= a.top), "{i}");
            }
        }
    }
}
