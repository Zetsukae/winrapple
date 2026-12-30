//! Win+K in the Apple look: the screens in use and how each is connected, the way to Win+P's modes, and whether a wireless
//! screen can be reached. Joining one is Windows' own list: there is no public call for it.

use super::*;
use windows_sys::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME, DisplayConfigGetDeviceInfo, QDC_ONLY_ACTIVE_PATHS,
};

const W: i32 = 344;
const PAD: i32 = SIDE_PAD;
const HEAD: i32 = 50;
const ROW: i32 = 44;
const BUTTON: i32 = 36;
const AIR: i32 = 76; // the wireless group
const MOST: usize = 4;
pub(super) const DISCOVER: &str = "ms-settings-connectabledevices:devicediscovery";

/// How a screen is connected (DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY).
fn cable(technology: i32) -> &'static str {
    match technology {
        0 => "VGA",
        4 => "DVI",
        5 => "HDMI",
        10 => "DisplayPort",
        15 => t!("Без проводов", "Wireless", ar: "لاسلكي", ja: "ワイヤレス", pt: "Sem fio", zh: "无线", cs: "Bezdrátově", es: "Inalámbrica", de: "Drahtlos", fr: "Sans fil", tr: "Kablosuz", tw: "無線", ko: "무선", uk: "Бездротовий", pl: "Bezprzewodowo"),
        6 | 11 | 13 | i32::MIN => t!("Встроенный", "Built-in", ar: "مدمجة", ja: "内蔵", pt: "Integrada", zh: "内置", cs: "Vestavěná", es: "Integrada", de: "Integriert", fr: "Intégré", tr: "Yerleşik", tw: "內建", ko: "내장", uk: "Вбудований", pl: "Wbudowany"),
        _ => "",
    }
}

#[derive(Clone, Default)]
struct Seen {
    screens: Vec<(String, i32)>,
    wifi: bool,
}

thread_local! { static SEEN: RefCell<Seen> = RefCell::new(Seen::default()); }

unsafe fn read() -> Seen {
    let mut screens = vec![];
    for p in screens::query(QDC_ONLY_ACTIVE_PATHS).map_or(vec![], |q| q.0) {
        let mut d: DISPLAYCONFIG_TARGET_DEVICE_NAME = zeroed();
        d.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
        d.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
        d.header.adapterId = p.targetInfo.adapterId;
        d.header.id = p.targetInfo.id;
        let known = DisplayConfigGetDeviceInfo(&mut d.header) == 0;
        let name = if known { wstr(&d.monitorFriendlyDeviceName) } else { String::new() };
        screens.push((name, p.targetInfo.outputTechnology));
    }
    Seen { screens, wifi: wlan_present() == Some(true) }
}

pub(super) unsafe fn on_open() {
    let seen = if PREVIEW.load(Relaxed) { invented() } else { read() };
    SEEN.set(seen);
}

/// What a picture for people shows: never the names of the screens it is made on.
fn invented() -> Seen {
    Seen { screens: vec![("Studio Display".into(), 10), ("Living room TV".into(), 5)], wifi: std::env::var_os("PANEL_WIFI").is_some() }
}

fn shown() -> i32 { SEEN.with_borrow(|s| s.screens.len().clamp(1, MOST)) as i32 }
fn button_y(rows: i32) -> i32 { HEAD + rows * ROW + CARD_GAP }
fn air_y(rows: i32) -> i32 { button_y(rows) + BUTTON + CARD_GAP }
fn size_of_rows(rows: i32) -> (i32, i32) { (W, air_y(rows) + AIR + PAD) }

pub(super) fn size() -> (i32, i32) { size_of_rows(shown()) }

fn rects_of(rows: i32, wifi: bool) -> Vec<(RECT, Act)> {
    let mut v = vec![
        (r(W - PAD - 32, 9, W - PAD, 41), Act::Settings("ms-settings:display")),
        (r(PAD, button_y(rows), W - PAD, button_y(rows) + BUTTON), Act::Modes),
    ];
    if wifi { v.push((r(PAD, air_y(rows), W - PAD, air_y(rows) + AIR), Act::Settings(DISCOVER))); }
    v
}

pub(super) fn rects() -> Vec<(RECT, Act)> { rects_of(shown(), SEEN.with_borrow(|s| s.wifi)) }

