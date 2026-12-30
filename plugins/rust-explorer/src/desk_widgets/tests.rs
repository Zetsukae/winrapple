use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};

unsafe fn gdiplus() {
    use windows_sys::Win32::Graphics::GdiPlus::*;
    let (mut tok, inp) = (0usize, GdiplusStartupInput { GdiplusVersion: 1, ..zeroed() });
    assert_eq!(GdiplusStartup(&mut tok, &inp, null_mut()), 0);
}

#[test]
fn a_card_is_solid_inside_and_clear_outside() {
    unsafe {
        gdiplus();
        ui::init_scale();
        for (kind, size) in ALL.into_iter().flat_map(|k| SIZES.map(|s| (k, s))) {
            let c = canvas::Canvas::new(draw::size(size)).unwrap();
            draw::paint(&c, kind, size, true, &data::now(), &data::load(), &Given { levels: batteries::invent(4), cities: world::invent(&data::now()), text: "2030-05-01\nName".into(), ..Default::default() });
            let (px, s) = (c.s.pixels(), &c.s);
            let alpha = |x: i32, y: i32| px[(y * s.w + x) as usize] >> 24;
            assert!(alpha(s.w / 2, s.h / 2) > 240, "{kind:?} {size:?}");
            assert_eq!(alpha(0, 0), 0, "{kind:?} {size:?}");
            // text that forgets the alpha leaves holes, one that forgets to premultiply is brighter than its alpha
            assert!(px.iter().all(|&p| [16, 8, 0].iter().all(|b| p >> b & 255 <= p >> 24)), "{kind:?} {size:?}");
        }
    }
}

#[test]
fn the_date_beside_the_clock_is_in_our_language() {
    let now = data::Now { date: [2026, 12, 30], time: [10, 9, 36], first_day: 0 };
    let text = unsafe { draw::day_and_month(&now) };
    assert!(text.starts_with("30 ") && text.len() > 5 || text == "December 30", "{text}");
}

