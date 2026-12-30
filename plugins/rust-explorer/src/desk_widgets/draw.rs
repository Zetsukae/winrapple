//! The pictures on the cards, in units of 1/96 inch from the card's corner.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{Given, batteries, canvas::Canvas, data::{Now, Load}, editor, geom, music, notes, photos, until, world};
use std::ptr::null;
use windows_sys::Win32::{Foundation::SYSTEMTIME, Globalization::{GetDateFormatEx, GetLocaleInfoEx, GetTimeFormatEx, LOCALE_SMONTHDAY, TIME_NOSECONDS}, Graphics::Gdi::{DT_CENTER, DT_LEFT}};
use winrust_common::{Lang, desk_widgets::{Kind, Size}, t};

/// The side of a small card.
pub(super) const SIDE: i32 = 164;
/// Between two cards: a longer one covers two small ones and this.
pub(super) const GAP: i32 = 13;
pub(super) const RADIUS: f32 = 24.0;
const RED: u32 = 0xFFFF_3B30;

pub(super) const LONG: i32 = 2 * SIDE + GAP;
/// How many times a large card is as long as a small one.
const BIG: f32 = LONG as f32 / SIDE as f32;

pub(super) fn size(size: Size) -> (i32, i32) {
    match size {
        Size::Small => (SIDE, SIDE),
        Size::Medium => (LONG, SIDE),
        Size::Large => (LONG, LONG),
    }
}

/// How many cells of the icon grid a card stands on.
pub(super) fn cells(size: Size) -> (i32, i32) {
    match size {
        Size::Small => (2, 2),
        Size::Medium => (4, 2),
        Size::Large => (4, 4),
    }
}

/// The scale (as DPI) at which a small card and its gap fill two cells of `cell` px: cards grow with the icons.
pub(super) fn dpi((cx, cy): (i32, i32)) -> u32 {
    (2 * cx.min(cy) * 96 / (SIDE + GAP)).max(1) as u32
}

/// Text and softer text.
pub(super) fn inks(light: bool) -> [u32; 2] {
    if light { [0xFF1C_1C1E, 0xFF8A_8A8E] } else { [0xFFFF_FFFF, 0xFF98_989F] }
}

pub(super) unsafe fn paint(c: &Canvas, kind: Kind, size: Size, light: bool, now: &Now, load: &Load, given: &Given) {
    let (w, h) = self::size(size);
    let (w, h) = (w as f32, h as f32);
    // the clock stands in a black case in both looks, as on a Mac
    let ground = if light && kind != Kind::Clock { 0xF7FF_FFFF } else { 0xF71C_1C1E };
    // the field over a note is not see-through
    c.card(w, h, RADIUS, if kind == Kind::Notes && editor::writes(kind) { ground | 0xFF00_0000 } else { ground });
    match kind {
        Kind::Clock => clock(c, size, light, now),
        Kind::Today => today(c, size, light, now),
        Kind::Month => month(c, size, light, now),
        Kind::System => system(c, size, light, load),
        Kind::Music => music::paint(c, size, light, inks(light), &given.song),
        Kind::Batteries => batteries::paint(c, size, light, inks(light), &given.levels),
        Kind::World => world::paint(c, size, light, inks(light), now, &given.cities),
        Kind::Countdown => until::paint(c, size, inks(light), now, &given.text),
        Kind::Notes => notes::paint(c, size, light, inks(light), &given.text),
        Kind::Photos => photos::paint(c, size, inks(light)[1], &given.text),
    }
}

unsafe fn clock(c: &Canvas, size: Size, light: bool, now: &Now) {
    dial(c, if size == Size::Large { BIG } else { 1.0 }, light, now);
    if size != Size::Medium { return; }
    let ([ink, dim], [y, m, d]) = (inks(false), now.date); // on the black case
    let left = LONG as f32 / 2.0 + 14.0;
    c.text(&name(DAY + geom::weekday(y, m, d) as u32).to_uppercase(), [left, 34.0, 146.0, 18.0], (13, 600), RED, DT_LEFT);
    c.text(&time(now), [left - 2.0, 52.0, 152.0, 54.0], (44, 500), ink, DT_LEFT);
    c.text(&day_and_month(now), [left, 108.0, 146.0, 20.0], (14, 500), dim, DT_LEFT);
}

