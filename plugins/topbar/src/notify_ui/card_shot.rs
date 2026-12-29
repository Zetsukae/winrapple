//! A picture of the Apple look's cards over a drawn wallpaper, for people; nothing appears on the screen.
//!   WINRUST_APPEARANCE=light|dark CARD_SHOT=out.bmp CARD_ICONS=a.exe;b.exe cargo test -p topbar card_picture -- --ignored
use super::*;
use super::anim::ShapeFrame;
use super::card::CardFonts;
use super::draw::{CardTheme, RenderCard, with_stack_rgba};
use super::model::{ToastCard, ToastSource};
use super::place::{AnchorInput, BarEdge, NotifySide, PresentMode, card_width, stack_rects};
use windows_sys::Win32::UI::WindowsAndMessaging::PrivateExtractIconsW;

#[test]
#[ignore = "makes a picture for people, checks nothing"]
fn card_picture() {
    let Some(out) = std::env::var_os("CARD_SHOT") else { return };
    unsafe {
        let (mut tok, mut inp): (usize, crate::GdiplusStartupInput) = (0, zeroed());
        inp.GdiplusVersion = 1;
        assert_eq!(crate::GdiplusStartup(&mut tok, &inp, null_mut()), 0);
        let scale = 2.0;
        let icons: Vec<Option<HICON>> = std::env::var("CARD_ICONS").unwrap_or_default().split(';').map(|p| {
            let (mut name, mut ic, mut id) = ([0u16; 260], null_mut(), 0u32);
            for (to, c) in name.iter_mut().take(259).zip(p.encode_utf16()) { *to = c; }
            PrivateExtractIconsW(name.as_ptr(), 0, 96, 96, &mut ic, &mut id, 1, 0);
            (!ic.is_null()).then_some(ic)
        }).collect();
        let app = |title: &str, body: &str| ToastCard::new(ToastSource::App { notif_id: 1, aumid: "a".into() }, title.into(), title.into(), body.into(), String::new(), 6000);
        let mut cards = [
            app("Files", "The copy is done: 24 items in Documents."),
            app("Calendar", "Dinner with Sam at 19:30, at the place next to the station. Bring the keys, the train tickets and the book you wanted to give back."),
            ToastCard::new(ToastSource::LowBattery { pct: 12 }, String::new(), "Low battery".into(), "12% left".into(), String::new(), 6000),
            ToastCard::new(ToastSource::ScreenshotSaved { path: "a.png".into(), size: String::new(), video: false }, String::new(), "Screenshot saved".into(), "Pictures, 1920 × 1080".into(), String::new(), 6000),
        ];
        if std::env::var_os("CARD_CHAT").is_some() {
            use crate::toast_acts::{Acts, Button, Kind, Reply};
            let b = |l: &str, kind| Button { label: l.into(), args: String::new(), kind };
            let chat = || Acts { buttons: vec![b("Reply", Kind::App), b("Like", Kind::App), b("Mute for an hour", Kind::App)], reply: Some(Reply { id: "t".into(), hint: "Message Sam".into(), button: 0 }), ..Acts::default() };
            cards = [app("Sam", "Are we still on for dinner tonight?"), app("Sam", "I can be there at 19:30."), app("Sam", "Bring the keys!"), app("Team meeting", "Starts in 15 minutes")];
            for c in &mut cards[..3] { c.acts = chat(); }
            cards[1].draft = Some(super::draft::Draft::default());
            let mut d = super::draft::Draft::default();
            d.insert("Yes, see you there. I will take the train at seven, 🙂 and bring them with me");
            if std::env::var_os("CARD_SHORT").is_some() { d.select_all(); d.insert("See you there"); d.key(windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_LEFT, true, true); }
            cards[2].draft = Some(d);
            cards[3].acts.buttons = vec![b("", Kind::Snooze), b("", Kind::Dismiss)];
            super::reply::type_on(3);
        }
        for (i, c) in cards.iter_mut().enumerate() { c.uid = i as u64 + 1; }
        cards[1].hovered = true;
        let (w, h) = (900, 860);
        let area = [0, 0, w, h];
        let anchor = AnchorInput { mon: area, work: area, bar: area, bar_visible: true, edge: BarEdge::Bottom, mode: PresentMode::Floating, side: NotifySide::Right, scale, square: false, dock_r: 0.0, card_r: 14.0 }.at_top_corner(super::apple::ROUND);
        let screen = GetDC(null_mut());
        let fonts = CardFonts::new(scale);
        let cw = card_width(w, scale);
        let sizes: Vec<_> = cards.iter().map(|c| super::apple::measure(screen, &fonts, c, cw, scale)).collect();
        ReleaseDC(null_mut(), screen);
        let lay = stack_rects(&anchor, &sizes.iter().map(|m| m.height).collect::<Vec<_>>(), 0);
        let wall: Vec<u32> = (0..w * h).map(|i| {
            let (x, y) = (i % w, i / w);
            let ring = (x - 500) * (x - 500) + (y - 420) * (y - 420) < 200 * 200;
            if ring { 0xF2A03C } else if (x + y) / 90 % 2 == 0 { 0x2F6FD0 } else { 0x5B3FA8 }
        }).collect();
        super::frost::set(super::frost::Frost::new(area, &wall));
        let items: Vec<RenderCard<'_>> = cards.iter().zip(&sizes).zip(&lay.cards).enumerate().map(|(i, ((card, measure), slot))| RenderCard {
            card, measure, frame: ShapeFrame { shape: slot.target_shape, opacity: 1.0, content_alpha: 1.0 }, anchor: slot.anchor, target: slot.target, bridge: None, cap: None,
            thumb: None, app_icon: icons.get(i).copied().flatten(), hot: None, pressed: None, focused: false,
        }).collect();
        let mut px = wall;
        with_stack_rgba(&CardTheme::live(), scale, &items, None, lay.bounds, |c, bw, bh| {
            for y in 0..bh {
                for x in 0..bw {
                    let (tx, ty) = (x + lay.bounds[0], y + lay.bounds[1]);
                    if tx >= 0 && ty >= 0 && tx < w && ty < h {
                        let p = &mut px[(ty * w + tx) as usize];
                        *p = super::liquid_draw::over_pixel(*p | 0xFF00_0000, c[(y * bw + x) as usize]);
                    }
                }
            }
        });
        super::frost::set(None);
        let mut file = b"BM".to_vec();
        for v in [54 + w * h * 4, 0, 54, 40, w, -h, 32 << 16 | 1, 0, 0, 0, 0, 0, 0] { file.extend(v.to_le_bytes()); }
        for p in &px { file.extend(p.to_le_bytes()); }
        std::fs::write(out, file).unwrap();
    }
}

