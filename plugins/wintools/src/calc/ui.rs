use super::{wide, eval::{categories, clean, convert, calc}, history, keys::press, look, num::{Num, RADIANS, show}};
use crate::gui::*;
use std::cell::{Cell, RefCell};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
use winrust_common::t;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Mode {
    Standard,
    Scientific,
    Programmer,
    Converter,
}

pub(super) const BASE: [&str; 24] = ["(", ")", "%", "C", "sqrt", "^", "⌫", "/", "7", "8", "9", "*", "4", "5", "6", "-", "1", "2", "3", "+", "±", "0", ".", "="];
pub(super) const SCI: [&str; 12] = ["sin", "cos", "tan", "asin", "acos", "atan", "ln", "log", "exp", "π", "e", "!"];
pub(super) const PROG: [&str; 12] = ["A", "B", "C ", "D", "E", "F", "and", "or", "xor", "~", "<<", ">>"];
pub(super) const MEMORY: [&str; 4] = ["MC", "MR", "M+", "M−"];
// control ids
pub(super) const FIELD: usize = 1;
pub(super) const HISTORY: usize = 2;
pub(super) const BASES: usize = 3;
pub(super) const CAT: usize = 4;
pub(super) const FROM: usize = 5;
pub(super) const TO: usize = 6;
pub(super) const RESULT: usize = 7;
pub(super) const KEY0: usize = 100; // BASE, then MEMORY
pub(super) const EXTRA0: usize = 200; // SCI or PROG
pub(super) const ANGLE: usize = 220; // DEG or RAD, under SCI
const SHOW_HISTORY: usize = 90; // the round buttons in the title bar
const PICK_MODE: usize = 91;
/// The keys of the plain Apple calculator, places in BASE.
const PLAIN: [usize; 20] = [6, 3, 2, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23];

/// The titles of the two menus.
const NAMES: [fn() -> &'static str; 2] = [
    || t!("Режим", "Mode", ja: "モード", pt: "Modo", zh: "模式", cs: "Režim", ko: "모드", tw: "模式", uk: "Режим", ar: "الوضع", es: "Modo", fr: "Mode", de: "Modus", tr: "Mod", pl: "Tryb"),
    || t!("Журнал", "History", ja: "履歴", pt: "Histórico", zh: "历史记录", tw: "歷程記錄", ko: "기록", uk: "Журнал", cs: "Historie", es: "Historial", fr: "Historique", de: "Verlauf", tr: "Geçmiş", pl: "Historia"),
];

thread_local! {
    pub(super) static MODE: Cell<Mode> = const { Cell::new(Mode::Standard) };
    pub(super) static STORED: Cell<Num> = Cell::default();
    static RESULT_SHOWN: RefCell<Option<String>> = const { RefCell::new(None) }; // what "=" left in the field, until it changes
    static SUM: RefCell<String> = const { RefCell::new(String::new()) }; // what gave that result, written over it
    pub(super) static MAIN_H: Cell<isize> = const { Cell::new(0) };
    pub(super) static LINES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) }; // results, as the history list shows them
}

pub(super) fn item(id: usize) -> HWND {
    unsafe { GetDlgItem(MAIN_H.get() as HWND, id as i32) }
}

pub(super) fn put(s: &str) {
    let f = item(FIELD);
    set_text(f, s);
    let n = s.encode_utf16().count();
    send(f, EM_SETSEL, n, n as isize);
}

/// Keeps `v` in the memory; MC and MR are grey while there is nothing in it.
pub(super) fn store(v: Num) {
    STORED.set(v);
    for id in [KEY0 + BASE.len(), KEY0 + BASE.len() + 1, wide::MC, wide::MR] {
        unsafe { EnableWindow(item(id), (v.v != 0.0) as i32) };
    }
}

pub(super) fn equals(h: HWND) {
    let s = closed(text(item(FIELD)));
    if s.is_empty() {
        return;
    }
    match calc(&s) {
        Some(v) => {
            let r = look::signs(v.show());
            let new = r != s;
            if new {
                history::add(&format!("{s} = {r}"), &r);
            }
            put(&r);
            RESULT_SHOWN.set(Some(r));
            if new {
                SUM.set(s);
                clear_label();
                redraw(h);
            }
        }
        None => info(h, t!("Не получается посчитать", "Cannot calculate that", ar: "تعذّر حساب ذلك", ja: "計算できません", pt: "Não é possível calcular isso", zh: "无法计算", cs: "Nelze vypočítat", ko: "계산할 수 없습니다", tw: "無法計算此算式", uk: "Не вдається обчислити", es: "No se puede calcular eso", fr: "Calcul impossible", de: "Das lässt sich nicht berechnen", tr: "Bu hesaplanamıyor", pl: "Nie można tego obliczyć")),
    }
}

