//! Widgets on the desktop: small cards that stand on the wallpaper, behind every window, on cells of the icon grid that the
//! icons then leave alone (`desk::Grid`). Like the fences they are popups
//! owned by the desktop's window. A card looks once a second whether it has something new to show; one that is covered by
//! other windows draws nothing. Which ones are on and where: `winrust_common::desk_widgets`.
#![allow(unsafe_op_in_unsafe_fn)]
use crate::{desk::{self, Block, Grid}, fences::{lower_fence, mouse_point}, menu, ui::{self, sc}, w};
use std::{cell::{Cell, RefCell}, mem::zeroed, ptr::{null, null_mut}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::{Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent}, WindowsAndMessaging::*}};
use winrust_common::{desk_widgets::{self as store, ALL, Kind, SIZES, Size}, style, t};

mod batteries;
pub(crate) mod canvas;
mod data;
mod draw;
mod editor;
mod geom;
mod music;
mod notes;
mod photos;
#[cfg(test)]
mod tests;
mod until;
mod world;

/// The menu's rows, one per widget from here on.
pub(crate) const FIRST: usize = 980;
const REMOVE: usize = 1;
const SIZE: usize = 2; // three rows from here on
const CHOOSE: usize = 5; // the folder of the photos, the date of the countdown
const WM_MOUSELEAVE: u32 = 0x02A3; // not among windows-sys' messages

/// What a card shows, its scale and its size; it is drawn again when this changes.
#[derive(PartialEq)]
struct Shown(data::Now, data::Load, bool, u32, Given, Size);

/// What only some kinds show.
#[derive(Clone, PartialEq, Default)]
struct Given { song: music::Song, levels: Vec<batteries::Level>, cities: Vec<world::City>, text: String, photo: u32 }

/// A card's window, the place it was given (as in the file) and the one it has: other cells when those are not there now.
#[derive(Clone, Default)]
struct Card {
    h: isize,
    at: Option<(i32, i32)>,
    size: Size,
    block: Option<Block>,
}

thread_local! {
    static CARDS: RefCell<[Card; ALL.len()]> = RefCell::default();
    static SHOWN: RefCell<[Option<Shown>; ALL.len()]> = const { RefCell::new([const { None }; ALL.len()]) };
    static GRIP: Cell<Option<POINT>> = const { Cell::new(None) }; // from the pointer to the corner of the cells, while dragging
    static PRESS: Cell<Option<POINT>> = const { Cell::new(None) }; // where the button went down, until that is a drag
    static KEPT: RefCell<[Option<String>; ALL.len()]> = const { RefCell::new([const { None }; ALL.len()]) }; // read once, only we write it
    static READY: Cell<bool> = const { Cell::new(false) }; // the desktop has its widgets: one that comes now was asked for
    #[cfg(test)]
    static STARTED: RefCell<Vec<std::path::PathBuf>> = const { RefCell::new(vec![]) }; // tests start no programs
}

fn kind_of(h: HWND) -> Kind {
    ALL[(unsafe { GetWindowLongPtrW(h, GWLP_USERDATA) } as usize).min(ALL.len() - 1)]
}

/// What the user gave this widget (`store::kept`).
fn kept(kind: Kind) -> String {
    KEPT.with_borrow_mut(|k| k[kind as usize].get_or_insert_with(|| store::kept(kind)).clone())
}

fn keep(kind: Kind, text: &str) {
    store::keep(kind, text);
    KEPT.with_borrow_mut(|k| k[kind as usize] = Some(text.into()));
}

unsafe fn given(kind: Kind, now: &data::Now) -> Given {
    match kind {
        Kind::Music => Given { song: music::song(), ..Default::default() },
        Kind::Batteries => Given { levels: batteries::levels(), ..Default::default() },
        Kind::World => Given { cities: world::there(&kept(kind), now.date, now.time), ..Default::default() },
        Kind::Countdown | Kind::Notes => Given { text: kept(kind), ..Default::default() },
        Kind::Photos => Given { text: kept(kind), photo: photos::count(), ..Default::default() },
        _ => Given::default(),
    }
}

fn list() -> HWND {
    crate::ST.with_borrow(|st| st.list)
}

/// Takes the widgets' cells out of the grid. The place each of them has now.
pub(crate) fn claim(g: &mut Grid) -> [Option<Block>; ALL.len()] {
    CARDS.with_borrow(|cards| ALL.map(|k| {
        let b = g.block(cards[k as usize].at?, draw::cells(cards[k as usize].size), &Default::default())?;
        g.hold(&b);
        Some(b)
    }))
}

