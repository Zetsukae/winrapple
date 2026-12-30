//! A see-through picture that GDI+ draws the shapes on and DirectWrite the text.
#![allow(unsafe_op_in_unsafe_fn)]
use crate::{fences::Scratch, ui};
use std::ptr::null_mut;
use windows_sys::Win32::{Foundation::RECT, Graphics::{Gdi::*, GdiPlus::*}};

/// Room around the card for its shadow, in units of 1/96 inch.
pub(crate) const MARGIN: i32 = 13;

pub(crate) struct Canvas {
    pub(crate) s: Scratch,
    img: *mut GpBitmap,
    g: *mut GpGraphics,
    k: f32,
}

impl Canvas {
    /// For a card of `w` by `h`, at the scale in force.
    pub(crate) unsafe fn new((w, h): (i32, i32)) -> Option<Canvas> {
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

    unsafe fn path(&self, [x, y, w, h]: [f32; 4], r: f32, fill: impl FnOnce(*mut GpPath)) {
        let (x, y, w, h, d) = (self.at(x), self.at(y), w * self.k, h * self.k, 2.0 * r * self.k);
        let mut path = null_mut();
        GdipCreatePath(FillModeAlternate, &mut path);
        if d > 0.0 {
            GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
            GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
            GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
            GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
            GdipClosePathFigure(path);
        } else {
            GdipAddPathRectangle(path, x, y, w, h);
        }
        fill(path);
        GdipDeletePath(path);
    }

    pub(crate) unsafe fn round(&self, x: f32, y: f32, w: f32, h: f32, r: f32, argb: u32) {
        self.brush(argb, |b| unsafe { self.path([x, y, w, h], r, |path| { GdipFillPath(self.g, b, path); }) });
    }

    pub(crate) unsafe fn dot(&self, x: f32, y: f32, r: f32, argb: u32) {
        self.brush(argb, |b| unsafe { GdipFillEllipse(self.g, b, self.at(x - r), self.at(y - r), 2.0 * r * self.k, 2.0 * r * self.k); });
    }

    pub(crate) unsafe fn line(&self, a: (f32, f32), b: (f32, f32), wide: f32, argb: u32) {
        self.pen(argb, wide, |p| unsafe { GdipDrawLine(self.g, p, self.at(a.0), self.at(a.1), self.at(b.0), self.at(b.1)); });
    }

    /// `part` (0..1) of a ring, clockwise from the top.
    pub(crate) unsafe fn ring(&self, (x, y): (f32, f32), r: f32, wide: f32, part: f32, argb: u32) {
        let (x, y, d) = (self.at(x - r), self.at(y - r), 2.0 * r * self.k);
        self.pen(argb, wide, |p| unsafe {
            if part >= 1.0 { GdipDrawEllipse(self.g, p, x, y, d, d); } else { GdipDrawArc(self.g, p, x, y, d, d, -90.0, 360.0 * part.max(0.001)); }
        });
    }

    /// A filled shape with soft corners.
    pub(crate) unsafe fn shape(&self, at: &[(f32, f32)], argb: u32) {
        let at: Vec<PointF> = at.iter().map(|p| PointF { X: self.at(p.0), Y: self.at(p.1) }).collect();
        self.brush(argb, |b| unsafe { GdipFillPolygon(self.g, b, at.as_ptr(), at.len() as i32, FillModeWinding); });
        self.pen(argb, 2.0, |p| unsafe {
            GdipSetPenLineJoin(p, LineJoinRound);
            GdipDrawPolygon(self.g, p, at.as_ptr(), at.len() as i32);
        });
    }

    /// The ground of a card at the corner, over its soft shadow.
    pub(crate) unsafe fn card(&self, w: f32, h: f32, r: f32, argb: u32) {
        for i in 1..=9 {
            let i = i as f32;
            self.round(-i, 3.0 - i, w + 2.0 * i, h + 2.0 * i, r + i, 0x0600_0000);
        }
        self.round(0.0, 0.0, w, h, r, argb);
    }

    /// A picture (width, height, premultiplied pixels) in the box (x, y, width, height) with round corners.
    pub(crate) unsafe fn picture(&self, (pw, ph, px): (i32, i32, &[u32]), [x, y, w, h]: [f32; 4], r: f32) {
        assert!(px.len() >= (pw * ph) as usize);
        let (mut img, mut tex) = (null_mut(), null_mut());
        GdipCreateBitmapFromScan0(pw, ph, pw * 4, 0x000E_200B, px.as_ptr() as *const u8, &mut img);
        GdipSetInterpolationMode(self.g, InterpolationModeHighQualityBicubic);
        GdipCreateTexture(img as *mut GpImage, WrapModeTileFlipXY, &mut tex); // flipped, so no edge fades into nothing
        if !tex.is_null() {
            GdipTranslateTextureTransform(tex, self.at(x), self.at(y), MatrixOrderPrepend);
            GdipScaleTextureTransform(tex, w * self.k / pw as f32, h * self.k / ph as f32, MatrixOrderPrepend);
            self.path([x, y, w, h], r, |path| unsafe { GdipFillPath(self.g, tex as *mut GpBrush, path); });
            GdipDeleteBrush(tex as *mut GpBrush);
        }
        GdipDisposeImage(img as *mut GpImage);
    }

    /// A bitmap of `px` by `px` pixels, not scaled, at the corner.
    pub(crate) unsafe fn stamp(&self, picture: *mut GpBitmap, px: i32) {
        let at = self.at(0.0).round() as i32;
        GdipDrawImageRectI(self.g, picture as *mut GpImage, at, at, px, px);
    }

    /// One line in the middle of the box (x, y, width, height); `font`: its height and weight.
    pub(crate) unsafe fn text(&self, s: &str, at: [f32; 4], font: (i32, i32), argb: u32, align: u32) {
        let face = winrust_common::style::custom_ui_font().unwrap_or_else(|| ui::ui_face().to_string());
        self.line_of(s, at, (font.0, font.1, &face), argb, align | DT_END_ELLIPSIS);
    }

    /// Several lines from the top of the box; a line that does not fit is left out.
    pub(crate) unsafe fn lines(&self, s: &str, [x, y, w, h]: [f32; 4], high: i32, argb: u32, flags: u32) {
        GdipFlush(self.g, FlushIntentionSync);
        let mut r = RECT { left: self.at(x).round() as i32, top: self.at(y).round() as i32, right: self.at(x + w).round() as i32, bottom: self.at(y + h).round() as i32 };
        let face = winrust_common::style::custom_ui_font().unwrap_or_else(|| ui::ui_face().to_string());
        let font = ui::font(high, 400, &face) as HGDIOBJ;
        let old = SelectObject(self.s.dc, font);
        let _alpha = winrust_common::dwrite::premultiplied_scope(true);
        let line = winrust_common::dwrite::measure_text(self.s.dc, "X", 0, DT_NOPREFIX).1.max(1);
        r.bottom = r.top + (r.bottom - r.top) / line * line;
        winrust_common::dwrite::draw_text(self.s.dc, s, r, (argb & 255) << 16 | argb & 0xFF00 | argb >> 16 & 255, flags | DT_NOPREFIX);
        SelectObject(self.s.dc, old);
        DeleteObject(font);
    }

    /// A line of a text file.
    pub(crate) unsafe fn mono(&self, s: &str, at: [f32; 4], height: i32, argb: u32) {
        self.line_of(s, at, (height, 400, "Consolas"), argb, DT_LEFT);
    }

    pub(super) unsafe fn line_of(&self, s: &str, [x, y, w, h]: [f32; 4], (high, weight, face): (i32, i32, &str), argb: u32, align: u32) {
        GdipFlush(self.g, FlushIntentionSync);
        let r = RECT { left: self.at(x).round() as i32, top: self.at(y).round() as i32, right: self.at(x + w).round() as i32, bottom: self.at(y + h).round() as i32 };
        let font = ui::font(high, weight, face) as HGDIOBJ;
        let old = SelectObject(self.s.dc, font);
        let colour = (argb & 255) << 16 | argb & 0xFF00 | argb >> 16 & 255;
        let _alpha = winrust_common::dwrite::premultiplied_scope(true);
        let flags = align | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX;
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
