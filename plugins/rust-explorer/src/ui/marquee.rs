#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use std::cell::RefCell;
use windows_sys::Win32::Graphics::GdiPlus::*;

/// True when the point (x, y) is inside list rectangle `r` or within `margin` pixels left of it.
pub(crate) fn in_list_area(r: RECT, x: i32, y: i32, margin: i32) -> bool {
    x >= r.left - margin && x < r.right && y >= r.top && y < r.bottom
}

/// True when a wheel message at the screen point in `lp` lies over the folder area: the list itself, its empty space
/// and its margins (the strip left of the list belongs to the parent window).
pub unsafe fn over_list_area(list: HWND, lp: LPARAM) -> bool {
    if list.is_null() { return false; }
    let mut r: RECT = std::mem::zeroed();
    if GetWindowRect(list, &mut r) == 0 { return false; }
    let margin = if desk() { 0 } else { sc(LIST_MARGIN) };
    in_list_area(r, lp as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32, margin)
}

/// A left press in the list margins (the gap left of the list or either side of the cards) is sent to the
/// list, so a drag from a margin selects rows the same way as a drag inside the list.
pub unsafe fn forward_margin_press(h: HWND, wp: WPARAM, lp: LPARAM) -> bool {
    let list = ST.with(|c| c.try_borrow().ok().map_or(ptr::null_mut(), |s| s.list));
    if list.is_null() { return false; }
    let mut pt = POINT { x: lp as i16 as i32, y: ((lp >> 16) & 0xFFFF) as i16 as i32 };
    MapWindowPoints(h, list, &mut pt as *mut POINT, 1);
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(list, &mut cr);
    if pt.y < 0 || pt.y >= cr.bottom { return false; }
    let grid = grid_view(list);
    if !grid {
        // the header band beside the margins is not part of the row area
        let hdr: HWND = SendMessageW(list, LVM_GETHEADER, 0, 0) as HWND;
        if !hdr.is_null() {
            let mut hr: RECT = std::mem::zeroed();
            if GetWindowRect(hdr, &mut hr) != 0 && pt.y < hr.bottom - hr.top { return false; }
        }
    }
    if custom_rows(list) {
        if point_on_row(list, cr, pt) { return false; }
        start_margin_drag(list, pt);
        return true;
    }
    if grid {
        if point_on_grid(list, cr, pt) { return false; }
        start_margin_drag(list, pt);
        return true;
    }
    let left_margin = pt.x < 0;
    let right_margin = pt.x >= grid_right(cr.right) && pt.x < cr.right;
    if !left_margin && !right_margin { return false; }
    let l = (((pt.y & 0xFFFF) as isize) << 16) | ((pt.x & 0xFFFF) as isize);
    grouped_margin_press(list, wp, l, pt);
    true
}

pub(crate) struct Marquee {
    pub(crate) hwnd: HWND,
    pub(crate) start: POINT,
    pub(crate) cur: POINT,
    pub(crate) base: Vec<usize>,
    pub(crate) applied: Vec<bool>,}

thread_local! {
    pub(crate) static MARQUEE: RefCell<Option<Marquee>> = const { RefCell::new(None) };
}

pub(crate) fn norm_rect(a: POINT, b: POINT) -> RECT {
    rc(a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y))
}

/// True when the list paints its own detail row cards (details views; not thumbnails, This PC's tiles or grouped icons).
pub(crate) unsafe fn custom_rows(h: HWND) -> bool {
    ST.with(|c| c.try_borrow().ok().is_some_and(|s| s.main_list == h && !s.thumbs))
}

/// True when the list is the plain thumbnail grid or This PC's tiles (not details or the grouped icon list).
pub(crate) unsafe fn grid_view(h: HWND) -> bool {
    ST.with(|c| c.try_borrow().ok().is_some_and(|s| !s.grouped_icons && s.thumbs && s.main_list == h))
}