/// Moves the cards to their cells, which change with the icon size, the bar and the monitors.
pub(crate) unsafe fn settle(list: HWND) {
    if CARDS.with_borrow(|c| c.iter().all(|c| c.h == 0)) {
        return;
    }
    let mut g = Grid::whole(list);
    let ((ox, oy), blocks) = (desk::on_screen(&g), claim(&mut g));
    for (k, b) in ALL.into_iter().zip(blocks) {
        let Some(b) = b else { continue }; // no room for it on this screen: it stays where it is
        let (h, size) = CARDS.with_borrow_mut(|c| { let c = &mut c[k as usize]; c.block = Some(b.clone()); (c.h as HWND, c.size) });
        let (w, h_) = ui::at_dpi(draw::dpi(b.cell), || { let (w, h) = draw::size(size); (sc(w + 2 * canvas::MARGIN), sc(h + 2 * canvas::MARGIN)) });
        let (x, y) = (ox + (b.rect[0] + b.rect[2] - w) / 2, oy + (b.rect[1] + b.rect[3] - h_) / 2);
        let mut r: RECT = zeroed();
        GetWindowRect(h, &mut r);
        if (r.left, r.top) != (x, y) {
            SetWindowPos(h, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        if SHOWN.with_borrow(|s| s[k as usize].as_ref().is_none_or(|s| (s.3, s.5) != (draw::dpi(b.cell), size))) {
            look(h, true);
        }
    }
}

/// The free cells nearest to `want`, or for a new card down the right edge; only without any the icons have to move.
fn find(kind: Kind, size: Size, want: Option<(i32, i32)>) -> Option<Block> {
    let mut g = Grid::whole(list());
    let old = CARDS.with_borrow_mut(|c| c[kind as usize].at.take()); // its own cells are free for it
    claim(&mut g);
    CARDS.with_borrow_mut(|c| c[kind as usize].at = old);
    let search = |taken: &_| match want {
        Some(p) => g.block(p, draw::cells(size), taken),
        None => g.right_block(draw::cells(size), taken),
    };
    search(&desk::icon_cells(list(), &g)).or_else(|| search(&Default::default()))
}

/// Creates and removes cards until they are what the file says. `desk`: the desktop's window.
pub(crate) unsafe fn sync(desk: HWND) {
    for (k, spot) in ALL.into_iter().zip(store::load()) {
        let h = CARDS.with_borrow(|c| c[k as usize].h) as HWND;
        if spot.on && h.is_null() {
            create(desk, k, spot.at, spot.size(k));
        } else if !spot.on && !h.is_null() {
            if editor::writes(k) { editor::close(true); }
            CARDS.with_borrow_mut(|c| c[k as usize] = Card::default());
            DestroyWindow(h);
        } else if spot.on && CARDS.with_borrow(|c| c[k as usize].size) != spot.size(k) {
            resize(k, spot.size(k));
        }
    }
    desk::relayout(list()); // icons make room, or come back to where a card was
    settle(list());
    READY.set(true);
}

/// A card gets another size where it stands; nothing changes when there is no room for it.
fn resize(kind: Kind, size: Size) {
    let (old, now) = CARDS.with_borrow(|c| (c[kind as usize].size, c[kind as usize].block.clone()));
    let want = now.map(|b| Grid::whole(list()).resized(&b, draw::cells(size)));
    let Some(b) = find(kind, size, want) else { return store::resize(kind, old) };
    let at = (b.rect[0], b.rect[1]);
    CARDS.with_borrow_mut(|c| (c[kind as usize].size, c[kind as usize].at) = (size, Some(at)));
    store::place(kind, at);
}

unsafe fn create(desk: HWND, kind: Kind, at: Option<(i32, i32)>, size: Size) {
    let (inst, class) = (GetModuleHandleW(null()), w(store::CLASS));
    let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: class.as_ptr(), ..zeroed() };
    RegisterClassW(&wc); // the second time it only says that it is there
    let h = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class.as_ptr(), w(kind.name()).as_ptr(), WS_POPUP, 0, 0, 1, 1, desk, null_mut(), inst, null());
    if h.is_null() {
        return;
    }
    SetWindowLongPtrW(h, GWLP_USERDATA, kind as isize);
    let at = at.or_else(|| {
        let b = find(kind, size, None)?;
        store::place(kind, (b.rect[0], b.rect[1]));
        Some((b.rect[0], b.rect[1]))
    });
    CARDS.with_borrow_mut(|c| c[kind as usize] = Card { h: h as isize, at, size, block: None });
    SHOWN.with_borrow_mut(|s| s[kind as usize] = None);
    settle(list());
    if kind == Kind::Batteries { batteries::ask(h); }
    if kind == Kind::Photos && !kept(kind).is_empty() { photos::next(h); }
    // no music when the PC starts, no card; but who has just switched it on wants to see where it is
    if kind == Kind::Music && !music::begin(READY.get()) { return; }
    ShowWindow(h, SW_SHOWNOACTIVATE);
    lower_fence(h);
}

