//! The pictures on the cards, in units of 1/96 inch from the card's corner.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{canvas::Canvas, data::{Now, Load}, geom, music::{self, Song}};
use windows_sys::Win32::Graphics::Gdi::{DT_CENTER, DT_LEFT};
use winrust_common::{Lang, desk_widgets::Kind, t};

/// The height of every card, and the width of a small one.
pub(super) const SIDE: i32 = 164;
/// Between two cards: a wide one covers two small ones and this.
pub(super) const GAP: i32 = 13;
const RADIUS: f32 = 24.0;
const RED: u32 = 0xFFFF_3B30;

pub(super) fn size(kind: Kind) -> (i32, i32) {
    (if wide(kind) { 2 * SIDE + GAP } else { SIDE }, SIDE)
}

fn wide(kind: Kind) -> bool {
    matches!(kind, Kind::System | Kind::Music)
}

/// How many cells of the icon grid a card stands on.
pub(super) fn cells(kind: Kind) -> (i32, i32) {
    (if wide(kind) { 4 } else { 2 }, 2)
}

/// The scale (as DPI) at which a small card and its gap fill two cells of `cell` px: cards grow with the icons.
pub(super) fn dpi((cx, cy): (i32, i32)) -> u32 {
    (2 * cx.min(cy) * 96 / (SIDE + GAP)).max(1) as u32
}

/// Text and softer text.
fn inks(light: bool) -> [u32; 2] {
    if light { [0xFF1C_1C1E, 0xFF8A_8A8E] } else { [0xFFFF_FFFF, 0xFF98_989F] }
}

pub(super) unsafe fn paint(c: &Canvas, kind: Kind, light: bool, now: &Now, load: &Load, song: &Song) {
    let (w, h) = size(kind);
    let (w, h) = (w as f32, h as f32);
    // the clock stands in a black case in both looks, as on a Mac
    let ground = if light && kind != Kind::Clock { 0xF7FF_FFFF } else { 0xF71C_1C1E };
    c.card(w, h, RADIUS, ground);
    match kind {
        Kind::Clock => clock(c, light, now),
        Kind::Today => today(c, light, now),
        Kind::Month => month(c, light, now),
        Kind::System => system(c, light, load),
        Kind::Music => music::paint(c, light, inks(light), song),
    }
}

/// The point `r` from (82, 82) at `turn` (0..1, clockwise from the top).
fn polar(turn: f32, r: f32) -> (f32, f32) {
    let (s, k) = (turn * std::f32::consts::TAU).sin_cos();
    (82.0 + r * s, 82.0 - r * k)
}

unsafe fn clock(c: &Canvas, light: bool, now: &Now) {
    let (face, ink, tick) = if light { (0xFFFF_FFFF, 0xFF00_0000, 0xFFB4_B4B8) } else { (0xFF2C_2C2E, 0xFFFF_FFFF, 0xFF6A_6A70) };
    c.dot(82.0, 82.0, 72.0, face);
    for i in 0..60 {
        let turn = i as f32 / 60.0;
        let ((x, y), (x2, y2)) = (polar(turn, 68.0), polar(turn, if i % 5 == 0 { 63.0 } else { 65.0 }));
        c.line((x, y), (x2, y2), if i % 5 == 0 { 1.6 } else { 1.0 }, if i % 5 == 0 { ink } else { tick });
    }
    for n in 1..=12 {
        let (x, y) = polar(n as f32 / 12.0, 52.0);
        c.text(&n.to_string(), [x - 15.0, y - 11.0, 30.0, 22.0], (16, 600), ink, DT_CENTER);
    }
    let [h, m, s] = now.time.map(|v| v as f32);
    let hand = |turn: f32, len: f32, wide: f32| unsafe {
        c.line(polar(turn, 0.0), polar(turn, 13.0), 2.4, ink); // the thin neck, then the hand itself
        c.line(polar(turn, 13.0), polar(turn, len), wide, ink);
    };
    hand((h % 12.0 + m / 60.0) / 12.0, 36.0, 6.0);
    hand((m + s / 60.0) / 60.0, 60.0, 6.0);
    c.dot(82.0, 82.0, 4.0, ink);
    let second = s / 60.0;
    c.line(polar(second + 0.5, 13.0), polar(second, 65.0), 1.5, 0xFFFF_9500);
    c.dot(82.0, 82.0, 2.8, 0xFFFF_9500);
    c.dot(82.0, 82.0, 1.2, face);
}

fn tag() -> &'static str {
    match winrust_common::lang() {
        Lang::En => "en-US", Lang::Ru => "ru-RU", Lang::Ja => "ja-JP", Lang::Pt => "pt-BR", Lang::Zh => "zh-CN", Lang::Cs => "cs-CZ", Lang::Es => "es-ES", Lang::De => "de-DE",
        Lang::Fr => "fr-FR", Lang::Tr => "tr-TR", Lang::ZhTw => "zh-TW", Lang::Ko => "ko-KR", Lang::Uk => "uk-UA", Lang::Ar => "ar-SA", Lang::Pl => "pl-PL",
    }
}