/// The visible card of a detail row; the space around it is a margin.
pub(crate) fn card_rect(item: RECT, right: i32) -> RECT {
    rc(sc(CARD_X), item.top + sc(compact::cur().card_top), right - sc(CARD_X), item.bottom - sc(compact::cur().card_bottom))
}

/// The visible card of a thumbnail grid item; the space around it is a margin.
pub(crate) fn grid_card_rect(item: RECT) -> RECT {
    rc(item.left + sc(GRID_CARD_X), item.top + sc(GRID_CARD_TOP), item.right - sc(GRID_CARD_X), item.bottom - sc(GRID_CARD_BOTTOM))
}

/// True when the client point is on a detail row card, or on a date heading row (which is still a clickable row).
pub(crate) unsafe fn point_on_row(h: HWND, cr: RECT, pt: POINT) -> bool {
    if pt.y < 0 || pt.y >= cr.bottom { return false; }
    let mut ht: LVHITTESTINFO = std::mem::zeroed();
    ht.pt = pt;
    let i = SendMessageW(h, LVM_HITTEST, 0, &mut ht as *mut _ as isize);
    let Some(i) = usize::try_from(i).ok() else { return false };
    let hdr = ST.with(|c| c.try_borrow().ok().and_then(|s| s.rows.get(i).map(|r| r.hdr)).unwrap_or(false));
    if hdr { return pt.x >= 0 && pt.x < fitted::rows_right(h, cr.right); }
    let mut r = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
    if SendMessageW(h, LVM_GETITEMRECT, i, &mut r as *mut _ as isize) == 0 { return false; }
    let card = card_rect(r, fitted::rows_right(h, cr.right));
    pt.x >= card.left && pt.x < card.right && pt.y >= card.top && pt.y < card.bottom
}

/// True when the client point is on a thumbnail grid item card; the gaps between the cards are margins.
pub(crate) unsafe fn point_on_grid(h: HWND, cr: RECT, pt: POINT) -> bool {
    if pt.x < 0 || pt.y < 0 || pt.x >= cr.right || pt.y >= cr.bottom { return false; }
    let mut ht: LVHITTESTINFO = std::mem::zeroed();
    ht.pt = pt;
    let i = SendMessageW(h, LVM_HITTEST, 0, &mut ht as *mut _ as isize);
    let Some(i) = usize::try_from(i).ok() else { return false };
    let mut r = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
    if SendMessageW(h, LVM_GETITEMRECT, i, &mut r as *mut _ as isize) == 0 { return false; }
    let card = grid_card_rect(r);
    pt.x >= card.left && pt.x < card.right && pt.y >= card.top && pt.y < card.bottom
}

pub(crate) fn marquee_rect_for(h: HWND) -> Option<RECT> {
    MARQUEE.with_borrow(|m| m.as_ref().filter(|m| m.hwnd == h).map(|m| norm_rect(m.start, m.cur)))
}

pub(crate) fn marquee_active(h: HWND) -> bool {
    MARQUEE.with_borrow(|m| m.as_ref().is_some_and(|m| m.hwnd == h))
}

pub(crate) unsafe fn invalidate_marquee(h: HWND, r: RECT) {
    if (r.right > r.left || r.bottom > r.top) && r.right >= r.left && r.bottom >= r.top {
        let d = RECT { left: r.left - 2, top: r.top - 2, right: r.right + 2, bottom: r.bottom + 2 };
        InvalidateRect(h, &d, 0);
        // the strip left of the list belongs to the main window: repaint the part of the box that lies in it
        let parent = GetParent(h);
        if !parent.is_null() {
            let mut o = POINT { x: 0, y: 0 };
            MapWindowPoints(h, parent, &mut o, 1);
            let mut m = r;
            MapWindowPoints(h, parent, &mut m as *mut RECT as *mut POINT, 2);
            let strip = rc(o.x - sc(LIST_MARGIN), m.top, o.x, m.bottom);
            let inter = rc(m.left.max(strip.left), m.top.max(strip.top), m.right.min(strip.right), m.bottom.min(strip.bottom));
            if inter.right > inter.left && inter.bottom > inter.top {
                let ir = RECT { left: inter.left - 2, top: inter.top - 2, right: inter.right + 2, bottom: inter.bottom + 2 };
                InvalidateRect(parent, &ir, 0);
            }
        }
    }
}

