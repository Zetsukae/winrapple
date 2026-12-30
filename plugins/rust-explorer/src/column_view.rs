//! The column view, as in Finder: the folders that lead to the open one stand beside each other, each with the way that was
//! taken marked, and the list itself is the last column. So names, menus, dragging and the keys are the list's own.
//! One click opens a folder, Right goes into the one chosen and Left goes back. It is a choice for the whole window, kept in
//! a marker file; a folder's own view comes back when it is switched off.
//! shortcut: the columns before the last only open things, no menu or drop on them; give them the list's when somebody asks.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use super::ui::{sc, text, fill};
use std::{cell::Cell, collections::HashMap, path::Path, time::SystemTime};
use windows_sys::Win32::{Graphics::Gdi::*, UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent}};

const COL: i32 = 200;
/// The list keeps at least this much.
const LIST: i32 = 280;
const WM_MOUSELEAVE: u32 = 0x02A3;

static ON: AtomicBool = AtomicBool::new(false);

struct Item { name: String, dir: bool, icon: i32 }
struct Col { dir: PathBuf, stamp: Option<SystemTime>, rows: Vec<Item>, scroll: i32 }
/// Folders that were read; None: as it was.
pub(crate) struct Answer { seq: u32, cols: Vec<Option<(Option<SystemTime>, Vec<Item>)>> }

thread_local! {
    static WND: Cell<isize> = const { Cell::new(0) };
    static COLS: RefCell<Vec<Col>> = const { RefCell::new(Vec::new()) };
    static ROOM: Cell<i32> = const { Cell::new(0) }; // for the columns and the list, at the last layout
    static HOT: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
    static SEQ: Cell<u32> = const { Cell::new(0) };
    static OPENED: Cell<u64> = const { Cell::new(0) }; // when a click opened a folder last
}

/// The rows are as high as the list's and start where its do; above them each column has its folder's name.
fn row() -> i32 {
    let list = ST.with(|s| s.try_borrow().map_or(ptr::null_mut(), |s| s.main_list));
    let mut r = RECT { left: LVIR_BOUNDS as i32, ..unsafe { std::mem::zeroed() } };
    if put(list, LVM_GETITEMRECT, 0, &mut r as *mut _ as isize) != 0 && r.bottom > r.top { r.bottom - r.top } else { sc(compact::cur().details_row_h) + 1 }
}
fn head() -> i32 {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    let list = ST.with(|s| s.try_borrow().map_or(ptr::null_mut(), |s| s.main_list));
    unsafe { GetClientRect(put(list, LVM_GETHEADER, 0, 0) as HWND, &mut r) };
    r.bottom
}

fn marker() -> PathBuf { compact_marker().with_file_name("column-view") }
pub(crate) fn label() -> &'static str { t!("Колонки", "Columns", ar: "أعمدة", ja: "カラム", pt: "Colunas", zh: "分栏", cs: "Sloupce", es: "Columnas", de: "Spalten", fr: "Colonnes", tr: "Sütunlar", tw: "直欄", ko: "계층", uk: "Стовпці", pl: "Kolumny") }

/// The view is chosen.
pub(crate) fn on() -> bool { ON.load(Relaxed) }
/// It is chosen and shows: only a real folder has a way to it.
pub(crate) fn here() -> bool {
    on() && !desk() && !ui::searching() && ST.with(|s| s.try_borrow().is_ok_and(|s| real(&s.dir)))
}
fn real(dir: &Path) -> bool {
    dir.is_absolute() && !no_folder(dir) && !is_bin(dir) && !sh::is_portable(&dir.to_path_buf()) && zipx::split_zip(dir).is_none()
}

pub(crate) unsafe fn init(parent: HWND) {
    ON.store(marker().exists(), Relaxed);
    let h = CreateWindowExW(0, w("RxColumns").as_ptr(), ptr::null(), WS_CHILD | WS_VISIBLE, 0, 0, 0, 0, parent, 0 as _, GetModuleHandleW(ptr::null()), ptr::null());
    WND.set(h as isize);
}
pub(crate) fn window() -> HWND { WND.get() as HWND }

/// The View menu's choice.
pub(crate) fn choose(h: HWND) {
    if on() { return; }
    navigate::plain_details(h);
    ON.store(true, Relaxed);
    flip_marker(&marker());
    relay(h);
    reload_kept(h);
}

