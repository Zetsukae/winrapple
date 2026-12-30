use super::{MENU, fill, label, soft, strip, tab_cross, ui_font};
use crate::{draw, gui::*, player::gdip::round_fill};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::Shell::DefSubclassProc,
};
use winrust_common::style::{self, pal};

pub(super) fn draw_menu(d: &DRAWITEMSTRUCT) {
    let p = pal();
    let (text, gutter) = MENU.with_borrow(|m| m.get(d.itemData).cloned()).unwrap_or_default();
    let hot = d.itemState & (ODS_SELECTED | ODS_HOTLIGHT) != 0;
    let checked = d.itemState & ODS_CHECKED != 0;
    let soft = soft::on() && hot && !text.is_empty();
    fill(d.hDC, &d.rcItem, if hot && !soft { p.hover } else { p.bg });
    if soft {
        draw::round(d.hDC, &RECT { left: d.rcItem.left + px(2), right: d.rcItem.right - px(2), ..d.rcItem }, px(10), p.accent, None);
    }
    let (ink, dim) = if soft { (draw::on(p.accent), draw::on(p.accent)) } else { (p.text, p.dim) };
    if text.is_empty() {
        let mid = (d.rcItem.top + d.rcItem.bottom) / 2;
        return fill(d.hDC, &RECT { top: mid, bottom: mid + 1, ..d.rcItem }, p.line);
    }
    let (name, key) = text.split_once('\t').unwrap_or((&text, ""));
    let pad = if gutter { px(22) } else { px(8) };
    let r = RECT { left: d.rcItem.left + pad, right: d.rcItem.right - px(8), ..d.rcItem };
    unsafe { SelectObject(d.hDC, ui_font()) };
    if checked {
        label(d.hDC, "✓", RECT { left: d.rcItem.left + px(6), right: d.rcItem.left + px(20), ..d.rcItem }, ink, DT_CENTER);
    }
    label(d.hDC, name, r, ink, DT_LEFT);
    label(d.hDC, key, r, dim, DT_RIGHT);
}

pub(super) fn measure_menu(h: HWND, m: &mut MEASUREITEMSTRUCT) {
    let (text, gutter) = MENU.with_borrow(|v| v.get(m.itemData).cloned()).unwrap_or_default();
    let expanded = text.replace('\t', "    ");
    let (cx, cy) = unsafe {
        let dc = GetDC(h);
        let old = SelectObject(dc, ui_font());
        let sz = winrust_common::dwrite::measure_text(dc, &expanded, 0, DT_SINGLELINE | DT_NOPREFIX);
        SelectObject(dc, old);
        ReleaseDC(h, dc);
        sz
    };
    m.itemWidth = (cx + if gutter { px(30) } else { px(16) }) as u32;
    m.itemHeight = if text.is_empty() { px(9) } else { cy + px(8) } as u32;
}

/// The signs a calculator shows, for what its keys type.
fn key_sign(caption: &str) -> &str {
    match caption {
        "/" => "÷",
        "*" => "×",
        "-" => "−",
        "sqrt" => "√",
        "^" => "xʸ",
        "±" => "⁺⁄₋",
        c => c,
    }
}