/// Starts a marquee drag from a margin of the details list. The press clears the old selection (Ctrl keeps and adds to
/// it), takes the mouse so the drag stays on the list, and lets the moves select the rows the box crosses.
pub unsafe fn start_margin_drag(list: HWND, pt: POINT) {
    if !(custom_rows(list) || grid_view(list)) || marquee_active(list) { return; }
    SetFocus(list);
    SetCapture(list);
    let ctrl = windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyState(windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_CONTROL as i32) < 0;
    let n = ST.with(|c| c.try_borrow().map_or(0, |s| s.rows.len()));
    let mut applied = vec![false; n];
    let mut selected = vec![];
    if ctrl {
        let mut i = -1isize;
        loop {
            i = SendMessageW(list, LVM_GETNEXTITEM, i as usize, LVNI_SELECTED as isize);
            let Some(u) = usize::try_from(i).ok() else { break };
            if u < n { applied[u] = true; selected.push(u); }
        }
    } else {
        let mut old = vec![];
        let mut i = -1isize;
        loop {
            i = SendMessageW(list, LVM_GETNEXTITEM, i as usize, LVNI_SELECTED as isize);
            let Some(u) = usize::try_from(i).ok() else { break };
            old.push(u);
        }
        let mut it: LVITEMW = std::mem::zeroed();
        it.stateMask = LVIS_SELECTED | LVIS_FOCUSED;
        SendMessageW(list, LVM_SETITEMSTATE, usize::MAX, &it as *const _ as isize);
        if custom_rows(list) { for u in old { redraw_row(list, u as isize); } }
    }
    let hot = ROWHOT.replace(-1);
    if hot >= 0 && custom_rows(list) { redraw_row(list, hot); }
    MARQUEE.with_borrow_mut(|m| *m = Some(Marquee { hwnd: list, start: pt, cur: pt, base: selected, applied }));
}

