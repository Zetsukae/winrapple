//! The card of the Apple look: a large app icon, title and "now" on one line, the text under it. The close button is a
//! round X on the card's corner, the arrow for more text stands where the time is; both only under the pointer.

use super::*;
use super::card::{CardFonts, Dib, ensure_icon_alpha, stamp_rrect_alpha};
use super::draw::{CardTheme, RenderCard};
use super::field::{field_box, send_box};
use super::icons::{BadgeGlyph, action_label, argb, draw_glyph, draw_thumb, island_rrect, source_badge};
use super::measure::{CardMeasure, layout_button_rows};
use super::model::{CardAction, ToastCard, ToastSource, actions_for};
use super::place::s;
use winrust_common::dwrite::{draw_text, measure_text};
use winrust_common::style::mix;

pub(super) const PAD: i32 = 14;
const ICON: i32 = 40;
const THUMB: (i32, i32) = (72, 46);
const GAP: i32 = 12;
const LINE_GAP: i32 = 2;
pub(super) const BTN_H: i32 = 26;
const BTN_AIR: i32 = 10;
const MORE: i32 = 22;
const CLOSE: i32 = 22;
const MIN_H: i32 = 68;
/// Corner radius of a card, logical px.
pub(super) const ROUND: f32 = 20.0;

pub(super) type Box4 = [i32; 4];

fn inside(r: Box4, x: i32, y: i32) -> bool {
    x >= r[0] && x < r[2] && y >= r[1] && y < r[3]
}

/// Where the text starts, from the card's left edge.
fn text_x(card: &ToastCard, scale: f32) -> i32 {
    s(PAD + if card.source.is_screenshot() { THUMB.0 } else { ICON } + GAP, scale)
}

/// The buttons under the text. A click on the card opens the app, so that needs no button, and "more" is the arrow.
fn pills(card: &ToastCard) -> Vec<CardAction> {
    actions_for(card).into_iter().filter(|a| !matches!(a, CardAction::OpenApp | CardAction::ToggleExpand)).collect()
}

/// The words at the right of the title: "now", after the app's name while its icon is not known.
fn when(card: &ToastCard) -> String {
    let now = t!("сейчас", "now", ar: "الآن", ja: "今", pt: "agora", zh: "现在", cs: "nyní", es: "ahora", de: "jetzt", fr: "maintenant", tr: "şimdi", tw: "現在", ko: "지금", uk: "зараз", pl: "teraz");
    let unknown = matches!(card.source, ToastSource::App { .. } | ToastSource::TrayBalloon) && super::app_icon::lookup_cached(&card.source, &card.app).is_none();
    if unknown && !card.app.is_empty() && !card.app.eq_ignore_ascii_case(&card.title) { format!("{} · {now}", card.app) } else { now.to_string() }
}

/// Height of a card whose text block is `text_h` high, with `rows` rows of buttons under it.
pub(super) fn height(text_h: i32, icon_h: i32, rows: i32, scale: f32) -> i32 {
    let main = (text_h.max(icon_h) + 2 * s(PAD, scale)).max(s(MIN_H, scale));
    main + if rows > 0 { rows * s(BTN_H, scale) + (rows - 1) * s(6, scale) + s(BTN_AIR, scale) } else { 0 }
}

