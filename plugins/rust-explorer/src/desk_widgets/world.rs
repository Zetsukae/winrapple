//! The world clock: up to four cities. Their names in every language and their time zones come from the ICU in Windows (since
//! 10 1903), so nothing is asked of the internet. Drawn in units of 1/96 inch from the card's corner.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{canvas::Canvas, data::Now, draw::{self, LONG}, geom};
use crate::{menu, w};
use std::{ffi::{CString, c_char, c_void}, ptr::null_mut, cell::RefCell, sync::OnceLock};
use windows_sys::Win32::{Graphics::Gdi::{DT_CENTER, DT_LEFT, DT_RIGHT}, System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW}, UI::WindowsAndMessaging::{CreatePopupMenu, HMENU}};
use winrust_common::{desk_widgets::{Kind, Size}, style, t};

/// The menu's rows, one per city from here on.
pub(super) const FIRST: usize = 300;
const MOST: usize = 4;
const FROM_START: [&str; MOST] = ["Europe/London", "America/New_York", "Asia/Tokyo", "Australia/Sydney"];

const EUROPE: &[&str] = &["Europe/Athens", "Europe/Berlin", "Europe/Istanbul", "Europe/Kiev", "Europe/Lisbon", "Europe/London", "Europe/Madrid", "Europe/Moscow", "Europe/Paris", "Europe/Prague", "Europe/Rome", "Europe/Stockholm", "Europe/Warsaw", "Europe/Zurich"];
const AMERICA: &[&str] = &["America/Bogota", "America/Buenos_Aires", "America/Chicago", "America/Denver", "America/Los_Angeles", "America/Mexico_City", "America/New_York", "America/Sao_Paulo", "America/Toronto", "America/Vancouver"];
const ASIA: &[&str] = &["Asia/Bangkok", "Asia/Dubai", "Asia/Hong_Kong", "Asia/Jakarta", "Asia/Calcutta", "Asia/Manila", "Asia/Riyadh", "Asia/Seoul", "Asia/Shanghai", "Asia/Singapore", "Asia/Taipei", "Asia/Tokyo"];
const SOUTH: &[&str] = &["Africa/Cairo", "Africa/Casablanca", "Africa/Johannesburg", "Africa/Lagos", "Africa/Nairobi", "Australia/Melbourne", "Australia/Perth", "Australia/Sydney", "Pacific/Auckland", "Pacific/Honolulu"];

fn cities() -> impl Iterator<Item = &'static str> {
    [EUROPE, AMERICA, ASIA, SOUTH].into_iter().flatten().copied()
}

/// A city, the time there and how many minutes it is ahead of here.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct City { name: String, date: [i32; 3], time: [i32; 2], ahead: i32 }

type Open = unsafe extern "C" fn(i32, i32, *const c_char, *const u16, i32, *const u16, i32, *mut i32) -> *mut c_void;
type Format = unsafe extern "C" fn(*const c_void, f64, *mut u16, i32, *mut c_void, *mut i32) -> i32;
type Close = unsafe extern "C" fn(*mut c_void);

/// Loaded by hand: with a normal import the desktop would not start on a Windows without it.
fn icu() -> Option<(Open, Format, Close)> {
    static ICU: OnceLock<Option<(Open, Format, Close)>> = OnceLock::new();
    *ICU.get_or_init(|| unsafe {
        let dll = LoadLibraryExW(w("icu.dll").as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if dll.is_null() { return None; }
        let get = |name: &std::ffi::CStr| GetProcAddress(dll, name.as_ptr() as _);
        Some((std::mem::transmute::<_, Open>(get(c"udat_open")?), std::mem::transmute::<_, Format>(get(c"udat_format")?), std::mem::transmute::<_, Close>(get(c"udat_close")?)))
    })
}

/// `ms` since 1970 as `pattern` says, in a time zone.
unsafe fn format(zone: &str, pattern: &str, tag: &str, ms: f64) -> Option<String> {
    let (open, format, close) = icu()?;
    let (tag, zone, pattern, mut e, mut b) = (CString::new(tag).ok()?, w(zone), w(pattern), 0, [0u16; 80]);
    let f = open(-2, -2, tag.as_ptr(), zone.as_ptr(), -1, pattern.as_ptr(), -1, &mut e); // UDAT_PATTERN
    if f.is_null() { return None; }
    let n = format(f, ms, b.as_mut_ptr(), 80, null_mut(), &mut e);
    close(f);
    (e <= 0 && (1..=80).contains(&n)).then(|| String::from_utf16_lossy(&b[..n as usize]))
}

unsafe fn name(zone: &str) -> String {
    format(zone, "VVV", draw::tag(), 0.0).unwrap_or_else(|| zone.rsplit('/').next().unwrap_or(zone).replace('_', " "))
}

/// The cities of the file; only ones we know, since other programs can write it too.
fn chosen(text: &str) -> Vec<&'static str> {
    let found: Vec<_> = text.lines().filter_map(|l| cities().find(|c| *c == l.trim())).take(MOST).collect();
    if found.is_empty() { FROM_START.to_vec() } else { found }
}