/// Moves the margin drag to `pt`: selects the rows whose cards the box crosses (plus the Ctrl base rows) and repaints
/// the old and new box regions.
pub(crate) unsafe fn move_margin_drag(h: HWND, pt: POINT) {
    let Some((start, old_cur, base)) = MARQUEE.with_borrow(|m| m.as_ref().filter(|m| m.hwnd == h).map(|m| (m.start, m.cur, m.base.clone()))) else { return };
    let old_r = norm_rect(start, old_cur);
    let new_r = norm_rect(start, pt);
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(h, &mut cr);
    let (n, hdrs) = ST.with(|c| c.try_borrow().map_or((0, vec![]), |s| (s.rows.len(), s.rows.iter().map(|r| r.hdr).collect::<Vec<_>>())));
    let mut wanted = vec![false; n];
    if n > 0 && grid_view(h) {
        let sp = SendMessageW(h, LVM_GETITEMSPACING, (viewmode::compact_icon() && !showing_drives()) as usize, 0) as u32;
        let (cx, cy) = ((sp & 0xFFFF) as i32, ((sp >> 16) & 0xFFFF) as i32);
        let mut r0 = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
        if cx > 0 && cy > 0 && SendMessageW(h, LVM_GETITEMRECT, 0, &mut r0 as *mut _ as isize) != 0 {
            let (is_list, span) = { let l = SendMessageW(h, LVM_GETVIEW, 0, 0) == LV_VIEW_LIST as isize; (l, (if l { cr.bottom / cy } else { cr.right / cx }).max(1) as usize) };
            let slack = sc(8); // a card can sit a few pixels past its cell
            for i in 0..n {
                if hdrs.get(i).copied().unwrap_or(false) { continue; }
                let (col, row) = if is_list { (i / span, i % span) } else { (i % span, i / span) };
                let cell = rc(r0.left + col as i32 * cx, r0.top + row as i32 * cy, r0.left + (col as i32 + 1) * cx, r0.top + (row as i32 + 1) * cy);
                if cell.right < new_r.left - slack || cell.left > new_r.right + slack || cell.bottom < new_r.top - slack || cell.top > new_r.bottom + slack { continue; }
                let mut r = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
                if SendMessageW(h, LVM_GETITEMRECT, i, &mut r as *mut _ as isize) == 0 { continue; }
                let card = grid_card_rect(r);
                wanted[i] = card.right > new_r.left && card.left < new_r.right && card.bottom > new_r.top && card.top < new_r.bottom;
            }
        }
    } else if n > 0 {
        let (left, right) = (sc(CARD_X), fitted::rows_right(h, cr.right) - sc(CARD_X));
        let x_hit = new_r.left < right && new_r.right > left;
        if x_hit {
            let row_h = sc(compact::cur().details_row_h).max(1);
            let top_idx = (SendMessageW(h, LVM_GETTOPINDEX, 0, 0) as i32).max(0);
            let mut tr = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
            let top_top = if SendMessageW(h, LVM_GETITEMRECT, top_idx as usize, &mut tr as *mut _ as isize) != 0 { tr.top } else {
                let hdr: HWND = SendMessageW(h, LVM_GETHEADER, 0, 0) as HWND;
                let mut hr: RECT = std::mem::zeroed();
                if !hdr.is_null() && GetClientRect(hdr, &mut hr) != 0 { hr.bottom } else { 0 }
            };
            let i0 = (top_idx + (new_r.top - top_top) / row_h - 2).max(0) as usize;
            let i1 = ((top_idx + (new_r.bottom - top_top) / row_h + 2).max(0) as usize).min(n);
            for i in i0..i1 {
                if hdrs.get(i).copied().unwrap_or(false) { continue; }
                let y = top_top + (i as i32 - top_idx) * row_h;
                let (ctop, cbot) = (y + sc(compact::cur().card_top), y + row_h - sc(compact::cur().card_bottom));
                wanted[i] = cbot > new_r.top && ctop < new_r.bottom;
            }
        }
    }
    for i in base { if let Some(want) = wanted.get_mut(i) { *want = true; } }
    // Rows outside today's box can have been selected by an earlier, larger box.
    let changed = MARQUEE.with_borrow_mut(|m| {
        let Some(m) = m.as_mut().filter(|m| m.hwnd == h) else { return Vec::new(); };
        m.applied.resize(n, false);
        m.applied.iter_mut().zip(wanted).enumerate().filter_map(|(i, (was, want))| {
            (std::mem::replace(was, want) != want).then_some((i, want))
        }).collect::<Vec<_>>()
    });
    for (i, want) in changed {
        let mut it: LVITEMW = std::mem::zeroed();
        it.stateMask = LVIS_SELECTED;
        it.state = if want { LVIS_SELECTED } else { 0 };
        SendMessageW(h, LVM_SETITEMSTATE, i, &it as *const _ as isize);
        if custom_rows(h) { redraw_row(h, i as isize); }
    }
    MARQUEE.with_borrow_mut(|m| if let Some(m) = m.as_mut() { if m.hwnd == h { m.cur = pt; } });
    let mut dirty = old_r;
    if new_r.right > new_r.left || new_r.bottom > new_r.top {
        if dirty.right <= dirty.left && dirty.bottom <= dirty.top { dirty = new_r; } else {
            dirty = rc(dirty.left.min(new_r.left), dirty.top.min(new_r.top), dirty.right.max(new_r.right), dirty.bottom.max(new_r.bottom));
        }
    }
    invalidate_marquee(h, dirty);
}

/// Ends the margin drag: applies the last point, removes the box and releases the mouse capture.
pub(crate) unsafe fn finish_margin_drag(h: HWND, release: bool, pt: Option<POINT>) {
    if !marquee_active(h) { return; }
    if let Some(p) = pt { move_margin_drag(h, p); }
    if let Some(m) = MARQUEE.with_borrow_mut(|m| m.take()) {
        if m.hwnd == h { invalidate_marquee(h, norm_rect(m.start, m.cur)); }
    }
    if release && GetCapture() == h { ReleaseCapture(); }
}