/// Another view was picked; whether the columns were on.
pub(crate) fn off(h: HWND) -> bool {
    if !ON.swap(false, Relaxed) { return false; }
    let _ = fs::remove_file(marker());
    relay(h);
    true
}

fn relay(h: HWND) {
    let mut cr: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetClientRect(h, &mut cr); ui::layout_children(cr.right, cr.bottom); }
}

/// The folders on the way to `dir`, the nearest `n`.
fn way(dir: &Path, n: usize) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = dir.ancestors().skip(1).filter(|p| !p.as_os_str().is_empty()).take(n).map(Path::to_path_buf).collect();
    v.reverse();
    v
}

/// The columns' width when they and the list have `room` px.
pub(crate) fn width(room: i32) -> i32 {
    ROOM.set(room);
    if !here() || WND.get() == 0 { return 0; }
    way(&cur_dir(), columns_in(room, sc(COL), sc(LIST))).len() as i32 * sc(COL)
}
fn columns_in(room: i32, col: i32, list: i32) -> usize { ((room - list) / col).clamp(0, 8) as usize }

/// Another folder is in the list, or something changed on the disk: the columns before it follow.
pub(crate) fn follow(h: HWND) {
    let wnd = window();
    if wnd.is_null() { return; }
    let mut cr: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetClientRect(wnd, &mut cr) };
    if width(ROOM.get()) != cr.right { return relay(h); } // comes back with the new size
    refill();
}

fn refill() {
    let wnd = window();
    let mut cr: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetClientRect(wnd, &mut cr) };
    SEQ.set(SEQ.get() + 1);
    if cr.right == 0 { return COLS.set(vec![]); }
    let dirs = way(&cur_dir(), (cr.right / sc(COL)) as usize);
    let ask: Vec<(PathBuf, Option<SystemTime>)> = COLS.with_borrow_mut(|c| {
        let mut old = std::mem::take(c);
        *c = dirs.into_iter().map(|dir| match old.iter().position(|o| o.dir == dir) {
            Some(i) => old.swap_remove(i),
            None => Col { dir, stamp: None, rows: vec![], scroll: 0 },
        }).collect();
        c.iter().map(|c| (c.dir.clone(), c.stamp)).collect()
    });
    HOT.set(None);
    show_way();
    let (seq, hw) = (SEQ.get(), wnd as isize);
    std::thread::spawn(move || {
        let cols = ask.into_iter().map(|(dir, old)| {
            let stamp = listing::changed_at(&dir);
            (stamp.is_none() || stamp != old).then(|| (stamp, read(&dir)))
        }).collect();
        let _ = wm::COLUMNS.post(hw, Answer { seq, cols });
    });
}

fn read(dir: &PathBuf) -> Vec<Item> {
    let mut rows = listing::rows_sorted(dir, (0, true)).unwrap_or_default();
    rows.retain(|r| !r.hdr);
    sort_rows(&mut rows, 0, true, None);
    let mut types: HashMap<String, i32> = HashMap::new();
    rows.into_iter().map(|r| {
        let ext = Path::new(&r.name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let ask = || icon_of(&dir.join(&r.name), r.dir);
        let icon = if r.dir || navigate::own_icon_type(&ext) { ask() } else { *types.entry(ext).or_insert_with(ask) };
        Item { dir: r.dir, icon, name: r.name }
    }).collect()
}

/// The row of column `i` that leads on: to the next column, or to the folder in the list.
fn taken(cols: &[Col], i: usize, dir: &Path) -> Option<usize> {
    let next = cols.get(i + 1).map_or(dir, |c| &c.dir).file_name()?.to_string_lossy().to_lowercase();
    cols[i].rows.iter().position(|r| r.dir && r.name.to_lowercase() == next)
}

/// Brings the marked rows into sight.
fn show_way() {
    let mut cr: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetClientRect(window(), &mut cr) };
    let dir = cur_dir();
    COLS.with_borrow_mut(|c| for i in 0..c.len() {
        let at = taken(c, i, &dir);
        let col = &mut c[i];
        if let Some(at) = at {
            let y = at as i32 * row();
            if y < col.scroll || y + row() > col.scroll + cr.bottom - head() { col.scroll = y - cr.bottom / 2; }
        }
        col.scroll = clamp(col.scroll, col.rows.len(), cr.bottom);
    });
    unsafe { InvalidateRect(window(), ptr::null(), 0) };
}
fn clamp(scroll: i32, rows: usize, height: i32) -> i32 { scroll.min(rows as i32 * row() + head() - height).max(0) }