/// `s` with the brackets that were left open closed, as the history shows it.
pub(super) fn closed(s: String) -> String {
    let open = s.matches('(').count().saturating_sub(s.matches(')').count());
    s + &")".repeat(open)
}

pub(super) fn show_converted(category: usize, v: Option<Num>, from: usize, to: usize) -> String {
    v.map(|v| convert(category, v.v, from, to)).filter(|r| r.is_finite()).map_or(String::new(), show)
}

pub(super) fn update() {
    clear_label();
    let v = calc(&text(item(FIELD)));
    if MODE.get() == Mode::Programmer {
        set_text(item(BASES), &v.map_or(String::new(), Num::bases));
    }
    if MODE.get() == Mode::Converter {
        let sel = |id| send(item(id), CB_GETCURSEL, 0, 0).max(0) as usize;
        set_text(item(RESULT), &show_converted(sel(CAT), v, sel(FROM), sel(TO)));
    }
}

pub(super) fn fill_units() {
    let c = send(item(CAT), CB_GETCURSEL, 0, 0).max(0) as usize;
    for (id, first) in [(FROM, 0), (TO, 1)] {
        send(item(id), CB_RESETCONTENT, 0, 0);
        for (name, _) in categories()[c].1 {
            send(item(id), CB_ADDSTRING, 0, w(name).as_ptr() as isize);
        }
        send(item(id), CB_SETCURSEL, first, 0);
    }
}

pub(super) fn set_mode(h: HWND, mode: Mode) {
    let left = text(item(FIELD));
    if clean(&left, mode) != left {
        // the other modes have no hex digits: 0xff would turn into 0 at the next key, and 2e+1 of the scientific mode into 20
        put(&calc(&left).map_or(String::new(), Num::show));
    }
    MODE.set(mode);
    let visible = |id: usize, on: bool| unsafe { ShowWindow(item(id), if on { SW_SHOW } else { SW_HIDE }) };
    let keys = mode != Mode::Converter;
    for i in 0..BASE.len() + MEMORY.len() {
        visible(KEY0 + i, keys && (!(look::plain() || look::long()) || PLAIN.contains(&i)));
    }
    for i in 0..30 {
        visible(wide::FIRST + i, look::long());
    }
    clear_label();
    for id in [SHOW_HISTORY, PICK_MODE] {
        visible(id, crate::theme::one_bar() && (keys || id == PICK_MODE));
    }
    let labels: &[&str] = if mode == Mode::Programmer { &PROG } else { &SCI };
    for (i, label) in labels.iter().enumerate() {
        set_text(item(EXTRA0 + i), label.trim());
        visible(EXTRA0 + i, (mode == Mode::Scientific && !look::long()) || mode == Mode::Programmer);
    }
    visible(ANGLE, mode == Mode::Scientific && !look::long());
    wide_labels();
    visible(HISTORY, keys && look::history_on());
    visible(BASES, mode == Mode::Programmer);
    for id in [CAT, FROM, TO, RESULT] {
        visible(id, !keys);
    }
    let (width, height) = look::window_size(mode);
    unsafe {
        SetWindowPos(h, std::ptr::null_mut(), 0, 0, px(width), px(height), SWP_NOMOVE | SWP_NOZORDER);
        send(h, WM_SIZE, 0, 0);
        windows_sys::Win32::Graphics::Gdi::InvalidateRect(h, std::ptr::null(), 1);
    }
    update();
}

/// Where the converter's answer starts, under the two lists of units.
pub(super) fn result_top() -> i32 {
    look::top() + px(72) + look::number_h()
}

/// The Apple history is a side bar on the left.
pub(super) fn shift() -> i32 {
    if winrust_common::style::apple() && look::history_on() && MODE.get() != Mode::Converter { px(look::HISTORY_W) } else { 0 }
}

/// As on a Mac: C while a sum is typed, AC with nothing or a result in the field. Programmers have a C of their own.
fn clear_label() {
    let typed = !text(item(FIELD)).is_empty() && SUM.with_borrow(String::is_empty) && MODE.get() != Mode::Programmer;
    let new = if !winrust_common::style::apple() || typed { "C" } else { "AC" };
    if text(item(KEY0 + 3)) != new {
        set_text(item(KEY0 + 3), new);
    }
}

