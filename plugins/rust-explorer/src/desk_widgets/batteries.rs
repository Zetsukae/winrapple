//! The battery card: a ring for each device, and the PC's own battery first. The bar reads the devices every 30 s and sends
//! what it found; without the bar only the PC's own is known. Drawn in units of 1/96 inch from the card's corner.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{canvas::Canvas, draw::{LONG, SIDE}, store};
use std::{cell::{Cell, RefCell}, mem::zeroed, ptr::null};
use windows_sys::Win32::{Foundation::{HWND, LPARAM, LRESULT}, Graphics::Gdi::{DT_CENTER, DT_LEFT, DT_RIGHT}, System::{DataExchange::COPYDATASTRUCT, Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS}}, UI::WindowsAndMessaging::{FindWindowW, PostMessageW}};
use winrust_common::{desk_widgets::{Battery, Size}, style, t};

#[derive(Clone, PartialEq, Debug)]
pub(super) struct Level { pub(super) of: Battery, pub(super) charging: bool }

/// Seconds without news from the bar after which its levels are old.
const OLD: u32 = 100;
const PC: char = '\u{E7F8}';
const NONE: &str = "\u{E996}";
const BOLT: &str = "\u{E945}";

thread_local! {
    static SENT: RefCell<Vec<Battery>> = const { RefCell::new(vec![]) };
    static AGE: Cell<u32> = const { Cell::new(0) };
}

/// A new card does not wait for the bar's next look.
pub(super) unsafe fn ask(h: HWND) {
    PostMessageW(FindWindowW(crate::w("topbar").as_ptr(), null()), store::date_msg(), h as usize, store::ASK_BATTERIES);
}

/// The bar's WM_COPYDATA; other programs' are left alone.
pub(super) unsafe fn take(lp: LPARAM) -> LRESULT {
    let Some(d) = (lp as *const COPYDATASTRUCT).as_ref().filter(|d| d.dwData == store::BATTERIES && d.cbData <= 8192) else { return 0 };
    let text = if d.lpData.is_null() || d.cbData == 0 { &[] } else { std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize) };
    SENT.set(store::batteries_from(&String::from_utf8_lossy(text)));
    AGE.set(0);
    1
}

/// Counts a second. Half way to being old it asks: the bar may have started after the card.
pub(super) unsafe fn beat(h: HWND) {
    AGE.set((AGE.get() + 1).min(OLD));
    if AGE.get() == OLD / 2 { ask(h); }
    if AGE.get() == OLD { SENT.take(); }
}

pub(super) unsafe fn levels() -> Vec<Level> {
    let mut s: SYSTEM_POWER_STATUS = zeroed();
    let own = if GetSystemPowerStatus(&mut s) != 0 { own(&s) } else { None };
    own.into_iter().chain(SENT.with_borrow(|s| s.iter().map(|b| Level { of: b.clone(), charging: false }).collect::<Vec<_>>())).collect()
}

/// The PC's own battery. 128: it has none; 255: unknown.
fn own(s: &SYSTEM_POWER_STATUS) -> Option<Level> {
    (s.BatteryFlag & 128 == 0 && s.BatteryLifePercent <= 100).then(|| Level {
        of: Battery { name: t!("Этот компьютер", "This PC", ar: "هذا الكمبيوتر", ja: "PC", pt: "Este Computador", zh: "此电脑", cs: "Tento počítač", es: "Este equipo", de: "Dieser PC", fr: "Ce PC", tr: "Bu Bilgisayar", tw: "本機", ko: "내 PC", uk: "Цей ПК", pl: "Ten komputer").into(), percent: s.BatteryLifePercent, glyph: PC },
        charging: s.ACLineStatus == 1,
    })
}

/// A ring with the device's sign in it; None: an empty place.
unsafe fn ring(c: &Canvas, (x, y): (f32, f32), r: f32, light: bool, [ink, _]: [u32; 2], level: Option<&Level>) {
    let wide = r * 0.23;
    c.ring((x, y), r, wide, 1.0, ink & 0x00FF_FFFF | if light { 0x1200_0000 } else { 0x2200_0000 });
    let Some(l) = level else { return };
    c.ring((x, y), r, wide, f32::from(l.of.percent) / 100.0, if l.of.percent <= 20 { 0xFFFF_3B30 } else if light { 0xFF34_C759 } else { 0xFF30_D158 });
    c.line_of(&l.of.glyph.to_string(), [x - r, y - r, 2.0 * r, 2.0 * r], ((r * 0.78) as i32, 400, style::icon_face()), ink, DT_CENTER);
    if l.charging {
        let high = r * 0.62;
        c.dot(x, y - r, high * 0.62, if light { 0xFFFF_FFFF } else { 0xFF1C_1C1E }); // a gap in the ring for the bolt
        c.line_of(BOLT, [x - r, y - r - high / 2.0, 2.0 * r, high], (high as i32, 400, style::icon_face()), ink, DT_CENTER);
    }
}