pub(super) unsafe fn measure(dc: HDC, fonts: &CardFonts, card: &ToastCard, width: i32, scale: f32) -> CardMeasure {
    let x = text_x(card, scale);
    let text_w = (width - x - s(PAD + 2, scale)).max(s(80, scale));
    SelectObject(dc, fonts.meta);
    let note = when(card);
    let (note_w, meta_h) = measure_text(dc, &note, 0, DT_SINGLELINE | DT_NOPREFIX);
    let time_w = (note_w + s(1, scale)).clamp(s(MORE, scale), text_w / 2);
    SelectObject(dc, fonts.title);
    let (_, title_h) = measure_text(dc, "Ag", 0, DT_SINGLELINE | DT_NOPREFIX);
    SelectObject(dc, fonts.body);
    let body_h = if card.body.is_empty() { 0 } else {
        let (_, line) = measure_text(dc, "Ag", 0, DT_SINGLELINE | DT_NOPREFIX);
        let (_, all) = measure_text(dc, &card.body, text_w, DT_WORDBREAK | DT_NOPREFIX);
        all.clamp(line, line * if card.expanded { 10 } else { 3 }) + s(1, scale)
    };
    SelectObject(dc, fonts.btn);
    let btn_widths: Vec<(CardAction, i32)> = if card.draft.is_some() { vec![] } else { pills(card).into_iter().map(|a| (a, if a == CardAction::OpenFolder { 0 } else { measure_text(dc, &action_label(a, card), 0, DT_SINGLELINE | DT_NOPREFIX).0 })).collect() };
    let btn_rows = if card.draft.is_some() { 1 } else { layout_button_rows(text_w, &btn_widths, scale).1 };
    let text_h = title_h + if body_h > 0 { s(LINE_GAP, scale) + body_h } else { 0 };
    let icon_h = s(if card.source.is_screenshot() { THUMB.1 } else { ICON }, scale);
    CardMeasure { width, height: height(text_h, icon_h, btn_rows, scale), meta_h, title_h, body_h, time_w, btn_x: x, btn_rows, btn_widths, apple: Some(note) }
}

/// The round X on the card's upper left corner.
pub(super) fn close_box(card: Box4, scale: f32) -> Box4 {
    let (x, y) = (card[0] - s(7, scale), card[1] - s(7, scale));
    [x, y, x + s(CLOSE, scale), y + s(CLOSE, scale)]
}

fn more_box(card: Box4, scale: f32) -> Box4 {
    let (r, t) = (card[2] - s(PAD - 2, scale), card[1] + s(PAD - 4, scale));
    [r - s(MORE, scale), t, r, t + s(MORE, scale)]
}

fn pill_boxes(card: Box4, m: &CardMeasure, scale: f32) -> Vec<(Box4, CardAction)> {
    let (rows, n) = layout_button_rows(card[2] - card[0] - m.btn_x - s(PAD + 2, scale), &m.btn_widths, scale);
    let (h, gap) = (s(BTN_H, scale), s(6, scale));
    let top = card[3] - s(PAD, scale) - n * h - (n - 1).max(0) * gap;
    rows.into_iter().map(|(row, x, w, a)| {
        let (l, t) = (card[0] + m.btn_x + x, top + row as i32 * (h + gap));
        ([l, t, l + w, t + h], a)
    }).collect()
}

/// What is under the pointer on a card that stands at `at`: None beside it, Some(None) on the card itself.
pub(super) fn hit(card: &ToastCard, m: &CardMeasure, at: Box4, x: i32, y: i32, scale: f32) -> Option<Option<CardAction>> {
    if card.hovered && inside(close_box(at, scale), x, y) {
        return Some(Some(CardAction::Dismiss));
    }
    if !inside(at, x, y) {
        return None;
    }
    if card.can_expand() && inside(more_box(at, scale), x, y) {
        return Some(Some(CardAction::ToggleExpand));
    }
    if card.draft.is_some() {
        let field = field_box(at, m, scale);
        let on = |r| inside(r, x, y);
        return Some(if on(send_box(field, scale)) { Some(CardAction::Send) } else { on(field).then_some(CardAction::Field) });
    }
    Some(pill_boxes(at, m, scale).into_iter().find(|(r, _)| inside(*r, x, y)).map(|(_, a)| a))
}

fn rect(r: Box4) -> RECT {
    RECT { left: r[0], top: r[1], right: r[2], bottom: r[3] }
}