/// One more city or one less. The first goes when there are too many, the last one stays.
fn flip(mut all: Vec<&'static str>, city: &'static str) -> Vec<&'static str> {
    match all.iter().position(|c| *c == city) {
        Some(_) if all.len() == 1 => {}
        Some(i) => { all.remove(i); }
        None => {
            if all.len() == MOST { all.remove(0); }
            all.push(city);
        }
    }
    all
}

fn minutes([y, m, d]: [i32; 3], [h, min]: [i32; 2]) -> i32 {
    geom::day_number(y, m, d) * 1440 + h * 60 + min
}

type Asked = (String, [i32; 3], [i32; 2]);
thread_local! {
    static LAST: RefCell<Option<(Asked, Vec<City>)>> = const { RefCell::new(None) };
}

/// `date` and `time`: here and now. Worked out once a minute, though the card asks every second.
pub(super) unsafe fn there(text: &str, date: [i32; 3], [h, m, _]: [i32; 3]) -> Vec<City> {
    let asked = (text.to_string(), date, [h, m]);
    if let Some(all) = LAST.with_borrow(|l| l.as_ref().filter(|l| l.0 == asked).map(|l| l.1.clone())) { return all; }
    let all = work_out(text, date, [h, m]);
    LAST.set(Some((asked, all.clone())));
    all
}

unsafe fn work_out(text: &str, date: [i32; 3], [h, m]: [i32; 2]) -> Vec<City> {
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_millis() as f64);
    chosen(text).into_iter().filter_map(|zone| {
        let now: Vec<i32> = format(zone, "yyyy M d H m", "en", ms)?.split(' ').filter_map(|v| v.parse().ok()).collect();
        let &[year, month, day, hour, minute] = &now[..] else { return None };
        // the two clocks may be read on both sides of a full minute: every zone is on a quarter of an hour
        let ahead = minutes([year, month, day], [hour, minute]) - minutes(date, [h, m]);
        Some(City { name: name(zone), date: [year, month, day], time: [hour, minute], ahead: (ahead as f32 / 15.0).round() as i32 * 15 })
    }).collect()
}

pub(super) unsafe fn append(m: HMENU, text: &str) {
    let (on, mut id) = (chosen(text), FIRST);
    let all = CreatePopupMenu();
    for (label, zones) in [
        (t!("Европа", "Europe", ar: "أوروبا", ja: "ヨーロッパ", pt: "Europa", zh: "欧洲", cs: "Evropa", es: "Europa", de: "Europa", fr: "Europe", tr: "Avrupa", tw: "歐洲", ko: "유럽", uk: "Європа", pl: "Europa"), EUROPE),
        (t!("Америка", "America", ar: "أمريكا", ja: "アメリカ", pt: "América", zh: "美洲", cs: "Amerika", es: "América", de: "Amerika", fr: "Amérique", tr: "Amerika", tw: "美洲", ko: "아메리카", uk: "Америка", pl: "Ameryka"), AMERICA),
        (t!("Азия", "Asia", ar: "آسيا", ja: "アジア", pt: "Ásia", zh: "亚洲", cs: "Asie", es: "Asia", de: "Asien", fr: "Asie", tr: "Asya", tw: "亞洲", ko: "아시아", uk: "Азія", pl: "Azja"), ASIA),
        (t!("Африка и Океания", "Africa and Oceania", ar: "أفريقيا وأوقيانوسيا", ja: "アフリカ・オセアニア", pt: "África e Oceania", zh: "非洲和大洋洲", cs: "Afrika a Oceánie", es: "África y Oceanía", de: "Afrika und Ozeanien", fr: "Afrique et Océanie", tr: "Afrika ve Okyanusya", tw: "非洲與大洋洲", ko: "아프리카 및 오세아니아", uk: "Африка й Океанія", pl: "Afryka i Oceania"), SOUTH),
    ] {
        let part = CreatePopupMenu();
        for zone in zones {
            menu::item(part, id, "\u{E774}", &name(zone), on.contains(zone));
            id += 1;
        }
        menu::submenu(all, "\u{E774}", label, part);
    }
    menu::submenu(m, "\u{E774}", t!("Города", "Cities", ar: "المدن", ja: "都市", pt: "Cidades", zh: "城市", cs: "Města", es: "Ciudades", de: "Städte", fr: "Villes", tr: "Şehirler", tw: "城市", ko: "도시", uk: "Міста", pl: "Miasta"), all);
}

