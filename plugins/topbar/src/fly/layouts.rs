//! Win+Z in the Apple look: how the window in front can share its screen. Each part of a layout can be clicked; while the
//! pointer is on one, the glass pane of a drag shows the place. Windows' own panel is shown in the other looks.

use super::*;

const PAD: i32 = SIDE_PAD;
const HEAD: i32 = 50;
const GAP: i32 = CARD_GAP;
const IN: i32 = 6; // from a tile's edge to its parts
const COLS: usize = 3;
const MOST: usize = 4;

/// The parts of each layout as left, top, right, bottom in twelfths of the screen. An upright screen turns them.
const LAYOUTS: [&[[i32; 4]]; 6] = [
    &[[0, 0, 6, 12], [6, 0, 12, 12]],
    &[[0, 0, 8, 12], [8, 0, 12, 12]],
    &[[0, 0, 4, 12], [4, 0, 12, 12]],
    &[[0, 0, 4, 12], [4, 0, 8, 12], [8, 0, 12, 12]],
    &[[0, 0, 6, 12], [6, 0, 12, 6], [6, 6, 12, 12]],
    &[[0, 0, 6, 6], [6, 0, 12, 6], [0, 6, 6, 12], [6, 6, 12, 12]],
];

#[derive(Clone, Copy)]
struct For {
    w: HWND,
    work: [i32; 4],
    monitor: [i32; 4],
}

thread_local! {
    static FOR: Cell<Option<For>> = const { Cell::new(None) };
    static SHOWN: Cell<Option<Act>> = const { Cell::new(None) }; // the part the pane is on
}

pub(super) unsafe fn on_open() {
    FOR.set(if PREVIEW.load(Relaxed) {
        let turned = std::env::var_os("PANEL_TURNED").is_some();
        let work = if turned { [0, 0, 1080, 1920] } else { [0, 0, 2560, 1440] };
        std::env::var_os("PANEL_NONE").is_none().then_some(For { w: null_mut(), work, monitor: work })
    } else {
        crate::snap::window_to_arrange().map(|(w, work, monitor)| For { w, work, monitor })
    });
    SHOWN.set(None);
}

pub(super) unsafe fn on_close() {
    SHOWN.set(None);
    crate::snapview::unpeek();
}

/// The screen the panel opens on: the window's.
pub(super) fn monitor() -> Option<[i32; 4]> { FOR.get().map(|f| f.monitor) }

fn upright() -> bool { FOR.get().is_some_and(|f| crate::winkeys::is_portrait(f.monitor)) }

fn part(layout: usize, i: usize, upright: bool) -> Option<[i32; 4]> {
    let [l, t, r, b] = *LAYOUTS.get(layout)?.get(i)?;
    Some(if upright { [t, l, b, r] } else { [l, t, r, b] })
}

/// `part` of the area `a`: neighbours share their edge to the pixel.
fn within(part: [i32; 4], a: [i32; 4]) -> [i32; 4] {
    let (w, h) = (a[2] - a[0], a[3] - a[1]);
    [a[0] + w * part[0] / 12, a[1] + h * part[1] / 12, a[0] + w * part[2] / 12, a[1] + h * part[3] / 12]
}

fn tile_size(upright: bool) -> (i32, i32) { if upright { (92, 140) } else { (140, 92) } }

fn size_for(upright: bool) -> (i32, i32) {
    let (w, h) = tile_size(upright);
    let (cols, rows) = (COLS as i32, LAYOUTS.len().div_ceil(COLS) as i32);
    (2 * PAD + cols * w + (cols - 1) * GAP, HEAD + rows * h + (rows - 1) * GAP + PAD)
}

pub(super) fn size() -> (i32, i32) { size_for(upright()) }

fn tile(i: usize, upright: bool) -> [i32; 4] {
    let (w, h) = tile_size(upright);
    let (x, y) = (PAD + (i % COLS) as i32 * (w + GAP), HEAD + (i / COLS) as i32 * (h + GAP));
    [x, y, x + w, y + h]
}

/// What can be clicked: every part of every layout.
fn parts(upright: bool) -> Vec<(RECT, Act)> {
    (0..LAYOUTS.len()).flat_map(|i| (0..MOST).filter_map(move |k| {
        let [l, t, rr, b] = tile(i, upright);
        let [l, t, rr, b] = within(part(i, k, upright)?, [l + IN, t + IN, rr - IN, b - IN]);
        Some((r(l, t, rr, b), Act::Layout((i * MOST + k) as u8)))
    })).collect()
}

pub(super) fn rects() -> Vec<(RECT, Act)> {
    if FOR.get().is_some() { parts(upright()) } else { vec![] }
}

/// Where the part `n` puts the window.
fn place(n: u8) -> Option<(HWND, [i32; 4])> {
    let f = FOR.get()?;
    let n = n as usize;
    Some((f.w, within(part(n / MOST, n % MOST, crate::winkeys::is_portrait(f.monitor))?, f.work)))
}

pub(super) unsafe fn choose(n: u8) {
    let to = place(n);
    close_now();
    if let Some((w, r)) = to {
        crate::snap::to_zone(w, r);
        crate::force_fg(w);
    }
}

