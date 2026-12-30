//! The calendar in the Apple look: the month with round days, the reminders in a group of their own, and under them the
//! notifications as cards like the ones that pop up. Everything sits where `rects()` puts it, as in the other looks.

use super::*;
use crate::mac::{draw_app, fill_round, wash};
use crate::fly::draw::pages::cal::{weeks, words};
use crate::notify_ui::{icon_of_app, toast_meta};

const EDGE: i32 = SIDE_PAD;
const IN: i32 = EDGE + 12; // to the words in a group

/// A veil of the panel's own colour over the glass: small text has to be readable over any wallpaper.
pub(in crate::fly) unsafe fn ground(dc: HDC, w: i32, h: i32, rad: i32) {
    let c = if style().light() { rgb(246, 247, 250) } else { rgb(24, 25, 30) };
    fill_round(dc, 1.0, 1.0, (sc(w) - 2) as f32, (sc(h) - 2) as f32, (sc(rad) - 1) as f32, c, 0.5);
}

/// A round button's ground: the largest circle in `rc`.
fn round(rc: RECT, d: i32) -> RECT {
    let (x, y, d) = ((rc.left + rc.right) / 2, (rc.top + rc.bottom) / 2, sc(d));
    RECT { left: x - d / 2, top: y - d / 2, right: x - d / 2 + d, bottom: y - d / 2 + d }
}

/// The place in a list, at its right edge.
unsafe fn mark(dc: HDC, w: i32, top: i32, height: i32, rows: usize, first: usize, total: usize) {
    if total <= rows { return; }
    let thumb = (height * rows as i32 / total as i32).max(16);
    let y = top + (height - thumb) * first as i32 / (total - rows) as i32;
    wash(dc, r(w - 7, y, w - 4, y + thumb), 0.35, sc(2));
}

pub(in crate::fly::draw) unsafe fn mac_cal(dc: HDC, w: i32, h: i32, [f_txt, f_small, f_glyph, f_title, f_big, f_semi, f_gs, f_tiny]: [HFONT; 8]) {
    let over = OVER.get();
    let hot = |a: Act| over == Some(a);
    let cm = cal_metrics();
    let cy = cm.clock_h;
    ground(dc, w, h, 20);
    if cm.show_clock {
        let now = display_now();
        SelectObject(dc, f_big);
        text(dc, &cal_clock_time(&now), r(TITLE_X, 12, w - 18, 50), pal().text, DT_LEFT);
        SelectObject(dc, f_small);
        text(dc, &cal_clock_date(&now), r(TITLE_X, 50, w - 18, 70), pal().dim, DT_LEFT);
    }

    // the month
    let (y, m) = CAL.get();
    SelectObject(dc, f_title);
    text(dc, &month_title(y, m), rm(TITLE_X, cy + 10, CAL_W - 100, cy + 42), pal().text, DT_LEFT);
    if let Some(day) = lunar_ui().and_then(|tw| lunar_today(y, m, tw)) {
        SelectObject(dc, f_small);
        text(dc, &day, rm(120, cy + 12, CAL_W - 92, cy + 42), pal().dim, DT_RIGHT);
    }
    SelectObject(dc, f_gs);
    for (a, glyph, x) in [(Act::CalPrev, "\u{E76B}", month_arrows() - 68), (Act::CalNext, "\u{E76C}", month_arrows() - 32)] {
        let rc = rm(x, cy + 10, x + 32, cy + 42);
        let c = round(rc, mz(28));
        wash(dc, c, if hot(a) { 0.18 } else { 0.08 }, (c.right - c.left) / 2);
        text(dc, glyph, rc, icon_ink(), DT_CENTER);
    }
    let picked = pick_day();
    if SELDAY.get().0 != 0 && (picked.0, picked.1) == (y, m) {
        if let Some(label) = day_distance(cal_today(), picked) {
            SelectObject(dc, f_tiny);
            text(dc, &label, rm(TITLE_X, cy + 38, CAL_W - 18, cy + 54), pal().accent, DT_LEFT);
        }
    }
    SelectObject(dc, f_tiny);
    for (i, d) in crate::fly::cal_wheel::glide::header(week_rule().first_day).iter().enumerate() {
        text(dc, d, rm(18 + 42 * i as i32, cy + 56, 60 + 42 * i as i32, cy + 78), pal().dim, DT_CENTER);
    }
    let day = |a: Act, rc: RECT, _: u32, _: u32, d: i32| if hot(a) { wash(dc, rc, 0.1, d / 2) };
    weeks::paint(dc, cy, &day, picked, f_txt, f_tiny);
    let page = calendar_page();
    if cm.show_rem { reminders(dc, w, &cm, &page, &hot, [f_small, f_glyph, f_semi, f_gs]); }
    if cm.show_notifs { notifications(dc, w, &cm, &page, &hot, [f_small, f_semi, f_gs, f_tiny]); }
}