/// The box of a mouse selection, as on a Mac: a neutral veil without the accent colour, with a thin edge. `inks`: the
/// veil, its edge and a line around it that keeps a light edge visible on a light picture, all ARGB.
pub(crate) unsafe fn select_box(g: *mut GpGraphics, r: RECT, [veil, edge, around]: [u32; 3]) {
    let rad = sc(4) as f32;
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
    crate::desk_icons::draw_rounded_rect(g, r, rad, veil, None);
    GdipSetPixelOffsetMode(g, PixelOffsetModeNone); // a line runs through the middle of its pixels: one sharp pixel
    let line = |out: i32, ink: u32| crate::desk_icons::draw_rounded_rect(g, rc(r.left - out, r.top - out, r.right - 1 + out, r.bottom - 1 + out), rad + out as f32, 0, Some((ink, 1.0)));
    line(1, around);
    line(0, edge);
    GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
}

/// `select_box` on the wallpaper, whatever its colours.
pub(crate) const ON_WALLPAPER: [u32; 3] = [0x3DE6_E6EB, 0xB3FF_FFFF, 0x3000_0000];

/// `select_box` where text of the colour `text` is written: grey on light, white on dark.
pub(crate) fn box_inks(text: u32) -> [u32; 3] {
    [crate::desk_icons::argb(24, text), crate::desk_icons::argb(88, text), 0]
}