/// The music card's second: it comes when something plays, and goes a while after.
unsafe fn beat(h: HWND) {
    let there = IsWindowVisible(h) != 0;
    if there && !seen(h) { return; } // under other windows nobody asks the players
    music::ask(h);
    let stay = music::stays();
    if stay == there { return; }
    if stay { look(h, true); }
    ShowWindow(h, if stay { SW_SHOWNOACTIVATE } else { SW_HIDE });
    if stay { lower_fence(h); }
}

/// The scale of a card, as DPI.
fn dpi_of(h: HWND) -> u32 {
    CARDS.with_borrow(|c| c[kind_of(h) as usize].block.as_ref().map_or(96, |b| draw::dpi(b.cell)))
}

fn size_of_card(h: HWND) -> Size {
    CARDS.with_borrow(|c| c[kind_of(h) as usize].size)
}

/// The card inside a widget's window: left, top, right, bottom.
unsafe fn card(h: HWND) -> [i32; 4] {
    let (mut r, m): (RECT, i32) = (zeroed(), ui::at_dpi(dpi_of(h), || sc(canvas::MARGIN)));
    GetWindowRect(h, &mut r);
    [r.left + m, r.top + m, r.right - m, r.bottom - m]
}

/// The desktop's slow tick: the cards stay under the windows of other programs.
pub(crate) unsafe fn refresh() {
    settle(list()); // no icons, no layout: a new bar or icon size is noticed here
    for h in CARDS.with_borrow(|c| c.each_ref().map(|c| c.h)).into_iter().filter(|&h| IsWindowVisible(h as HWND) != 0) {
        let (h, desk) = (h as HWND, GetWindow(h as HWND, GW_OWNER));
        // the next window down that is not one of ours has to be none before the desktop comes
        let mut next = GetWindow(h, GW_HWNDNEXT);
        while !next.is_null() && next != desk && (GetWindow(next, GW_OWNER) == desk || IsWindowVisible(next) == 0) {
            next = GetWindow(next, GW_HWNDNEXT);
        }
        if next != desk {
            lower_fence(h);
        }
    }
}

/// Whether some of the card can be seen: its middle or a corner is the topmost thing there.
unsafe fn seen(h: HWND) -> bool {
    let [l, t, r, b] = card(h);
    let d = sc(14);
    [((l + r) / 2, (t + b) / 2), (l + d, t + d), (r - d, t + d), (l + d, b - d), (r - d, b - d)].into_iter().any(|(x, y)| WindowFromPoint(POINT { x, y }) == h)
}

/// Draws the card when it shows something else than before, or `anyway`.
unsafe fn look(h: HWND, anyway: bool) {
    let kind = kind_of(h);
    if !anyway && !seen(h) {
        return;
    }
    let mut now = data::now();
    let given = given(kind, &now);
    if kind != Kind::Clock {
        now.time = [0; 3];
    }
    // every other second is often enough for the rings
    let load = match kind {
        Kind::System if now_even() || anyway => data::load(),
        Kind::System => return,
        _ => data::Load::default(),
    };
    let shown = Shown(now, load, style::style().light(), dpi_of(h), given, size_of_card(h));
    if !anyway && SHOWN.with_borrow(|s| s[kind as usize].as_ref() == Some(&shown)) {
        return;
    }
    let Some(c) = ui::at_dpi(shown.3, || {
        let c = canvas::Canvas::new(draw::size(shown.5))?;
        draw::paint(&c, kind, shown.5, shown.2, &shown.0, &shown.1, &shown.4);
        Some(c)
    }) else { return };
    put(h, &c);
    SHOWN.with_borrow_mut(|s| s[kind as usize] = Some(shown));
}

