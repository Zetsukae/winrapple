//! topbar: the virtual desktops above the windows in the Win+Tab grid, as in Mission Control: their names, a + for a new
//! one, a click goes there. Without Explorer the desktops are ours (spaces.rs), and a card dropped on one moves there. With
//! it they are Windows', which switches through its own shortcuts and moves windows only in its own Task View.
use super::*;

const ROW: i32 = 30;
const GAP: i32 = 6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Hit { Desk(usize), Close(usize), New }

#[derive(Default)]
struct Row {
    names: Vec<String>, // empty: no row
    cur: usize,
    rects: Vec<RECT>, // the desktops, then the +
    hot: Option<Hit>,
    ours: bool,
}

/// A card held by the pointer, and its preview once it moves.
struct Drag { w: HWND, card: RECT, down: (i32, i32), lifted: Option<Option<thumbs::Thumbnail>> }

thread_local! {
    static DESKS: RefCell<Row> = const { RefCell::new(Row { names: Vec::new(), cur: 0, rects: Vec::new(), hot: None, ours: false }) };
    static DRAG: RefCell<Option<Drag>> = const { RefCell::new(None) };
}

/// The grid is about to open for Win+Tab: ask for the desktops.
pub(super) unsafe fn load() {
    if spaces::ours() {
        let (cur, n) = spaces::at();
        DESKS.set(Row { names: (0..n).map(run::default_desktop_name).collect(), cur, ours: true, ..Row::default() });
    } else if !find_other("Shell_TrayWnd").is_null() {
        let (cur, names) = popups::desktop_list();
        DESKS.set(Row { names, cur, ..Row::default() });
    }
}

pub(super) fn clear() { DESKS.take(); }

/// The desktops changed under the open grid.
unsafe fn again(sw: HWND) {
    load();
    sw_layout(sw);
    InvalidateRect(sw, null(), 0);
}

pub(super) fn shown() -> bool { DESKS.with_borrow(|d| !d.names.is_empty()) }

/// How much higher the grid gets.
pub(super) fn height() -> i32 { if shown() { sc(ROW) + sc(thumbs::GAP) } else { 0 } }

unsafe fn with_font<T>(dc: HDC, op: impl FnOnce() -> T) -> T {
    let f = CreateFontW(-sc(13), 0, 0, 0, 500, 0, 0, 0, 1, 0, 0, 5, 0, wide(ui_face()).as_ptr());
    let old = SelectObject(dc, f);
    let out = op();
    SelectObject(dc, old);
    DeleteObject(f);
    out
}

/// The desktops side by side and the + after them, from (0,0), and their whole width. Too many: they share the room.
fn row(widths: &[i32], h: i32, gap: i32, room: i32) -> (Vec<RECT>, i32) {
    let n = widths.len() as i32;
    let most = if widths.iter().sum::<i32>() + n * gap + h > room { ((room - h) / n.max(1) - gap).max(1) } else { i32::MAX };
    let mut x = 0;
    let rects = widths.iter().map(|w| *w.min(&most)).chain([h]).map(|w| {
        let r = RECT { left: x, top: 0, right: x + w, bottom: h };
        x += w + gap;
        r
    }).collect();
    (rects, x - gap)
}

/// Lays the row out in at most `room`; the width it takes.
pub(super) unsafe fn lay(sw: HWND, room: i32) -> i32 {
    if !shown() { return 0; }
    DESKS.with_borrow_mut(|d| {
        let dc = GetDC(sw);
        let widths: Vec<i32> = with_font(dc, || d.names.iter()
            .map(|s| winrust_common::dwrite::measure_text(dc, s, sc(220), DT_SINGLELINE | DT_NOPREFIX).0 + sc(2 * ROW)).collect());
        ReleaseDC(sw, dc);
        let (rects, w) = row(&widths, sc(ROW), sc(GAP), room);
        d.rects = rects;
        w
    })
}

/// Moves the row where it belongs in the grid.
pub(super) fn put(x: i32, y: i32) {
    DESKS.with_borrow_mut(|d| for r in &mut d.rects { *r = RECT { left: r.left + x, top: r.top + y, right: r.right + x, bottom: r.bottom + y }; });
}

