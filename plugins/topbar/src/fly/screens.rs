//! Win+P in the Apple look: which screens are used, as four large tiles in the middle of the screen. Windows' own panel
//! does the same; it is shown in the other looks.

use super::*;
use windows_sys::Win32::Devices::Display::{
    DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO, GetDisplayConfigBufferSizes, QDC_ALL_PATHS, QDC_DATABASE_CURRENT, QueryDisplayConfig,
    SDC_APPLY, SetDisplayConfig,
};

const PAD: i32 = SIDE_PAD;
const TILE: (i32, i32) = (124, 122);
const GAP: i32 = CARD_GAP;
const HEAD: i32 = 50;

/// The modes in the order of Win+P, as Windows numbers them (DISPLAYCONFIG_TOPOLOGY_*, also the SDC_TOPOLOGY_* flag).
pub(super) const MODES: [u32; 4] = [1, 2, 4, 8];

thread_local! {
    /// The mode in use (its place in `MODES`) and whether a second screen is there, read when the panel opens.
    static NOW: Cell<(Option<usize>, bool)> = const { Cell::new((None, false)) };
}

pub(super) unsafe fn query(flags: u32) -> Option<(Vec<DISPLAYCONFIG_PATH_INFO>, i32)> {
    for _ in 0..2 {
        let (mut paths_n, mut modes_n, mut mode) = (0, 0, 0);
        if GetDisplayConfigBufferSizes(flags, &mut paths_n, &mut modes_n) != 0 { return None; }
        let mut paths: Vec<DISPLAYCONFIG_PATH_INFO> = vec![zeroed(); paths_n as usize];
        let mut modes: Vec<DISPLAYCONFIG_MODE_INFO> = vec![zeroed(); modes_n as usize];
        let to = if flags == QDC_DATABASE_CURRENT { &mut mode as *mut _ } else { null_mut() };
        if QueryDisplayConfig(flags, &mut paths_n, paths.as_mut_ptr(), &mut modes_n, modes.as_mut_ptr(), to) == 0 {
            paths.truncate(paths_n as usize);
            return Some((paths, mode)); // else a screen came or went in between: once more
        }
    }
    None
}

pub(super) unsafe fn read() -> (Option<usize>, bool) {
    let mode = query(QDC_DATABASE_CURRENT).and_then(|q| MODES.iter().position(|&m| m as i32 == q.1));
    let mut ids: Vec<_> = query(QDC_ALL_PATHS).map_or(vec![], |q| q.0).iter().map(|p| p.targetInfo).filter(|t| t.targetAvailable != 0)
        .map(|t| (t.adapterId.HighPart, t.adapterId.LowPart, t.id)).collect();
    ids.sort_unstable();
    ids.dedup();
    (mode, ids.len() > 1)
}

/// The panel opens: the mode in use has the keyboard, so the arrows start from it.
pub(super) unsafe fn on_open() {
    NOW.set(read());
    OVER.set(NOW.get().0.map(|i| Act::Screens(i as u8)));
}

/// Win+P with the panel open goes to the next mode, as it does in Windows.
pub(super) fn after(now: Option<usize>) -> usize { now.map_or(0, |i| (i + 1) % MODES.len()) }

pub(super) unsafe fn step() {
    let at = match OVER.get() { Some(Act::Screens(i)) => Some(i as usize), _ => None };
    panel_keys::go_to(Act::Screens(after(at) as u8));
    invalidate();
}

pub(super) fn size() -> (i32, i32) { (2 * PAD + 4 * TILE.0 + 3 * GAP, HEAD + TILE.1 + PAD) }

fn tile(i: usize) -> RECT {
    let x = PAD + i as i32 * (TILE.0 + GAP);
    r(x, HEAD, x + TILE.0, HEAD + TILE.1)
}

fn more(w: i32) -> RECT { r(w - PAD - 36, 9, w - PAD, 41) }

/// Without a second screen only the way to the settings can be clicked.
fn rects_of(second: bool) -> Vec<(RECT, Act)> {
    let mut v = vec![(more(size().0), Act::Settings("ms-settings:display"))];
    if second { v.extend((0..MODES.len()).map(|i| (tile(i), Act::Screens(i as u8)))); }
    v
}

pub(super) fn rects() -> Vec<(RECT, Act)> { rects_of(NOW.get().1) }