unsafe fn reminders(dc: HDC, w: i32, cm: &CalMetrics, page: &CalendarPage, hot: &dyn Fn(Act) -> bool, [f_small, f_glyph, f_semi, f_gs]: [HFONT; 4]) {
    let ry = cm.rem_y;
    wash(dc, r(EDGE, ry, w - EDGE, ry + cm.rem_h - 4), 0.07, sc(16));
    let every = rem_every(w);
    if REM_PAST.get() {
        SelectObject(dc, f_small);
        text(dc, words::refused(), r(IN, ry + 6, w - IN, ry + 34), WARN, DT_LEFT);
    } else {
        // "Reminders · 29 December 2026": the first part leads, the rest is said quietly after it
        let all = day_heading(pick_day(), page.picked_day.as_ref());
        let (lead, rest) = all.split_once(" · ").unwrap_or((&all, ""));
        let line = RECT { right: every.left - sc(4), ..r(IN, ry + 6, w, ry + 34) };
        let lead_w = crate::text_size(dc, f_semi, lead).0;
        text(dc, lead, line, pal().text, DT_LEFT);
        SelectObject(dc, f_small);
        text(dc, rest, RECT { left: line.left + lead_w + sc(8), ..line }, pal().dim, DT_LEFT);
        let on = every_label(REM_EVERY.get());
        if hot(Act::RemEvery) || !on.is_empty() { wash(dc, draw::inset(every, sc(1)), if hot(Act::RemEvery) { 0.16 } else { 0.1 }, sc(13)); }
        if on.is_empty() {
            SelectObject(dc, f_gs);
            text(dc, "\u{E8EE}", every, pal().dim, DT_CENTER);
        } else {
            text(dc, on, every, pal().accent, DT_CENTER);
        }
    }
    // the field, and a round plus that wakes up once something is typed
    let field = rem_input(w);
    wash(dc, field, 0.1, (field.bottom - field.top) / 2);
    SelectObject(dc, f_small);
    let typed = REM_TEXT.with_borrow(Clone::clone);
    let inner = RECT { left: field.left + sc(14), right: field.right - sc(10), ..field };
    if !ime::paint(dc, &typed, inner) {
        text(dc, words::example(), RECT { left: inner.left + sc(5), ..inner }, pal().dim, DT_LEFT);
    }
    let add = round(rem_add(w), 30);
    let ready = !typed.trim().is_empty();
    if ready {
        fill_round(dc, add.left as f32, add.top as f32, sc(30) as f32, sc(30) as f32, sc(15) as f32, if hot(Act::RemAdd) { mix(pal().accent, rgb(255, 255, 255), 0.12) } else { pal().accent }, 1.0);
    } else {
        wash(dc, add, if hot(Act::RemAdd) { 0.18 } else { 0.1 }, sc(15));
    }
    SelectObject(dc, f_glyph);
    text(dc, "\u{E710}", add, if ready { on_accent() } else { icon_ink() }, DT_CENTER);
    let (rows, first, total) = &page.reminders;
    for (i, rem) in rows.iter().enumerate() {
        let top = ry + 74 + 30 * i as i32;
        SelectObject(dc, f_semi);
        let ink = if crate::rem::missed(rem.at, crate::rem::now()) { WARN } else { pal().accent };
        text(dc, &format!("{:02}:{:02}", rem.at.3, rem.at.4), r(IN, top, 70, top + 26), ink, DT_LEFT);
        SelectObject(dc, f_small);
        let label = every_label(rem.every);
        text(dc, &if label.is_empty() { rem.text.clone() } else { format!("{label} · {}", rem.text) }, r(72, top, w - 54, top + 26), pal().text, DT_LEFT);
        cross(dc, rem_del(w, i as i32), hot(Act::RemDel(i)), f_gs);
    }
    mark(dc, w, ry + 74, 30 * REM_ROWS as i32 - 4, REM_ROWS, *first, *total);
}

/// The round X that takes something off a list.
unsafe fn cross(dc: HDC, rc: RECT, hot: bool, f_gs: HFONT) {
    wash(dc, round(rc, 22), if hot { 0.26 } else { 0.12 }, sc(11));
    SelectObject(dc, f_gs);
    text(dc, "\u{E711}", rc, if hot { pal().text } else { pal().dim }, DT_CENTER);
}

