//! What is under the pointer while icons are dragged in the Apple look, on the desktop and in folder windows: the icon that
//! was taken, a little see-through, and how many there are.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{DRAG_FROM, PREVIEW};
use crate::{ST, desk_arrow, desk_icons, desk_metrics, desk_thumbs, desk_widgets::canvas::{Canvas, MARGIN}, ui};
use windows_sys::Win32::{Foundation::{HWND, RECT}, Graphics::{Gdi::DT_CENTER, GdiPlus::{GdipDisposeImage, GpBitmap, GpImage}}, UI::{Controls::{ILD_TRANSPARENT, ImageList_GetIcon, LVIR_ICON, LVM_GETITEMRECT}, WindowsAndMessaging::{DestroyIcon, SendMessageW}}};

pub struct Picture {
    /// a bitmap (premultiplied) that whoever has the picture deletes
    pub bmp: *mut std::ffi::c_void,
    pub side: i32,
    /// where in it the pointer is
    pub hand: (i32, i32),
}

/// For the drag that has just begun on the desktop. None in the other looks.
pub(crate) unsafe fn picture() -> Option<Picture> {
    if !winrust_common::style::apple() { return None; }
    let from = DRAG_FROM.get()?;
    let (row, icon, (x, y), link, px, count) = PREVIEW.with_borrow(|p| {
        let p = p.as_ref()?;
        let far = |(x, y): (i32, i32)| (x - from.0).pow(2) + (y + p.px / 2 - from.1).pow(2);
        let it = p.items.iter().min_by_key(|it| far(it.icon))?;
        Some((it.row, it.sys_idx, it.icon, it.link, desk_metrics::scaled(p.px, p.grid.area(it.cell).scale), p.items.len()))
    })?;
    let thumb = ST.with_borrow(|st| st.rows.get(row).and_then(|r| desk_thumbs::thumb_path(&st.dir, &r.name, r.dir, r.hdr))).map_or(std::ptr::null_mut(), |f| desk_thumbs::get(&f, px));
    let icon = if thumb.is_null() { desk_icons::ensure_cached(icon, px) } else { thumb };
    if icon.is_null() { return None; }
    let arrow = if link { desk_arrow::ensure(px) } else { std::ptr::null_mut() };
    let (side, pixels) = draw(icon, arrow, px, count)?;
    let edge = ui::sc(MARGIN);
    Some(Picture { bmp: desk_icons::pixels_to_hbitmap(&pixels, side), side, hand: (from.0 - x + px / 2 + edge, from.1 - y + edge) }).filter(|p| !p.bmp.is_null())
}

/// For a drag of `count` items that began at `at` on `row` of a folder window. None in the other looks.
pub(crate) unsafe fn of_row(list: HWND, row: i32, at: (i32, i32), count: usize) -> Option<Picture> {
    let (icon, link, thumb) = ST.with_borrow(|st| {
        let r = st.rows.get(usize::try_from(row).ok()?)?;
        let drives = crate::this_pc(&st.dir) && !ui::searching();
        let pictures = st.thumbs && !drives && !crate::viewmode::compact_icon() && !crate::icons_only::on();
        let from = if st.grouped_icons { st.ghiml } else { st.himl };
        Some((r.icon, !drives && desk_arrow::is_shortcut_name(&r.name), (pictures && r.thumb >= 0).then_some((from, r.thumb))))
    })?;
    of_item(list, row, at, count, (icon, link), thumb)
}