unsafe fn put(h: HWND, c: &canvas::Canvas) {
    let (size, from) = (windows_sys::Win32::Foundation::SIZE { cx: c.s.w, cy: c.s.h }, POINT { x: 0, y: 0 });
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
    GdiFlush();
    UpdateLayeredWindow(h, null_mut(), null(), &size, c.s.dc, &from, 0, &blend, ULW_ALPHA);
}

/// The countdown's date or the photos' folder.
unsafe fn choose(h: HWND) {
    match kind_of(h) {
        Kind::Photos => photos::ask(GetWindow(h, GW_OWNER), h),
        k => editor::open(h, k, card(h), dpi_of(h)),
    }
}

/// Where the pointer is on the card, in its units.
unsafe fn spot(h: HWND, lp: LPARAM) -> (f32, f32) {
    let (p, k) = (mouse_point(lp), dpi_of(h) as f32 / 96.0);
    (p.x as f32 / k - canvas::MARGIN as f32, p.y as f32 / k - canvas::MARGIN as f32)
}

/// A click: the bar's date or Bluetooth panel, Task Manager, or what the music card has there.
unsafe fn click(h: HWND, lp: LPARAM) {
    AllowSetForegroundWindow(u32::MAX); // ASFW_ANY: what opens takes the focus, and closes when it loses that
    let kind = kind_of(h);
    if kind == Kind::Music && music::press(spot(h, lp), size_of_card(h)) {
        return look(h, true); // the button follows at once
    }
    match kind {
        Kind::Photos if !kept(kind).is_empty() => return photos::next(h),
        Kind::Photos | Kind::Countdown | Kind::Notes => return choose(h),
        _ => {}
    }
    if kind != Kind::System {
        PostMessageW(FindWindowW(w("topbar").as_ptr(), null()), store::date_msg(), h as usize, match kind { Kind::Music => 1, Kind::Batteries => store::SHOW_DEVICES, _ => 0 });
        return;
    }
    // the installer puts ours in place of Windows' own
    let exe = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join(r"System32\taskmgr.exe");
    #[cfg(test)]
    STARTED.with_borrow_mut(|s| s.push(exe));
    #[cfg(not(test))]
    crate::actions::shell_open(GetWindow(h, GW_OWNER), exe);
}

unsafe fn now_even() -> bool {
    data::now().time[2] % 2 == 0
}

/// Wakes the card just after the next full second.
unsafe fn wait(h: HWND) {
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_millis());
    SetTimer(h, 1, 1010 - ms, None);
}

