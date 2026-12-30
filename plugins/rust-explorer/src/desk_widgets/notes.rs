//! The note: a few lines to write on the desktop. Drawn in units of 1/96 inch from the card's corner.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{canvas::Canvas, draw, editor};
use windows_sys::Win32::Graphics::Gdi::{DT_LEFT, DT_WORDBREAK};
use winrust_common::{desk_widgets::{Kind, Size}, t};

/// The height of the letters, on the card and in the field over it.
pub(super) const HIGH: i32 = 14;

/// Where the text is on a card of `w` by `h`.
pub(super) fn place(w: f32, h: f32) -> [f32; 4] {
    [17.0, 40.0, w - 34.0, h - 54.0]
}

pub(super) unsafe fn paint(c: &Canvas, size: Size, light: bool, [ink, dim]: [u32; 2], text: &str) {
    let (w, h) = draw::size(size);
    c.text(Kind::Notes.name(), [17.0, 15.0, w as f32 - 34.0, 18.0], (13, 700), if light { 0xFFD6_9A00 } else { 0xFFFF_D60A }, DT_LEFT);
    if editor::writes(Kind::Notes) { return; }
    let hint = t!("Нажмите, чтобы написать", "Click to write", ar: "انقر للكتابة", ja: "クリックして入力", pt: "Clique para escrever", zh: "点击即可书写", cs: "Kliknutím pište", es: "Haz clic para escribir", de: "Zum Schreiben klicken", fr: "Cliquez pour écrire", tr: "Yazmak için tıklayın", tw: "按一下即可書寫", ko: "클릭하여 쓰기", uk: "Клацніть, щоб писати", pl: "Kliknij, aby pisać");
    let (text, ink) = if text.is_empty() { (hint, dim) } else { (text, ink) };
    c.lines(text, place(w as f32, h as f32), HIGH, ink, DT_LEFT | DT_WORDBREAK);
}
