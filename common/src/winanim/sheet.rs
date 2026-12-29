//! A click-through window with pixels of our own; each frame reaches the screen as a whole.
use super::*;

/// The screen's pixels in `r`. `layered`: also those of see-through windows, which makes the pointer blink once.
pub(super) fn grab(r: RECT, layered: bool) -> Option<Vec<u32>> {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let c = Canvas::new(w, h)?;
    unsafe {
        let screen = GetDC(null_mut());
        let done = BitBlt(c.dc, 0, 0, w, h, screen, r.left, r.top, SRCCOPY | if layered { CAPTUREBLT } else { 0 }) != 0;
        ReleaseDC(null_mut(), screen);
        GdiFlush();
        done.then(|| std::slice::from_raw_parts(c.bits, (w * h) as usize).to_vec())
    }
}

pub(super) struct Canvas {
    pub(super) dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    pub(super) bits: *mut u32,
}

impl Canvas {
    pub(super) fn new(w: i32, h: i32) -> Option<Canvas> {
        if w <= 0 || h <= 0 {
            return None;
        }
        unsafe {
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
            let mut bits = null_mut();
            let dc = CreateCompatibleDC(null_mut());
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bmp.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            Some(Canvas { dc, bmp, old: SelectObject(dc, bmp), bits: bits.cast() })
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

pub(super) struct Sheet {
    pub(super) h: HWND,
    pub(super) at: RECT,
    pub(super) canvas: Canvas,
    drawn: (usize, usize), // the rows with something in them
}

impl Sheet {
    /// `below`: a window it stays under (the dock), or null.
    pub(super) fn new(at: RECT, below: HWND) -> Option<Sheet> {
        Sheet::with(at, below, Canvas::new(at.right - at.left, at.bottom - at.top)?)
    }

    /// The same with pixels of another size.
    pub(super) fn with(at: RECT, below: HWND, canvas: Canvas) -> Option<Sheet> {
        let h = unsafe { layer(at, 0) };
        if h.is_null() {
            return None;
        }
        unsafe { SetWindowPos(h, if below.is_null() { HWND_TOPMOST } else { below }, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
        Some(Sheet { h, at, canvas, drawn: (0, 0) })
    }

    pub(super) fn draw(&mut self, picture: &Picture, b: &Bend, opacity: f32) -> bool {
        let (w, h) = ((self.at.right - self.at.left) as usize, (self.at.bottom - self.at.top) as usize);
        let (top, bottom) = b.ends();
        let row = |y: f32| (y - self.at.top as f32).clamp(0.0, h as f32) as usize;
        let now = (row(top.floor()), row(bottom.ceil()));
        let (first, end) = if self.drawn.0 == self.drawn.1 { now } else { (now.0.min(self.drawn.0), now.1.max(self.drawn.1)) };
        self.drawn = now;
        if first >= end {
            return true;
        }
        let px = unsafe { std::slice::from_raw_parts_mut(self.canvas.bits, w * h) };
        picture.draw(b, opacity, (self.at.left, self.at.top), w, first, &mut px[first * w..end * w]);
        self.send(RECT { left: 0, top: first as i32, right: w as i32, bottom: end as i32 }, 1.0)
    }

    fn send(&self, dirty: RECT, alpha: f32) -> bool {
        let (at, zero) = (POINT { x: self.at.left, y: self.at.top }, POINT { x: 0, y: 0 });
        let size = SIZE { cx: self.at.right - self.at.left, cy: self.at.bottom - self.at.top };
        let how = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: (alpha.clamp(0.0, 1.0) * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8 };
        let mut info: UPDATELAYEREDWINDOWINFO = unsafe { std::mem::zeroed() };
        info.cbSize = size_of::<UPDATELAYEREDWINDOWINFO>() as u32;
        (info.pptDst, info.psize, info.hdcSrc, info.pptSrc) = (&at, &size, self.canvas.dc, &zero);
        (info.pblend, info.dwFlags, info.prcDirty) = (&how, ULW_ALPHA, &dirty);
        unsafe { UpdateLayeredWindowIndirect(self.h, &info) != 0 }
    }

    #[cfg(test)]
    pub(super) fn window(&self) -> HWND {
        self.h
    }

    pub(super) fn appear(&self) {
        unsafe { ShowWindow(self.h, SW_SHOWNOACTIVATE) };
        flush(2);
    }

    /// Lets the window under it be painted and then see it through.
    pub(super) fn leave(self) {
        rest(40);
        frames(70.0, || true, |t| fade(self.h, 1.0 - t));
    }
}

impl Drop for Sheet {
    fn drop(&mut self) {
        unsafe {
            ShowWindow(self.h, SW_HIDE);
            DestroyWindow(self.h);
        }
    }
}

/// Another opacity for a window that `UpdateLayeredWindow` filled.
pub(super) fn fade(h: HWND, alpha: f32) -> bool {
    let how = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: (alpha.clamp(0.0, 1.0) * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8 };
    unsafe { UpdateLayeredWindow(h, null_mut(), null(), null(), null_mut(), null(), 0, &how, ULW_ALPHA) != 0 }
}

/// A still picture of a part of the screen over that part, gone when dropped: nobody sees what happens behind it.
pub(super) struct Still(pub(super) Sheet);

impl Still {
    pub(super) fn new(r: RECT) -> Option<Still> {
        let px = grab(r, false)?;
        let s = Sheet::new(r, null_mut())?;
        for (i, p) in px.iter().enumerate() {
            unsafe { *s.canvas.bits.add(i) = p | 0xFF00_0000 };
        }
        s.send(RECT { left: 0, top: 0, right: r.right - r.left, bottom: r.bottom - r.top }, 1.0);
        s.appear();
        Some(Still(s))
    }

    pub(super) fn window(&self) -> HWND {
        self.0.h
    }

    pub(super) fn fade(&self, alpha: f32) {
        fade(self.0.h, alpha);
    }
}
