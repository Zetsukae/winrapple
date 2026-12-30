//! Writing on a card: a text field right on the note, or a small panel with a name and a calendar for the countdown. A layered
//! window does not show its children, so the field is a popup over it. It closes when the keyboard goes elsewhere.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{canvas::{self, Canvas}, data, draw, notes, until};
use crate::{ui, w};
use std::{cell::RefCell, mem::zeroed, ptr::{null, null_mut}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::{Controls::{EM_SETCUEBANNER, EM_SETLIMITTEXT, EM_SETSEL}, Input::KeyboardAndMouse::{GetFocus, SetFocus, VK_ESCAPE, VK_RETURN}, Shell::{DefSubclassProc, SetWindowSubclass}, WindowsAndMessaging::*}};
use winrust_common::{desk_widgets::Kind, style, t};

const LEFT: u32 = WM_APP + 2; // the field lost the keyboard, on the next turn: it may come right back
/// The panel, and where its calendar begins; that is as large as on a card and a half.
pub(super) const PANEL: (i32, i32) = (246, 282);
const TOP: f32 = 34.0;
const Z: f32 = 1.5;

struct Open { edit: isize, card: isize, kind: Kind, panel: isize, font: isize, brush: isize, month: (i32, i32), date: Option<[i32; 3]>, dpi: u32 }

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

/// Whether the text of this card is being written: then the card leaves it out.
pub(super) fn writes(kind: Kind) -> bool {
    OPEN.with_borrow(|o| o.as_ref().is_some_and(|o| o.kind == kind))
}

fn ground(light: bool) -> u32 { if light { 0xFFFF_FFFF } else { 0xFF1C_1C1E } }
fn colorref(argb: u32) -> u32 { (argb & 255) << 16 | argb & 0xFF00 | argb >> 16 & 255 }

/// The field's colours, asked for with WM_CTLCOLOREDIT.
pub(super) unsafe fn colours(dc: WPARAM) -> LRESULT {
    let light = style::style().light();
    SetTextColor(dc as HDC, colorref(draw::inks(light)[0]));
    SetBkColor(dc as HDC, colorref(ground(light)));
    OPEN.with_borrow(|o| o.as_ref().map_or(0, |o| o.brush))
}

/// `card`: the card inside its window on the screen, `dpi`: its scale.
pub(super) unsafe fn open(h: HWND, kind: Kind, card: [i32; 4], dpi: u32) {
    close(true);
    let text = super::kept(kind);
    let (date, name) = until::parse(&text);
    let today = data::now().date;
    let [y, m, _] = date.unwrap_or(today);
    let mut o = Open { edit: 0, card: h as isize, kind, panel: 0, font: 0, brush: CreateSolidBrush(colorref(ground(style::style().light()))) as isize, month: (y, m), date, dpi };
    let px = |v: f32| (v * dpi as f32 / 96.0).round() as i32;
    let (inst, note) = (GetModuleHandleW(null()), kind == Kind::Notes);
    let ([x, y, wide, high], owner, text, how) = if note {
        let [x, y, wide, high] = { let (w, h) = draw::size(super::size_of_card(h)); notes::place(w as f32, h as f32) };
        ([card[0] + px(x), card[1] + px(y), px(wide), px(high)], h, text.replace('\n', "\r\n"), ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN)
    } else {
        let class = w("WinRappleWidgetPanel");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(panel), hInstance: inst, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: class.as_ptr(), ..zeroed() });
        // over the middle of the card, and wholly on its screen
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi);
        let (r, edge) = (mi.rcWork, px(canvas::MARGIN as f32));
        let fit = |mid: i32, long: i32, from: i32, to: i32| (mid - long / 2).min(to - long - edge).max(from + edge);
        let (x, y) = (fit((card[0] + card[2]) / 2, px(PANEL.0 as f32), r.left, r.right), fit((card[1] + card[3]) / 2, px(PANEL.1 as f32), r.top, r.bottom));
        let p = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, class.as_ptr(), null(), WS_POPUP, x - edge, y - edge, 1, 1, null_mut(), null_mut(), inst, null());
        o.panel = p as isize;
        ([x + px(26.0), y + px(18.0), px(194.0), px(20.0)], p, name, ES_AUTOHSCROLL)
    };
    let edit = CreateWindowExW(WS_EX_TOOLWINDOW | if note { 0 } else { WS_EX_TOPMOST }, w("EDIT").as_ptr(), w(&text).as_ptr(), WS_POPUP | how as u32, x, y, wide, high, owner, null_mut(), inst, null());
    if edit.is_null() {
        DestroyWindow(o.panel as HWND);
        DeleteObject(o.brush as HGDIOBJ);
        return;
    }
    let face = style::custom_ui_font().unwrap_or_else(|| ui::ui_face().to_string());
    o.font = ui::at_dpi(dpi, || ui::font(notes::HIGH, 400, &face));
    o.edit = edit as isize;
    SendMessageW(edit, WM_SETFONT, o.font as usize, 0);
    SendMessageW(edit, EM_SETLIMITTEXT, if note { 4000 } else { 60 }, 0);
    let cue = w(t!("Название", "Name", ar: "الاسم", ja: "名前", pt: "Nome", zh: "名称", cs: "Název", es: "Nombre", de: "Name", fr: "Nom", tr: "Ad", tw: "名稱", ko: "이름", uk: "Назва", pl: "Nazwa"));
    SendMessageW(edit, EM_SETCUEBANNER, 1, cue.as_ptr() as LPARAM); // a note has none: only one line can
    SendMessageW(edit, EM_SETSEL, i32::MAX as usize, i32::MAX as LPARAM);
    SetWindowSubclass(edit, Some(field), 1, 0);
    let panel = o.panel as HWND;
    OPEN.set(Some(o));
    if note { super::look(h, true); }
    if !panel.is_null() {
        show();
        ShowWindow(panel, SW_SHOWNOACTIVATE);
    }
    ShowWindow(edit, SW_SHOW);
    SetFocus(edit);
}