unsafe fn notifications(dc: HDC, w: i32, cm: &CalMetrics, page: &CalendarPage, hot: &dyn Fn(Act) -> bool, [f_small, f_semi, f_gs, f_tiny]: [HFONT; 4]) {
    let ny = cm.note_y;
    SelectObject(dc, f_semi);
    text(dc, words::notifications(), r(TITLE_X, ny + 6, w - 120, ny + 34), pal().text, DT_LEFT);
    let notes = match page.notes.as_deref() {
        Some(notes @ [_, ..]) => notes,
        other => {
            SelectObject(dc, f_small);
            return text(dc, if other.is_some() { words::none_new() } else { words::not_shared() }, r(16, ny + 34, w - 16, ny + 62), pal().dim, DT_CENTER);
        }
    };
    SelectObject(dc, f_small);
    let clear_w = crate::text_size(dc, f_small, words::clear()).0 + sc(24);
    let clear = r(w - 110, ny + 8, w - EDGE, ny + 32);
    let pill = RECT { left: clear.left.max(clear.right - clear_w), ..clear };
    wash(dc, pill, if hot(Act::NoteClear) { 0.2 } else { 0.1 }, sc(12));
    text(dc, words::clear(), pill, pal().text, DT_CENTER);
    if READING.get().is_none() {
        mark(dc, w, ny + 42, cm.note_h - 54, crate::notif::ROWS, page.first, page.total);
    }
    for (n, rect, x) in note_cards(notes, w) {
        let card = RECT { left: sc(EDGE), right: sc(w - EDGE), ..rect };
        let lit = hot(Act::NoteOpen(n.id)) || hot(Act::Note(n.id));
        wash(dc, card, if lit { 0.17 } else { 0.1 }, sc(14));
        let side = sc(32);
        let (ix, iy) = (card.left + sc(8), card.top + sc(8));
        match icon_of_app(n.id, &n.aumid, &n.app) {
            Some(ic) => draw_app(dc, ic, ix as f32, iy as f32, side as f32, side as f32, 0.0),
            None => {
                // not known: the app's first letter on a grey tile
                fill_round(dc, ix as f32, iy as f32, side as f32, side as f32, side as f32 * 0.225, rgb(142, 142, 147), 1.0);
                SelectObject(dc, f_semi);
                let first: String = n.app.trim().chars().take(1).flat_map(char::to_uppercase).collect();
                text(dc, &first, RECT { left: ix, top: iy, right: ix + side, bottom: iy + side }, rgb(255, 255, 255), DT_CENTER);
            }
        }
        // the title as on the card that popped up; without one the app's name
        let (title, body) = toast_meta(n.id).filter(|t| !t.0.is_empty()).map_or_else(|| (n.app.clone(), n.text.clone()), |t| (t.0, t.1));
        let area = RECT { left: ix + side + sc(10), top: card.top + sc(6), right: if lit { x.left - sc(2) } else { card.right - sc(12) }, bottom: card.bottom - sc(6) };
        let head = RECT { bottom: area.top + sc(18), ..area };
        let mut head_right = head.right;
        if title != n.app && !lit {
            let name_w = crate::text_size(dc, f_tiny, &n.app).0.min((head.right - head.left) * 2 / 5);
            text(dc, &n.app, RECT { left: head.right - name_w - 1, ..head }, pal().dim, DT_RIGHT);
            head_right -= name_w + sc(8);
        }
        SelectObject(dc, f_semi);
        text(dc, &title, RECT { right: head_right, ..head }, pal().text, DT_LEFT);
        SelectObject(dc, f_small);
        let under = RECT { top: head.bottom, ..area };
        let soft = mix(pal().text, pal().dim, 0.55);
        if READING.get() == Some(n.id) {
            let flags = DT_WORDBREAK | DT_NOPREFIX;
            let height = under.bottom - under.top;
            let (_, all) = winrust_common::dwrite::measure_text(dc, &n.text, under.right - under.left, flags);
            let offset = NOTE_SCROLL.get().min((all - height).max(0));
            NOTE_SCROLL.set(offset);
            if all > height {
                let thumb = (height * height / all).max(sc(16));
                let y = under.top + (height - thumb) * offset / (all - height);
                wash(dc, RECT { left: sc(w - 7), top: y, right: sc(w - 4), bottom: y + thumb }, 0.35, sc(2));
            }
            winrust_common::dwrite::draw_text_clipped(dc, &n.text, RECT { top: under.top - offset, bottom: under.top + all - offset, ..under }, under, soft, flags);
        } else {
            text(dc, &body.replace(['\r', '\n'], " "), under, soft, DT_LEFT);
        }
        if lit { cross(dc, x, hot(Act::Note(n.id)), f_gs); }
    }
}