/// WIDGETS_SHOT=out.bmp, a drawn wallpaper with every card on it in every size, light and dark; WIDGETS_SCALE in percent.
#[test]
#[ignore = "makes a picture for people, checks nothing"]
fn widgets_picture() {
    let Some(out) = std::env::var_os("WIDGETS_SHOT") else { return };
    let devices = std::env::var("WIDGETS_DEVICES").ok().and_then(|v| v.parse().ok()).unwrap_or(4);
    unsafe {
        gdiplus();
        ui::set_dpi(std::env::var("WIDGETS_SCALE").ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(200) * 96 / 100);
        let (w, h) = (sc(3700), sc(1600));
        let song = music::invent(std::env::var_os("WIDGETS_COVER"));
        let mut px: Vec<u32> = (0..w * h).map(|i| {
            let (x, y) = (i % w, i / w);
            let lift = if (x + y * 2) / sc(60).max(1) % 2 == 0 { 0 } else { 14 };
            ((60 + 110 * x / w + lift) as u32) << 16 | ((90 + 60 * y / h + lift) as u32) << 8 | (190 - 40 * x / w + lift) as u32
        }).collect();
        let now = data::Now { date: [2026, 12, 30], time: [10, 9, 36], first_day: 0 };
        let photos = std::env::var("WIDGETS_PHOTOS").unwrap_or_default();
        photos::invent(&photos);
        let empty = std::env::var_os("WIDGETS_EMPTY").is_some();
        let given = |kind: Kind| Given { song: song.clone(), levels: batteries::invent(devices), cities: world::invent(&now), text: match kind {
            _ if empty => String::new(),
            Kind::Countdown => "2027-07-24\nSummer trip".into(),
            Kind::Notes => "Milk, bread, apples\n\nCall the garage about the bike, they close at six\nReturn the library books".into(),
            _ => photos.clone(),
        }, photo: 0 };
        for (row, light) in [true, false].into_iter().enumerate() {
            let mut left = 40;
            for (kind, size) in SIZES.into_iter().flat_map(|s| ALL.map(|k| (k, s))) {
                let c = canvas::Canvas::new(draw::size(size)).unwrap();
                let top = row as i32 * 780 + [40, 217, 394][size as usize];
                if kind == Kind::Clock { left = 40; }
                draw::paint(&c, kind, size, light, &now, &data::Load { cpu: 23, memory: 47, disk: 61 }, &given(kind));
                let (x0, y0) = (sc(left - canvas::MARGIN), sc(top - canvas::MARGIN));
                for (i, p) in c.s.pixels().into_iter().enumerate() {
                    let at = ((y0 + i as i32 / c.s.w) * w + x0 + i as i32 % c.s.w) as usize;
                    let (under, a) = (px[at], p >> 24);
                    px[at] = [16, 8, 0].iter().fold(0, |o, b| o | ((p >> b & 255) + (under >> b & 255) * (255 - a) / 255).min(255) << b);
                }
                left += draw::size(size).0 + draw::GAP;
            }
        }
        for (i, light) in [true, false].into_iter().enumerate() { // the countdown's panel, on the free place
            let c = canvas::Canvas::new(editor::PANEL).unwrap();
            editor::paint(&c, light, (2027, 7), Some([2027, 7, 24]));
            c.text("Summer trip", [27.0, 18.0, 192.0, 20.0], (notes::HIGH, 400), draw::inks(light)[0], DT_LEFT);
            for (n, p) in c.s.pixels().into_iter().enumerate().filter(|p| p.1 >> 24 == 255) {
                px[((sc(40) + n as i32 / c.s.w) * w + sc(2300 + 300 * i as i32) + n as i32 % c.s.w) as usize] = p;
            }
        }
        let mut file = Vec::from(*b"BM");
        for v in [54 + 4 * px.len() as u32, 0, 54, 40, w as u32, (-h) as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { file.extend(v.to_le_bytes()); }
        px.iter().for_each(|p| file.extend(p.to_le_bytes()));
        std::fs::write(out, file).unwrap();
    }
}

thread_local! {
    static ASKED: RefCell<Vec<(usize, isize)>> = const { RefCell::new(vec![]) };
}

unsafe extern "system" fn bar(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m == store::date_msg() { ASKED.with_borrow_mut(|a| a.push((wp, lp))); }
    unsafe { DefWindowProcW(h, m, wp, lp) }
}

/// Real windows, over a window that plays the desktop. It writes widgets.txt, so it only runs where APPDATA is a folder for tests.
#[test]
#[ignore = "needs WIDGETS_LIVE and an APPDATA of its own"]
fn widgets_come_move_and_go() {
    if std::env::var_os("WIDGETS_LIVE").is_none() { return }
    unsafe {
        gdiplus();
        ui::init_scale();
        let _ = std::fs::remove_file(std::path::Path::new(&std::env::var("APPDATA").unwrap()).join(r"WinRust\widgets.txt"));
        // SS_NOTIFY: without it a STATIC lets the pointer through
        let make = |x: i32, w_: i32| CreateWindowExW(WS_EX_NOACTIVATE, w("STATIC").as_ptr(), null(), WS_POPUP | WS_VISIBLE | 0x100, x, 0, w_, 1000, null_mut(), null_mut(), null_mut(), null());
        let pump = |ms: u64| { let end = std::time::Instant::now() + std::time::Duration::from_millis(ms); let mut m: MSG = zeroed(); while std::time::Instant::now() < end { while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 { DispatchMessageW(&m); } std::thread::sleep(std::time::Duration::from_millis(5)); } };
        let at = |k: Kind| CARDS.with_borrow(|c| c[k as usize].h) as HWND;
        // plays the bar, on a desktop where there is none
        assert!(FindWindowW(w("topbar").as_ptr(), null()).is_null(), "only on a desktop without the bar");
        let class = w("topbar");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(bar), lpszClassName: class.as_ptr(), ..zeroed() });
        CreateWindowExW(0, class.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), null_mut(), null());
        let desk = make(0, 4000);
        sync(desk);
        assert!(ALL.iter().all(|&k| at(k).is_null())); // nothing until it is asked for
        for k in ALL { assert!(pick(FIRST + k as usize)); }
        sync(desk);
        assert!(!pick(FIRST + ALL.len()) && !pick(0));
        sync(desk);
        let cards: Vec<_> = ALL.iter().map(|&k| card(at(k))).collect();
        println!("placed {cards:?}");
        for (i, a) in cards.iter().enumerate() {
            assert!(IsWindowVisible(at(ALL[i])) != 0 && seen(at(ALL[i])), "{i}");
            assert!(cards[i + 1..].iter().all(|b| a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1]), "{cards:?}");
        }
        // the clock goes on by itself, and stands still under another window
        let time = || SHOWN.with_borrow(|s| s[0].as_ref().unwrap().0.time);
        let first = time();
        pump(1300);
        assert_ne!(time(), first);
        let cover = make(0, 4000);
        SetWindowPos(cover, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        refresh();
        let covered = time();
        pump(1300);
        assert_eq!(time(), covered, "a covered clock draws nothing");
        DestroyWindow(cover);
        // a card that got above the desktop's neighbours is still over the desktop itself
        refresh();
        assert!(seen(at(Kind::Clock)));
        // dragged a little less than onto the next cells it goes there, and the place is remembered
        let h = at(Kind::Clock);
        let block = || CARDS.with_borrow(|c| c[0].block.clone().unwrap());
        let (was, from, window) = (card(h), block(), { let mut r: RECT = zeroed(); GetWindowRect(h, &mut r); r });
        let lp = |x: i32, y: i32| (y << 16 | x & 0xFFFF) as LPARAM;
        SendMessageW(h, WM_LBUTTONDOWN, 1, lp(60, 60));
        SendMessageW(h, WM_MOUSEMOVE, 1, lp(60 - 5 * from.cell.0 + 9, 60 + 2 * from.cell.1 - 7));
        SendMessageW(h, WM_LBUTTONUP, 0, 0);
        let now = card(h);
        assert_eq!((now[0], now[1]), (was[0] - 5 * from.cell.0, was[1] + 2 * from.cell.1), "{window:?}", window = (window.left, window.top));
        assert_eq!(store::load()[0].at, Some((block().rect[0], block().rect[1])));
        // onto another card: beside it
        SendMessageW(h, WM_LBUTTONDOWN, 1, lp(60, 60));
        let to = CARDS.with_borrow(|c| c[1].block.clone().unwrap().rect);
        SendMessageW(h, WM_MOUSEMOVE, 1, lp(60 + to[0] - block().rect[0], 60 + to[1] - block().rect[1]));
        let b = block().rect;
        assert!(b[2] <= to[0] || b[3] <= to[1] || to[3] <= b[1], "{b:?} {to:?}");
        SendMessageW(h, WM_LBUTTONUP, 0, 0);
        let now = card(h);
        // off and on again: the same place
        pick(FIRST);
        sync(desk);
        assert!(at(Kind::Clock).is_null() && IsWindow(h) == 0);
        pick(FIRST);
        sync(desk);
        assert_eq!(card(at(Kind::Clock)), now);
        // a click asks the bar for the date panel, System starts Task Manager; the drags before did neither
        pump(30);
        assert!(ASKED.with_borrow_mut(|a| { let n = a.len(); a.retain(|a| a.1 != store::ASK_BATTERIES); n - a.len() }) == 1, "a new battery card asks once");
        assert!(ASKED.take().is_empty() && STARTED.take().is_empty());
        let click = |k: Kind, to: i32| {
            let place = card(at(k));
            SendMessageW(at(k), WM_LBUTTONDOWN, 1, lp(60, 60));
            SendMessageW(at(k), WM_MOUSEMOVE, 1, lp(60 + to, 60)); // no hand is still
            SendMessageW(at(k), WM_LBUTTONUP, 0, lp(60 + to, 60));
            pump(30);
            assert_eq!(card(at(k)), place, "{k:?} stays where it is");
        };
        for k in [Kind::Clock, Kind::Today, Kind::Month] {
            click(k, 1);
            assert_eq!(ASKED.take(), [(at(k) as usize, 0)]);
        }
        click(Kind::Batteries, 1);
        assert_eq!(ASKED.take(), [(at(Kind::Batteries) as usize, store::SHOW_DEVICES)]);
        // the bar sends the levels to whichever card it finds, and the battery card shows them
        let text = store::batteries_text([store::Battery { name: "Mouse".into(), percent: 55, glyph: 'm' }].into_iter());
        let data = windows_sys::Win32::System::DataExchange::COPYDATASTRUCT { dwData: store::BATTERIES, cbData: text.len() as u32, lpData: text.as_ptr() as *mut _ };
        assert_eq!(SendMessageW(FindWindowW(w(store::CLASS).as_ptr(), null()), WM_COPYDATA, 0, &raw const data as isize), 1);
        pump(1200);
        assert!(SHOWN.with_borrow(|s| s[Kind::Batteries as usize].as_ref().unwrap().4.levels.iter().any(|l| l.of.name == "Mouse" && l.of.percent == 55)));
        click(Kind::System, 0);
        assert!(STARTED.take()[0].is_file() && ASKED.take().is_empty());
        click(Kind::System, 30); // a drag too short for the next cells is no click either
        SendMessageW(at(Kind::System), WM_LBUTTONUP, 0, lp(60, 60)); // let go without a press
        assert!(STARTED.take().is_empty());
        // a note is written on its card, and kept when the keyboard goes elsewhere
        let kept_file = |k: &str| std::fs::read_to_string(std::path::Path::new(&std::env::var("APPDATA").unwrap()).join(format!(r"WinRust\widget-{k}.txt"))).unwrap_or_default();
        click(Kind::Notes, 0);
        let (edit, _) = editor::windows().unwrap();
        let (mut r, on) = (zeroed::<RECT>(), card(at(Kind::Notes)));
        GetWindowRect(edit, &mut r);
        assert!(r.left > on[0] && r.right < on[2] && r.top > on[1] && r.bottom < on[3], "the field is on the card");
        for c in "Milk\rBread".encode_utf16() { SendMessageW(edit, WM_CHAR, c as usize, 0); }
        assert!(GetFocus() == edit, "the keyboard is in the field");
        pump(50);
        assert!(editor::windows().is_some());
        SetFocus(desk);
        pump(50);
        assert!(editor::windows().is_none() && IsWindow(edit) == 0);
        assert_eq!(kept_file("notes"), "Milk\nBread");
        click(Kind::Notes, 0);
        SendMessageW(editor::windows().unwrap().0, WM_CHAR, '!' as usize, 0);
        SendMessageW(editor::windows().unwrap().0, WM_KEYDOWN, 0x1B, 0);
        assert_eq!(kept_file("notes"), "Milk\nBread!");
        // the countdown: a name, the next month, a day, and Enter
        click(Kind::Countdown, 0);
        let (edit, panel) = editor::windows().unwrap();
        for c in "Release".encode_utf16() { SendMessageW(edit, WM_CHAR, c as usize, 0); }
        let k = dpi_of(at(Kind::Countdown)) as f32 / 96.0;
        let press = |x: f32, y: f32| SendMessageW(panel, WM_LBUTTONDOWN, 1, lp(((x + 13.0) * k) as i32, ((y + 13.0) * k) as i32));
        press(215.0, 62.0);
        press(123.0, 160.0); // the middle of the second or third week
        SendMessageW(edit, WM_KEYDOWN, 0x0D, 0);
        assert!(editor::windows().is_none() && IsWindow(panel) == 0);
        let ((date, name), now) = (until::parse(&kept_file("countdown")), data::now().date);
        let away = geom::day_number(date.unwrap()[0], date.unwrap()[1], date.unwrap()[2]) - geom::day_number(now[0], now[1], now[2]);
        assert!(name == "Release" && (1..=56).contains(&away), "{date:?}");
        // Esc leaves it as it was
        click(Kind::Countdown, 0);
        SendMessageW(editor::windows().unwrap().0, WM_CHAR, 'x' as usize, 0);
        SendMessageW(editor::windows().unwrap().0, WM_KEYDOWN, 0x1B, 0);
        assert_eq!(until::parse(&kept_file("countdown")), (date, name));
        // another city, and the photos of a folder one after the other
        assert!(!world::pick(5) && world::pick(world::FIRST));
        look(at(Kind::World), true);
        assert_eq!(SHOWN.with_borrow(|s| s[Kind::World as usize].as_ref().unwrap().4.cities.len()), 4);
        if let Ok(folder) = std::env::var("WIDGETS_PHOTOS") {
            keep(Kind::Photos, &folder);
            for _ in 0..2 {
                let before = photos::count();
                click(Kind::Photos, 0);
                for _ in 0..60 { if photos::count() == before { pump(50); } }
                assert!(photos::count() == before + 1);
            }
        }
        assert!(ASKED.take().is_empty());
        // the music card: its buttons, its line, and the rest of it for the player's window
        let h = at(Kind::Music);
        assert!(IsWindowVisible(h) != 0, "just asked for: it shows its place");
        assert!(!winrust_common::window_list::app_style(GetWindowLongW(h, GWL_EXSTYLE) as u32), "Win+D and Win+W leave it there");
        let tap = |x: f32, y: f32| {
            let k = dpi_of(h) as f32 / 96.0;
            let p = lp(((x + 13.0) * k) as i32, ((y + 13.0) * k) as i32);
            SendMessageW(h, WM_MOUSEMOVE, 0, p);
            SendMessageW(h, WM_LBUTTONDOWN, 1, p);
            SendMessageW(h, WM_LBUTTONUP, 0, p);
            pump(30);
        };
        tap(80.0, 80.0);
        assert!(ASKED.take().is_empty(), "no track, no player");
        music::invent(None);
        for (x, y) in [(196.0, 125.0), (244.0, 125.0), (292.0, 125.0), (200.0, 80.0), (80.0, 80.0)] { tap(x, y); }
        assert_eq!(music::SENT.take(), [0, 1, 2, 9]);
        assert_eq!(ASKED.take(), [(h as usize, 1)]);
        // no music any more: gone after a while, and back with the next track, below the other windows
        beat(h); // it plays: the count begins anew
        SendMessageW(h, WM_MOUSELEAVE, 0, 0);
        *winrust_common::media::MEDIA.lock().unwrap() = None;
        for _ in 0..29 { beat(h); }
        assert!(IsWindowVisible(h) != 0);
        beat(h);
        beat(h);
        assert!(IsWindowVisible(h) == 0);
        refresh();
        assert!(IsWindowVisible(h) == 0);
        music::invent(None);
        beat(h);
        assert!(IsWindowVisible(h) != 0 && seen(h));
        // at the start of the PC it waits for music
        *winrust_common::media::MEDIA.lock().unwrap() = None;
        READY.set(false);
        pick(FIRST + Kind::Music as usize);
        sync(desk);
        READY.set(false);
        pick(FIRST + Kind::Music as usize);
        sync(desk);
        assert!(!at(Kind::Music).is_null() && IsWindowVisible(at(Kind::Music)) == 0);
        // another size: it stands on other cells, shows itself anew, and keeps clear of the others
        for k in ALL { if at(k).is_null() { pick(FIRST + k as usize); } }
        sync(desk);
        music::invent(None);
        beat(at(Kind::Music));
        for size in [Size::Large, Size::Small, Size::Medium] {
            for k in [Kind::Clock, Kind::Music] {
                store::resize(k, size);
                sync(desk);
                let (h, b) = (at(k), CARDS.with_borrow(|c| c[k as usize].block.clone().unwrap()));
                let cells = draw::cells(size);
                assert_eq!((b.rect[2] - b.rect[0], b.rect[3] - b.rect[1]), (cells.0 * b.cell.0, cells.1 * b.cell.1), "{k:?} {size:?}");
                let (r, side) = (card(h), draw::size(size));
                let z = dpi_of(h) as f32 / 96.0;
                assert!(((r[2] - r[0]) as f32 - side.0 as f32 * z).abs() < 4.0 && ((r[3] - r[1]) as f32 - side.1 as f32 * z).abs() < 4.0, "{k:?} {size:?} {r:?}");
                assert_eq!(store::load()[k as usize].at, Some((b.rect[0], b.rect[1])));
            }
            let cards: Vec<_> = ALL.iter().filter(|&&k| !at(k).is_null()).map(|&k| card(at(k))).collect();
            for (i, a) in cards.iter().enumerate() {
                assert!(cards[i + 1..].iter().all(|b| a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1]), "{cards:?}");
            }
        }
        // a screen that is gone: the card comes to the main one, its own place stays written down
        pick(FIRST);
        sync(desk);
        store::place(Kind::Clock, (-90_000, 50));
        pick(FIRST);
        sync(desk);
        assert!(seen(at(Kind::Clock)));
        assert_eq!(store::load()[0].at, Some((-90_000, 50)));
        let t = std::time::Instant::now();
        for _ in 0..50 { look(at(Kind::Clock), true); }
        println!("one drawing: {:?}", t.elapsed() / 50);
    }

}