/// Closes the field; `keep`: what was typed stays.
pub(super) unsafe fn close(keep: bool) {
    let Some(o) = OPEN.take() else { return }; // from here on its own messages find nothing to close
    let mut b = vec![0u16; 4100];
    let n = GetWindowTextW(o.edit as HWND, b.as_mut_ptr(), b.len() as i32) as usize;
    let typed = String::from_utf16_lossy(&b[..n]);
    if keep {
        super::keep(o.kind, &if o.kind == Kind::Notes { typed.replace("\r\n", "\n").trim_end().to_string() } else { until::text(o.date, &typed) });
    }
    DestroyWindow(o.edit as HWND);
    DestroyWindow(o.panel as HWND);
    DeleteObject(o.font as HGDIOBJ);
    DeleteObject(o.brush as HGDIOBJ);
    if IsWindow(o.card as HWND) != 0 {
        super::look(o.card as HWND, true);
        crate::fences::lower_fence(o.card as HWND);
    }
}

unsafe extern "system" fn field(h: HWND, m: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    match m {
        WM_KEYDOWN if wp == VK_ESCAPE as usize => { close(writes(Kind::Notes)); 0 } // a note is never lost
        WM_KEYDOWN if wp == VK_RETURN as usize && !writes(Kind::Notes) => { close(true); 0 }
        WM_CHAR if [VK_ESCAPE, VK_RETURN].contains(&(wp as u16)) && !writes(Kind::Notes) => 0, // no beep
        WM_KILLFOCUS => { PostMessageW(h, LEFT, 0, 0); DefSubclassProc(h, m, wp, lp) }
        LEFT => { if GetFocus() != h { close(true); } 0 }
        // switched off or the PC shuts down while it is open
        WM_ENDSESSION if wp != 0 => { close(true); 0 }
        _ => DefSubclassProc(h, m, wp, lp),
    }
}

/// What is at a point of the panel: the arrows (a month back or on) or a day.
#[derive(PartialEq, Debug)]
enum Part { Turn(i32), Day(i32), Rest }

fn part((x, y): (f32, f32), (year, month): (i32, i32), first_day: i32) -> Part {
    if (TOP + 14.0..TOP + 44.0).contains(&y) {
        if (170.0..200.0).contains(&x) { return Part::Turn(-1); }
        if (200.0..232.0).contains(&x) { return Part::Turn(1); }
    }
    draw::day_at((x, y - TOP), (year, month), first_day, Z).map_or(Part::Rest, Part::Day)
}

