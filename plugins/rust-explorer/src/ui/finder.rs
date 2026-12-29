//! rust-explorer: what the Apple style changes here. One toolbar row with the path in it (the file commands and New are under
//! the three dots and the right-click menu), a calm sidebar with blue signs, solid blue selections and blue folders.

#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use std::collections::HashMap;

#[cfg(test)]
thread_local!(pub(crate) static FINDER: Cell<bool> = const { Cell::new(false) });

/// Whether the window looks like Finder. The tests choose it themselves.
pub(crate) fn on() -> bool {
    #[cfg(test)]
    return FINDER.get();
    #[cfg(not(test))]
    winrust_common::style::apple()
}

#[cfg(test)]
thread_local!(pub(crate) static ONE_BAR: Cell<bool> = const { Cell::new(false) });

/// Whether the toolbar is the window's only bar: the window buttons stand in it, and the tabs get a row under it once
/// there are two.
pub(crate) fn one_bar() -> bool {
    #[cfg(test)]
    return ONE_BAR.get();
    #[cfg(not(test))]
    winrust_common::style::one_bar()
}

/// Room for the window buttons at the right, logical px.
pub(crate) const BUTTONS: i32 = winrust_common::style::buttons_width(3) + 4;

/// How far the tabs are moved down from the window's top edge.
pub(crate) fn tabs_dy() -> i32 { if one_bar() { sc(winrust_common::style::TOP - 6) } else { 0 } }

/// Where the tabs end: what is dropped or scrolled above it is meant for them.
pub(crate) fn tabs_end(n: usize) -> i32 {
    if !one_bar() { sc(40) } else if n > 1 { sc(winrust_common::style::TOP + 36) } else { sc(winrust_common::style::TOP) }
}

/// How many tabs there are; while the state is held elsewhere, how many there were.
pub(crate) fn tab_count() -> usize {
    thread_local!(static LAST: Cell<usize> = const { Cell::new(1) });
    if let Some(n) = ST.with(|s| s.try_borrow().ok().map(|s| s.tabs.len())) { LAST.set(n); }
    LAST.get()
}

/// Whether nothing is at a point of the bar: there it moves the window.
pub(crate) unsafe fn free(chrome: HWND, x: i32, y: i32) -> bool {
    let mut r: RECT = std::mem::zeroed();
    GetClientRect(chrome, &mut r);
    let l = layout(r.right, tab_count());
    y < sc(winrust_common::style::TOP) && hit(&l, x, y) == NONE && crumb_at(x, y).is_none() && !inside(&l.pill, x, y)
}

/// The second tab came or the last but one went: the row under the bar comes or goes with it.
pub(crate) unsafe fn fit_tabs(chrome: HWND) {
    if !one_bar() { return; }
    let (h, mut c, mut r): (_, RECT, RECT) = (GetParent(chrome), std::mem::zeroed(), std::mem::zeroed());
    if h.is_null() || IsIconic(h) != 0 { return; }
    GetClientRect(chrome, &mut c);
    GetClientRect(h, &mut r);
    if c.bottom != chrome_height(r.right) { layout_children(r.right, r.bottom); }
}

/// The fill of a selected row and the colour of its texts: blue and white while the list has the focus, grey otherwise.
pub(crate) fn selection(focus: bool) -> (u32, u32) {
    if focus { (pal().accent, winrust_common::style::rgb(255, 255, 255)) } else { (mix(listbg(), pal().text, 0.14), pal().text) }
}

/// The blue of a folder for a pixel (0xAARRGGBB) of Windows' yellow one: the same light and shade in another colour.
pub(crate) fn folder_pixel(px: u32) -> u32 {
    let (r, g, b) = ((px >> 16 & 255) as f32, (px >> 8 & 255) as f32, (px & 255) as f32);
    if px >> 24 == 0 || r < b + 24.0 {
        return px; // see-through, or not yellow: a white sheet inside stays white
    }
    let light = ((r * 0.35 + g * 0.65) / 255.0).clamp(0.0, 1.0);
    let ramp = |dark: f32, mid: f32, high: f32| {
        // most of the folder lies around 0.8
        let v = if light < 0.8 { dark + (mid - dark) * (light / 0.8) } else { mid + (high - mid) * ((light - 0.8) / 0.2) };
        v.round() as u32
    };
    px & 0xFF00_0000 | ramp(10.0, 74.0, 140.0) << 16 | ramp(70.0, 168.0, 210.0) << 8 | ramp(130.0, 238.0, 255.0)
}

/// The system icon of a folder without a picture of its own.
pub(crate) fn plain_folder() -> i32 {
    static ICON: std::sync::OnceLock<i32> = std::sync::OnceLock::new();
    *ICON.get_or_init(|| unsafe {
        let mut fi: SHFILEINFOW = std::mem::zeroed();
        let ok = SHGetFileInfoW(w("folder").as_ptr(), 0x10, &mut fi, size_of::<SHFILEINFOW>() as u32, SHGFI_SYSICONINDEX | SHGFI_USEFILEATTRIBUTES);
        if ok == 0 { -1 } else { fi.iIcon }
    })
}