/// Real icons on a real list: a card takes free cells, icons give way to one that is put on them, and come home after it.
#[test]
#[ignore = "needs WIDGETS_LIVE and an APPDATA of its own"]
fn icons_and_widgets_keep_apart() {
    if std::env::var_os("WIDGETS_LIVE").is_none() { return }
    unsafe {
        gdiplus();
        ui::init_scale();
        let dir = std::path::PathBuf::from(std::env::var("APPDATA").unwrap());
        for f in [r"WinRust\widgets.txt", r"rust-explorer\desktop-icons.txt"] { let _ = std::fs::remove_file(dir.join(f)); }
        let desk = CreateWindowExW(WS_EX_NOACTIVATE, w("STATIC").as_ptr(), null(), WS_POPUP | WS_VISIBLE, 0, 0, 4000, 1500, null_mut(), null_mut(), null_mut(), null());
        let l = CreateWindowExW(0, w("SysListView32").as_ptr(), null(), WS_CHILD | WS_VISIBLE | crate::desk::LIST_VIEW, 0, 0, 4000, 1500, desk, null_mut(), null_mut(), null());
        let n = 40;
        crate::ST.with_borrow_mut(|st| {
            st.list = l;
            st.rows = (0..n).map(|i| crate::Row { display_date: None, name: format!("icon {i}"), dir: false, size: 0, time: 0, icon: -1, thumb: -2, hdr: false, grp: -1 }).collect();
        });
        desk::fill(l, n);
        let icons = || { let g = Grid::whole(l); let c = desk::icon_cells(l, &g); assert_eq!(c.len(), n, "two icons on one cell"); c };
        let apart = || {
            let on = icons();
            for b in CARDS.with_borrow(|c| c.iter().filter_map(|c| c.block.clone()).collect::<Vec<_>>()) {
                let r = b.rect;
                assert!(on.iter().all(|c| c.0 + b.cell.0 <= r[0] || r[2] <= c.0 || c.1 + b.cell.1 <= r[1] || r[3] <= c.1), "{r:?} {on:?}");
            }
        };
        let home = icons();
        for k in ALL { pick(FIRST + k as usize); }
        sync(desk);
        apart();
        assert_eq!(icons(), home, "a new widget moves no icon");
        // dragged over the icons it only ever stands beside them
        let h = CARDS.with_borrow(|c| c[0].h) as HWND;
        let lp = |x: i32, y: i32| (y << 16 | x & 0xFFFF) as LPARAM;
        let t = std::time::Instant::now();
        for step in 0..60 {
            let mut o = POINT { x: 60, y: 60 };
            if step == 0 { SendMessageW(h, WM_LBUTTONDOWN, 1, lp(60, 60)); }
            o.x = 2300 - step * 39;
            o.y = 60 + step * 5;
            ScreenToClient(h, &mut o);
            SendMessageW(h, WM_MOUSEMOVE, 1, lp(o.x, o.y));
            apart();
        }
        println!("one step of a drag: {:?}", t.elapsed() / 60);
        SendMessageW(h, WM_LBUTTONUP, 0, 0);
        assert_eq!(icons(), home);
        // a place right on the first icons, as an older file may have it: they go beside it
        pick(FIRST);
        sync(desk);
        store::place(Kind::Clock, (0, 0));
        pick(FIRST);
        sync(desk);
        apart();
        assert!(icons() != home && CARDS.with_borrow(|c| c[0].block.clone().unwrap().rect[..2] == [0, 0]));
        // and come home when it is gone
        pick(FIRST);
        sync(desk);
        assert_eq!(icons(), home);
        DestroyWindow(desk);
    }
}
