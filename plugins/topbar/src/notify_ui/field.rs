//! The reply field on a card of the Apple look: a round line with the text, the caret and the button that sends it.

use super::*;
use super::apple::{BTN_H, Box4, PAD};
use super::card::{CardFonts, Dib};
use super::draft::Draft;
use super::draw::{CardTheme, RenderCard};
use super::icons::{argb, island_rrect, reply_hint};
use super::measure::CardMeasure;
use super::model::CardAction;
use super::place::s;
use winrust_common::dwrite::{draw_text, measure_text};
use winrust_common::style::mix;

/// The reply field, in the place of the buttons.
pub(super) fn field_box(card: Box4, m: &CardMeasure, scale: f32) -> Box4 {
    let b = card[3] - s(PAD, scale);
    [card[0] + m.btn_x, b - s(BTN_H, scale), card[2] - s(PAD, scale), b]
}

/// The round button at the field's right end.
pub(super) fn send_box(field: Box4, scale: f32) -> Box4 {
    let (n, air) = (s(BTN_H - 6, scale), s(3, scale));
    [field[2] - air - n, field[1] + air, field[2] - air, field[1] + air + n]
}

/// Left and right end of the text in the field.
fn text_span(field: Box4, scale: f32) -> (i32, i32) {
    (field[0] + s(12, scale), send_box(field, scale)[0] - s(6, scale))
}

unsafe fn wide_to(dc: HDC, text: &str) -> i32 {
    if text.is_empty() { 0 } else { measure_text(dc, text, 0, DT_SINGLELINE | DT_NOPREFIX).0 }
}

/// Where the text begins, so that the caret is in view.
unsafe fn text_from(dc: HDC, d: &Draft, span: (i32, i32), scale: f32) -> i32 {
    span.0.min(span.1 - wide_to(dc, &d.text[..d.caret]) - s(2, scale))
}

unsafe fn with_field_font<R>(scale: f32, f: impl FnOnce(HDC) -> R) -> R {
    let dc = GetDC(null_mut());
    let fonts = CardFonts::new(scale);
    let old = SelectObject(dc, fonts.body);
    let out = f(dc);
    SelectObject(dc, old);
    ReleaseDC(null_mut(), dc);
    out
}

/// The place in the text nearest to a click at `x`.
pub(super) unsafe fn caret_at(d: &Draft, m: &CardMeasure, card: Box4, x: i32, scale: f32) -> Option<usize> {
    let span = text_span(field_box(card, m, scale), scale);
    with_field_font(scale, |dc| {
        let from = text_from(dc, d, span, scale);
        let ends = d.text.char_indices().map(|(i, _)| i).chain([d.text.len()]);
        ends.min_by_key(|&i| (from + wide_to(dc, &d.text[..i]) - x).abs())
    })
}

/// The caret on the screen, for the window of an input method.
pub(super) unsafe fn caret_pos(d: &Draft, m: &CardMeasure, card: Box4, scale: f32) -> (i32, i32) {
    let field = field_box(card, m, scale);
    (with_field_font(scale, |dc| text_from(dc, d, text_span(field, scale), scale) + wide_to(dc, &d.text[..d.caret])), field[1] + s(4, scale))
}

pub(super) unsafe fn draw(dib: &Dib, item: &RenderCard<'_>, d: &Draft, theme: &CardTheme, fonts: &CardFonts, scale: f32) {
    let (dc, field) = (dib.dc, field_box([0, 0, dib.w, dib.h], item.measure, scale));
    let round = |r: Box4, c: u32| island_rrect(dc, r[0] as f32, r[1] as f32, (r[2] - r[0]) as f32, (r[3] - r[1]) as f32, (r[3] - r[1]) as f32, c);
    round(field, argb(theme.text, 30));
    SelectObject(dc, fonts.body);
    let (span, line) = (text_span(field, scale), DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
    let clip = RECT { left: span.0, top: field[1], right: span.1, bottom: field[3] };
    let typing = super::reply::typing(item.card.uid);
    let bar = |l: i32, r: i32, c: u32| if r > l { round_bar(dc, l, r, field, c, scale) };
    if d.text.is_empty() {
        draw_text(dc, &reply_hint(item.card), clip, mix(theme.text, theme.bg, 0.3), line | DT_END_ELLIPSIS);
    }
    let from = text_from(dc, d, span, scale);
    let r = d.range();
    if !r.is_empty() {
        bar((from + wide_to(dc, &d.text[..r.start])).max(span.0), (from + wide_to(dc, &d.text[..r.end])).min(span.1), argb(theme.accent, 90));
    }
    if !d.text.is_empty() {
        let wide = wide_to(dc, &d.text) + s(8, scale);
        winrust_common::dwrite::draw_text_clipped(dc, &d.text, RECT { left: from, right: from + wide, ..clip }, clip, theme.text, line);
    }
    if typing {
        let x = from + wide_to(dc, &d.text[..d.caret]);
        bar(x, x + s(2, scale).max(1), argb(theme.accent, 255));
    }
    let send = send_box(field, scale);
    let ready = !d.text.trim().is_empty() && !item.card.busy;
    let a = if !ready { 40 } else if item.hot == Some(CardAction::Send) { 225 } else { 255 };
    round(send, argb(if ready { theme.accent } else { theme.text }, a));
    // an arrow up
    let ink = if ready { theme.on_accent } else { mix(theme.text, theme.bg, 0.45) };
    let (cx, cy, k) = ((send[0] + send[2]) as f32 / 2.0, (send[1] + send[3]) as f32 / 2.0, scale);
    island_rrect(dc, cx - 0.9 * k, cy - 4.5 * k, 1.8 * k, 9.5 * k, 1.8 * k, argb(ink, 255));
    crate::chevron(dc, cx.round() as i32, (cy - 2.6 * k).round() as i32, s(4, scale), 0.0, ink);
}

/// A narrow bar in the field: the caret or the selection.
unsafe fn round_bar(dc: HDC, l: i32, r: i32, field: Box4, c: u32, scale: f32) {
    let air = s(5, scale);
    island_rrect(dc, l as f32, (field[1] + air) as f32, (r - l) as f32, (field[3] - field[1] - 2 * air) as f32, (2.0 * scale).min((r - l) as f32), c);
}