pub(super) unsafe fn choose(i: usize) {
    let (now, second) = NOW.get();
    close_now(); // the screens go dark for a moment: nothing may be left on them
    if let Some(&mode) = MODES.get(i).filter(|_| second && now != Some(i)) {
        crate::shared::spawn(move || unsafe {
            if SetDisplayConfig(0, null(), 0, null(), SDC_APPLY | mode) != 0 {
                let way = ["/internal", "/clone", "/extend", "/external"][i];
                let _ = std::process::Command::new("DisplaySwitch.exe").arg(way).spawn();
            }
        });
    }
}

fn name(i: usize) -> &'static str {
    match i {
        0 => t!("Только этот ПК", "PC screen only", ar: "شاشة الكمبيوتر فقط", ja: "PC 画面のみ", pt: "Somente a tela do PC", zh: "仅电脑屏幕", cs: "Jen obrazovka počítače", es: "Solo la pantalla del PC", de: "Nur PC-Bildschirm", fr: "Écran du PC uniquement", tr: "Yalnızca bilgisayar ekranı", tw: "僅限電腦螢幕", ko: "PC 화면만", uk: "Лише екран ПК", pl: "Tylko ekran komputera"),
        1 => t!("Повторять", "Duplicate", ar: "تكرار", ja: "複製", pt: "Duplicar", zh: "复制", cs: "Duplikovat", es: "Duplicar", de: "Duplizieren", fr: "Dupliquer", tr: "Çoğalt", tw: "同步顯示", ko: "복제", uk: "Дублювати", pl: "Duplikuj"),
        2 => t!("Расширить", "Extend", ar: "توسيع", ja: "拡張", pt: "Estender", zh: "扩展", cs: "Rozšířit", es: "Extender", de: "Erweitern", fr: "Étendre", tr: "Genişlet", tw: "延伸", ko: "확장", uk: "Розширити", pl: "Rozszerz"),
        _ => t!("Только второй экран", "Second screen only", ar: "الشاشة الثانية فقط", ja: "2 番目の画面のみ", pt: "Somente a segunda tela", zh: "仅第二屏幕", cs: "Jen druhá obrazovka", es: "Solo la segunda pantalla", de: "Nur zweiter Bildschirm", fr: "Second écran uniquement", tr: "Yalnızca ikinci ekran", tw: "僅限第二個螢幕", ko: "두 번째 화면만", uk: "Лише другий екран", pl: "Tylko drugi ekran"),
    }
}

/// One screen on its foot, `w` px wide with its top left corner at (x, y): lit, or an empty frame when it is off.
unsafe fn screen(dc: HDC, x: f32, y: f32, w: f32, lit: bool, ink: u32, back: u32) {
    use crate::mac::fill_round;
    let (h, t, a) = (w * 0.64, sc(2) as f32, if lit { 1.0 } else { 0.35 });
    fill_round(dc, x + w * 0.44, y + h, w * 0.12, w * 0.1, 0.0, ink, a);
    fill_round(dc, x + w * 0.28, y + h + w * 0.1, w * 0.44, t, t / 2.0, ink, a);
    fill_round(dc, x, y, w, h, w * 0.1, ink, a);
    fill_round(dc, x + t, y + t, w - 2.0 * t, h - 2.0 * t, w * 0.1 - t, back, 1.0);
    if lit {
        fill_round(dc, x + 2.0 * t, y + 2.0 * t, w - 4.0 * t, h - 4.0 * t, w * 0.06, ink, 1.0);
    }
}

unsafe fn picture(dc: HDC, i: usize, rc: RECT, ink: u32, back: u32) {
    let (cx, y) = ((rc.left + rc.right) as f32 / 2.0, (rc.top + sc(24)) as f32);
    let (big, gap) = (sc(42) as f32, sc(5) as f32);
    match i {
        // the same picture on both: one in front of the other
        1 => {
            screen(dc, cx - big / 2.0 + sc(11) as f32, y - sc(5) as f32, big, false, ink, back);
            screen(dc, cx - big / 2.0 - sc(11) as f32, y + sc(5) as f32, big, true, ink, back);
        }
        _ => {
            screen(dc, cx - big - gap / 2.0, y, big, i != 3, ink, back);
            screen(dc, cx + gap / 2.0, y, big, i != 0, ink, back);
        }
    }
}