/// The clock itself, `z` times as big as on a small card.
unsafe fn dial(c: &Canvas, z: f32, light: bool, now: &Now) {
    let mid = 82.0 * z;
    // the point `r` from the middle at `turn` (0..1, clockwise from the top)
    let polar = |turn: f32, r: f32| {
        let (s, k) = (turn * std::f32::consts::TAU).sin_cos();
        (mid + r * z * s, mid - r * z * k)
    };
    let (face, ink, tick) = if light { (0xFFFF_FFFF, 0xFF00_0000, 0xFFB4_B4B8) } else { (0xFF2C_2C2E, 0xFFFF_FFFF, 0xFF6A_6A70) };
    c.dot(mid, mid, 72.0 * z, face);
    for i in 0..60 {
        let turn = i as f32 / 60.0;
        let (from, to) = (polar(turn, 68.0), polar(turn, if i % 5 == 0 { 63.0 } else { 65.0 }));
        c.line(from, to, z * if i % 5 == 0 { 1.6 } else { 1.0 }, if i % 5 == 0 { ink } else { tick });
    }
    for n in 1..=12 {
        let (x, y) = polar(n as f32 / 12.0, 52.0);
        c.text(&n.to_string(), [x - 15.0 * z, y - 11.0 * z, 30.0 * z, 22.0 * z], ((16.0 * z) as i32, 600), ink, DT_CENTER);
    }
    let [h, m, s] = now.time.map(|v| v as f32);
    let hand = |turn: f32, len: f32| unsafe {
        c.line(polar(turn, 0.0), polar(turn, 13.0), 2.4 * z, ink); // the thin neck, then the hand itself
        c.line(polar(turn, 13.0), polar(turn, len), 6.0 * z, ink);
    };
    hand((h % 12.0 + m / 60.0) / 12.0, 36.0);
    hand((m + s / 60.0) / 60.0, 60.0);
    c.dot(mid, mid, 4.0 * z, ink);
    let second = s / 60.0;
    c.line(polar(second + 0.5, 13.0), polar(second, 65.0), 1.5 * z, 0xFFFF_9500);
    c.dot(mid, mid, 2.8 * z, 0xFFFF_9500);
    c.dot(mid, mid, 1.2 * z, face);
}

pub(super) fn tag() -> &'static str {
    match winrust_common::lang() {
        Lang::En => "en-US", Lang::Ru => "ru-RU", Lang::Ja => "ja-JP", Lang::Pt => "pt-BR", Lang::Zh => "zh-CN", Lang::Cs => "cs-CZ", Lang::Es => "es-ES", Lang::De => "de-DE",
        Lang::Fr => "fr-FR", Lang::Tr => "tr-TR", Lang::ZhTw => "zh-TW", Lang::Ko => "ko-KR", Lang::Uk => "uk-UA", Lang::Ar => "ar-SA", Lang::Pl => "pl-PL",
    }
}

/// A name out of Windows' own tables, in the language of winrapple.
unsafe fn name(id: u32) -> String {
    let mut b = [0u16; 80];
    let n = GetLocaleInfoEx(crate::w(tag()).as_ptr(), id, b.as_mut_ptr(), 80);
    String::from_utf16_lossy(&b[..(n - 1).max(0) as usize])
}
const DAY: u32 = 0x2A; // LOCALE_SDAYNAME1, Monday
const MONTH: u32 = 0x38; // LOCALE_SMONTHNAME1
const SHORTEST: u32 = 0x60; // LOCALE_SSHORTESTDAYNAME1, Monday

pub(super) fn system_time(now: &Now) -> SYSTEMTIME {
    let ([y, m, d], [h, min, s]) = (now.date.map(|v| v as u16), now.time.map(|v| v as u16));
    SYSTEMTIME { wYear: y, wMonth: m, wDay: d, wHour: h, wMinute: min, wSecond: s, wDayOfWeek: 0, wMilliseconds: 0 }
}

/// Hours and minutes as Windows is set to show them.
pub(super) unsafe fn time(now: &Now) -> String {
    let mut b = [0u16; 80];
    let n = GetTimeFormatEx(null(), TIME_NOSECONDS, &system_time(now), null(), b.as_mut_ptr(), 80);
    String::from_utf16_lossy(&b[..(n - 1).max(0) as usize])
}

