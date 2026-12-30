//! A see-through picture that GDI+ draws the shapes on and DirectWrite the text.
#![allow(unsafe_op_in_unsafe_fn)]
use crate::{fences::Scratch, ui};
use std::ptr::null_mut;
use windows_sys::Win32::{Foundation::RECT, Graphics::{Gdi::*, GdiPlus::*}};

/// Room around the card for its shadow, in units of 1/96 inch.
pub(super) const MARGIN: i32 = 13;

pub(super) struct Canvas {
    pub(super) s: Scratch,
    img: *mut GpBitmap,
    g: *mut GpGraphics,
    k: f32,
}

impl Canvas {
    /// For a card of `w` by `h`, at the scale in force.
    pub(super) unsafe fn new((w, h): (i32, i32)) -> Option<Canvas> {
        let s = Scratch::new(ui::sc(w + 2 * MARGIN), ui::sc(h + 2 * MARGIN))?;
        let (mut img, mut g) = (null_mut(), null_mut());
        GdipCreateBitmapFromScan0(s.w, s.h, s.w * 4, 0x000E_200B, s.bits as *const u8, &mut img); // PixelFormat32bppPARGB
        GdipGetImageGraphicsContext(img as *mut GpImage, &mut g);
        if g.is_null() {
            GdipDisposeImage(img as *mut GpImage);
            return None;
        }
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
        Some(Canvas { s, img, g, k: ui::scale() })
    }

    fn at(&self, v: f32) -> f32 {
        (v + MARGIN as f32) * self.k
    }

    unsafe fn brush(&self, argb: u32, fill: impl FnOnce(*mut GpBrush)) {
        let mut b = null_mut();
        GdipCreateSolidFill(argb, &mut b);
        fill(b as *mut GpBrush);
        GdipDeleteBrush(b as *mut GpBrush);
    }

    unsafe fn pen(&self, argb: u32, wide: f32, draw: impl FnOnce(*mut GpPen)) {
        let mut p = null_mut();
        GdipCreatePen1(argb, wide * self.k, UnitPixel, &mut p);
        GdipSetPenLineCap197819(p, LineCapRound, LineCapRound, DashCapRound);
        draw(p);
        GdipDeletePen(p);
    }

    pub(super) unsafe fn round(&self, x: f32, y: f32, w: f32, h: f32, r: f32, argb: u32) {
        let (x, y, w, h, d) = (self.at(x), self.at(y), w * self.k, h * self.k, 2.0 * r * self.k);
        let mut path = null_mut();
        GdipCreatePath(FillModeAlternate, &mut path);
        GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
        GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
        GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
        GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
        GdipClosePathFigure(path);
        self.brush(argb, |b| unsafe { GdipFillPath(self.g, b, path); });
        GdipDeletePath(path);
    }

    pub(super) unsafe fn dot(&self, x: f32, y: f32, r: f32, argb: u32) {
        self.brush(argb, |b| unsafe { GdipFillEllipse(self.g, b, self.at(x - r), self.at(y - r), 2.0 * r * self.k, 2.0 * r * self.k); });
    }

    pub(super) unsafe fn line(&self, a: (f32, f32), b: (f32, f32), wide: f32, argb: u32) {
        self.pen(argb, wide, |p| unsafe { GdipDrawLine(self.g, p, self.at(a.0), self.at(a.1), self.at(b.0), self.at(b.1)); });
    }

    /// `part` (0..1) of a ring, clockwise from the top.
    pub(super) unsafe fn ring(&self, (x, y): (f32, f32), r: f32, wide: f32, part: f32, argb: u32) {
        let (x, y, d) = (self.at(x - r), self.at(y - r), 2.0 * r * self.k);
        self.pen(argb, wide, |p| unsafe {
            if part >= 1.0 { GdipDrawEllipse(self.g, p, x, y, d, d); } else { GdipDrawArc(self.g, p, x, y, d, d, -90.0, 360.0 * part.max(0.001)); }
        });
    }

    /// One line in the middle of the box (x, y, width, height); `font`: its height and weight.
    pub(super) unsafe fn text(&self, s: &str, [x, y, w, h]: [f32; 4], font: (i32, i32), argb: u32, align: u32) {
        GdipFlush(self.g, FlushIntentionSync);
        let r = RECT { left: self.at(x).round() as i32, top: self.at(y).round() as i32, right: self.at(x + w).round() as i32, bottom: self.at(y + h).round() as i32 };
        let face = winrust_common::style::custom_ui_font().unwrap_or_else(|| ui::ui_face().to_string());
        let font = ui::font(font.0, font.1, &face) as HGDIOBJ;
        let old = SelectObject(self.s.dc, font);
        let colour = (argb & 255) << 16 | argb & 0xFF00 | argb >> 16 & 255;
        let _alpha = winrust_common::dwrite::premultiplied_scope(true);
        let flags = align | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS;
        if !winrust_common::dwrite::draw_semibold(self.s.dc, s, r, colour, flags) {
            winrust_common::dwrite::draw_text(self.s.dc, s, r, colour, flags);
        }
        SelectObject(self.s.dc, old);
        DeleteObject(font);
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteGraphics(self.g);
            GdipDisposeImage(self.img as *mut GpImage);
        }
    }
}