fn hit(x: i32, y: i32) -> Option<(usize, usize)> {
    COLS.with_borrow(|c| {
        let i = usize::try_from(x / sc(COL)).ok()?;
        let col = c.get(i)?;
        let y = y - head();
        (y >= 0).then(|| (i, ((y + col.scroll) / row()) as usize)).filter(|p| p.1 < col.rows.len())
    })
}

/// A click in one of the columns before the list.
fn press(h: HWND, (i, k): (usize, usize)) {
    let Some((dir, name, folder)) = COLS.with_borrow(|c| c.get(i).and_then(|c| c.rows.get(k).map(|r| (c.dir.clone(), r.name.clone(), r.dir)))) else { return };
    let path = dir.join(name);
    if folder { enter(h, path); } else { listing::go_then(h, dir, move || unsafe { select_paths(&[path]) }); }
}

fn enter(h: HWND, path: PathBuf) {
    OPENED.set(ui::now());
    listing::go(h, path);
}

/// The second half of a double click lands in the folder the first one opened: it must not open anything there.
pub(crate) fn just_opened() -> bool { ui::now() - OPENED.get() < u64::from(unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() }) }

/// One plain click on row `i` of the list; whether it opened a folder.
pub(crate) fn clicked(h: HWND, i: i32, keys: u32) -> bool {
    if keys != 0 || !here() || just_opened() { return false; }
    let Some(path) = ST.with_borrow(|st| st.rows.get(usize::try_from(i).ok()?).filter(|r| r.dir && !r.hdr).map(|r| st.dir.join(&r.name))) else { return false };
    enter(h, path);
    true
}

/// Right and Left in the list.
pub(crate) fn key(h: HWND, vk: u32, paths: &[PathBuf]) -> bool {
    if !here() { return false; }
    match (vk, paths) {
        (0x27, [p]) if p.is_dir() => listing::go_then(h, p.clone(), || {
            let first = ST.with_borrow(|st| st.rows.iter().find(|r| !r.hdr).map(|r| st.dir.join(&r.name)));
            if let Some(p) = first { unsafe { select_paths(&[p]) }; }
        }),
        (0x25, _) => if let Some(p) = up_target(&cur_dir()).filter(|p| real(p)) { listing::go(h, p); },
        _ => return false,
    }
    true
}

unsafe fn paint(h: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let to = BeginPaint(h, &mut ps);
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(h, &mut cr);
    thread_local!(static FRAME: winrust_common::backbuf::BackBuffer = const { winrust_common::backbuf::BackBuffer::new() });
    let dc = FRAME.with(|f| f.get(to, cr.right, cr.bottom));
    if dc.is_null() { EndPaint(h, &ps); return; }
    fill(dc, cr, ui::listbg(), 0);
    SetBkMode(dc, TRANSPARENT as i32);
    let (names, heads, signs) = (ui::kept_font(14, 400, ui::ui_face()) as HFONT, ui::kept_font(12, 600, ui::ui_face()) as HFONT, ui::kept_font(10, 400, winrust_common::style::icon_face()) as HFONT);
    let old = SelectObject(dc, names);
    let (dir, hot, icons) = (cur_dir(), HOT.get(), ui::small_icons());
    let (head, high, gaps) = (head(), row(), compact::cur());
    fill(dc, RECT { bottom: head, ..cr }, ui::pal().bg, 0);
    COLS.with_borrow(|cols| for (i, col) in cols.iter().enumerate() {
        let (left, chosen) = (i as i32 * sc(COL), taken(cols, i, &dir));
        SaveDC(dc);
        SelectObject(dc, heads);
        text(dc, &navigate::label(&col.dir), RECT { left: left + sc(12), top: 0, right: left + sc(COL - 8), bottom: head }, ui::pal().dim, DT_LEFT);
        SelectObject(dc, names);
        IntersectClipRect(dc, left, head, left + sc(COL), cr.bottom);
        let first = (col.scroll / high).max(0) as usize;
        for (k, r) in col.rows.iter().enumerate().skip(first) {
            let y = head + k as i32 * high - col.scroll;
            if y >= cr.bottom { break; }
            let row = RECT { left: left + sc(6), top: y + sc(gaps.card_top), right: left + sc(COL - 7), bottom: y + high - sc(gaps.card_bottom) };
            let mid = (row.top + row.bottom) / 2;
            let ink = if chosen == Some(k) {
                let (back, ink) = ui::finder::selection(false);
                fill(dc, row, back, sc(10));
                ink
            } else {
                if hot == Some((i, k)) { fill(dc, row, ui::pal().hover, sc(10)); }
                ui::pal().text
            };
            let at = (mid - sc(8), row.left + sc(8));
            if r.icon >= 0 && icons != 0 && !ui::finder::icon(icons, r.icon, dc, at.1, at.0, 255) { ImageList_Draw(icons as _, r.icon, dc, at.1, at.0, ILD_TRANSPARENT); }
            let mut end = row.right - sc(if r.dir { 20 } else { 8 });
            if let Some(c) = labels::color(&col.dir.join(&r.name)) { ui::tag_spot(dc, end - sc(6), mid, c, false); end -= sc(18); }
            text(dc, &shown_name(&r.name, false), RECT { left: at.1 + sc(24), right: end, ..row }, ink, DT_LEFT);
            if r.dir {
                SelectObject(dc, signs);
                text(dc, "\u{E76C}", RECT { left: row.right - sc(20), ..row }, ui::pal().dim, DT_CENTER);
                SelectObject(dc, names);
            }
        }
        RestoreDC(dc, -1);
        fill(dc, RECT { left: left + sc(COL) - 1, top: 0, right: left + sc(COL), bottom: cr.bottom }, ui::pal().line, 0);
    });
    SelectObject(dc, old);
    FRAME.with(|f| f.show(to, &cr));
    EndPaint(h, &ps);
}

