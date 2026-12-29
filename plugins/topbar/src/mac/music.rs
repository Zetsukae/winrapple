//! The dock's music icon: there while something plays, unless `Opt::NoMusic` says never. Its controls (fly/music.rs) open on a click, and by
//! themselves when the pointer rests on it: then they take no focus, and go when the pointer has left both.

use super::*;
use windows_sys::Win32::Graphics::GdiPlus::{FillModeWinding, GdipCreatePen1, GdipDeletePen, GdipDrawPolygon, GdipFillPolygon, GdipSetPenLineJoin, GpPen, LineJoinRound, PointF, UnitPixel, GdipCreateTexture, GdipGetImageHeight, GdipGetImageWidth, GdipScaleTextureTransform, GdipTranslateTextureTransform, GpTexture, MatrixOrderAppend, WrapModeClamp};

pub(crate) const TIMER: usize = 62;
const REST_MS: u32 = 260; // the pointer rests on the icon: its controls open
const LOOK_MS: u32 = 100;
const AWAY: u32 = 4; // looks without the pointer until they close
const LINGER: u32 = 5; // seconds without music until the icon goes: players leave a gap between two tracks

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Playing {
    #[default]
    Nothing,
    Paused,
    On,
}

#[derive(Clone, Copy)]
struct Hover {
    dock: HWND,
    open: bool,
    away: u32,
}

thread_local! {
    static STATE: Cell<(Playing, u32)> = const { Cell::new((Playing::Nothing, 0)) }; // and for how many seconds nothing was there
    static HOVER: Cell<Option<Hover>> = const { Cell::new(None) };
}

/// What the icon shows after a second in which the players say `now`; `open`: its controls are on the screen.
fn next((was, gone): (Playing, u32), now: Playing, open: bool) -> (Playing, u32) {
    match now {
        Playing::On => (now, 0),
        _ if was == Playing::Nothing || (gone + 1 >= LINGER && !open) => (Playing::Nothing, 0),
        _ => (Playing::Paused, gone + 1),
    }
}

pub(crate) fn music_state() -> Playing {
    STATE.get().0
}

#[cfg(test)]
pub(crate) fn music_show(now: Playing) {
    STATE.set((now, 0));
}

/// Once a second: asks the players, and shows what they said last.
pub(crate) unsafe fn music_tick() {
    if opt(Opt::NoMusic) != 0 {
        STATE.set((Playing::Nothing, 0));
        if fly::is_open(fly::Kind::Music) { fly::close(); }
        return;
    }
    crate::island::listen();
    let now = crate::quick::MEDIA.lock().map_or(Playing::Nothing, |m| match m.as_ref() {
        Some(m) if m.playing => Playing::On,
        Some(_) => Playing::Paused,
        None => Playing::Nothing,
    });
    let was = STATE.get();
    let new = next(was, now, fly::is_open(fly::Kind::Music));
    STATE.set(new);
    if new.0 != was.0 {
        InvalidateRect(BAR.load(Relaxed) as HWND, null(), 0);
        second::invalidate();
    }
}

/// The icon's width (0 when nothing plays).
pub(crate) fn music_w() -> i32 {
    if music_state() == Playing::Nothing || opt(Opt::NoMusic) != 0 { 0 } else { (32.0 * side().1 * crate::SCALE.get()).round() as i32 }
}

/// The icon's left edge: it stands left of the bell, or of the clock without one.
pub(crate) fn music_x(l: &Layout) -> i32 {
    bell_x(l) - if bell_w() > 0 { group_gap() } else { 0 } - music_w()
}

pub(super) unsafe fn paint_icon(dc: HDC, cell: RECT, font: HFONT, ink: u32, lit: f32) {
    let open = fly::is_open(fly::Kind::Music);
    wash(dc, cell, if open { lit.max(0.1) } else { lit }, sc(8));
    SelectObject(dc, font);
    text(dc, "\u{EC4F}", cell, if music_state() == Playing::On { ink } else { mix(ink, pal().dim, 0.6) }, DT_CENTER);
}

