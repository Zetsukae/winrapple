//! A picture of a panel of the Apple look with invented contents, for people; nothing appears on the screen.
//!   WINRUST_STYLE=mac WINRUST_APPEARANCE=light|dark PANEL_SHOT=out.bmp PANEL=cal|screens PANEL_ICONS=a.exe;b.exe
//!   cargo test -p topbar panel_picture -- --ignored

use super::*;
use windows_sys::Win32::UI::WindowsAndMessaging::PrivateExtractIconsW;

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
        let kind = if std::env::var("PANEL").is_ok_and(|p| p == "screens") { Kind::Screens } else { Kind::Cal };
        if kind == Kind::Cal { CAL.set((cal_today().0, cal_today().1)); }
        toggle(kind);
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