/// At the desktop's scale, which its icon grid is counted at; only what is drawn has the card's own (`dpi_of`).
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_CREATE => { wait(h); 0 }
        WM_TIMER => { wait(h); match kind_of(h) { Kind::Music => beat(h), Kind::Batteries => batteries::beat(h), Kind::Photos if seen(h) && !kept(Kind::Photos).is_empty() => photos::beat(h), _ => {} } look(h, false); 0 }
        music::NEWS => { look(h, false); 0 }
        WM_CTLCOLOREDIT => editor::colours(wp),
        WM_COPYDATA => batteries::take(lp), // any card may get it
        WM_MOUSELEAVE => { if music::point(None, size_of_card(h)) { look(h, true); } 0 }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_WINDOWPOSCHANGING => {
            let pos = &mut *(lp as *mut WINDOWPOS);
            if pos.flags & SWP_NOZORDER == 0 { pos.hwndInsertAfter = HWND_BOTTOM; }
            0
        }
        WM_NCHITTEST => { // the shadow belongs to the desktop
            let (p, [l, t, r, b]) = (mouse_point(lp), card(h));
            if (l..r).contains(&p.x) && (t..b).contains(&p.y) { HTCLIENT as LRESULT } else { HTTRANSPARENT as LRESULT }
        }
        WM_LBUTTONDOWN => {
            let (mut p, k) = (mouse_point(lp), kind_of(h));
            ClientToScreen(h, &mut p);
            PRESS.set(Some(p));
            if let Some(b) = CARDS.with_borrow(|c| c[k as usize].block.clone()) {
                GRIP.set(Some(POINT { x: b.rect[0] - p.x, y: b.rect[1] - p.y }));
                SetCapture(h);
            }
            0
        }
        WM_MOUSEMOVE => { // from free cells to free cells: never over an icon
            if let Some(g) = GRIP.get().filter(|_| GetCapture() == h) {
                let (mut p, k) = (mouse_point(lp), kind_of(h));
                ClientToScreen(h, &mut p);
                if let Some(from) = PRESS.get() {
                    if (p.x - from.x).abs() < GetSystemMetrics(SM_CXDRAG) && (p.y - from.y).abs() < GetSystemMetrics(SM_CYDRAG) { return 0; }
                    PRESS.set(None);
                }
                if let Some(b) = find(k, size_of_card(h), Some((g.x + p.x, g.y + p.y))) {
                    let at = Some((b.rect[0], b.rect[1]));
                    if CARDS.with_borrow_mut(|c| std::mem::replace(&mut c[k as usize].at, at)) != at {
                        settle(list());
                    }
                }
            } else if kind_of(h) == Kind::Music && music::point(Some(spot(h, lp)), size_of_card(h)) {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                TrackMouseEvent(&mut t);
                look(h, true);
            }
            0
        }
        WM_LBUTTONUP => {
            let clicked = PRESS.take().is_some() && GetCapture() == h;
            ReleaseCapture();
            if clicked { click(h, lp); }
            0
        }
        WM_CAPTURECHANGED => {
            PRESS.set(None);
            let at = CARDS.with_borrow(|c| c[kind_of(h) as usize].at);
            if let Some(at) = at.filter(|_| GRIP.take().is_some() && store::load()[kind_of(h) as usize].at != at) {
                store::place(kind_of(h), at);
                desk::relayout(list()); // icons that had to go for it come back
            }
            0
        }
        WM_RBUTTONUP => {
            let mut p = mouse_point(lp);
            ClientToScreen(h, &mut p);
            let (desk, m) = (GetWindow(h, GW_OWNER), CreatePopupMenu());
            menu::item(m, REMOVE, "\u{E74D}", t!("Убрать виджет", "Remove widget", ar: "إزالة الأداة", ja: "ウィジェットを削除", pt: "Remover widget", zh: "移除小组件", cs: "Odebrat widget", es: "Quitar widget", de: "Widget entfernen", fr: "Retirer le widget", tr: "Aracı kaldır", tw: "移除小工具", ko: "위젯 제거", uk: "Прибрати віджет", pl: "Usuń widżet"), false);
            menu::sep(m);
            for s in SIZES { menu::item(m, SIZE + s as usize, "\u{E740}", s.name(), s == size_of_card(h)); }
            menu::sep(m);
            match kind_of(h) {
                Kind::World => world::append(m, &kept(Kind::World)),
                Kind::Countdown => menu::item(m, CHOOSE, "\u{E787}", until::choose(), false),
                Kind::Photos => menu::item(m, CHOOSE, "\u{E838}", photos::choose(), false),
                _ => {}
            }
            if matches!(kind_of(h), Kind::World | Kind::Countdown | Kind::Photos) { menu::sep(m); }
            rows(m);
            match menu::track_at(desk, m, Some(p)) as usize {
                REMOVE => store::flip(kind_of(h)),
                id if let Some(&s) = id.checked_sub(SIZE).and_then(|i| SIZES.get(i)) => { store::resize(kind_of(h), s); sync(desk); }
                CHOOSE => choose(h),
                id if world::pick(id) => look(h, true),
                id => { pick(id); }
            }
            0
        }
        m if m == style::msg() => { style::reload(); look(h, true); 0 }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

/// The desktop menu's "Widgets".
pub(crate) unsafe fn append(m: HMENU) {
    let sub = CreatePopupMenu();
    rows(sub);
    menu::submenu(m, "\u{ECA5}", store::title(), sub);
}

unsafe fn rows(m: HMENU) {
    for (k, spot) in ALL.into_iter().zip(store::load()) {
        menu::item(m, FIRST + k as usize, ["\u{E823}", "\u{E8BF}", "\u{E787}", "\u{E9D9}", "\u{EC4F}", "\u{E83F}", "\u{E774}", "\u{E916}", "\u{E70B}", "\u{E91B}"][k as usize], k.name(), spot.on);
    }
}

/// Whether `id` was one of the rows; that widget comes or goes.
pub(crate) fn pick(id: usize) -> bool {
    let Some(&k) = id.checked_sub(FIRST).and_then(|i| ALL.get(i)) else { return false };
    store::flip(k);
    true
}