/// Whether `id` was a city's row.
pub(super) fn pick(id: usize) -> bool {
    let Some(city) = id.checked_sub(FIRST).and_then(|i| cities().nth(i)) else { return false };
    super::keep(Kind::World, &flip(chosen(&super::kept(Kind::World)), city).join("\n"));
    true
}

fn ahead(m: i32) -> String {
    format!("{}{}:{:02}", if m < 0 { '\u{2212}' } else { '+' }, m.abs() / 60, m.abs() % 60)
}

fn day(c: &City, here: [i32; 3]) -> &'static str {
    let number = |[y, m, d]: [i32; 3]| geom::day_number(y, m, d);
    match number(c.date) - number(here) {
        d if d > 0 => t!("Завтра", "Tomorrow", ar: "غدًا", ja: "明日", pt: "Amanhã", zh: "明天", cs: "Zítra", es: "Mañana", de: "Morgen", fr: "Demain", tr: "Yarın", tw: "明天", ko: "내일", uk: "Завтра", pl: "Jutro"),
        d if d < 0 => t!("Вчера", "Yesterday", ar: "أمس", ja: "昨日", pt: "Ontem", zh: "昨天", cs: "Včera", es: "Ayer", de: "Gestern", fr: "Hier", tr: "Dün", tw: "昨天", ko: "어제", uk: "Вчора", pl: "Wczoraj"),
        _ => Kind::Today.name(),
    }
}

/// A clock without a second hand, white by day and dark by night.
unsafe fn dial(c: &Canvas, (x, y): (f32, f32), r: f32, light: bool, [h, m]: [i32; 2]) {
    let by_day = (6..18).contains(&h);
    let (face, ink) = if by_day { (if light { 0xFFEC_ECF0 } else { 0xFFFF_FFFF }, 0xFF1C_1C1E) } else { (if light { 0xFF1C_1C1E } else { 0xFF48_484C }, 0xFFFF_FFFF) };
    let polar = |turn: f32, r: f32| { let (s, k) = (turn * std::f32::consts::TAU).sin_cos(); (x + r * s, y - r * k) };
    c.dot(x, y, r, face);
    for i in 0..12 { c.line(polar(i as f32 / 12.0, r * 0.90), polar(i as f32 / 12.0, r * if i % 3 == 0 { 0.74 } else { 0.82 }), r * 0.04, ink & 0x00FF_FFFF | if i % 3 == 0 { 0xFF00_0000 } else { 0x8000_0000 }); }
    let (h, m) = (h as f32, m as f32);
    c.line((x, y), polar((h % 12.0 + m / 60.0) / 12.0, r * 0.45), r * 0.09, ink);
    c.line((x, y), polar(m / 60.0, r * 0.72), r * 0.09, ink);
    c.dot(x, y, r * 0.09, 0xFFFF_9500);
}