/// The × of desktop `i`: never the last one, and Windows' shortcut closes only the current one.
fn close_box(d: &Row, i: usize) -> Option<RECT> {
    let r = d.rects.get(i).filter(|_| i < d.names.len() && d.names.len() > 1 && (d.ours || i == d.cur))?;
    Some(RECT { left: r.right - sc(ROW) + sc(4), top: r.top + sc(4), right: r.right - sc(4), bottom: r.bottom - sc(4) })
}

fn hit(d: &Row, x: i32, y: i32) -> Option<Hit> {
    let i = thumbs::card_at(&d.rects, x, y)?;
    if i == d.names.len() { return Some(Hit::New); }
    Some(if close_box(d, i).is_some_and(|r| thumbs::card_at(&[r], x, y).is_some()) { Hit::Close(i) } else { Hit::Desk(i) })
}

/// The pointer is at (x, y); None: it left.
pub(super) unsafe fn moved(sw: HWND, at: Option<(i32, i32)>) {
    let changed = DESKS.with_borrow_mut(|d| {
        let now = at.and_then(|(x, y)| hit(d, x, y));
        std::mem::replace(&mut d.hot, now) != now
    });
    if changed {
        let mut r: RECT = zeroed();
        GetClientRect(sw, &mut r);
        r.bottom = sc(thumbs::GAP) + sc(4) + sc(ROW);
        InvalidateRect(sw, &r, 0);
    }
}

/// The button went down on card `k`: it may become a drag to another desktop.
pub(super) fn press(k: usize, x: i32, y: i32) {
    if DESKS.with_borrow(|d| d.ours) {
        let card = SW_CARDS.with_borrow(|(r, _)| r[k]);
        DRAG.set(SW.with_borrow(|(v, _)| v.get(k).copied()).map(|w| Drag { w, card, down: (x, y), lifted: None }));
    }
}

/// The pointer moved with a card in hand; false when there is none.
pub(super) unsafe fn drag(sw: HWND, x: i32, y: i32, held: bool) -> bool {
    if !held { let_go(sw); }
    let on = DRAG.with_borrow_mut(|d| {
        let Some(d) = d else { return false };
        if d.lifted.is_none() {
            if nudged(d.down, (x, y), sc(6)) { return true; }
            d.lifted = Some(thumbs::lift(sw, d.w, &d.card));
        }
        if let Some(Some(t)) = &d.lifted { thumbs::carry(t, x, y); }
        true
    });
    if on && DRAG.with_borrow(|d| d.as_ref().is_some_and(|d| d.lifted.is_some())) {
        if GetCapture() != sw { SetCapture(sw); }
        moved(sw, Some((x, y)));
    }
    on
}

/// The drag is over, whatever came of it.
pub(super) unsafe fn let_go(sw: HWND) {
    if let Some(d) = DRAG.take() {
        if let Some(Some(t)) = d.lifted { thumbs::put_down(t); }
        moved(sw, None);
    }
}

/// The button came up: a dragged card goes to the desktop under it. False when nothing was dragged: a click.
pub(super) unsafe fn drop(sw: HWND, x: i32, y: i32) -> bool {
    let dragged = DRAG.with_borrow(|d| d.as_ref().filter(|d| d.lifted.is_some()).map(|d| d.w));
    let_go(sw);
    let Some(w) = dragged else { return false };
    ReleaseCapture();
    match DESKS.with_borrow(|d| hit(d, x, y)) {
        Some(Hit::Desk(i) | Hit::Close(i)) => spaces::send(w, i), // its card goes when the window does
        Some(Hit::New) => { spaces::send(w, spaces::add()); again(sw); }
        None => {}
    }
    true
}