/// "30 December", in the order of the language of winrapple.
pub(super) unsafe fn day_and_month(now: &Now) -> String {
    let tag = crate::w(if winrust_common::lang() == Lang::Ar { "ar-EG" } else { tag() }); // Saudi Arabia counts the days in another calendar
    let (mut pattern, mut b) = ([0u16; 80], [0u16; 80]);
    GetLocaleInfoEx(tag.as_ptr(), LOCALE_SMONTHDAY, pattern.as_mut_ptr(), 80);
    let n = GetDateFormatEx(tag.as_ptr(), 0, &system_time(now), pattern.as_ptr(), b.as_mut_ptr(), 80, null());
    String::from_utf16_lossy(&b[..(n - 1).max(0) as usize])
}

unsafe fn today(c: &Canvas, size: Size, light: bool, now: &Now) {
    let ([ink, dim], [y, m, d]) = (inks(light), now.date);
    let (weekday, month) = (name(DAY + geom::weekday(y, m, d) as u32).to_uppercase(), format!("{} {y}", name(MONTH + m as u32 - 1)));
    if size != Size::Large {
        c.text(&weekday, [18.0, 17.0, 134.0, 18.0], (13, 600), RED, DT_LEFT);
        c.text(&d.to_string(), [15.0, 36.0, 140.0, 80.0], (72, 400), ink, DT_LEFT);
        c.text(&month, [18.0, 126.0, 134.0, 20.0], (13, 500), dim, DT_LEFT);
        if size == Size::Medium { days(c, light, now, (y, m), [(SIDE + GAP) as f32, -9.0], 1.0); }
        return;
    }
    c.text(&weekday, [26.0, 24.0, 290.0, 26.0], (20, 600), RED, DT_LEFT);
    c.text(&d.to_string(), [20.0, 50.0, 300.0, 146.0], (136, 400), ink, DT_LEFT);
    c.text(&month, [26.0, 198.0, 290.0, 28.0], (20, 500), dim, DT_LEFT);
    // this week
    c.round(26.0, 240.0, 289.0, 1.0, 0.0, dim & 0x00FF_FFFF | 0x4000_0000);
    let first = (geom::weekday(y, m, d) - now.first_day).rem_euclid(7);
    for col in 0..7 {
        let (x, day) = (22.0 + 42.4 * col as f32, geom::day_after((y, m, d), col - first));
        let (name, rest) = (name(SHORTEST + ((now.first_day + col) % 7) as u32), (now.first_day + col) % 7 > 4);
        c.text(&name, [x, 254.0, 42.4, 18.0], (12, 600), dim, DT_CENTER);
        if col == first { c.dot(x + 21.2, 293.0, 17.0, RED); }
        let ink = if col == first { 0xFFFF_FFFF } else if rest { dim } else { ink };
        c.text(&day.to_string(), [x, 281.0, 42.4, 24.0], (18, if col == first { 700 } else { 500 }), ink, DT_CENTER);
    }
}

unsafe fn month(c: &Canvas, size: Size, light: bool, now: &Now) {
    let [y, m, _] = now.date;
    let z = if size == Size::Large { BIG } else { 1.0 };
    let title = |m: i32, x: f32| unsafe { c.text(&name(MONTH + m as u32 - 1).to_uppercase(), [x + 17.0 * z, 13.0 * z, 134.0 * z, 16.0 * z], ((12.0 * z) as i32, 700), RED, DT_LEFT) };
    title(m, 0.0);
    days(c, light, now, (y, m), [0.0, 0.0], z);
    if size == Size::Medium {
        let (next, x) = (if m == 12 { (y + 1, 1) } else { (y, m + 1) }, (SIDE + GAP) as f32);
        title(next.1, x);
        days(c, light, now, next, [x, 0.0], 1.0);
    }
}

/// The days of a month under the letters of the week, `z` times as big as on a small card.
pub(super) unsafe fn days(c: &Canvas, light: bool, now: &Now, (y, m): (i32, i32), [x, y0]: [f32; 2], z: f32) {
    let [ink, dim] = inks(light);
    let (lead, days) = geom::month(y, m, now.first_day);
    let cell = |col: i32, top: f32| [x + (12.0 + 20.0 * col as f32) * z, y0 + top * z, 20.0 * z, 18.0 * z];
    let font = |high: f32| if z > 1.0 { (high * z * 0.86) as i32 } else { high as i32 };
    let step = row_step(z, lead + days);
    for col in 0..7 {
        c.text(&name(SHORTEST + ((now.first_day + col) % 7) as u32), cell(col, 31.0), (font(9.0), 600), dim, DT_CENTER);
    }
    for day in 1..=days {
        let (col, row) = ((lead + day - 1) % 7, (lead + day - 1) / 7);
        let (at, today) = (cell(col, 48.0 + step * row as f32), [y, m, day] == now.date);
        if today {
            c.dot(at[0] + 10.0 * z, at[1] + 9.0 * z, 8.8 * z, RED);
        }
        let ink = if today { 0xFFFF_FFFF } else if (now.first_day + col) % 7 > 4 { dim } else { ink };
        c.text(&day.to_string(), at, (font(11.0), if today { 700 } else { 500 }), ink, DT_CENTER);
    }
}