/// Paints the drag box above the list, clipped to `clip`; the rows stay visible.
pub(crate) unsafe fn draw_marquee(dc: HDC, clip: RECT, mut mr: RECT) {
    if mr.right == mr.left && mr.bottom > mr.top { mr.right += 1; } else if mr.bottom == mr.top && mr.right > mr.left { mr.bottom += 1; }
    if mr.right <= mr.left || mr.bottom <= mr.top || mr.right <= clip.left || mr.left >= clip.right || mr.bottom <= clip.top || mr.top >= clip.bottom { return; }
    let saved = SaveDC(dc);
    IntersectClipRect(dc, clip.left, clip.top, clip.right, clip.bottom);
    let mut g: *mut GpGraphics = ptr::null_mut();
    if GdipCreateFromHDC(dc, &mut g) == 0 && !g.is_null() {
        select_box(g, mr, box_inks(pal().text));
        GdipDeleteGraphics(g);
    }
    RestoreDC(dc, saved);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinking_a_details_marquee_deselects_rows_outside_the_box() {
        let _spacing = compact::TESTING.lock().unwrap_or_else(|e| e.into_inner());
        unsafe {
            InitCommonControlsEx(&INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_LISTVIEW_CLASSES });
            let inst = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(ptr::null());
            let host = CreateWindowExW(0, w("STATIC").as_ptr(), ptr::null(), WS_POPUP, 0, 0, 360, 400, ptr::null_mut(), ptr::null_mut(), inst, ptr::null());
            assert!(!host.is_null());
            struct Window(HWND);
            impl Drop for Window { fn drop(&mut self) { unsafe { DestroyWindow(self.0); } } }
            let _host = Window(host);
            let list = CreateWindowExW(0, w("SysListView32").as_ptr(), ptr::null(), WS_CHILD | LVS_REPORT | LVS_OWNERDATA, 0, 0, 340, 380, host, ptr::null_mut(), inst, ptr::null());
            assert!(!list.is_null());
            col(list, 0, "Name", 250);
            put(list, LVM_SETITEMCOUNT, 8, 0);
            ST.with_borrow_mut(|s| {
                s.main_list = list;
                s.rows = (0..8).map(|i| row(i.to_string(), None)).collect();
            });
            let base = LVITEMW { state: LVIS_SELECTED, stateMask: LVIS_SELECTED, ..std::mem::zeroed() };
            put(list, LVM_SETITEMSTATE, 7, &base as *const _ as isize);
            let mut top: RECT = std::mem::zeroed();
            assert_ne!(put(list, LVM_GETITEMRECT, 0, &mut top as *mut _ as isize), 0);
            let start = POINT { x: 0, y: top.top + 1 };
            let mut applied = vec![false; 8];
            applied[7] = true;
            MARQUEE.with_borrow_mut(|m| *m = Some(Marquee { hwnd: list, start, cur: start, base: vec![7], applied }));
            let selected = || (0..8).filter(|&i| put(list, LVM_GETITEMSTATE, i, LVIS_SELECTED as isize) != 0).collect::<Vec<_>>();
            move_margin_drag(list, POINT { x: 200, y: top.top + sc(DETAILS_ROW_H) * 3 + sc(CARD_TOP) + 3 });
            assert_eq!(selected(), [0, 1, 2, 3, 7]);
            move_margin_drag(list, POINT { x: 200, y: top.top + sc(CARD_TOP) + 3 });
            assert_eq!(selected(), [0, 7]);
            move_margin_drag(list, POINT { x: 0, y: top.top + sc(DETAILS_ROW_H) });
            assert_eq!(selected(), [7]);
            MARQUEE.with_borrow_mut(|m| *m = None);
        }
    }

    /// SELECT_SHOT=out.bmp also saves the box on a blue, a white and a black ground, and on a light and a dark folder.
    #[test]
    fn the_selection_box_has_no_colour_of_its_own() {
        unsafe {
            let (mut tok, inp) = (0usize, GdiplusStartupInput { GdiplusVersion: 1, ..std::mem::zeroed() });
            assert_eq!(GdiplusStartup(&mut tok, &inp, ptr::null_mut()), 0);
            let (w, h) = (260, 180);
            let grounds = [(0xFF1E_7FE6, ON_WALLPAPER), (0xFFFF_FFFF, ON_WALLPAPER), (0xFF00_0000, ON_WALLPAPER), (0xFFFF_FFFF, box_inks(0x001D_1D1D)), (0xFF1E_1E1E, box_inks(0x00FF_FFFF))];
            let mut px: Vec<u32> = (0..w * h * 5).map(|i| grounds[(i / (w * h)) as usize].0).collect();
            for (i, &(ground, inks)) in grounds.iter().enumerate() {
                let (mut img, mut g) = (ptr::null_mut(), ptr::null_mut());
                GdipCreateBitmapFromScan0(w, h, w * 4, 0x0026_200A, px[i * (w * h) as usize..].as_mut_ptr() as *const u8, &mut img);
                GdipGetImageGraphicsContext(img as *mut GpImage, &mut g);
                select_box(g, rc(20, 20, 240, 160), inks);
                GdipDeleteGraphics(g);
                GdipDisposeImage(img as *mut GpImage);
                let at = |x: i32, y: i32| px[(i as i32 * w * h + y * w + x) as usize];
                let (inside, edge) = (at(130, 90), at(130, 20));
                assert_eq!(at(5, 5), ground);
                assert_ne!(inside, ground, "{i}: the veil can be seen");
                assert!(edge != inside || i == 1 && at(130, 19) != ground, "{i}: so can its edge");
                if i > 0 { assert!([inside, edge].iter().all(|p| { let [b, g, r, _] = p.to_le_bytes(); b.abs_diff(r) < 4 && b.abs_diff(g) < 4 }), "{i}: {inside:x} {edge:x}"); }
            }
            let Some(out) = std::env::var_os("SELECT_SHOT") else { return };
            let mut file = Vec::from(*b"BM");
            for v in [54 + 4 * px.len() as u32, 0, 54, 40, w as u32, (-h * 5) as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { file.extend(v.to_le_bytes()); }
            px.iter().for_each(|p| file.extend(p.to_le_bytes()));
            std::fs::write(out, file).unwrap();
        }
    }
}