/// The pointer came onto the icon of `dock` (`on`), or onto something else there.
pub(crate) unsafe fn music_point(dock: HWND, on: bool) {
    let bar = BAR.load(Relaxed) as HWND;
    match HOVER.get() {
        None if on && !fly::any_open() => {
            HOVER.set(Some(Hover { dock, open: false, away: 0 }));
            SetTimer(bar, TIMER, REST_MS, None);
        }
        Some(h) if !on && !h.open => forget(bar),
        _ => {}
    }
}

unsafe fn forget(bar: HWND) {
    HOVER.set(None);
    KillTimer(bar, TIMER);
}

/// The controls are open for the pointer alone: a click in them must not take the focus from the app in front.
pub(crate) fn music_hovering() -> bool {
    HOVER.get().is_some_and(|h| h.open)
}

/// A click on the icon. Controls that the pointer opened stay for it; any others open or close.
pub(crate) unsafe fn music_click() {
    let hovering = music_hovering() && fly::is_open(fly::Kind::Music);
    forget(BAR.load(Relaxed) as HWND);
    if hovering { fly::hold_music() } else { fly::toggle_music() }
}

pub(crate) unsafe fn music_timer(bar: HWND) {
    let Some(mut h) = HOVER.get() else { KillTimer(bar, TIMER); return };
    let mut p: POINT = zeroed();
    GetCursorPos(&mut p);
    let mut dock: RECT = zeroed();
    GetWindowRect(h.dock, &mut dock);
    if !h.open {
        let still = PtInRect(&dock, p) != 0 && if second::is_bar(h.dock) { second::hot_music(h.dock) } else { HOT.get() == MUSIC };
        if !still || fly::any_open() || music_w() == 0 || GetAsyncKeyState(VK_LBUTTON as i32) < 0 {
            return forget(bar);
        }
        thumbs::hide_preview();
        hide_tip(bar);
        fly::peek_music(h.dock);
        h.open = true;
        SetTimer(bar, TIMER, LOOK_MS, None);
    } else if !fly::is_open(fly::Kind::Music) {
        return forget(bar);
    }
    let mut panel: RECT = zeroed();
    if let Some(w) = fly::current_hwnd() { GetWindowRect(w, &mut panel); }
    h.away = if keeps(&panel, &dock, p) { 0 } else { h.away + 1 };
    if h.away >= AWAY {
        fly::close();
        return forget(bar);
    }
    HOVER.set(Some(h));
}

/// Whether the pointer `p` holds the `panel` open: on it, or in the column between it and the dock's far edge.
fn keeps(panel: &RECT, dock: &RECT, p: POINT) -> bool {
    p.x >= panel.left && p.x < panel.right && p.y >= panel.top.min(dock.top) && p.y < panel.bottom.max(dock.bottom)
}

/// The cover `img` filling `r` with round corners of `rad`.
pub(crate) unsafe fn draw_cover(dc: HDC, img: *mut GpImage, r: RECT, rad: f32) {
    let g = if img.is_null() { null_mut() } else { canvas(dc) };
    if g.is_null() { return; }
    let (x, y, w, h) = (r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32);
    let (mut iw, mut ih) = (0u32, 0u32);
    GdipGetImageWidth(img, &mut iw);
    GdipGetImageHeight(img, &mut ih);
    let mut brush: *mut GpTexture = null_mut();
    if iw > 0 && ih > 0 && GdipCreateTexture(img, WrapModeClamp, &mut brush) == 0 && !brush.is_null() {
        let k = (w / iw as f32).max(h / ih as f32);
        GdipScaleTextureTransform(brush, k, k, MatrixOrderAppend);
        GdipTranslateTextureTransform(brush, x - (iw as f32 * k - w) / 2.0, y - (ih as f32 * k - h) / 2.0, MatrixOrderAppend);
        let path = round_path(x, y, w, h, rad);
        GdipFillPath(g, brush as *mut GpBrush, path);
        GdipDeletePath(path);
        GdipDeleteBrush(brush as *mut GpBrush);
    }
    GdipDeleteGraphics(g);
}