/// The day of the month at a point of what `days` drew.
pub(super) fn day_at((x, y): (f32, f32), (year, m): (i32, i32), first_day: i32, z: f32) -> Option<i32> {
    let (lead, days) = geom::month(year, m, first_day);
    let step = row_step(z, lead + days);
    let (col, row) = (((x / z - 12.0) / 20.0).floor() as i32, ((y / z - 48.0 + (step - 18.0) / 2.0) / step).floor() as i32);
    let day = row * 7 + col - lead + 1;
    ((0..7).contains(&col) && row >= 0 && (1..=days).contains(&day)).then_some(day)
}

/// From one week to the next; a large month without a sixth one has more room.
fn row_step(z: f32, cells: i32) -> f32 {
    if z > 1.0 && cells <= 35 { 20.0 } else { 17.0 }
}

pub(super) unsafe fn month_name(m: i32) -> String {
    name(MONTH + m as u32 - 1)
}

unsafe fn system(c: &Canvas, size: Size, light: bool, load: &Load) {
    let [_, dim] = inks(light);
    let rows = [
        (t!("Процессор", "CPU", ar: "المعالج", ja: "CPU", pt: "CPU", zh: "处理器", cs: "Procesor", es: "CPU", de: "CPU", fr: "Processeur", tr: "İşlemci", tw: "處理器", ko: "CPU", uk: "Процесор", pl: "Procesor"), load.cpu, [0xFFFA_2D55, 0xFFD3_0F45]),
        (t!("Память", "Memory", ar: "الذاكرة", ja: "メモリ", pt: "Memória", zh: "内存", cs: "Paměť", es: "Memoria", de: "Arbeitsspeicher", fr: "Mémoire", tr: "Bellek", tw: "記憶體", ko: "메모리", uk: "Пам’ять", pl: "Pamięć"), load.memory, [0xFF30_D158, 0xFF24_8A3D]),
        (t!("Диск", "Disk", ar: "القرص", ja: "ディスク", pt: "Disco", zh: "磁盘", cs: "Disk", es: "Disco", de: "Datenträger", fr: "Disque", tr: "Disk", tw: "磁碟", ko: "디스크", uk: "Диск", pl: "Dysk"), load.disk, [0xFF0A_9BFF, 0xFF00_71E3]),
    ];
    // where the rings are, the radius of the first, how wide they are and from one to the next
    let (mid, r, wide, step) = match size {
        Size::Small => ((82.0, 63.0), 43.0, 11.0, 13.5),
        Size::Medium => ((82.0, 82.0), 56.0, 14.0, 17.0),
        Size::Large => ((LONG as f32 / 2.0, 138.0), 101.0, 25.0, 30.0),
    };
    for (i, (label, percent, [colour, on_white])) in rows.into_iter().enumerate() {
        let (r, i) = (r - step * i as f32, i as f32);
        c.ring(mid, r, wide, 1.0, colour & 0x00FF_FFFF | 0x3300_0000);
        c.ring(mid, r, wide, percent as f32 / 100.0, colour);
        let (ink, share) = (if light { on_white } else { colour }, format!("{percent} %"));
        match size {
            Size::Small => c.text(&share, [10.0 + 48.0 * i, 128.0, 48.0, 20.0], (13, 600), ink, DT_CENTER),
            Size::Medium => {
                let top = 26.0 + 39.0 * i;
                c.text(label, [176.0, top, 156.0, 15.0], (12, 500), dim, DT_LEFT);
                c.text(&share, [176.0, top + 13.0, 156.0, 24.0], (19, 600), ink, DT_LEFT);
            }
            Size::Large => {
                let left = 16.0 + 103.0 * i;
                c.text(label, [left, 268.0, 103.0, 18.0], (13, 500), dim, DT_CENTER);
                c.text(&share, [left, 285.0, 103.0, 32.0], (25, 600), ink, DT_CENTER);
            }
        }
    }
}