/// Recolours a plain folder's pixels in this style; every other icon stays as it is.
pub(crate) fn recolour(icon: i32, px: &mut [u32]) {
    if on() && icon >= 0 && icon == plain_folder() {
        px.iter_mut().for_each(|p| *p = folder_pixel(*p));
    }
}

/// `ImageList_Draw` for a row's icon, with blue folders. `alpha`: 255, or less for a cut file.
pub(crate) unsafe fn icon(himl: isize, icon: i32, dc: HDC, x: i32, y: i32, alpha: u8) -> bool {
    if !on() || icon != plain_folder() { return false; }
    thread_local!(static FOLDER: RefCell<HashMap<isize, (i32, i32, isize)>> = RefCell::new(HashMap::new()));
    let made = FOLDER.with_borrow_mut(|f| *f.entry(himl).or_insert_with(|| {
        let ico = ImageList_GetIcon(himl as _, icon, ILD_TRANSPARENT);
        let px = if ico.is_null() { None } else { crate::desk_icons::hicon_pixels(ico) };
        if !ico.is_null() { DestroyIcon(ico); }
        let Some((w, h, mut px)) = px.filter(|p| p.0 == p.1) else { return (0, 0, 0) };
        for p in &mut px {
            let c = folder_pixel(*p);
            let a = c >> 24;
            let by = |s: u32| (((c >> s) & 255) * a / 255) << s;
            *p = a << 24 | by(16) | by(8) | by(0);
        }
        (w, h, crate::desk_icons::pixels_to_hbitmap(&px, w) as isize)
    }));
    let (iw, ih, bmp) = made;
    if bmp == 0 { return false; }
    let mem = CreateCompatibleDC(dc);
    let old = SelectObject(mem, bmp as _);
    let how = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
    let done = AlphaBlend(dc, x, y, iw, ih, mem, 0, 0, iw, ih, how) != 0;
    SelectObject(mem, old);
    DeleteDC(mem);
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_yellow_folder_turns_blue_and_keeps_its_shade_and_its_sheet() {
        let (light, dark) = (folder_pixel(0xFFFF_D75E), folder_pixel(0xFFD9_9A1C));
        for c in [light, dark] {
            assert!(c & 255 > (c >> 16 & 255) + 60, "blue: {c:08X}");
        }
        assert!(light >> 8 & 255 > dark >> 8 & 255);
        assert_eq!(folder_pixel(0xFFF4_F4F4), 0xFFF4_F4F4);
        assert_eq!(folder_pixel(0x0012_3400), 0x0012_3400);
        assert_eq!(folder_pixel(0x80FF_D75E) >> 24, 0x80);
    }

    #[test]
    fn one_bar_holds_the_tools_and_leaves_room_for_the_window_buttons_and_for_dragging() {
        FINDER.set(true);
        ONE_BAR.set(true);
        for dpi in [96, 120, 144, 192] {
            set_dpi(dpi);
            for width in [300, 420, 520, 760, 985, 1600, 2560] {
                for n in [1, 2, 5] {
                    let (cw, l) = (sc(width), layout(sc(width), n));
                    let top = sc(winrust_common::style::TOP);
                    let free = cw - sc(BUTTONS);
                    for r in [l.back, l.fwd, l.up, l.reload, l.search, l.view, l.side, l.more] {
                        assert!(r.right <= free && r.bottom <= top, "{width} at {dpi}");
                    }
                    assert!(l.pill.right - l.pill.left >= sc(if width < 520 { 0 } else { 100 }), "{width} at {dpi}: {}", l.pill.right - l.pill.left);
                    assert!(l.pill.left > l.reload.right && l.pill.right < l.more.left);
                    assert_eq!(hit(&l, free - sc(8), top / 2), NONE, "a place to take the window at");
                    assert_eq!(chrome_height_of(cw, n), if n > 1 { sc(88) } else { top });
                    if n > 1 {
                        assert!(l.tabs[0].top >= top && l.tabs[0].bottom <= chrome_height_of(cw, n) && l.plus.top >= top);
                    } else {
                        assert_eq!((l.tabs.len(), l.tabs[0].right), (1, 0));
                        if width >= 760 { assert_eq!(hit(&l, l.plus.left + 2, top / 2), PLUS); }
                    }
                }
            }
        }
        set_dpi(96);
        FINDER.set(false);
        ONE_BAR.set(false);
    }

    #[test]
    fn the_toolbar_is_one_row_with_the_path_between_its_buttons() {
        FINDER.set(true);
        for dpi in [96, 120, 144, 192] {
            set_dpi(dpi);
            for cw in [sc(520), sc(760), sc(1099), sc(1600)] {
                let l = layout(cw, 2);
                assert!(l.cmds.is_empty() && l.new.right <= l.new.left);
                assert_eq!(l.pill.top, l.search.top);
                assert!(l.pill.left > l.reload.right && l.pill.right < l.search.left && l.pill.right - l.pill.left >= sc(100), "{cw} at {dpi}");
                assert_eq!(chrome_height(cw), sc(CHROME_H));
            }
        }
        set_dpi(96);
        FINDER.set(false);
    }
}
