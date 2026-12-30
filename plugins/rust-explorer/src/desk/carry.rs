//! What is under the pointer while desktop icons are dragged in the Apple look: the icon that was taken, at its own size and
//! a little see-through, and how many there are.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{DRAG_FROM, PREVIEW};
use crate::{ST, desk_arrow, desk_icons, desk_metrics, desk_thumbs, desk_widgets::canvas::{Canvas, MARGIN}, ui};
use windows_sys::Win32::Graphics::{Gdi::DT_CENTER, GdiPlus::GpBitmap};

pub struct Picture {
    /// a bitmap (premultiplied) that whoever has the picture deletes
    pub bmp: *mut std::ffi::c_void,
    pub side: i32,
    /// where in it the pointer is
    pub hand: (i32, i32),
}

/// For the drag that has just begun. None in the other looks.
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
        let x = wide + 6.0 - w;
        c.round(x, -8.0, w, 20.0, 10.0, 0xFFFF_3B30);
        c.text(&text, [x, -8.0, w, 20.0], (12, 600), 0xFFFF_FFFF, DT_CENTER);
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
    #[ignore = "makes a picture for people, checks nothing"]
    fn carry_picture() {
        unsafe {
            use windows_sys::Win32::Graphics::GdiPlus::{GdiplusStartup, GdiplusStartupInput};
            let (mut token, input) = (0usize, GdiplusStartupInput { GdiplusVersion: 1, ..std::mem::zeroed() });
            assert_eq!(GdiplusStartup(&mut token, &input, std::ptr::null_mut()), 0);
            let icon = desk_icons::ensure_cached(crate::desk_round::index("App.lnk", 2), 64);
            let mut rows = vec![];
            for n in [1, 3, 128] {
                let (side, px) = draw(icon, std::ptr::null_mut(), 64, n).unwrap();
                assert_eq!(px.len(), (side * side) as usize);
                rows.push(format!("{side} {}", px.iter().map(|p| format!("{p:08x}")).collect::<String>()));
            }
            std::fs::write(std::env::var_os("CARRY_OUT").unwrap(), rows.join("\n")).unwrap();
        }
    }
}