/// The pane follows the pointer and the keys.
unsafe fn peek(over: Option<Act>) {
    let over = over.filter(|a| matches!(a, Act::Layout(_)));
    if PREVIEW.load(Relaxed) || SHOWN.replace(over) == over {
        return;
    }
    match over.and_then(|a| if let Act::Layout(n) = a { place(n) } else { None }) {
        Some((_, [left, top, right, bottom])) => crate::snapview::peek(FH.get(), RECT { left, top, right, bottom }),
        None => crate::snapview::unpeek(),
    }
}

pub(super) unsafe fn paint(dc: HDC, w: i32, [f_small, _, f_title, _]: [HFONT; 4]) {
    use crate::mac::{fill_round, wash};
    let (up, some, over) = (upright(), FOR.get().is_some(), OVER.get());
    draw::ground(dc, w, size().1, 20);
    SelectObject(dc, f_title);
    let title = t!("Расположение окна", "Window layout", ar: "تخطيط النافذة", ja: "ウィンドウの配置", pt: "Layout da janela", zh: "窗口布局", cs: "Rozložení okna", es: "Diseño de ventana", de: "Fensteranordnung", fr: "Disposition de la fenêtre", tr: "Pencere düzeni", tw: "視窗版面配置", ko: "창 레이아웃", uk: "Розташування вікна", pl: "Układ okna");
    text(dc, title, r(TITLE_X, 9, w - PAD, 41), pal().text, DT_LEFT);
    let title_w = crate::text_size(dc, f_title, title).0;
    let fill = |rc: RECT, c: u32, rad: i32| fill_round(dc, rc.left as f32, rc.top as f32, (rc.right - rc.left) as f32, (rc.bottom - rc.top) as f32, sc(rad) as f32, c, 1.0);
    for i in 0..LAYOUTS.len() {
        let [l, t, rr, b] = tile(i, up);
        wash(dc, r(l, t, rr, b), 0.08, sc(14));
    }
    let rest = if style().light() { rgb(196, 202, 212) } else { rgb(92, 95, 106) };
    for (rc, act) in parts(up) {
        let c = if !some { mix(rest, pal().bg, 0.6) } else if over == Some(act) { pal().accent } else { rest };
        fill(draw::inset(rc, sc(2)), c, 7);
    }
    if !some {
        SelectObject(dc, f_small);
        let says = t!("Нет окна, размер которого можно изменить", "No window here can be resized", ar: "لا توجد نافذة يمكن تغيير حجمها", ja: "サイズを変更できるウィンドウがありません", pt: "Nenhuma janela pode ser redimensionada", zh: "没有可调整大小的窗口", cs: "Žádné okno nelze zvětšit ani zmenšit", es: "Ninguna ventana se puede redimensionar", de: "Kein Fenster mit änderbarer Größe", fr: "Aucune fenêtre redimensionnable", tr: "Boyutu değiştirilebilen pencere yok", tw: "沒有可調整大小的視窗", ko: "크기를 조절할 수 있는 창이 없습니다", uk: "Немає вікна, розмір якого можна змінити", pl: "Brak okna o zmiennym rozmiarze");
        text(dc, says, RECT { left: sc(PAD + 14) + title_w, ..r(PAD, 9, w - PAD, 41) }, pal().dim, DT_RIGHT);
    }
    peek(over);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layout_fills_the_screen_without_gaps_or_overlaps() {
        for (i, layout) in LAYOUTS.iter().enumerate() {
            assert!(layout.len() <= MOST);
            for up in [false, true] {
                for area in [[0, 0, 2560, 1391], [2560, -256, 3640, 1601], [-7, 3, 1360, 760]] {
                    let all: Vec<_> = (0..layout.len()).map(|k| within(part(i, k, up).unwrap(), area)).collect();
                    let sum: i32 = all.iter().map(|r| (r[2] - r[0]) * (r[3] - r[1])).sum();
                    assert_eq!(sum, (area[2] - area[0]) * (area[3] - area[1]), "layout {i}");
                    for (k, a) in all.iter().enumerate() {
                        assert!(all[k + 1..].iter().all(|b| a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1]));
                    }
                }
            }
        }
    }

    #[test]
    fn an_upright_screen_stacks_the_halves() {
        assert_eq!(within(part(0, 0, true).unwrap(), [0, 0, 1080, 1920]), [0, 0, 1080, 960]);
        assert_eq!(within(part(0, 1, false).unwrap(), [0, 0, 2560, 1440]), [1280, 0, 2560, 1440]);
    }

    #[test]
    fn all_parts_lie_in_the_panel_and_each_is_its_own() {
        for up in [false, true] {
            let ((w, h), all) = (size_for(up), parts(up));
            assert_eq!(all.len(), LAYOUTS.iter().map(|l| l.len()).sum::<usize>());
            for (i, (a, act)) in all.iter().enumerate() {
                assert!(a.left >= sc(PAD) && a.top >= sc(HEAD) && a.right <= sc(w - PAD) && a.bottom <= sc(h - PAD));
                assert!(all[i + 1..].iter().all(|(_, b)| b != act));
            }
        }
    }
}