pub(super) unsafe fn paint(c: &Canvas, size: Size, light: bool, inks: [u32; 2], levels: &[Level]) {
    let ([ink, dim], (w, h)) = (inks, super::draw::size(size));
    let share = |l: &Level| format!("{} %", l.of.percent);
    if levels.is_empty() {
        let (mid, w) = (h as f32 / 2.0, w as f32);
        c.line_of(NONE, [0.0, mid - 38.0, w, 44.0], (38, 400, style::icon_face()), dim, DT_CENTER);
        let text = t!("Нет батарей", "No batteries", ar: "لا توجد بطاريات", ja: "バッテリーなし", pt: "Sem baterias", zh: "没有电池", cs: "Žádné baterie", es: "Sin baterías", de: "Keine Batterien", fr: "Aucune batterie", tr: "Pil yok", tw: "沒有電池", ko: "배터리 없음", uk: "Немає батарей", pl: "Brak baterii");
        return c.text(text, [12.0, mid + 12.0, w - 24.0, 20.0], (13, 600), dim, DT_CENTER);
    }
    match size {
        Size::Small if levels.len() == 1 => {
            ring(c, (82.0, 66.0), 42.0, light, inks, levels.first());
            c.text(&share(&levels[0]), [12.0, 122.0, 140.0, 26.0], (21, 600), ink, DT_CENTER);
        }
        Size::Small => for i in 0..4 {
            ring(c, (47.0 + 70.0 * (i % 2) as f32, 47.0 + 70.0 * (i / 2) as f32), 26.0, light, inks, levels.get(i));
        },
        Size::Medium => for i in 0..4 {
            let x = LONG as f32 / 2.0 + (i as f32 - 1.5) * 79.0;
            ring(c, (x, 66.0), 29.0, light, inks, levels.get(i));
            if let Some(l) = levels.get(i) { c.text(&share(l), [x - 39.0, 110.0, 78.0, 26.0], (19, 600), ink, DT_CENTER); }
        },
        Size::Large => for (i, l) in levels.iter().take(6).enumerate() {
            let (y, right) = (SIDE as f32 * 0.24 + 52.0 * i as f32, LONG as f32 - 22.0);
            if i > 0 { c.round(76.0, y - 26.5, right - 76.0, 1.0, 0.0, dim & 0x00FF_FFFF | 0x4000_0000); }
            ring(c, (42.0, y), 18.0, light, inks, Some(l));
            c.text(&l.of.name, [76.0, y - 12.0, right - 76.0 - 66.0, 24.0], (15, 500), ink, DT_LEFT);
            c.text(&share(l), [right - 62.0, y - 12.0, 62.0, 24.0], (15, 600), dim, DT_RIGHT);
        },
    }
}

/// Levels for tests: this PC, and as many devices as asked for.
#[cfg(test)]
pub(super) fn invent(devices: usize) -> Vec<Level> {
    let all = [("MX Master 3S", 80, '\u{E962}'), ("AirPods Pro", 64, '\u{E7F6}'), ("DualSense", 15, '\u{E7FC}'), ("MX Keys", 100, '\u{E765}'), ("Arctis Nova 7", 42, '\u{E7F6}')];
    let pc = SYSTEM_POWER_STATUS { ACLineStatus: 1, BatteryFlag: 8, BatteryLifePercent: 91, ..unsafe { zeroed() } };
    let mut v: Vec<_> = all[..devices].iter().map(|&(name, percent, glyph)| Level { of: Battery { name: name.into(), percent, glyph }, charging: false }).collect();
    if devices > 1 { v.insert(0, own(&pc).unwrap()); }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pc_without_a_battery_shows_none() {
        let s = |flag, percent| SYSTEM_POWER_STATUS { ACLineStatus: 0, BatteryFlag: flag, BatteryLifePercent: percent, ..unsafe { zeroed() } };
        assert_eq!([own(&s(128, 255)), own(&s(255, 255)), own(&s(0, 255))], [None, None, None]);
        assert_eq!(own(&s(1, 70)).map(|l| (l.of.percent, l.charging)), Some((70, false)));
    }

    #[test]
    fn what_the_bar_sent_is_forgotten_when_no_more_comes() {
        let text = store::batteries_text([Battery { name: "Mouse".into(), percent: 7, glyph: 'm' }].into_iter());
        let mut d = COPYDATASTRUCT { dwData: 1, cbData: text.len() as u32, lpData: text.as_ptr() as *mut _ };
        let devices = || SENT.with_borrow(Vec::len);
        unsafe {
            assert_eq!((take(&raw const d as LPARAM), take(0), devices()), (0, 0, 0));
            d.dwData = store::BATTERIES;
            assert_eq!((take(&raw const d as LPARAM), devices()), (1, 1));
            for _ in 1..OLD { beat(std::ptr::null_mut()); }
            assert_eq!(devices(), 1);
            beat(std::ptr::null_mut());
            assert_eq!(devices(), 0);
        }
    }
}