/// Puts the app's icon on the card as the tile the dock shows. False when it cannot be read.
unsafe fn icon_tile(dib: &mut Dib, ic: HICON, x: i32, y: i32, n: i32) -> bool {
    let Some(px) = mac::app_tile(ic, n) else { return false };
    let (w, h) = (dib.w, dib.h);
    let out = dib.slice_mut();
    for (i, p) in px.chunks_exact(4).enumerate() {
        let (tx, ty) = (x + i as i32 % n, y + i as i32 / n);
        if tx >= 0 && ty >= 0 && tx < w && ty < h {
            let a = p[3] as u32;
            let k = |v: u8| v as u32 * a / 255;
            out[(ty * w + tx) as usize] = a << 24 | k(p[2]) << 16 | k(p[1]) << 8 | k(p[0]);
        }
    }
    true
}

pub(super) unsafe fn draw(dib: &mut Dib, item: &RenderCard<'_>, theme: &CardTheme, fonts: &CardFonts, scale: f32) {
    let (w, h) = (dib.w, dib.h);
    let (card, m, at) = (item.card, item.measure, [0, 0, w, h]);
    SetBkMode(dib.dc, TRANSPARENT as i32);
    dib.slice_mut().fill(0);
    let pad = s(PAD, scale);
    let foot = if m.btn_rows > 0 { m.btn_rows * s(BTN_H, scale) + (m.btn_rows - 1) * s(6, scale) + s(BTN_AIR, scale) } else { 0 };
    let mid = (h - foot) / 2;
    let (glyph, tint) = source_badge(&card.source, theme);

    if card.source.is_screenshot() {
        let (tw, th) = (s(THUMB.0, scale), s(THUMB.1, scale));
        let r = rect([pad, mid - th / 2, pad + tw, mid - th / 2 + th]);
        draw_thumb(dib.dc, r, item.thumb, matches!(card.source, ToastSource::ScreenshotSaved { video: true, .. }), theme, scale);
        stamp_rrect_alpha(dib, r, 8.0 * scale);
    } else {
        let n = s(ICON, scale);
        let top = if card.expanded { pad } else { mid - n / 2 };
        if !item.app_icon.is_some_and(|ic| icon_tile(dib, ic, pad, top, n)) {
            // no icon: its sign in white on a tile of its colour
            island_rrect(dib.dc, pad as f32, top as f32, n as f32, n as f32, n as f32 * 0.45, argb(tint, 255));
            let p = s(9, scale);
            draw_glyph(dib.dc, glyph, rect([pad + p, top + p, pad + n - p, top + n - p]), rgb(255, 255, 255));
            ensure_icon_alpha(dib, rect([pad, top, pad + n, top + n]));
        }
    }

    let _pm = winrust_common::dwrite::premultiplied_scope(true);
    winrust_common::dwrite::begin_text_frame(dib.dc, w, h);
    let (x, right) = (m.btn_x, w - s(PAD + 2, scale));
    let text_h = m.title_h + if m.body_h > 0 { s(LINE_GAP, scale) + m.body_h } else { 0 };
    let top = mid - text_h / 2;
    let soft = mix(theme.text, theme.bg, 0.28);
    let more = card.can_expand() && card.hovered;
    if more {
        let r = more_box(at, scale);
        let a = if item.hot == Some(CardAction::ToggleExpand) { 60 } else { 34 };
        island_rrect(dib.dc, r[0] as f32, r[1] as f32, (r[2] - r[0]) as f32, (r[3] - r[1]) as f32, (r[2] - r[0]) as f32, argb(theme.text, a));
        crate::chevron(dib.dc, (r[0] + r[2]) / 2, (r[1] + r[3]) / 2, s(4, scale), if card.expanded { 0.0 } else { 180.0 }, theme.text);
    } else {
        SelectObject(dib.dc, fonts.meta);
        draw_text(dib.dc, m.apple.as_deref().unwrap_or_default(), RECT { left: right - m.time_w, top, right, bottom: top + m.title_h }, soft, DT_RIGHT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX);
    }
    SelectObject(dib.dc, fonts.title);
    let (title, ink) = match card.feedback.as_deref() {
        Some(msg) if !msg.is_empty() => (msg, mix(theme.bad, theme.text, 0.25)),
        _ => (card.title.as_str(), theme.text),
    };
    draw_text(dib.dc, title, RECT { left: x, top, right: right - m.time_w - s(8, scale), bottom: top + m.title_h }, ink, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX);
    if m.body_h > 0 {
        SelectObject(dib.dc, fonts.body);
        let y = top + m.title_h + s(LINE_GAP, scale);
        draw_text(dib.dc, &card.body, RECT { left: x, top: y, right, bottom: y + m.body_h }, mix(theme.text, theme.bg, 0.1), DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX);
    }
    if let Some(d) = &card.draft {
        super::field::draw(dib, item, d, theme, fonts, scale);
    }
    for (r, act) in pill_boxes(at, m, scale) {
        let a = if item.pressed == Some(act) { 70 } else if item.hot == Some(act) { 52 } else { 34 };
        let bh = (r[3] - r[1]) as f32;
        island_rrect(dib.dc, r[0] as f32, r[1] as f32, (r[2] - r[0]) as f32, bh, bh, argb(theme.text, a));
        if act == CardAction::OpenFolder {
            let p = s(6, scale);
            draw_glyph(dib.dc, BadgeGlyph::Folder, rect([r[0] + p, r[1] + p, r[2] - p, r[3] - p]), theme.text);
        } else {
            SelectObject(dib.dc, fonts.btn);
            draw_text(dib.dc, &action_label(act, card), rect(r), theme.text, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX);
        }
    }
    winrust_common::dwrite::finish_text_frame();
}