/// A name out of Windows' own tables, in the language of winrapple.
unsafe fn name(id: u32) -> String {
    let mut b = [0u16; 80];
    let n = windows_sys::Win32::Globalization::GetLocaleInfoEx(crate::w(tag()).as_ptr(), id, b.as_mut_ptr(), 80);
    String::from_utf16_lossy(&b[..(n - 1).max(0) as usize])
}
const DAY: u32 = 0x2A; // LOCALE_SDAYNAME1, Monday
const MONTH: u32 = 0x38; // LOCALE_SMONTHNAME1
const SHORTEST: u32 = 0x60; // LOCALE_SSHORTESTDAYNAME1, Monday

unsafe fn today(c: &Canvas, light: bool, now: &Now) {
    let ([ink, dim], [y, m, d]) = (inks(light), now.date);
    c.text(&name(DAY + geom::weekday(y, m, d) as u32).to_uppercase(), [18.0, 17.0, 134.0, 18.0], (13, 600), RED, DT_LEFT);
    c.text(&d.to_string(), [15.0, 36.0, 140.0, 80.0], (72, 400), ink, DT_LEFT);
    c.text(&format!("{} {y}", name(MONTH + m as u32 - 1)), [18.0, 126.0, 134.0, 20.0], (13, 500), dim, DT_LEFT);
}

unsafe fn month(c: &Canvas, light: bool, now: &Now) {
    let ([ink, dim], [y, m, d]) = (inks(light), now.date);
    c.text(&name(MONTH + m as u32 - 1).to_uppercase(), [17.0, 13.0, 134.0, 16.0], (12, 700), RED, DT_LEFT);
    let (lead, days) = geom::month(y, m, now.first_day);
    let cell = |col: i32, top: f32| [12.0 + 20.0 * col as f32, top, 20.0, 18.0];
    for col in 0..7 {
        c.text(&name(SHORTEST + ((now.first_day + col) % 7) as u32), cell(col, 31.0), (9, 600), dim, DT_CENTER);
    }
    for day in 1..=days {
        let (col, row) = ((lead + day - 1) % 7, (lead + day - 1) / 7);
        let at = cell(col, 48.0 + 17.0 * row as f32);
        if day == d {
            c.dot(at[0] + 10.0, at[1] + 9.0, 8.8, RED);
        }
        let ink = if day == d { 0xFFFF_FFFF } else if (now.first_day + col) % 7 > 4 { dim } else { ink };
        c.text(&day.to_string(), at, (11, if day == d { 700 } else { 500 }), ink, DT_CENTER);
    }
}

unsafe fn system(c: &Canvas, light: bool, load: &Load) {
    let [_, dim] = inks(light);
    let rows = [
        (t!("Процессор", "CPU", ar: "المعالج", ja: "CPU", pt: "CPU", zh: "处理器", cs: "Procesor", es: "CPU", de: "CPU", fr: "Processeur", tr: "İşlemci", tw: "處理器", ko: "CPU", uk: "Процесор", pl: "Procesor"), load.cpu, [0xFFFA_2D55, 0xFFD3_0F45]),
        (t!("Память", "Memory", ar: "الذاكرة", ja: "メモリ", pt: "Memória", zh: "内存", cs: "Paměť", es: "Memoria", de: "Arbeitsspeicher", fr: "Mémoire", tr: "Bellek", tw: "記憶體", ko: "메모리", uk: "Пам’ять", pl: "Pamięć"), load.memory, [0xFF30_D158, 0xFF24_8A3D]),
        (t!("Диск", "Disk", ar: "القرص", ja: "ディスク", pt: "Disco", zh: "磁盘", cs: "Disk", es: "Disco", de: "Datenträger", fr: "Disque", tr: "Disk", tw: "磁碟", ko: "디스크", uk: "Диск", pl: "Dysk"), load.disk, [0xFF0A_9BFF, 0xFF00_71E3]),
    ];
    for (i, (label, percent, [colour, on_white])) in rows.into_iter().enumerate() {
        let r = 56.0 - 17.0 * i as f32;
        c.ring((82.0, 82.0), r, 14.0, 1.0, colour & 0x00FF_FFFF | 0x3300_0000);
        c.ring((82.0, 82.0), r, 14.0, percent as f32 / 100.0, colour);
        let top = 26.0 + 39.0 * i as f32;
        c.text(label, [176.0, top, 156.0, 15.0], (12, 500), dim, DT_LEFT);
        c.text(&format!("{percent} %"), [176.0, top + 13.0, 156.0, 24.0], (19, 600), if light { on_white } else { colour }, DT_LEFT);
    }
}