/// A calculator key as a pill: grey digits, lighter functions, orange operators.
fn apple_key(c: &NMCUSTOMDRAW, kind: usize, caption: &str, pressed: bool, level: f32) {
    let (p, light, mix) = (pal(), style::style().light(), crate::anim::mix);
    let white = style::rgb(255, 255, 255);
    let (back, ink) = match kind {
        KIND_KEY_OP | KIND_KEY_EQ => (style::rgb(255, 149, 0), style::rgb(255, 255, 255)),
        KIND_KEY_FN => (mix(p.bg, p.text, if light { 0.17 } else { 0.38 }), p.text),
        // lit while "2nd" is down
        KIND_KEY_SCI if !unsafe { GetPropW(c.hdr.hwndFrom, w("wr-active").as_ptr()) }.is_null() => (mix(p.bg, p.text, 0.8), p.bg),
        KIND_KEY_SCI => (mix(p.bg, p.text, 0.08), if c.uItemState & CDIS_DISABLED != 0 { mix(p.bg, p.text, 0.35) } else { p.text }),
        KIND_KEY_HISTORY | KIND_KEY_MODE => (if light { white } else { mix(p.bg, p.text, 0.07) }, p.text),
        _ => (if light { style::rgb(255, 255, 255) } else { mix(p.bg, p.text, 0.17) }, p.text),
    };
    let back = held(mix(back, if light { p.text } else { style::rgb(255, 255, 255) }, level * 0.1), pressed);
    fill(c.hdc, &c.rc, p.bg);
    // a thin rim that catches the light, as on glass
    let d = (c.rc.bottom - c.rc.top).min(c.rc.right - c.rc.left);
    round_fill(c.hdc, c.rc, mix(back, if light { p.text } else { white }, if light { 0.08 } else { 0.12 }), d);
    let inner = RECT { left: c.rc.left + px(1), top: c.rc.top + px(1), right: c.rc.right - px(1), bottom: c.rc.bottom - px(1) };
    round_fill(c.hdc, inner, back, d - px(2));
    if kind == KIND_KEY_HISTORY {
        // a window with a side bar and three lines in it
        let (x, y) = ((c.rc.left + c.rc.right) / 2 - px(9), (c.rc.top + c.rc.bottom) / 2 - px(7));
        let part = |l: i32, t: i32, r: i32, b: i32| RECT { left: x + px(l), top: y + px(t), right: x + px(r), bottom: y + px(b) };
        round_fill(c.hdc, part(0, 0, 18, 14), ink, px(7));
        round_fill(c.hdc, part(1, 1, 17, 13), back, px(5));
        fill(c.hdc, &part(6, 1, 7, 13), ink);
        for t in [3, 5, 7] {
            fill(c.hdc, &part(3, t, 5, t + 1), ink);
        }
        return;
    }
    let picture = match (kind, caption) {
        (KIND_KEY_MODE, _) => Some(("\u{E8EF}", 13)),
        (_, "⌫") => Some(("\u{E750}", 15)),
        _ => None,
    };
    if let Some((g, pt)) = picture {
        return draw::glyph(c.hdc, g, c.rc, ink, pt);
    }
    let sign = key_sign(caption);
    let size = match kind {
        KIND_KEY_OP | KIND_KEY_EQ => 23,
        KIND_KEY_SCI => 13,
        _ if caption == "AC" || caption.chars().count() == 1 || kind == KIND_KEY || sign != caption => 18,
        _ => 13,
    };
    let font = draw::Font::new(super::ui_face(), size, 400);
    draw::text(c.hdc, sign, c.rc, ink, &font, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
}

/// A held button is darker, in every program.
fn held(fill: u32, pressed: bool) -> u32 {
    if pressed { winrust_common::motion::pressed(fill, 1.0) } else { fill }
}

/// Push buttons are drawn whole; other custom-draw notifications are left to the control.
pub(super) fn draw_button(c: &NMCUSTOMDRAW) -> Option<LRESULT> {
    let mut name = [0u16; 16];
    unsafe { GetClassNameW(c.hdr.hwndFrom, name.as_mut_ptr(), 16) };
    if !from_w(&name).eq_ignore_ascii_case("button") || c.dwDrawStage != CDDS_PREPAINT {
        return None;
    }
    let p = pal();
    let h = c.hdr.hwndFrom;
    let kind = unsafe { GetPropW(h, w("wr-kind").as_ptr()) } as usize;
    let pressed = c.uItemState & CDIS_SELECTED != 0;
    let level = crate::anim::hover(h, c.uItemState & CDIS_HOT != 0);
    let active = !unsafe { GetPropW(h, w("wr-active").as_ptr()) }.is_null();
    let radius = if style::style().square() { 0 } else { px(12) };
    let mix = crate::anim::mix;
    let caption = text(h);
    if kind >= KIND_KEY && style::apple() {
        unsafe { SelectObject(c.hdc, send(h, WM_GETFONT, 0, 0) as HFONT) };
        apple_key(c, kind, &caption, pressed, level);
        return Some(CDRF_SKIPDEFAULT as LRESULT);
    }
    let kind = match kind {
        KIND_KEY_EQ => KIND_ACCENT,
        KIND_KEY.. => 0,
        k => k,
    };
    unsafe { SelectObject(c.hdc, send(h, WM_GETFONT, 0, 0) as HFONT) };
    match kind {
        KIND_TAB => {
            let s = strip();
            fill(c.hdc, &c.rc, s);
            let ground = mix(s, p.text, if active { 0.1 } else { level * 0.05 });
            // the active tab runs on into the window below it; an Apple one is a capsule of its own
            if style::apple() {
                if active || level > 0.0 {
                    draw::smooth(c.hdc, &RECT { top: c.rc.top + px(1), bottom: c.rc.bottom - px(5), ..c.rc }, ground);
                }
            } else if active {
                draw::round(c.hdc, &RECT { bottom: c.rc.bottom + radius, ..c.rc }, radius, p.bg, None);
            } else if level > 0.0 {
                draw::round(c.hdc, &RECT { bottom: c.rc.bottom - px(4), ..c.rc }, radius, mix(s, p.bg, level * 0.8), None);
            }
            let ink = if active { p.text } else { mix(p.dim, p.text, level) };
            let c_rc = if style::apple() { RECT { top: c.rc.top + px(1), bottom: c.rc.bottom - px(5), ..c.rc } } else { c.rc };
            let cross = tab_cross(c.rc.right - c.rc.left, active);
            label(c.hdc, &caption, RECT { left: c.rc.left + px(12), right: c.rc.right - px(if cross { 30 } else { 4 }), ..c_rc }, ink, DT_LEFT | DT_NOPREFIX | DT_END_ELLIPSIS);
            if cross && (active || level > 0.0) {
                draw::glyph(c.hdc, "\u{E8BB}", RECT { left: c.rc.right - px(30), right: c.rc.right - px(8), ..c_rc }, p.dim, 7);
            }
        }
        KIND_FLAT | KIND_FLAT_STRIP => {
            let base = if kind == KIND_FLAT_STRIP { strip() } else { p.bg };
            fill(c.hdc, &c.rc, base);
            let t = if pressed { 1.0 } else { level };
            if t > 0.0 {
                draw::round(c.hdc, &c.rc, radius, held(mix(base, p.hover, t), pressed && style::apple()), None);
            }
            let ink = if c.uItemState & CDIS_DISABLED != 0 { mix(p.bg, p.text, 0.35) } else { p.text };
            label(c.hdc, &caption, c.rc, ink, DT_CENTER | DT_NOPREFIX);
        }
        KIND_ACCENT => {
            fill(c.hdc, &c.rc, p.bg);
            let ink = draw::on(p.accent);
            draw::round(c.hdc, &c.rc, radius, if pressed && style::apple() { held(p.accent, true) } else { mix(p.accent, ink, if pressed { 0.25 } else { level * 0.14 }) }, None);
            label(c.hdc, &caption, c.rc, ink, DT_CENTER | DT_NOPREFIX);
        }
        _ => {
            let border = if c.uItemState & CDIS_FOCUS != 0 { p.accent } else { p.line };
            let back = if pressed { held(p.active, style::apple()) } else { mix(p.bg, p.active, level) };
            let border = if level > 0.0 { mix(border, p.accent, level * 0.6) } else { border };
            fill(c.hdc, &c.rc, p.bg);
            if soft::on() {
                // a soft plate, in the accent for the keys' place
                let plate = mix(p.bg, p.text, if pressed { 0.24 } else { 0.1 + level * 0.06 });
                if c.uItemState & CDIS_FOCUS != 0 {
                    draw::round(c.hdc, &c.rc, radius, plate, Some(p.accent));
                } else {
                    draw::round(c.hdc, &c.rc, radius, plate, None);
                }
            } else {
                draw::round(c.hdc, &c.rc, radius, back, Some(border));
            }
            label(c.hdc, &caption, c.rc, p.text, DT_CENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
            if active {
                fill(c.hdc, &RECT { left: c.rc.left + px(8), right: c.rc.right - px(8), top: c.rc.bottom - px(3), bottom: c.rc.bottom - px(1) }, p.accent);
            }
        }
    }
    Some(CDRF_SKIPDEFAULT as LRESULT)
}

/// DarkMode_Explorer has no edge for an edit box or a list box and Windows draws a thick white one: this puts the grey line of the other boxes there.
pub(super) unsafe extern "system" fn edge_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, soft_only: usize) -> LRESULT {
    let done = unsafe { DefSubclassProc(h, msg, wp, lp) };
    if soft_only != 0 && !soft::on() {
        return done;
    }
    if msg == WM_NCPAINT && (style::apple() || !style::style().light()) && unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32 & WS_EX_CLIENTEDGE != 0 {
        unsafe {
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(h, &mut r);
            OffsetRect(&mut r, -r.left, -r.top);
            let dc = GetWindowDC(h);
            let ground = soft::ground(h);
            for colour in [if soft::on() { ground } else if style::apple() { pal().line } else { 0x9B9B9B }, ground] {
                let b = CreateSolidBrush(colour);
                FrameRect(dc, &r, b);
                DeleteObject(b);
                InflateRect(&mut r, -1, -1);
            }
            ReleaseDC(h, dc);
        }
    }
    done
}

/// On the list view: its header reports custom draw to the list, not to the main window.
pub(super) unsafe extern "system" fn header_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    if msg == WM_NOTIFY && unsafe { (*(lp as *const NMHDR)).code } == NM_CUSTOMDRAW {
        let c = unsafe { &*(lp as *const NMCUSTOMDRAW) };
        match c.dwDrawStage {
            CDDS_PREPAINT => {
                return (CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT) as LRESULT;
            }
            // the header paints its own background right of the last column: cover it afterwards
            CDDS_POSTPAINT => {
                let mut r = c.rc;
                unsafe { GetClientRect(c.hdr.hwndFrom, &mut r) };
                for i in 0..send(c.hdr.hwndFrom, HDM_GETITEMCOUNT, 0, 0) {
                    let mut item: RECT = unsafe { std::mem::zeroed() };
                    send(c.hdr.hwndFrom, HDM_GETITEMRECT, i as usize, &mut item as *mut _ as isize);
                    r.left = r.left.max(item.right);
                }
                if r.left < r.right {
                    if soft::on() { soft::title(c.hdc, r, "") } else { fill(c.hdc, &r, pal().bg) }
                }
            }
            CDDS_ITEMPREPAINT => {
                let p = pal();
                let mut b = [0u16; 128];
                let mut it: HDITEMW = unsafe { std::mem::zeroed() };
                it.mask = HDI_TEXT | HDI_FORMAT;
                it.pszText = b.as_mut_ptr();
                it.cchTextMax = 128;
                send(c.hdr.hwndFrom, HDM_GETITEMW, c.dwItemSpec, &mut it as *mut _ as isize);
                let arrow = if it.fmt & HDF_SORTUP != 0 { "  ↑" } else if it.fmt & HDF_SORTDOWN != 0 { "  ↓" } else { "" };
                if soft::on() {
                    soft::title(c.hdc, c.rc, &(from_w(&b) + arrow));
                    return CDRF_SKIPDEFAULT as LRESULT;
                }
                fill(c.hdc, &c.rc, p.bg);
                fill(c.hdc, &RECT { left: c.rc.right - 1, ..c.rc }, p.line);
                fill(c.hdc, &RECT { top: c.rc.bottom - 1, ..c.rc }, p.line);
                label(c.hdc, &(from_w(&b) + arrow), RECT { left: c.rc.left + px(6), ..c.rc }, p.dim, DT_LEFT | DT_END_ELLIPSIS);
                return CDRF_SKIPDEFAULT as LRESULT;
            }
            _ => {}
        }
    }
    unsafe { DefSubclassProc(h, msg, wp, lp) }
}