pub(crate) unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = (i32::from(lp as i16), i32::from((lp >> 16) as i16));
    match m {
        m if m == wm::COLUMNS.id => {
            let got = wm::COLUMNS.take(wp);
            if got.seq == SEQ.get() {
                COLS.with_borrow_mut(|c| for (c, new) in c.iter_mut().zip(got.cols) { if let Some((stamp, rows)) = new { (c.stamp, c.rows) = (stamp, rows); } });
                show_way();
            }
            0
        }
        WM_SIZE => { refill(); 0 }
        WM_ERASEBKGND => 1,
        WM_PAINT => { paint(h); 0 }
        WM_MOUSEMOVE | WM_MOUSELEAVE => {
            let hot = if m == WM_MOUSEMOVE { hit(x, y) } else { None };
            if HOT.replace(hot) != hot {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                if hot.is_some() { TrackMouseEvent(&mut t); }
                InvalidateRect(h, ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => { if let Some(at) = hit(x, y) { press(GetParent(h), at); } 0 }
        WM_MOUSEWHEEL => {
            let mut p = POINT { x, y }; // of the screen
            ScreenToClient(h, &mut p);
            let mut cr: RECT = std::mem::zeroed();
            GetClientRect(h, &mut cr);
            let by = -i32::from((wp >> 16) as u16 as i16) * row() * 3 / 120;
            COLS.with_borrow_mut(|c| if let Some(c) = usize::try_from(p.x / sc(COL)).ok().and_then(|i| c.get_mut(i)) { c.scroll = clamp(c.scroll + by, c.rows.len(), cr.bottom); });
            HOT.set(hit(p.x, p.y));
            InvalidateRect(h, ptr::null(), 0);
            0
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_columns_are_the_way_to_the_folder() {
        let dir = Path::new(r"C:\a\b\c");
        assert_eq!(way(dir, 9), [r"C:\", r"C:\a", r"C:\a\b"].map(PathBuf::from));
        assert_eq!(way(dir, 1), [PathBuf::from(r"C:\a\b")]);
        assert!(way(Path::new(r"C:\"), 9).is_empty());
        let col = |dir: &str, names: &[&str]| Col { dir: dir.into(), stamp: None, scroll: 0, rows: names.iter().map(|n| Item { name: (*n).into(), dir: true, icon: -1 }).collect() };
        let cols = [col(r"C:\", &["x", "A"]), col(r"C:\a", &["b"])];
        assert_eq!((taken(&cols, 0, Path::new(r"C:\a\B")), taken(&cols, 1, Path::new(r"C:\a\B")), taken(&cols, 1, Path::new(r"C:\a\z"))), (Some(1), Some(0), None));
    }

    #[test]
    fn the_list_keeps_its_room() {
        assert_eq!([100, 279, 479, 480, 700, 9000].map(|w| columns_in(w, 200, 280)), [0, 0, 0, 1, 2, 8]);
    }
}
