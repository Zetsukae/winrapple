//! How big the calculator is, how large it writes the number, and whether the history is beside the keys.
use super::ui::{FIELD, MODE, Mode, RESULT, item};
use crate::{gui::*, theme::{one_bar, ui_face}};
use std::cell::{Cell, RefCell};
use winrust_common::style::apple;

/// The history's column.
pub(super) const HISTORY_W: i32 = 190;
/// Sizes of the number in the Apple style, in points: the largest that fits.
const SIZES: [i32; 4] = [36, 28, 21, 15];

thread_local! {
    static HISTORY_ON: Cell<Option<bool>> = const { Cell::new(None) };
    static FONTS: RefCell<Vec<(i32, isize)>> = const { RefCell::new(Vec::new()) };
}

/// The Apple style starts with the keys alone; the History menu brings the list.
pub(super) fn history_on() -> bool {
    HISTORY_ON.get().unwrap_or(!apple())
}

pub(super) fn toggle_history() {
    HISTORY_ON.set(Some(!history_on()));
}

pub(super) fn window_size(mode: Mode) -> (i32, i32) {
    let (w, h) = match (apple(), mode) {
        (true, Mode::Standard) => (310 + HISTORY_W, 500),
        (true, Mode::Scientific) => (760 + HISTORY_W, 454),
        (true, Mode::Programmer) => (600 + HISTORY_W, 692),
        (true, Mode::Converter) => return (400, 330),
        (false, Mode::Standard) => (390 + HISTORY_W, 500),
        (false, Mode::Scientific) => (590 + HISTORY_W, 500),
        (false, Mode::Programmer) => (590 + HISTORY_W, 580),
        (false, Mode::Converter) => return (440, 260),
    };
    (if history_on() { w } else { w - HISTORY_W }, h)
}

/// The smallest window: the title is whole and the keys can still be hit.
pub(super) fn least_size(mode: Mode) -> (i32, i32) {
    let (w, h) = window_size(mode);
    if mode == Mode::Converter { (w * 3 / 4, h) } else { ((w * 4 / 5).max(248), h * 3 / 4) }
}

/// Where a key stands in its cell: as high as it is wide at most, so that a tall window has round keys and not eggs.
pub(super) fn key_box(cx: i32, cy: i32) -> (i32, i32) {
    let high = if apple() { cy.min(cx) } else { cy };
    ((cy - high) / 2, high)
}

/// The edge of the number's box: an Apple calculator has none.
pub(super) fn edge() -> u32 {
    if apple() { 0 } else { WS_EX_CLIENTEDGE }
}

/// Where the number's strip begins: under the title bar where that is part of the page.
pub(super) fn top() -> i32 {
    px(if one_bar() { winrust_common::style::TOP } else if apple() { 8 } else { 4 })
}

/// From the window's edge to the keys.
pub(super) fn side() -> i32 {
    px(if apple() { 14 } else { 4 })
}

/// The keys of a plain Apple calculator, by their places in `BASE`; the others wait in the scientific mode.
pub(super) fn plain() -> bool {
    apple() && MODE.get() == Mode::Standard
}

/// The long Apple calculator, with its functions beside the plain keys.
pub(super) fn long() -> bool {
    apple() && MODE.get() == Mode::Scientific
}

/// The signs of a printed sum.
pub(super) fn signs(s: String) -> String {
    if apple() { s.replace('/', "÷").replace('*', "×") } else { s }
}

/// Height of the strip the number stands in.
pub(super) fn number_h() -> i32 {
    px(if apple() { 88 } else { 52 })
}

/// The point size for `len` signs in `width` (96 dpi) pixels: a digit of Inter is about 0.85 px wide for each point.
fn size_for(len: usize, width: i32) -> i32 {
    SIZES.into_iter().find(|s| len as i32 * s * 85 / 100 <= width).unwrap_or(SIZES[SIZES.len() - 1])
}

fn number_font(size: i32) -> isize {
    FONTS.with_borrow_mut(|f| {
        if let Some(&(_, h)) = f.iter().find(|x| x.0 == size) {
            return h;
        }
        let h = font(ui_face(), size) as isize;
        f.push((size, h));
        h
    })
}

/// Puts a number's box in its strip; in the Apple style as large as fits and standing on the strip's bottom.
pub(super) fn place_number(id: usize, x: i32, y: i32, cx: i32) {
    let h = item(id);
    if !apple() {
        return place(h, x, y, cx, number_h());
    }
    let size = size_for(text(h).encode_utf16().count(), cx * 100 / px(100).max(1) - 8);
    let new = number_font(size);
    if send(h, WM_GETFONT, 0, 0) != new {
        send(h, WM_SETFONT, new as usize, 1);
        send(h, EM_SETMARGINS, (EC_LEFTMARGIN | EC_RIGHTMARGIN) as usize, 0); // a new font brings its own
    }
    let high = px(size * 9 / 5);
    place(h, x + px(4), y + number_h() - high, cx - px(8), high);
}

/// After the text changed: its size may have to.
pub(super) fn refit(h: HWND) {
    if apple() {
        let (cx, _) = client(h);
        let x = side() + super::ui::shift();
        place_number(FIELD, x, top(), cx - x - side());
        if MODE.get() == Mode::Converter {
            place_number(RESULT, side(), super::ui::result_top(), cx - 2 * side());
        }
    }
}

#[test]
fn a_longer_number_is_written_smaller() {
    assert_eq!([1, 8, 11, 14, 60].map(|n| size_for(n, 264)), [36, 36, 28, 21, 15]);
}
