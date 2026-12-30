//! The countdown: the days until a date, or since it. The file has the date on its first line and a name on the second.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{canvas::Canvas, data::Now, draw::{self, LONG}, geom};
use std::ptr::null;
use windows_sys::Win32::{Globalization::{DATE_SHORTDATE, GetDateFormatEx}, Graphics::Gdi::{DT_CENTER, DT_LEFT, DT_RIGHT}};
use winrust_common::{desk_widgets::{Kind, Size}, style, t};

const ACCENT: u32 = 0xFFFF_9500;

pub(super) fn parse(text: &str) -> (Option<[i32; 3]>, String) {
    let mut lines = text.lines();
    let date: Option<Vec<i32>> = lines.next().unwrap_or_default().trim().split('-').map(|v| v.parse().ok()).collect();
    let date = date.and_then(|d| <[i32; 3]>::try_from(d).ok()).filter(|&[y, m, d]| (1601..=9999).contains(&y) && (1..=12).contains(&m) && (1..=geom::month(y, m, 0).1).contains(&d));
    (date, lines.next().unwrap_or_default().trim().to_string())
}

pub(super) fn text(date: Option<[i32; 3]>, name: &str) -> String {
    format!("{}\n{}", date.map_or_else(String::new, |[y, m, d]| format!("{y}-{m:02}-{d:02}")), name.trim())
}

/// The date as Windows is set to show it.
unsafe fn shown([y, m, d]: [i32; 3]) -> String {
    let mut b = [0u16; 80];
    let n = GetDateFormatEx(null(), DATE_SHORTDATE, &draw::system_time(&Now { date: [y, m, d], time: [0; 3], first_day: 0 }), null(), b.as_mut_ptr(), 80, null());
    String::from_utf16_lossy(&b[..(n - 1).max(0) as usize])
}

/// What stands beside the number.
fn unit(days: i32) -> &'static str {
    match days {
        1 => t!("день остался", "day left", ar: "يوم متبقٍ", ja: "日後", pt: "dia restante", zh: "天后", cs: "den zbývá", es: "día restante", de: "Tag noch", fr: "jour restant", tr: "gün kaldı", tw: "天後", ko: "일 남음", uk: "день залишився", pl: "dzień pozostał"),
        2.. => t!("дн. осталось", "days left", ar: "أيام متبقية", ja: "日後", pt: "dias restantes", zh: "天后", cs: "dnů zbývá", es: "días restantes", de: "Tage noch", fr: "jours restants", tr: "gün kaldı", tw: "天後", ko: "일 남음", uk: "дн. залишилося", pl: "dni pozostało"),
        -1 => t!("день назад", "day ago", ar: "يوم مضى", ja: "日前", pt: "dia atrás", zh: "天前", cs: "den poté", es: "día después", de: "Tag her", fr: "jour écoulé", tr: "gün önce", tw: "天前", ko: "일 전", uk: "день тому", pl: "dzień temu"),
        _ => t!("дн. назад", "days ago", ar: "أيام مضت", ja: "日前", pt: "dias atrás", zh: "天前", cs: "dnů poté", es: "días después", de: "Tage her", fr: "jours écoulés", tr: "gün önce", tw: "天前", ko: "일 전", uk: "дн. тому", pl: "dni temu"),
    }
}

pub(super) unsafe fn paint(c: &Canvas, size: Size, [ink, dim]: [u32; 2], now: &Now, text: &str) {
    let ((date, name), (w, h)) = (parse(text), draw::size(size));
    let Some(date) = date else {
        let mid = h as f32 / 2.0;
        c.line_of("\u{E787}", [0.0, mid - 40.0, w as f32, 44.0], (38, 400, style::icon_face()), dim, DT_CENTER);
        return c.text(choose(), [8.0, mid + 10.0, w as f32 - 16.0, 20.0], (13, 600), dim, DT_CENTER);
    };
    let number = |[y, m, d]: [i32; 3]| geom::day_number(y, m, d);
    let days = number(date) - number(now.date);
    let (big, unit) = if days == 0 { (Kind::Today.name().to_string(), "") } else { (days.abs().to_string(), unit(days)) };
    let name = if name.is_empty() { Kind::Countdown.name() } else { &name };
    // a word or a long number is as wide as the card allows
    let fit = |high: f32, room: f32| high.min(room / (big.chars().map(|c| if c.is_ascii() { 0.58 } else { 0.95 }).sum::<f32>())) as i32;
    match size {
        Size::Small => {
            c.text(name, [17.0, 16.0, 132.0, 18.0], (14, 600), ACCENT, DT_LEFT);
            c.text(&big, [15.0, 36.0, 140.0, 72.0], (fit(66.0, 132.0), 500), ink, DT_LEFT);
            c.text(unit, [17.0, 108.0, 132.0, 18.0], (14, 600), ink, DT_LEFT);
            c.text(&shown(date), [17.0, 127.0, 132.0, 18.0], (13, 500), dim, DT_LEFT);
        }
        Size::Medium => {
            c.text(name, [22.0, 18.0, 297.0, 24.0], (18, 600), ACCENT, DT_LEFT);
            c.text(&big, [19.0, 42.0, 300.0, 84.0], (fit(80.0, 290.0), 500), ink, DT_LEFT);
            c.text(unit, [22.0, 126.0, 170.0, 20.0], (15, 600), ink, DT_LEFT);
            c.text(&shown(date), [190.0, 126.0, 129.0, 20.0], (14, 500), dim, DT_RIGHT);
        }
        Size::Large => {
            let line = |s: &str, y: f32, high: f32, font, ink| unsafe { c.text(s, [20.0, y, LONG as f32 - 40.0, high], font, ink, DT_CENTER) };
            line(name, 34.0, 32.0, (24, 600), ACCENT);
            line(&big, 76.0, 156.0, (fit(148.0, 290.0), 500), ink);
            line(unit, 236.0, 30.0, (22, 600), ink);
            line(&shown(date), 270.0, 24.0, (17, 500), dim);
        }
    }
}

pub(super) fn choose() -> &'static str {
    t!("Выбрать дату…", "Choose a date…", ar: "اختيار تاريخ…", ja: "日付を選択…", pt: "Escolher data…", zh: "选择日期…", cs: "Vybrat datum…", es: "Elegir fecha…", de: "Datum wählen …", fr: "Choisir une date…", tr: "Tarih seç…", tw: "選擇日期…", ko: "날짜 선택…", uk: "Вибрати дату…", pl: "Wybierz datę…")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_holds_a_real_date_or_none() {
        assert_eq!(parse(&text(Some([2027, 1, 7]), " Release ")), (Some([2027, 1, 7]), "Release".into()));
        assert_eq!(parse(&text(None, "Name")), (None, "Name".into()));
        for bad in ["", "2027-02-29", "2027-13-01", "2027-1", "2027-1-1-1", "a-b-c", "0-1-1"] { assert_eq!(parse(bad).0, None, "{bad}"); }
        assert_eq!(geom::day_number(2027, 1, 7) - geom::day_number(2026, 12, 30), 8);
        assert_eq!(geom::day_number(2028, 3, 1) - geom::day_number(2027, 3, 1), 366);
    }
}