/// The button `i` of a player in `r`, solid with soft corners: 0 back, 1 play or `playing`: pause, 2 on.
pub(crate) unsafe fn draw_transport(dc: HDC, r: RECT, i: u8, playing: bool, c: u32) {
    let (x, y, s) = ((r.left + r.right) as f32 / 2.0, (r.top + r.bottom) as f32 / 2.0, sc(100) as f32 / 100.0);
    if i == 1 && playing {
        for left in [-7.0, 2.0] {
            super::fill_round(dc, x + left * s, y - 8.0 * s, 5.0 * s, 16.0 * s, 1.6 * s, c, 1.0);
        }
        return;
    }
    let g = canvas(dc);
    if g.is_null() { return; }
    // from its flat side to its tip, a little inside: the round pen adds the rest
    let heads: &[(f32, f32, f32)] = match i { 0 => &[(-0.5, -9.5, 5.5), (10.5, 1.5, 5.5)], 1 => &[(-5.0, 7.5, 7.5)], _ => &[(-10.5, -1.5, 5.5), (0.5, 9.5, 5.5)] };
    let (mut brush, mut pen): (*mut GpSolidFill, *mut GpPen) = (null_mut(), null_mut());
    GdipCreateSolidFill(argb(c, 1.0), &mut brush);
    GdipCreatePen1(argb(c, 1.0), 2.0 * s, UnitPixel, &mut pen);
    GdipSetPenLineJoin(pen, LineJoinRound);
    for &(flat, tip, half) in heads {
        let at = [PointF { X: x + flat * s, Y: y - half * s }, PointF { X: x + tip * s, Y: y }, PointF { X: x + flat * s, Y: y + half * s }];
        GdipFillPolygon(g, brush as *mut GpBrush, at.as_ptr(), 3, FillModeWinding);
        GdipDrawPolygon(g, pen, at.as_ptr(), 3);
    }
    GdipDeletePen(pen);
    GdipDeleteBrush(brush as *mut GpBrush);
    GdipDeleteGraphics(g);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_outlives_the_gap_between_two_tracks() {
        use Playing::*;
        assert_eq!(next((Nothing, 0), Nothing, false), (Nothing, 0));
        assert_eq!(next((Nothing, 0), On, false), (On, 0));
        let mut s = (On, 0);
        for _ in 1..LINGER {
            s = next(s, Nothing, false);
            assert_eq!(s.0, Paused);
        }
        assert_eq!(next(s, On, false), (On, 0), "the next track came");
        assert_eq!(next(s, Nothing, true).0, Paused, "not under its open controls");
        assert_eq!(next(s, Nothing, false), (Nothing, 0));
        // paused is not playing: the icon goes as well, and a paused player does not bring it
        assert_eq!(next((On, 0), Paused, false), (Paused, 1));
        assert_eq!(next((Paused, LINGER), Paused, true).0, Paused);
        assert_eq!(next((Paused, LINGER), Paused, false), (Nothing, 0));
        assert_eq!(next((Nothing, 0), Paused, false), (Nothing, 0));
    }

    #[test]
    fn the_way_from_the_icon_to_the_controls_keeps_them() {
        let (panel, dock) = (RECT { left: 100, top: 50, right: 300, bottom: 150 }, RECT { left: 0, top: 160, right: 400, bottom: 200 });
        for (x, y) in [(150, 100), (150, 155), (150, 180), (100, 50)] {
            assert!(keeps(&panel, &dock, POINT { x, y }));
        }
        for (x, y) in [(90, 100), (150, 40), (350, 180), (150, 200)] {
            assert!(!keeps(&panel, &dock, POINT { x, y }));
        }
    }

    #[test]
    fn the_icon_has_its_own_room_left_of_the_bell() {
        if !mac_dock() { return; }
        crate::SCALE.set(1.0);
        for s in [Playing::Nothing, Playing::On] {
            music_show(s);
            let l = crate::layout(1600);
            assert_eq!(music_w() > 0, s == Playing::On);
            assert!(music_x(&l) + music_w() <= bell_x(&l) && l.power.1 <= music_x(&l) + if music_w() == 0 { group_gap() } else { 0 });
        }
        music_show(Playing::Nothing);
    }
}