pub(super) unsafe fn paint(dc: HDC, w: i32, [f_small, f_glyph, f_title, f_semi]: [HFONT; 4]) {
    use crate::mac::{fill_round, wash};
    let (now, second) = NOW.get();
    let over = OVER.get();
    draw::ground(dc, w, size().1, 20);
    SelectObject(dc, f_title);
    text(dc, t!("Экраны", "Screens", ar: "الشاشات", ja: "画面", pt: "Telas", zh: "屏幕", cs: "Obrazovky", es: "Pantallas", de: "Bildschirme", fr: "Écrans", tr: "Ekranlar", tw: "螢幕", ko: "화면", uk: "Екрани", pl: "Ekrany"), r(TITLE_X, 9, 220, 41), pal().text, DT_LEFT);
    if !second {
        SelectObject(dc, f_small);
        text(dc, t!("Второй экран не подключён", "No second screen is connected", ar: "لا توجد شاشة ثانية متصلة", ja: "2 番目の画面は接続されていません", pt: "Nenhuma segunda tela conectada", zh: "未连接第二个屏幕", cs: "Druhá obrazovka není připojena", es: "No hay una segunda pantalla conectada", de: "Kein zweiter Bildschirm verbunden", fr: "Aucun second écran connecté", tr: "İkinci ekran bağlı değil", tw: "未連接第二個螢幕", ko: "연결된 두 번째 화면이 없습니다", uk: "Другий екран не підключено", pl: "Brak podłączonego drugiego ekranu"), r(180, 9, w - PAD - 46, 41), pal().dim, DT_RIGHT);
    }
    let gear = more(w);
    wash(dc, RECT { left: gear.right - (gear.bottom - gear.top), ..gear }, if over == Some(Act::Settings("ms-settings:display")) { 0.18 } else { 0.08 }, sc(16));
    SelectObject(dc, f_glyph);
    text(dc, "\u{E713}", RECT { left: gear.right - (gear.bottom - gear.top), ..gear }, icon_ink(), DT_CENTER);
    let ground = if style().light() { rgb(236, 238, 242) } else { rgb(44, 45, 51) };
    for i in 0..MODES.len() {
        let (rc, on, hot) = (tile(i), now == Some(i), over == Some(Act::Screens(i as u8)));
        let (ink, back) = if on {
            let c = if hot { mix(pal().accent, rgb(255, 255, 255), 0.1) } else { pal().accent };
            fill_round(dc, rc.left as f32, rc.top as f32, (rc.right - rc.left) as f32, (rc.bottom - rc.top) as f32, sc(16) as f32, c, 1.0);
            (on_accent(), c)
        } else {
            let c = if hot { mix(ground, pal().text, 0.12) } else { ground };
            fill_round(dc, rc.left as f32, rc.top as f32, (rc.right - rc.left) as f32, (rc.bottom - rc.top) as f32, sc(16) as f32, c, 1.0);
            (if second { icon_ink() } else { mix(icon_ink(), c, 0.6) }, c)
        };
        picture(dc, i, rc, ink, back);
        // in two lines where the words are long; one short line stands in the middle of the two
        SelectObject(dc, if on { f_semi } else { f_small });
        let flags = DT_CENTER | DT_WORDBREAK | DT_NOPREFIX;
        let (_, th) = winrust_common::dwrite::measure_text(dc, name(i), rc.right - rc.left - sc(16), flags);
        let mid = rc.bottom - sc(26);
        let label = RECT { left: rc.left + sc(8), right: rc.right - sc(8), top: mid - th / 2, bottom: mid - th / 2 + th };
        winrust_common::dwrite::draw_text(dc, name(i), label, ink, flags);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win_p_again_goes_through_the_modes() {
        assert_eq!([None, Some(0), Some(1), Some(2), Some(3)].map(after), [0, 1, 2, 3, 0]);
        assert_eq!(MODES.map(u32::count_ones), [1; 4]);
    }

    #[test]
    fn tiles_lie_side_by_side_in_the_panel_and_need_a_second_screen() {
        let (w, h) = (sc(size().0), sc(size().1));
        let all = rects_of(true);
        assert_eq!(all.len(), 1 + MODES.len());
        for (i, (a, _)) in all.iter().enumerate() {
            assert!(a.left >= 0 && a.top >= 0 && a.right <= w && a.bottom <= h);
            for (b, _) in &all[i + 1..] {
                assert!(a.right <= b.left || b.right <= a.left || a.bottom <= b.top || b.bottom <= a.top);
            }
        }
        assert!(rects_of(false).iter().all(|(_, a)| !matches!(a, Act::Screens(_))));
    }

    /// Reads only: the screens are never switched by a test.
    #[test]
    fn the_mode_in_use_is_read_quickly() {
        let t = std::time::Instant::now();
        let (mode, _) = unsafe { read() };
        println!("{mode:?} in {:?}", t.elapsed());
        assert!(mode.is_none_or(|i| i < MODES.len()));
    }
}