/// Runs the real window with a card through its whole life. By hand and on a desktop of its own only: it shows a window.
#[test]
#[ignore = "shows a window"]
fn a_card_slides_in_at_the_top_right_and_leaves_again() {
    if std::env::var_os("CARD_LIVE").is_none() || !mac() { return; }
    unsafe {
        let (mut tok, mut inp): (usize, crate::GdiplusStartupInput) = (0, zeroed());
        inp.GdiplusVersion = 1;
        assert_eq!(crate::GdiplusStartup(&mut tok, &inp, null_mut()), 0);
        let pump = |ms: u64| {
            let t0 = std::time::Instant::now();
            while t0.elapsed().as_millis() < ms as u128 {
                let mut m: MSG = zeroed();
                while PeekMessageW(&mut m, null_mut(), 0, 0, 1) != 0 { TranslateMessage(&m); DispatchMessageW(&m); }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        };
        let path = std::path::PathBuf::from("no-such-picture.png");
        super::wnd::present_card(ToastCard::new(ToastSource::ScreenshotSaved { path, size: String::new(), video: false }, String::new(), "Saved".into(), "a.png".into(), String::new(), 2500));
        let (hwnd, first) = super::wnd::HOST.with_borrow(|h| (h.hwnd, h.anims.values().next().unwrap().sample(std::time::Instant::now()).shape));
        assert!(!hwnd.is_null());
        pump(1500);
        let (rest, target) = super::wnd::HOST.with_borrow(|h| (h.anims.values().next().unwrap().sample(std::time::Instant::now()).shape, h.last_layout.as_ref().unwrap().cards[0].target));
        println!("from {first:?} to {rest:?}, monitor {:?}", barmon::rect());
        assert!(IsWindowVisible(hwnd) != 0 && first.x > rest.x, "comes in from the right");
        assert_eq!([rest.x.round() as i32, rest.y.round() as i32], [target[0], target[1]]);
        assert!(target[1] < barmon::rect()[1] + 60 && target[2] > barmon::rect()[2] - 60);
        super::frost::with(|f| assert!(f.is_some(), "the screen behind is there"));
        pump(3500);
        assert!(IsWindowVisible(hwnd) == 0, "gone when its time is over");
        super::frost::with(|f| assert!(f.is_none()));
    }
}

/// Sends silent messages through Windows, more than one at a time: our cards show them and Windows' own pop-up is never seen. By hand only, on
/// the real desktop (`TOAST_LIVE` is a script that sends the message): it shows a card, without mouse or focus.
#[test]
#[ignore = "shows a card on the screen"]
fn our_card_takes_the_place_of_the_popup_of_windows() {
    let Some(script) = std::env::var_os("TOAST_LIVE") else { return };
    if !mac() { return; }
    unsafe {
        let (mut tok, mut inp): (usize, crate::GdiplusStartupInput) = (0, zeroed());
        inp.GdiplusVersion = 1;
        assert_eq!(crate::GdiplusStartup(&mut tok, &inp, null_mut()), 0);
        crate::SCALE.set(1.0);
        notif::poll(true); // what is there already counts as seen
        let t0 = std::time::Instant::now();
        let (mut sent, mut cards, mut longest, mut polled) = (None, 0, 0.0f32, 0);
        let mut since: Option<std::time::Instant> = None;
        let popup = || FindWindowW(wide("Windows.UI.Core.CoreWindow").as_ptr(), wide("New notification").as_ptr());
        while t0.elapsed().as_secs() < 20 {
            let mut m: MSG = zeroed();
            while PeekMessageW(&mut m, null_mut(), 0, 0, 1) != 0 { TranslateMessage(&m); DispatchMessageW(&m); }
            if sent.is_none() && t0.elapsed().as_secs() >= 2 {
                assert!(notif::readable(), "Windows lets us read its messages");
                crate::buttons::watch_native_toasts();
                sent = Some(std::process::Command::new("powershell").args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(&script).spawn().unwrap());
            }
            let ms = t0.elapsed().as_millis();
            if sent.is_some() && ms / 250 != polled { polled = ms / 250; notif::poll(true); super::api::drain_and_show(); }
            let w = popup();
            let (mut r, mut cloaked): (RECT, u32) = (zeroed(), 0);
            GetWindowRect(w, &mut r);
            windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute(w, 14, &mut cloaked as *mut _ as _, 4);
            if !w.is_null() && IsWindowVisible(w) != 0 && cloaked == 0 && r.bottom > r.top { longest = longest.max(since.get_or_insert_with(std::time::Instant::now).elapsed().as_secs_f32() * 1000.0); } else { since = None; }
            cards = cards.max(super::wnd::HOST.with_borrow(|h| h.queue.visible.iter().filter(|c| c.title.starts_with("winrapple test")).count()));
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        sent.unwrap().wait().unwrap();
        println!("{cards} cards at once, the popup of Windows was open for {longest:.1} ms at most");
        assert!(cards >= 2 && longest < 12.0);
    }
}