/// `icon`: in the system's list, and whether it gets the shortcut arrow; `thumb`: an image list and the picture in it to show instead.
pub(crate) unsafe fn of_item(list: HWND, row: i32, at: (i32, i32), count: usize, (icon, link): (i32, bool), thumb: Option<(isize, i32)>) -> Option<Picture> {
    if !winrust_common::style::apple() { return None; }
    let mut r = RECT { left: LVIR_ICON as i32, ..std::mem::zeroed() };
    if SendMessageW(list, LVM_GETITEMRECT, usize::try_from(row).ok()?, &mut r as *mut RECT as isize) == 0 { return None; }
    let (px, hand) = held(r, at, (ui::sc(40), ui::sc(96)));
    let thumb = thumb.and_then(|(from, i)| from_list(from, i, px));
    let shown = thumb.as_ref().map_or_else(|| desk_icons::ensure_cached(icon, px), |t| t.1);
    let arrow = if link { desk_arrow::ensure(px) } else { std::ptr::null_mut() };
    let drawn = if shown.is_null() { None } else { draw(shown, arrow, px, count) };
    if let Some((_, gp)) = thumb { GdipDisposeImage(gp as *mut GpImage); }
    let (side, pixels) = drawn?;
    let edge = ui::sc(MARGIN);
    Some(Picture { bmp: desk_icons::pixels_to_hbitmap(&pixels, side), side, hand: (hand.0 + edge, hand.1 + edge) }).filter(|p| !p.bmp.is_null())
}

/// The top right corner of what can be seen in a picture `w` wide: a wide photo has empty lines above it.
fn corner(pixels: &[u32], w: i32) -> (i32, i32) {
    pixels.iter().zip(0i32..).filter(|(p, _)| **p >> 24 > 64).fold((0, i32::MAX), |(right, top), (_, i)| (right.max(i % w + 1), top.min(i / w)))
}

/// How big the icon in `r` is under the pointer, and where in it the pointer `at` is: the same spot as in the list, or the
/// nearest edge when a name was taken.
fn held(r: RECT, at: (i32, i32), (least, most): (i32, i32)) -> (i32, (i32, i32)) {
    let (w, h) = ((r.right - r.left).max(1), (r.bottom - r.top).max(1));
    let px = w.min(h).clamp(least, most);
    (px, (((at.0 - r.left) * px / w).clamp(0, px), ((at.1 - r.top) * px / h).clamp(0, px)))
}

/// Picture `i` of an image list at `px`; one in the grouped view has blank lines above it.
unsafe fn from_list(from: isize, i: i32, px: i32) -> Option<(Box<[u32]>, *mut GpBitmap)> {
    let icon = ImageList_GetIcon(from as _, i, ILD_TRANSPARENT);
    if icon.is_null() { return None; }
    let got = desk_icons::hicon_pixels(icon);
    DestroyIcon(icon);
    let (w, h, mut pixels) = got?;
    if h > w { pixels.drain(..((h - w) * w) as usize); }
    desk_icons::scale_to_px(w, h.min(w), pixels, px)
}