pub(super) unsafe fn paint(dc: HDC, w: i32, [f_small, f_glyph, f_title, f_semi]: [HFONT; 4]) {
    use crate::mac::wash;
    let Seen { screens, wifi } = SEEN.with_borrow(Clone::clone);
    let (rows, hot) = (shown(), |a: Act| OVER.get() == Some(a));
    draw::ground(dc, w, size().1, 20);
    SelectObject(dc, f_title);
    text(dc, t!("Повтор экрана", "Screen mirroring", ar: "انعكاس الشاشة", ja: "画面ミラーリング", pt: "Espelhamento de tela", zh: "屏幕镜像", cs: "Zrcadlení obrazovky", es: "Duplicar pantalla", de: "Bildschirmsynchronisierung", fr: "Recopie de l’écran", tr: "Ekran Yansıtma", tw: "螢幕鏡像輸出", ko: "화면 미러링", uk: "Повтор екрана", pl: "Klonowanie ekranu"), r(TITLE_X, 9, W - 60, 41), pal().text, DT_LEFT);
    let all = rects();
    let gear = all[0].0;
    wash(dc, gear, if hot(all[0].1) { 0.18 } else { 0.08 }, sc(16));
    SelectObject(dc, f_glyph);
    text(dc, "\u{E713}", gear, icon_ink(), DT_CENTER);

    wash(dc, r(PAD, HEAD, W - PAD, HEAD + rows * ROW), 0.08, sc(14));
    for (i, (name, technology)) in screens.iter().take(MOST).enumerate() {
        let y = HEAD + i as i32 * ROW;
        if i > 0 { wash(dc, RECT { bottom: sc(y) + 1, ..r(PAD + 44, y, W - PAD, y) }, 0.12, 0); }
        SelectObject(dc, f_glyph);
        text(dc, "\u{E7F4}", r(PAD + 8, y, PAD + 40, y + ROW), pal().accent, DT_CENTER);
        SelectObject(dc, f_small);
        let how = cable(*technology);
        let how_w = crate::text_size(dc, f_small, how).0;
        let line = r(PAD + 46, y, W - PAD - 14, y + ROW);
        text(dc, how, line, pal().dim, DT_RIGHT);
        SelectObject(dc, f_semi);
        let fallback = t!("Экран", "Screen", ar: "الشاشة", ja: "画面", pt: "Tela", zh: "屏幕", cs: "Obrazovka", es: "Pantalla", de: "Bildschirm", fr: "Écran", tr: "Ekran", tw: "螢幕", ko: "화면", uk: "Екран", pl: "Ekran");
        text(dc, if name.is_empty() { fallback } else { name }, RECT { right: line.right - how_w - sc(10), ..line }, pal().text, DT_LEFT);
    }

    wash(dc, all[1].0, if hot(Act::Modes) { 0.2 } else { 0.11 }, sc(BUTTON / 2));
    SelectObject(dc, f_semi);
    text(dc, t!("Повторять или расширить…", "Duplicate or extend…", ar: "تكرار أو توسيع…", ja: "複製または拡張…", pt: "Duplicar ou estender…", zh: "复制或扩展…", cs: "Duplikovat nebo rozšířit…", es: "Duplicar o extender…", de: "Duplizieren oder erweitern…", fr: "Dupliquer ou étendre…", tr: "Çoğalt veya genişlet…", tw: "同步顯示或延伸…", ko: "복제 또는 확장…", uk: "Дублювати або розширити…", pl: "Duplikuj lub rozszerz…"), all[1].0, pal().text, DT_CENTER);

    let y = air_y(rows);
    wash(dc, r(PAD, y, W - PAD, y + AIR), if wifi && hot(Act::Settings(DISCOVER)) { 0.17 } else { 0.08 }, sc(14));
    SelectObject(dc, f_glyph);
    text(dc, "\u{E701}", r(PAD + 8, y + 8, PAD + 40, y + 32), if wifi { pal().accent } else { pal().dim }, DT_CENTER);
    SelectObject(dc, f_semi);
    text(dc, t!("Беспроводной экран", "Wireless screen", ar: "شاشة لاسلكية", ja: "ワイヤレス画面", pt: "Tela sem fio", zh: "无线屏幕", cs: "Bezdrátová obrazovka", es: "Pantalla inalámbrica", de: "Drahtloser Bildschirm", fr: "Écran sans fil", tr: "Kablosuz ekran", tw: "無線螢幕", ko: "무선 화면", uk: "Бездротовий екран", pl: "Ekran bezprzewodowy"), r(PAD + 46, y + 8, W - PAD - 28, y + 32), pal().text, DT_LEFT);
    SelectObject(dc, f_small);
    let says = if wifi {
        t!("Найти телевизор или экран поблизости", "Look for a TV or screen nearby", ar: "البحث عن تلفاز أو شاشة قريبة", ja: "近くのテレビや画面を探す", pt: "Procurar uma TV ou tela próxima", zh: "查找附近的电视或屏幕", cs: "Najít televizi nebo obrazovku v okolí", es: "Buscar un televisor o una pantalla cercana", de: "Fernseher oder Bildschirm in der Nähe suchen", fr: "Chercher une télé ou un écran à proximité", tr: "Yakındaki bir TV veya ekranı ara", tw: "尋找附近的電視或螢幕", ko: "주변 TV 또는 화면 찾기", uk: "Знайти телевізор або екран поруч", pl: "Szukaj telewizora lub ekranu w pobliżu")
    } else {
        t!("Нужен Wi-Fi, а адаптер не найден. Подключите экран кабелем.", "This needs Wi-Fi, and no adapter was found. Connect the screen with a cable.", ar: "يتطلب ذلك Wi-Fi ولم يُعثر على محوّل. وصّل الشاشة بكابل.", ja: "Wi-Fi が必要ですが、アダプターが見つかりません。ケーブルで接続してください。", pt: "Isso requer Wi-Fi, e nenhum adaptador foi encontrado. Conecte a tela com um cabo.", zh: "此功能需要 Wi-Fi，但未找到适配器。请用线缆连接屏幕。", cs: "Je potřeba Wi-Fi, ale adaptér nebyl nalezen. Připojte obrazovku kabelem.", es: "Requiere Wi-Fi y no se encontró ningún adaptador. Conecta la pantalla con un cable.", de: "Dafür ist WLAN nötig, es wurde aber kein Adapter gefunden. Schließe den Bildschirm per Kabel an.", fr: "Le Wi-Fi est nécessaire, mais aucun adaptateur n’a été trouvé. Branchez l’écran avec un câble.", tr: "Bunun için Wi-Fi gerekir, ancak bağdaştırıcı bulunamadı. Ekranı kabloyla bağlayın.", tw: "此功能需要 Wi-Fi，但找不到介面卡。請用纜線連接螢幕。", ko: "Wi-Fi가 필요하지만 어댑터를 찾을 수 없습니다. 케이블로 화면을 연결하세요.", uk: "Потрібен Wi-Fi, але адаптер не знайдено. Підключіть екран кабелем.", pl: "Wymaga to Wi-Fi, a nie znaleziono karty. Podłącz ekran kablem.")
    };
    winrust_common::dwrite::draw_text(dc, says, r(PAD + 46, y + 32, W - PAD - 12, y + AIR - 6), pal().dim, DT_LEFT | DT_WORDBREAK | DT_NOPREFIX);
    if wifi {
        SelectObject(dc, f_glyph);
        text(dc, "\u{E76C}", r(W - PAD - 30, y, W - PAD - 6, y + 40), pal().dim, DT_CENTER);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_lies_in_the_panel_and_apart() {
        for rows in 1..=MOST as i32 {
            let (w, h) = size_of_rows(rows);
            for wifi in [false, true] {
                let all = rects_of(rows, wifi);
                assert_eq!(all.len(), 2 + wifi as usize);
                for (i, (a, _)) in all.iter().enumerate() {
                    assert!(a.left >= 0 && a.top >= 0 && a.right <= sc(w) && a.bottom <= sc(h));
                    assert!(all[i + 1..].iter().all(|(b, _)| a.bottom <= b.top));
                }
            }
        }
    }

    /// Reads only.
    #[test]
    fn the_screens_are_read_quickly() {
        let t = std::time::Instant::now();
        let seen = unsafe { read() };
        println!("{} screens, Wi-Fi {} in {:?}", seen.screens.len(), seen.wifi, t.elapsed());
        assert!(t.elapsed().as_secs() < 5);
    }
}