fn wide_labels() {
    for i in 0..30 {
        let key = item(wide::FIRST + i);
        if text(key) != wide::label(i) {
            set_text(key, wide::label(i));
        }
        unsafe {
            if wide::shifted(i) { SetPropW(key, w("wr-active").as_ptr(), 1 as HANDLE); } else { RemovePropW(key, w("wr-active").as_ptr()); }
            windows_sys::Win32::Graphics::Gdi::InvalidateRect(key, std::ptr::null(), 0);
        }
    }
}

fn redraw(h: HWND) {
    unsafe { windows_sys::Win32::Graphics::Gdi::InvalidateRect(h, std::ptr::null(), 0) };
}

/// The menus stand on the window, or behind its two round buttons.
fn sync_menu(h: HWND) {
    let on = !crate::theme::one_bar();
    unsafe {
        if on == GetMenu(h).is_null() {
            SetMenu(h, if on { menu_of(h) } else { std::ptr::null_mut() });
        }
    }
}

fn paint(h: HWND) {
    crate::draw::paint(h, |dc, r| {
        crate::draw::fill(dc, &r, winrust_common::style::pal().bg);
        if winrust_common::style::apple() {
            use windows_sys::Win32::Graphics::Gdi::*;
            let at = RECT { left: look::side() + shift(), top: look::top() + px(2), right: r.right - look::side() - px(5), bottom: look::top() + px(26) };
            SUM.with_borrow(|s| crate::draw::text(dc, s, at, winrust_common::style::pal().dim, &crate::draw::Font::new(crate::theme::ui_face(), 14, 400), DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS));
            if look::long() && RADIANS.get() {
                crate::draw::text(dc, "Rad", at, winrust_common::style::pal().dim, &crate::draw::Font::new(crate::theme::ui_face(), 11, 400), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            }
        }
        winrust_common::style::paint_top(h, dc);
    });
}

pub(super) fn layout(h: HWND) {
    sync_menu(h);
    let (cx, cy) = client(h);
    let (side, shift) = (look::side(), shift());
    let apple = winrust_common::style::apple();
    for (i, id) in [SHOW_HISTORY, PICK_MODE].into_iter().enumerate() {
        let at = if MODE.get() == Mode::Converter { 0 } else { i as i32 };
        place(item(id), side + at * px(44), px(9), px(36), px(36));
    }
    let gap = px(if winrust_common::style::apple() { 8 } else { 4 });
    let mode = MODE.get();
    look::place_number(FIELD, side + shift, look::top(), cx - 2 * side - shift);
    let mut top = if apple { look::top() } else { px(8) } + look::number_h();
    if mode == Mode::Converter {
        let gap = if apple { side } else { gap };
        let half = (cx - 3 * gap) / 2;
        place(item(CAT), gap, top, cx - 2 * gap, px(200));
        place(item(FROM), gap, top + px(34), half, px(240));
        place(item(TO), 2 * gap + half, top + px(34), half, px(240));
        if apple {
            for id in [CAT, FROM, TO] {
                crate::theme::soft::combo_height(item(id), px(28));
            }
        }
        look::place_number(RESULT, side, result_top(), cx - 2 * side);
        return;
    }
    if mode == Mode::Programmer {
        place(item(BASES), side + shift, top, cx - 2 * side - shift, px(76));
        top += px(80);
    }
    let history = if look::history_on() { px(look::HISTORY_W) } else { 0 };
    if look::plain() || look::long() {
        let left = if look::long() { 6 } else { 0 };
        let (kw, kh) = ((cx - shift - 2 * side + gap) / (4 + left), (cy - top - side + gap) / 5);
        let (down, high) = look::key_box(kw - gap, kh - gap);
        for (n, i) in PLAIN.into_iter().enumerate() {
            let n = n as i32;
            place(item(KEY0 + i), side + shift + (left + n % 4) * kw, top + down + n / 4 * kh, kw - gap, high);
        }
        for n in 0..5 * left {
            place(item(wide::FIRST + n as usize), side + shift + n % 6 * kw, top + down + n / 6 * kh, kw - gap, high);
        }
        place(item(HISTORY), side, look::top(), history - side, cy - look::top() - side);
        return redraw(h);
    }
    let columns = if mode == Mode::Standard { 4 } else { 7 };
    let area = cx - history - if apple { 2 * side - gap } else { 2 * gap }; // the same margin on both sides
    let left_edge = side + shift;
    let foot = if apple { side - gap } else { 0 };
    // the memory keys are only letters: in the Apple style they take a lower row, so that the others come out round
    let memory = if winrust_common::style::apple() { px(36) } else { (cy - top - gap) / 7 };
    let (kw, kh) = (area / columns, (cy - top - gap - memory - foot) / 6);
    for i in 0..4 {
        place(item(KEY0 + BASE.len() + i as usize), left_edge + i * (area / 4), top, area / 4 - gap, memory - gap);
    }
    let keys = top + memory;
    let left = if columns == 4 { 0 } else { 3 };
    let (down, high) = look::key_box(kw - gap, kh - gap);
    let keys = keys + down;
    for i in 0..24 {
        place(item(KEY0 + i as usize), left_edge + (left + i % 4) * kw, keys + i / 4 * kh, kw - gap, high);
    }
    for i in 0..12 {
        place(item(EXTRA0 + i as usize), left_edge + (i % 3) * kw, keys + i / 3 * kh, kw - gap, high);
    }
    place(item(ANGLE), left_edge, keys + 4 * kh, 3 * kw - gap, high);
    if apple {
        place(item(HISTORY), side, look::top(), history - side, cy - look::top() - side);
    } else {
        place(item(HISTORY), cx - history, top, history - gap, cy - top - gap);
    }
    redraw(h);
}

pub(super) unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            MAIN_H.set(h as isize);
            let e = ctl(h, "EDIT", "", WS_TABSTOP | (ES_RIGHT | ES_AUTOHSCROLL) as u32, look::edge(), FIELD);
            send(e, WM_SETFONT, font(crate::theme::ui_face(), 20) as usize, 1);
            if winrust_common::style::apple() {
                send(e, EM_SETCUEBANNER, 1, w("0").as_ptr() as isize);
            }
            ctl(h, "LISTBOX", "", WS_TABSTOP | WS_VSCROLL | (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32 | WS_HSCROLL, look::edge(), HISTORY);
            let b = ctl(h, "EDIT", "", (ES_MULTILINE | ES_READONLY) as u32, 0, BASES);
            send(b, WM_SETFONT, font("Consolas", 11) as usize, 1);
            for (i, k) in BASE.iter().chain(&MEMORY).enumerate() {
                let b = ctl(h, "BUTTON", k, WS_TABSTOP, 0, KEY0 + i);
                set_kind(b, match *k {
                    "=" => KIND_KEY_EQ,
                    _ if i >= BASE.len() => KIND_FLAT,
                    "/" | "*" | "-" | "+" => KIND_KEY_OP,
                    "(" | ")" | "%" | "C" | "sqrt" | "^" | "⌫" => KIND_KEY_FN,
                    _ => KIND_KEY,
                });
            }
            for i in 0..30 { set_kind(ctl(h, "BUTTON", "", WS_TABSTOP, 0, wide::FIRST + i), KIND_KEY_SCI); }
            store(Num::default());
            for i in 0..12 { set_kind(ctl(h, "BUTTON", "", WS_TABSTOP, 0, EXTRA0 + i), KIND_KEY_FN); }
            set_kind(ctl(h, "BUTTON", "DEG", WS_TABSTOP, 0, ANGLE), KIND_KEY_FN);
            let cat = ctl(h, "COMBOBOX", "", WS_TABSTOP | CBS_DROPDOWNLIST as u32, 0, CAT);
            for (name, _) in categories() {
                send(cat, CB_ADDSTRING, 0, w(name).as_ptr() as isize);
            }
            send(cat, CB_SETCURSEL, 0, 0);
            for id in [FROM, TO] {
                ctl(h, "COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32, 0, id);
            }
            let r = ctl(h, "EDIT", "", (ES_RIGHT | ES_READONLY) as u32, look::edge(), RESULT);
            send(r, WM_SETFONT, font(crate::theme::ui_face(), 20) as usize, 1);
            fill_units();
            menu(h, &[(NAMES[0](), &[(10, t!("Обычный\tCtrl+1", "Standard\tCtrl+1", ja: "標準\tCtrl+1", pt: "Padrão\tCtrl+1", zh: "标准\tCtrl+1", cs: "Standardní\tCtrl+1", ko: "표준\tCtrl+1", tw: "標準\tCtrl+1", uk: "Звичайний\tCtrl+1", ar: "القياسي\tCtrl+1", es: "Estándar\tCtrl+1", fr: "Standard\tCtrl+1", de: "Standard\tStrg+1", tr: "Standart\tCtrl+1", pl: "Standardowy\tCtrl+1")), (11, t!("Инженерный\tCtrl+2", "Scientific\tCtrl+2", ja: "関数電卓\tCtrl+2", pt: "Científica\tCtrl+2", zh: "科学\tCtrl+2", cs: "Vědecká\tCtrl+2", ko: "공학용\tCtrl+2", tw: "工程\tCtrl+2", uk: "Інженерний\tCtrl+2", ar: "العلمي\tCtrl+2", es: "Científica\tCtrl+2", fr: "Scientifique\tCtrl+2", de: "Wissenschaftlich\tStrg+2", tr: "Bilimsel\tCtrl+2", pl: "Naukowy\tCtrl+2")), (12, t!("Программист\tCtrl+3", "Programmer\tCtrl+3", ja: "プログラマー\tCtrl+3", pt: "Programador\tCtrl+3", zh: "程序员\tCtrl+3", cs: "Programátorská\tCtrl+3", ko: "프로그래머\tCtrl+3", tw: "程式設計師\tCtrl+3", uk: "Програміст\tCtrl+3", ar: "المبرمج\tCtrl+3", es: "Programador\tCtrl+3", fr: "Programmeur\tCtrl+3", de: "Programmierer\tStrg+3", tr: "Programcı\tCtrl+3", pl: "Programisty\tCtrl+3")), (13, t!("Конвертер\tCtrl+4", "Converter\tCtrl+4", ja: "単位変換\tCtrl+4", pt: "Conversor\tCtrl+4", zh: "单位换算\tCtrl+4", cs: "Převodník\tCtrl+4", ko: "변환기\tCtrl+4", tw: "單位轉換器\tCtrl+4", uk: "Конвертер\tCtrl+4", ar: "المحوّل\tCtrl+4", es: "Conversor\tCtrl+4", fr: "Convertisseur\tCtrl+4", de: "Umrechner\tStrg+4", tr: "Dönüştürücü\tCtrl+4", pl: "Konwerter\tCtrl+4"))]),
                (NAMES[1](), &[
                    (history::SHOW, t!("Показать или скрыть\tCtrl+H", "Show or hide\tCtrl+H", ja: "表示 / 非表示\tCtrl+H", pt: "Mostrar ou ocultar\tCtrl+H", zh: "显示或隐藏\tCtrl+H", tw: "顯示或隱藏\tCtrl+H", ko: "표시 또는 숨기기\tCtrl+H", uk: "Показати або сховати\tCtrl+H", ar: "إظهار أو إخفاء\tCtrl+H", cs: "Zobrazit nebo skrýt\tCtrl+H", es: "Mostrar u ocultar\tCtrl+H", fr: "Afficher ou masquer\tCtrl+H", de: "Ein- oder ausblenden\tStrg+H", tr: "Göster veya gizle\tCtrl+H", pl: "Pokaż lub ukryj\tCtrl+H")),
                    (history::COPY, t!("Копировать результат", "Copy result", ja: "結果をコピー", pt: "Copiar resultado", zh: "复制结果", tw: "複製結果", ko: "결과 복사", uk: "Копіювати результат", cs: "Kopírovat výsledek", es: "Copiar resultado", fr: "Copier le résultat", de: "Ergebnis kopieren", tr: "Sonucu kopyala", pl: "Kopiuj wynik")),
                    (history::CLEAR, t!("Очистить журнал", "Clear history", ja: "履歴を消去", pt: "Limpar histórico", zh: "清除历史记录", tw: "清除歷程記錄", ko: "기록 지우기", uk: "Очистити журнал", cs: "Vymazat historii", es: "Borrar historial", fr: "Effacer l’historique", de: "Verlauf löschen", tr: "Geçmişi temizle", pl: "Wyczyść historię"))])]);
            unsafe { SetPropW(h, w("wr-top").as_ptr(), 1 as HANDLE) };
            for (id, kind, n) in [(SHOW_HISTORY, KIND_KEY_HISTORY, 1), (PICK_MODE, KIND_KEY_MODE, 0)] {
                set_kind(ctl(h, "BUTTON", NAMES[n](), WS_TABSTOP, 0, id), kind);
            }
        }
        WM_SIZE => layout(h),
        WM_PAINT => paint(h),
        WM_GETMINMAXINFO => {
            let (w, hgt) = look::least_size(MODE.get());
            unsafe { (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: px(w), y: px(hgt) } };
        }
        WM_SETFOCUS => unsafe { SetFocus(item(FIELD)); },
        WM_CONTEXTMENU if wp as HWND == item(HISTORY) => history::menu(h, lp),
        WM_COMMAND => {
            let (id, code) = (wp & 0xffff, (wp >> 16) as u32);
            match id {
                FIELD if code == EN_CHANGE => {
                    // typed or pasted letters vanish, the caret stays where it was
                    let s = text(item(FIELD));
                    if let Some(new) = RESULT_SHOWN.take().and_then(|r| super::after_result(&r, &s)) {
                        put(&new);
                        return 0;
                    }
                    if !SUM.take().is_empty() {
                        redraw(h);
                    }
                    let good = look::signs(clean(&s, MODE.get()));
                    if good != s {
                        let mut end = 0u32;
                        send(item(FIELD), EM_GETSEL, 0, &mut end as *mut u32 as isize);
                        let at = (end as usize).saturating_sub(s.encode_utf16().count().saturating_sub(good.encode_utf16().count()));
                        set_text(item(FIELD), &good);
                        send(item(FIELD), EM_SETSEL, at, at as isize);
                    }
                    update();
                    look::refit(h);
                }
                CAT if code == CBN_SELCHANGE => {
                    fill_units();
                    update();
                    look::refit(h);
                }
                FROM | TO if code == CBN_SELCHANGE => {
                    update();
                    look::refit(h);
                }
                HISTORY if code == LBN_DBLCLK => history::take(),
                SHOW_HISTORY => {
                    send(h, WM_COMMAND, history::SHOW, 0);
                    unsafe { SetFocus(item(FIELD)) };
                }
                PICK_MODE => unsafe {
                    let mut r: RECT = std::mem::zeroed();
                    GetWindowRect(item(PICK_MODE), &mut r);
                    let m = GetSubMenu(menu_of(h), 0);
                    crate::theme::menu_bg(m);
                    TrackPopupMenu(m, TPM_LEFTALIGN | TPM_TOPALIGN, r.left, r.bottom + px(4), 0, h, std::ptr::null());
                    SetFocus(item(FIELD));
                },
                8 if unsafe { GetFocus() } == item(HISTORY) => history::take(),
                8 => equals(h),
                9 => put(""),
                10 => set_mode(h, Mode::Standard),
                11 => set_mode(h, Mode::Scientific),
                12 => set_mode(h, Mode::Programmer),
                13 => set_mode(h, Mode::Converter),
                history::COPY => {
                    if let Some(r) = history::chosen() {
                        copy_text(h, &r);
                    }
                }
                history::CLEAR => history::clear(),
                history::SHOW => {
                    // the keys stay where they are: the side bar opens beside them, on the screen
                    let (was, mut r) = (shift(), unsafe { std::mem::zeroed::<RECT>() });
                    look::toggle_history();
                    set_mode(h, MODE.get());
                    unsafe {
                        GetWindowRect(h, &mut r);
                        let mut screen: MONITORINFO = std::mem::zeroed();
                        screen.cbSize = size_of::<MONITORINFO>() as u32;
                        GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut screen);
                        let x = (r.left + was - shift()).max(screen.rcWork.left);
                        SetWindowPos(h, std::ptr::null_mut(), x, r.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                    }
                }
                ANGLE if code == BN_CLICKED => {
                    RADIANS.set(!RADIANS.get());
                    set_text(item(ANGLE), if RADIANS.get() { "RAD" } else { "DEG" });
                    unsafe { SetFocus(item(FIELD)) };
                }
                i if (wide::FIRST..wide::FIRST + 30).contains(&i) && code == BN_CLICKED => {
                    match wide::press(i - wide::FIRST) {
                        Some(key) => press(h, &key),
                        None => {
                            wide_labels();
                            redraw(h);
                        }
                    }
                    unsafe { SetFocus(item(FIELD)) };
                }
                i if i >= KEY0 && code == BN_CLICKED => {
                    let key = if i >= EXTRA0 {
                        if MODE.get() == Mode::Programmer { PROG[i - EXTRA0] } else { SCI[i - EXTRA0] }
                    } else {
                        BASE.iter().chain(&MEMORY).nth(i - KEY0).copied().unwrap_or("")
                    };
                    press(h, key);
                    unsafe { SetFocus(item(FIELD)) };
                }
                _ => {}
            }
        }
        WM_DESTROY => {
            super::last::keep(MODE.get());
            unsafe { PostQuitMessage(0) };
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

