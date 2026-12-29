//! A picture of a panel of the Apple look with invented contents, for people; nothing appears on the screen.
//!   WINRUST_STYLE=mac WINRUST_APPEARANCE=light|dark PANEL_SHOT=out.bmp PANEL=cal|screens|cast|layouts|music|clip|emoji PANEL_ICONS=a.exe;b.exe
//!   cargo test -p topbar panel_picture -- --ignored

use super::*;
use windows_sys::Win32::UI::WindowsAndMessaging::PrivateExtractIconsW;

/// A panel without glass, written as a picture with its round corners.
pub(crate) unsafe fn flat(out: std::ffi::OsString, w: i32, h: i32, draw: impl Fn(HDC, RECT)) {
    let mut bi: BITMAPINFO = zeroed();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..zeroed() };
    let (dc, mut bits) = (CreateCompatibleDC(null_mut()), null_mut());
    let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    let old = SelectObject(dc, bmp as _);
    draw(dc, RECT { left: 0, top: 0, right: w, bottom: h });
    GdiFlush();
    let px = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
    crate::mac::round_panel::cut(px, w as usize, sc(crate::mac::round_panel::RADIUS) as f32, crate::mac::round_panel::rim());
    let mut file = vec![b'B', b'M'];
    for v in [54 + px.len() as i32, 0, 54, 40, w, -h, 0x20_0001, 0, px.len() as i32, 0, 0, 0, 0] { file.extend(v.to_le_bytes()); }
    file.extend_from_slice(px);
    std::fs::write(out, file).unwrap();
    SelectObject(dc, old);
    DeleteObject(bmp as _);
    DeleteDC(dc);
}

#[test]
#[ignore = "makes a picture for people, checks nothing"]
fn panel_picture() {
    let Some(out) = std::env::var_os("PANEL_SHOT") else { return };
    unsafe {
        let (mut tok, mut inp): (usize, crate::GdiplusStartupInput) = (0, zeroed());
        inp.GdiplusVersion = 1;
        assert_eq!(crate::GdiplusStartup(&mut tok, &inp, null_mut()), 0);
        winrust_common::style::load_private_fonts();
        init(GetModuleHandleW(null()));
        PREVIEW.store(true, Relaxed);
        let panel = std::env::var("PANEL").unwrap_or_default();
        if panel == "clip" || panel == "emoji" {
            let (w, h) = if panel == "clip" { crate::hist::picture_size() } else { crate::emoji::picture_size() };
            return flat(out, w, h, |dc, rc| if panel == "clip" { crate::hist::picture(dc, rc) } else { crate::emoji::picture(dc, rc) });
        }
        let _ = crate::liquid::PICTURE.set(out.into());
        let names = ["Serein", "Claude", "Files", "Unknown app"];
        TAPPS.with_borrow_mut(|list| {
            for (path, name) in std::env::var("PANEL_ICONS").unwrap_or_default().split(';').zip(names) {
                let (mut file, mut ic, mut id) = ([0u16; 260], null_mut(), 0u32);
                for (to, c) in file.iter_mut().take(259).zip(path.encode_utf16()) { *to = c; }
                PrivateExtractIconsW(file.as_ptr(), 0, 96, 96, &mut ic, &mut id, 1, 0);
                if !ic.is_null() { list.push(crate::TIcon { hwnd: null_mut(), uid: 0, guid: [0; 16], pid: 0, icon: ic, cb: 0, ver: 0, hidden: false, standard_tip: false, tip: String::new(), overflow_key: String::new(), key: name.into() }); }
            }
        });
        let kind = match panel.as_str() { "screens" => Kind::Screens, "cast" => Kind::Cast, "layouts" => Kind::Layouts, "music" => Kind::Music, _ => Kind::Cal };
        if kind == Kind::Cal { CAL.set((cal_today().0, cal_today().1)); }
        if kind == Kind::Music { music::invent(std::env::var_os("PANEL_COVER")); }
        toggle(kind);
        if let Some(n) = std::env::var("PANEL_OVER").ok().and_then(|v| v.parse().ok()).filter(|_| kind == Kind::Layouts) { OVER.set(Some(Act::Layout(n))); }
        if kind == Kind::Cal {
            let texts = [("HavocOG", "Help with what"), ("Pop-up fix pushed", "Both cards appear and nothing else is on the screen."), ("", "The copy is done: 24 items in Documents.")];
            let notes: Vec<_> = texts.iter().zip(names).enumerate().map(|(i, ((title, body), app))| {
                crate::notify_ui::record_toast_meta(i as u32 + 1, (*title).into(), (*body).into(), String::new());
                crate::notif::Note { id: i as u32 + 1, aumid: String::new(), app: app.into(), text: format!("{title} {body}") }
            }).chain([crate::notif::Note { id: 9, aumid: String::new(), app: names[3].into(), text: "One more".into() }]).collect();
            *crate::notif::LIST.lock().unwrap() = Some(notes);
            if std::env::var_os("PANEL_TYPED").is_some() {
                REM_TEXT.set("15:30 call mum".into());
                OVER.set(Some(Act::NoteOpen(2)));
            }
            refresh_calendar();
        }
        for _ in 0..3 {
            RedrawWindow(FH.get(), null(), null_mut(), RDW_INVALIDATE | RDW_UPDATENOW);
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        close_now();
    }
}

/// Opens the clipboard and the emoji panel for real: they become round windows and are painted again when asked.
#[test]
#[ignore = "opens windows: run it on a desktop of its own"]
fn panels_without_glass_open_round() {
    unsafe {
        let pump = || for _ in 0..20 {
            let mut m: MSG = zeroed();
            while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 { DispatchMessageW(&m); }
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        for (class, open) in [("WinRustClipboard", (|| crate::hist::show(null_mut(), 0)) as fn()), ("topbar_emoji", || crate::emoji::show())] {
            open();
            let hw = FindWindowW(wide(class).as_ptr(), null());
            assert!(!hw.is_null(), "{class} opens");
            RedrawWindow(hw, null(), null_mut(), RDW_INVALIDATE | RDW_UPDATENOW);
            assert_eq!(GetWindowLongPtrW(hw, GWL_EXSTYLE) & WS_EX_LAYERED as isize != 0, crate::mac(), "{class}");
            InvalidateRect(hw, null(), 0);
            pump();
            assert_eq!(GetUpdateRect(hw, null_mut(), 0), 0, "{class} is painted again");
            println!("{class} ok, visible {}", IsWindowVisible(hw));
            open(); // the same key closes it
            pump();
            assert!(!crate::hist::is_open() && !crate::emoji::is_open());
        }
    }
}