/// A click beside the cards: on the row it closes the grid and goes to that desktop.
pub(super) unsafe fn click(x: i32, y: i32) {
    let (Some(hit), cur, ours) = DESKS.with_borrow(|d| (hit(d, x, y), d.cur, d.ours)) else { return };
    if let Hit::Close(i) = hit && ours && i != cur {
        spaces::close(i);
        return again(SWWND.get());
    }
    SWITCHING.store(false, Relaxed);
    alt_done(true); // first: the focus goes back, or it would pull us to the old desktop again
    match hit {
        Hit::Desk(i) => run::step_desktops(i as isize - cur as isize),
        Hit::New if ours => spaces::go(spaces::add()),
        Hit::Close(i) if ours => spaces::close(i),
        Hit::New => keys(&[VK_CONTROL, VK_LWIN, b'D' as u16]),
        Hit::Close(_) => keys(&[VK_CONTROL, VK_LWIN, VK_F4]),
    }
}

/// Drawn into the grid's picture; `solid` keeps a place from being see-through.
pub(crate) unsafe fn paint(mem: HDC, bounds: RECT, clip: RECT, solid: impl Fn(RECT, i32)) {
    DESKS.with_borrow(|d| if !d.names.is_empty() {
        with_font(mem, || {
            let carried = DRAG.with_borrow(|d| d.as_ref().is_some_and(|d| d.lifted.is_some()));
            for (i, &r) in d.rects.iter().enumerate() {
                let hot = match d.hot { Some(Hit::Desk(k) | Hit::Close(k)) => k == i, Some(Hit::New) => i == d.names.len(), None => false };
                let target = carried && hot && i != d.cur; // the card in hand would go here
                if i == d.cur || hot {
                    fill(mem, r, if target { pal().accent } else if i == d.cur { mix(pal().hover, pal().text, 0.10) } else { pal().hover }, sc(ROW) / 2);
                    solid(r, sc(ROW) / 2);
                }
                let Some(name) = d.names.get(i) else { thumbs::icon_glyph(mem, "\u{E710}", r, clip, if target { on_accent() } else { pal().text }); continue };
                let close = close_box(d, i).filter(|_| hot && !carried);
                let inner = RECT { left: r.left + sc(10), right: r.right - sc(10), ..r };
                let ink = if target { on_accent() } else if i == d.cur || hot { pal().text } else { mix(pal().bg, pal().text, 0.72) };
                // the × takes the room at the right, and the same at the left keeps the name in the middle
                let side = if close.is_some() { sc(ROW) - sc(10) } else { 0 };
                thumbs::text_clipped(mem, name, RECT { left: inner.left + side, right: inner.right - side, ..inner }, clip, ink, DT_CENTER);
                if let Some(x) = close {
                    if d.hot == Some(Hit::Close(i)) {
                        fill(mem, x, mix(pal().hover, pal().text, 0.24), (x.bottom - x.top) / 2);
                    }
                    thumbs::icon_glyph(mem, thumbs::CLOSE_GLYPH, x, clip, pal().text);
                }
            }
            if SW_CARDS.with_borrow(|(r, _)| r.is_empty()) {
                let says = t!("На этом рабочем столе нет окон", "No windows on this desktop", ar: "لا توجد نوافذ على سطح المكتب هذا", ja: "このデスクトップにウィンドウはありません", pt: "Nenhuma janela nesta área de trabalho", zh: "此桌面上没有窗口", cs: "Na této ploše nejsou žádná okna", es: "No hay ventanas en este escritorio", de: "Keine Fenster auf diesem Desktop", fr: "Aucune fenêtre sur ce bureau", tr: "Bu masaüstünde pencere yok", tw: "此桌面上沒有視窗", ko: "이 데스크톱에 창이 없습니다", uk: "На цьому робочому столі немає вікон", pl: "Brak okien na tym pulpicie");
                thumbs::text_clipped(mem, says, RECT { top: height(), ..bounds }, clip, mix(pal().bg, pal().text, 0.6), DT_CENTER);
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desktops_stand_in_a_row_with_the_plus_after_them() {
        let (r, w) = row(&[100, 80], 30, 6, 500);
        assert_eq!(r.iter().map(|r| (r.left, r.right)).collect::<Vec<_>>(), [(0, 100), (106, 186), (192, 222)]);
        assert_eq!(w, 222);
        let (r, w) = row(&[200; 9], 30, 6, 600); // too many for the screen
        assert!(w <= 600 && r.len() == 10 && r[8].right - r[8].left > 40, "{w}");
    }

    #[test]
    fn the_last_desktop_cannot_be_closed_and_of_windows_own_only_the_current() {
        let two = |cur| Row { ours: false, names: vec!["a".into(), "b".into()], cur, rects: row(&[100, 100], sc(ROW), 6, 900).0, hot: None };
        let (x, y) = (100 - sc(ROW) / 2, sc(ROW) / 2);
        assert_eq!(hit(&two(0), x, y), Some(Hit::Close(0)));
        assert_eq!(hit(&Row { ours: true, ..two(1) }, x, y), Some(Hit::Close(0)));
        assert_eq!(hit(&two(1), x, y), Some(Hit::Desk(0)));
        assert_eq!(hit(&two(0), 20, y), Some(Hit::Desk(0)));
        assert_eq!(hit(&two(0), 212 + sc(ROW) / 2, y), Some(Hit::New));
        assert_eq!(hit(&two(0), 103, y), None);
        let one = Row { ours: true, names: vec!["a".into()], cur: 0, rects: row(&[100], sc(ROW), 6, 900).0, hot: None };
        assert_eq!(hit(&one, x, y), Some(Hit::Desk(0)));
    }

    /// WINRUST_STYLE=mac WINRUST_APPEARANCE=light|dark GRID_SHOT=out.bmp GRID_ICONS=a.exe;b.exe GRID_HOT=n (9: the ×) GRID_DRAG=1
    #[test]
    #[ignore = "makes a picture for people, checks nothing"]
    fn grid_picture() {
        let Some(out) = std::env::var_os("GRID_SHOT") else { return };
        unsafe {
            let (mut tok, mut inp): (usize, GdiplusStartupInput) = (0, zeroed());
            inp.GdiplusVersion = 1;
            assert_eq!(GdiplusStartup(&mut tok, &inp, null_mut()), 0);
            winrust_common::style::load_private_fonts();
            fly::init(GetModuleHandleW(null()));
            let hi = GetModuleHandleW(null());
            let sw = CreateWindowExW(WS_EX_TOOLWINDOW, wide("STATIC").as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), hi, null());
            SWWND.set(sw);
            SW_MON.set(RECT { left: 0, top: 0, right: 1600, bottom: 1000 });
            let icons = std::env::var("GRID_ICONS").unwrap_or_default();
            let wins: Vec<HWND> = icons.split(';').filter(|p| !p.is_empty()).map(|path| {
                let title = std::path::Path::new(path).file_stem().unwrap().to_string_lossy().into_owned();
                let w = CreateWindowExW(0, wide("STATIC").as_ptr(), wide(&title).as_ptr(), WS_OVERLAPPEDWINDOW, 0, 0, 640, 400, null_mut(), null_mut(), hi, null());
                let ic = windows_sys::Win32::UI::Shell::ExtractIconW(hi, wide(path).as_ptr(), 0);
                SendMessageW(w, WM_SETICON, 1, ic as isize);
                w
            }).collect();
            DESKS.set(Row { names: vec!["Desktop 1".into(), "Work".into(), "Desktop 3".into()], cur: 1, ours: true, ..Row::default() });
            SW.set((wins.clone(), usize::from(wins.len() > 1)));
            sw_layout(sw);
            for (k, &w) in wins.iter().enumerate() {
                let r = SW_CARDS.with_borrow(|(r, _)| r[k]);
                let _ = thumbs::next_card(sw, w, &r, || true);
            }
            let hot = std::env::var("GRID_HOT").ok().and_then(|v| v.parse().ok());
            DESKS.with_borrow_mut(|d| d.hot = hot.map(|n| if n == 9 { Hit::Close(1) } else if n == d.names.len() { Hit::New } else { Hit::Desk(n) }));
            if std::env::var_os("GRID_DRAG").is_some() { DRAG.set(Some(Drag { w: wins[0], card: zeroed(), down: (0, 0), lifted: Some(None) })); }
            let mut c: RECT = zeroed();
            GetClientRect(sw, &mut c);
            fly::flat(out, c.right, c.bottom, |dc, rc| SW.with_borrow(|(v, i)| SW_CARDS.with_borrow(|(r, _)| thumbs::paint_picture(sw, dc, rc, v, r, *i))));
        }
    }
}