fn turned((y, m): (i32, i32), by: i32) -> (i32, i32) {
    let all = (y * 12 + m - 1 + by).clamp(1601 * 12, 9999 * 12 + 11);
    (all / 12, all % 12 + 1)
}

unsafe fn show() {
    let Some((h, dpi, month, date)) = OPEN.with_borrow(|o| o.as_ref().map(|o| (o.panel as HWND, o.dpi, o.month, o.date))) else { return };
    let light = style::style().light();
    let Some(c) = ui::at_dpi(dpi, || {
        let c = Canvas::new(PANEL)?;
        paint(&c, light, month, date);
        Some(c)
    }) else { return };
    super::put(h, &c);
}

pub(super) unsafe fn paint(c: &Canvas, light: bool, month: (i32, i32), date: Option<[i32; 3]>) {
    let [ink, dim] = draw::inks(light);
    c.card(PANEL.0 as f32, PANEL.1 as f32, 18.0, ground(light));
    c.round(18.0, 42.0, 210.0, 1.0, 0.0, dim & 0x00FF_FFFF | 0x6000_0000); // under the name
    c.text(&format!("{} {}", draw::month_name(month.1), month.0), [22.0, TOP + 19.0, 150.0, 20.0], (15, 600), ink, DT_LEFT);
    for (x, sign) in [(170.0, "\u{E76B}"), (201.0, "\u{E76C}")] { c.line_of(sign, [x, TOP + 19.0, 30.0, 20.0], (13, 400, style::icon_face()), 0xFFFF_3B30, DT_CENTER); }
    // the chosen day stands where the calendar card has today
    let now = data::Now { date: date.unwrap_or_default(), ..data::now() };
    draw::days(c, light, &now, month, [0.0, TOP], Z);
}

unsafe extern "system" fn panel(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT, // the field keeps the keyboard
        WM_CTLCOLOREDIT => colours(wp),
        WM_LBUTTONDOWN => {
            let Some((dpi, month)) = OPEN.with_borrow(|o| o.as_ref().map(|o| (o.dpi, o.month))) else { return 0 };
            let (p, k) = (crate::fences::mouse_point(lp), dpi as f32 / 96.0);
            let at = (p.x as f32 / k - canvas::MARGIN as f32, p.y as f32 / k - canvas::MARGIN as f32);
            let part = part(at, month, data::now().first_day);
            OPEN.with_borrow_mut(|o| match (o.as_mut(), &part) {
                (Some(o), Part::Turn(by)) => o.month = turned(month, *by),
                (Some(o), Part::Day(d)) => o.date = Some([month.0, month.1, *d]),
                _ => {}
            });
            if part != Part::Rest { show(); }
            0
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

/// The field of the open card, for tests.
#[cfg(test)]
pub(super) fn windows() -> Option<(HWND, HWND)> {
    OPEN.with_borrow(|o| o.as_ref().map(|o| (o.edit as HWND, o.panel as HWND)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_finds_the_day_it_is_on() {
        // December 2026 begins on a Tuesday
        let at = |col: f32, row: f32| part(((12.0 + 20.0 * col + 10.0) * Z, TOP + (48.0 + 20.0 * row + 9.0) * Z), (2026, 12), 0);
        assert_eq!([at(1.0, 0.0), at(0.0, 1.0), at(3.0, 4.0)], [Part::Day(1), Part::Day(7), Part::Day(31)]);
        assert_eq!([at(0.0, 0.0), at(5.0, 4.0), at(7.5, 1.0)], [Part::Rest, Part::Rest, Part::Rest]);
        assert_eq!([part((180.0, TOP + 28.0), (2026, 12), 0), part((215.0, TOP + 28.0), (2026, 12), 0)], [Part::Turn(-1), Part::Turn(1)]);
        assert_eq!([turned((2026, 12), 1), turned((2027, 1), -1), turned((2027, 5), 1)], [(2027, 1), (2026, 12), (2027, 6)]);
    }
}