/// The side of the picture and its pixels, premultiplied.
unsafe fn draw(icon: *mut GpBitmap, arrow: *mut GpBitmap, px: i32, count: usize) -> Option<(i32, Vec<u32>)> {
    let wide = px as f32 / ui::scale();
    let c = Canvas::new((wide.ceil() as i32, wide.ceil() as i32))?;
    c.stamp(icon, px);
    if !arrow.is_null() { c.stamp(arrow, px); }
    let mut pixels = c.s.pixels();
    for p in &mut pixels {
        *p = [0, 8, 16, 24].into_iter().fold(0, |all, at| all | (((*p >> at & 255) * 4 / 5) << at));
    }
    if count > 1 {
        let c = Canvas::new((wide.ceil() as i32, wide.ceil() as i32))?;
        let text = count.to_string();
        let w = 20.0 + 6.0 * (text.len() - 1) as f32;
        let (right, top) = corner(&pixels, c.s.w);
        let dip = |v: i32| v as f32 / ui::scale() - MARGIN as f32;
        let (x, y) = (dip(right) + 6.0 - w, dip(top) - 8.0);
        c.round(x, y, w, 20.0, 10.0, 0xFFFF_3B30);
        c.text(&text, [x, y, w, 20.0], (12, 600), 0xFFFF_FFFF, DT_CENTER);
        for (p, b) in pixels.iter_mut().zip(c.s.pixels()) {
            let left = 255 - (b >> 24);
            *p = [0, 8, 16, 24].into_iter().fold(b, |all, at| all + (((*p >> at & 255) * left / 255) << at));
        }
    }
    Some((c.s.w, pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_keeps_its_spot_and_a_name_holds_the_nearest_edge() {
        let r = |w, h| RECT { left: 100, top: 50, right: 100 + w, bottom: 50 + h };
        assert_eq!(held(r(64, 64), (116, 82), (32, 96)), (64, (16, 32)));
        assert_eq!(held(r(256, 256), (228, 178), (32, 96)), (96, (48, 48)), "a big picture is made smaller");
        assert_eq!(held(r(16, 16), (300, 58), (32, 96)), (32, (32, 16)), "taken by its name, right of the icon");
        assert_eq!(held(r(0, 0), (0, 0), (32, 96)), (32, (0, 0)));
    }

    #[test]
    fn the_count_goes_to_the_corner_of_what_is_seen() {
        let mut px = vec![0x1000_0000; 100];
        for i in [42, 43, 46, 52, 57] { px[i] = 0xFF00_0000; }
        assert_eq!(corner(&px, 10), (8, 4));
    }

    unsafe fn gdiplus() {
        use windows_sys::Win32::Graphics::GdiPlus::{GdiplusStartup, GdiplusStartupInput};
        let (mut token, input) = (0usize, GdiplusStartupInput { GdiplusVersion: 1, ..std::mem::zeroed() });
        assert_eq!(GdiplusStartup(&mut token, &input, std::ptr::null_mut()), 0);
    }

    /// An image list with one picture of `w` by `h` in it.
    unsafe fn images(bmp: windows_sys::Win32::Graphics::Gdi::HBITMAP, w: i32, h: i32) -> isize {
        use windows_sys::Win32::UI::Controls::ImageList_Add;
        let list = crate::listing::pictures::create_imagelist(w, h);
        assert_eq!(ImageList_Add(list as _, bmp, std::ptr::null_mut()), 0);
        list
    }

    #[test]
    fn a_picture_of_the_grouped_view_loses_the_blank_lines_above_it() {
        use windows_sys::Win32::{Graphics::Gdi::{BITMAPINFO, BITMAPINFOHEADER, CreateDIBSection, DeleteObject}, UI::Controls::ImageList_Destroy};
        unsafe {
            gdiplus();
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: 40, biHeight: -60, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(std::ptr::null_mut(), &bi, 0, &mut bits, std::ptr::null_mut(), 0);
            std::slice::from_raw_parts_mut(bits as *mut u32, 40 * 60)[40 * 20..].fill(0xFF20_80C0);
            let list = images(bmp, 40, 60);
            let (pixels, gp) = from_list(list, 0, 40).unwrap();
            GdipDisposeImage(gp as *mut GpImage);
            ImageList_Destroy(list as _);
            DeleteObject(bmp);
            assert!(pixels[40 * 2 + 2..40 * 38].iter().filter(|&&p| p == 0xFF20_80C0).count() > 1300, "the picture alone, filling its square");
        }
    }

    #[test]
    #[ignore = "makes a picture for people, checks nothing"]
    fn carry_picture() {
        unsafe {
            gdiplus();
            let icon = desk_icons::ensure_cached(crate::desk_round::index("App.lnk", 2), 64);
            let mut rows = vec![];
            for n in [1, 3, 128] {
                let (side, px) = draw(icon, std::ptr::null_mut(), 64, n).unwrap();
                assert_eq!(px.len(), (side * side) as usize);
                rows.push(format!("{side} {}", px.iter().map(|p| format!("{p:08x}")).collect::<String>()));
            }
            if let Some(dir) = std::env::var_os("CARRY_FILES") { folder_window(std::path::Path::new(&dir), &mut rows); }
            std::fs::write(std::env::var_os("CARRY_OUT").unwrap(), rows.join("\n")).unwrap();
        }
    }

    /// Drags that begin on real rows: a folder and a shortcut in the list, a photo in the grouped icon view.
    unsafe fn folder_window(dir: &std::path::Path, out: &mut Vec<String>) {
        use windows_sys::Win32::{Graphics::Gdi::{BITMAPINFO, BITMAPINFOHEADER, BITMAP, DIB_RGB_COLORS, GetDC, GetDIBits, GetObjectW}, UI::{Controls::*, WindowsAndMessaging::{CreateWindowExW, WS_POPUP}}};
        ui::finder::FINDER.set(true);
        let list = CreateWindowExW(0, crate::w("SysListView32").as_ptr(), std::ptr::null(), WS_POPUP | LVS_REPORT | LVS_SHAREIMAGELISTS, 0, 0, 600, 400, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null());
        SendMessageW(list, LVM_SETIMAGELIST, LVSIL_SMALL as usize, ui::small_icons());
        let col = LVCOLUMNW { mask: LVCF_WIDTH, cx: 300, ..std::mem::zeroed() };
        SendMessageW(list, LVM_INSERTCOLUMNW, 0, &col as *const _ as isize);
        let photo = dir.join("a sunset.jpg");
        let bmp = crate::sh::image(&photo, crate::thumb()).unwrap();
        let bmp = crate::sh::pad_group(bmp as _);
        let (w, h) = (crate::thumb(), crate::thumb() + ui::sc(crate::GROUP_HEAD_PAD));
        let row = |name: &str, dir, icon, thumb| crate::Row { display_date: None, name: name.into(), dir, size: 0, time: 0, icon, thumb, hdr: false, grp: -1 };
        ST.with_borrow_mut(|st| {
            st.dir = dir.to_path_buf();
            st.ghiml = images(bmp as _, w, h);
            st.rows = vec![row("Holiday pictures", true, ui::finder::plain_folder(), -2), row("App.lnk", false, 2, -2), row("a sunset.jpg", false, 2, 0)];
        });
        for i in 0..3 {
            let item = LVITEMW { mask: LVIF_IMAGE, iItem: i, iImage: 0, ..std::mem::zeroed() };
            assert_eq!(SendMessageW(list, LVM_INSERTITEMW, 0, &item as *const _ as isize) as i32, i);
        }
        let mut take = |row, count| {
            let p = of_row(list, row, (150, 10), count).unwrap();
            let mut bm: BITMAP = std::mem::zeroed();
            GetObjectW(p.bmp, size_of::<BITMAP>() as i32, &mut bm as *mut _ as _);
            assert_eq!((bm.bmWidth, bm.bmHeight.abs()), (p.side, p.side));
            assert!((0..p.side).contains(&p.hand.0) && (0..p.side).contains(&p.hand.1), "{:?} in {}", p.hand, p.side);
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: p.side, biHeight: -p.side, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
            let mut px = vec![0u32; (p.side * p.side) as usize];
            GetDIBits(GetDC(std::ptr::null_mut()), p.bmp, 0, p.side as u32, px.as_mut_ptr() as _, &mut bi, DIB_RGB_COLORS);
            out.push(format!("{} {}", p.side, px.iter().map(|p| format!("{p:08x}")).collect::<String>()));
        };
        take(0, 1);
        take(0, 3);
        take(1, 1);
        ST.with_borrow_mut(|st| { st.thumbs = true; st.grouped_icons = true; });
        SendMessageW(list, LVM_SETIMAGELIST, LVSIL_NORMAL as usize, ST.with_borrow(|st| st.ghiml));
        SendMessageW(list, LVM_SETVIEW, LV_VIEW_ICON as usize, 0);
        take(2, 1);
        take(2, 12);
    }
}