/// The round X over the finished picture (premultiplied, `bw` wide, its left top corner at `from` on the screen).
pub(super) fn draw_close(out: &mut [u32], bw: i32, bh: i32, from: (i32, i32), card: Box4, theme: &CardTheme, hot: bool, scale: f32) {
    let r = close_box(card, scale);
    let half = (r[2] - r[0]) as f32 / 2.0;
    let (cx, cy) = ((r[0] - from.0) as f32 + half, (r[1] - from.1) as f32 + half);
    let (ground, ink) = if theme.light { (if hot { 0xFFFFFFu32 } else { 0xF4F4F6 }, 0x3A3A3Cu32) } else { (if hot { 0x6A6A70 } else { 0x505056 }, 0xF5F5F7) };
    let over = |p: &mut u32, c: u32, a: f32| {
        let a = (a.clamp(0.0, 1.0) * 255.0).round() as u32;
        let ch = |k: u32| ((c >> k & 255) * a + (*p >> k & 255) * (255 - a) + 127) / 255;
        *p = (a + (*p >> 24) * (255 - a) / 255).min(255) << 24 | ch(16) << 16 | ch(8) << 8 | ch(0);
    };
    let reach = (half + 3.0 * scale).ceil() as i32;
    for y in (cy as i32 - reach).max(0)..(cy as i32 + reach).min(bh) {
        for x in (cx as i32 - reach).max(0)..(cx as i32 + reach).min(bw) {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let d = dx.hypot(dy) - half;
            let p = &mut out[(y * bw + x) as usize];
            over(p, 0, 0.22 * (1.0 - (d / (3.0 * scale)).max(0.0)));
            over(p, ground, 0.5 - d);
            // the X: two bars with round ends, turned by 45 degrees
            let (u, v) = ((dx + dy).abs() * std::f32::consts::FRAC_1_SQRT_2, (dx - dy).abs() * std::f32::consts::FRAC_1_SQRT_2);
            let bar = |a: f32, b: f32| (a - half * 0.42).max(0.0).hypot(b) - 0.8 * scale;
            over(p, ink, 0.5 - bar(u, v).min(bar(v, u)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::draft::Draft;

    fn card(body: &str) -> ToastCard {
        ToastCard::new(ToastSource::App { notif_id: 1, aumid: "a".into() }, "App".into(), "Title".into(), body.into(), String::new(), 6000)
    }

    fn measured(c: &ToastCard) -> CardMeasure {
        CardMeasure { width: 364, height: 80, meta_h: 14, title_h: 18, body_h: 18, time_w: 30, btn_x: text_x(c, 1.0), btn_rows: 0, btn_widths: vec![], apple: Some("now".into()) }
    }

    #[test]
    fn the_x_is_there_only_under_the_pointer_and_the_card_opens_its_app() {
        let mut c = card("short");
        let (m, at) = (measured(&c), [1000, 20, 1364, 100]);
        assert!(pills(&c).is_empty());
        assert_eq!(hit(&c, &m, at, 995, 16, 1.0), None);
        assert_eq!(hit(&c, &m, at, 1004, 24, 1.0), Some(None));
        c.hovered = true;
        assert_eq!(hit(&c, &m, at, 995, 16, 1.0), Some(Some(CardAction::Dismiss)));
        assert_eq!(hit(&c, &m, at, 1340, 40, 1.0), Some(None), "nothing more to read");
        assert_eq!(hit(&c, &m, at, 1400, 40, 1.0), None);
    }

    #[test]
    fn the_reply_field_takes_the_place_of_the_buttons() {
        use crate::toast_acts::{Acts, Button, Kind, Reply};
        let b = |l: &str| Button { label: l.into(), args: l.into(), kind: Kind::App };
        let mut c = card("Dinner?");
        c.acts = Acts { buttons: vec![b("Like"), b("Send")], reply: Some(Reply { id: "t".into(), hint: String::new(), button: 1 }), ..Acts::default() };
        assert_eq!(pills(&c), [CardAction::Toast(0), CardAction::Reply]);
        c.draft = Some(Draft::default());
        let mut m = measured(&c);
        (m.btn_rows, m.height) = (1, height(38, ICON, 1, 1.0));
        let at = [100, 50, 464, 50 + m.height];
        let f = field_box(at, &m, 1.0);
        assert!(f[0] == 100 + m.btn_x && f[2] == 464 - PAD && f[3] == at[3] - PAD && f[1] > 50 + PAD + 38);
        let to = send_box(f, 1.0);
        assert_eq!(hit(&c, &m, at, f[0] + 20, f[1] + 5, 1.0), Some(Some(CardAction::Field)));
        assert_eq!(hit(&c, &m, at, to[0] + 5, to[1] + 5, 1.0), Some(Some(CardAction::Send)));
        assert_eq!(hit(&c, &m, at, at[0] + 5, at[1] + 5, 1.0), Some(None), "beside it the card still opens its app");
    }

    #[test]
    fn long_text_has_an_arrow_and_pictures_keep_their_buttons() {
        let c = card(&"word ".repeat(40));
        assert_eq!(hit(&c, &measured(&c), [0, 0, 364, 80], 340, 20, 1.0), Some(Some(CardAction::ToggleExpand)));
        let shot = ToastCard::new(ToastSource::ScreenshotSaved { path: "a.png".into(), size: String::new(), video: false }, String::new(), "Saved".into(), "a.png".into(), String::new(), 6000);
        let mut m = measured(&shot);
        m.btn_widths = pills(&shot).into_iter().map(|a| (a, 40)).collect();
        (m.btn_rows, m.height) = (1, height(38, 46, 1, 1.0));
        let at = [0, 0, 364, m.height];
        let boxes = pill_boxes(at, &m, 1.0);
        assert_eq!(boxes.len(), 3);
        for (r, a) in boxes {
            assert!(r[0] >= m.btn_x && r[2] <= 364 - PAD && r[3] <= m.height - PAD && r[1] >= 60);
            assert_eq!(hit(&shot, &m, at, r[0] + 2, r[1] + 2, 1.0), Some(Some(a)));
        }
    }
}