pub(super) unsafe fn paint(c: &Canvas, size: Size, light: bool, [ink, dim]: [u32; 2], here: &Now, all: &[City]) {
    let time = |city: &City| unsafe { draw::time(&Now { date: city.date, time: [city.time[0], city.time[1], 0], first_day: 0 }) };
    let (w, h) = draw::size(size);
    if all.is_empty() { // a Windows without ICU
        return c.line_of("\u{E774}", [0.0, 0.0, w as f32, h as f32], (38, 400, style::icon_face()), dim, DT_CENTER);
    }
    let n = all.len() as f32;
    for (i, city) in all.iter().enumerate() {
        let i = i as f32;
        match size {
            Size::Small => {
                let y = 82.0 + (i - (n - 1.0) / 2.0) * 34.0;
                c.text(&city.name, [16.0, y - 15.0, 74.0, 17.0], (13, 600), ink, DT_LEFT);
                c.text(&ahead(city.ahead), [16.0, y + 1.0, 74.0, 13.0], (10, 500), dim, DT_LEFT);
                c.text(&time(city), [84.0, y - 13.0, 66.0, 24.0], (17, 500), ink, DT_RIGHT);
            }
            Size::Medium => {
                let x = LONG as f32 / 2.0 + (i - (n - 1.0) / 2.0) * 79.0;
                dial(c, (x, 58.0), 33.0, light, city.time);
                c.text(&city.name, [x - 38.0, 98.0, 76.0, 18.0], (13, 600), ink, DT_CENTER);
                c.text(day(city, here.date), [x - 38.0, 115.0, 76.0, 15.0], (11, 500), dim, DT_CENTER);
                c.text(&ahead(city.ahead), [x - 38.0, 129.0, 76.0, 15.0], (11, 500), dim, DT_CENTER);
            }
            Size::Large => {
                let y = 48.0 + 81.0 * i;
                if i > 0.0 { c.round(92.0, y - 41.0, 227.0, 1.0, 0.0, dim & 0x00FF_FFFF | 0x4000_0000); }
                dial(c, (50.0, y), 28.0, light, city.time);
                c.text(&city.name, [92.0, y - 21.0, 132.0, 22.0], (17, 600), ink, DT_LEFT);
                c.text(&format!("{}, {}", day(city, here.date), ahead(city.ahead)), [92.0, y + 1.0, 140.0, 18.0], (13, 500), dim, DT_LEFT);
                c.text(&time(city), [214.0, y - 18.0, 105.0, 36.0], (27, 400), ink, DT_RIGHT);
            }
        }
    }
}

/// Four cities as they were at one moment, for pictures.
#[cfg(test)]
pub(super) unsafe fn invent(now: &Now) -> Vec<City> {
    FROM_START.into_iter().zip([-60, -360, 480, 600]).map(|(zone, ahead)| {
        let at = now.time[0] * 60 + now.time[1] + ahead;
        City { name: name(zone), date: [now.date[0], now.date[1], now.date[2] + at.div_euclid(1440)], time: [at.rem_euclid(1440) / 60, at.rem_euclid(60)], ahead }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cities_come_and_go() {
        assert_eq!(chosen(""), FROM_START);
        assert_eq!(chosen("Asia/Seoul\r\nNowhere/City\n"), ["Asia/Seoul"]);
        assert_eq!(flip(vec!["Asia/Seoul"], "Asia/Seoul"), ["Asia/Seoul"], "the last one stays");
        assert_eq!(flip(FROM_START.to_vec(), "Asia/Seoul"), ["America/New_York", "Asia/Tokyo", "Australia/Sydney", "Asia/Seoul"]);
        assert_eq!([ahead(0), ahead(330), ahead(-210)], ["+0:00", "+5:30", "\u{2212}3:30"]);
    }

    #[test]
    fn windows_knows_every_city() {
        unsafe {
            let summer = 1_782_000_000_000.0; // June 2026
            assert_eq!(format("Asia/Calcutta", "yyyy M d H m", "en", 0.0).as_deref(), Some("1970 1 1 5 30"));
            assert_eq!(format("Europe/Paris", "VVV", "ru", 0.0).as_deref(), Some("Париж"));
            for zone in cities() { assert_ne!(format(zone, "VVV", "en", summer), format("Nowhere/City", "VVV", "en", summer), "{zone}"); }
            let now = super::super::data::now();
            let all = there("Europe/London\nAsia/Tokyo", now.date, now.time);
            assert!(all.len() == 2 && [480, 540].contains(&(all[1].ahead - all[0].ahead)), "{all:?}");
        }
    }
}
