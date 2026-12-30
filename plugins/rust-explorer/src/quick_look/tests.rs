use super::*;

/// QUICK_LOOK=folder with the files, QUICK_SHOT=folder for the pictures: a real list and a real card on it.
#[test]
#[ignore = "needs QUICK_LOOK, a folder with files to show"]
fn the_card_follows_the_selection() {
    use windows_sys::Win32::{Graphics::GdiPlus::*, UI::Controls::*};
    let Some(dir) = std::env::var_os("QUICK_LOOK").map(PathBuf::from) else { return };
    unsafe {
        let (mut tok, inp) = (0usize, GdiplusStartupInput { GdiplusVersion: 1, ..zeroed() });
        assert_eq!(GdiplusStartup(&mut tok, &inp, null_mut()), 0);
        ui::init_scale();
        let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        let owner = CreateWindowExW(WS_EX_NOACTIVATE, w("STATIC").as_ptr(), null(), WS_POPUP | WS_VISIBLE, 200, 100, 900, 600, null_mut(), null_mut(), null_mut(), null());
        let list = CreateWindowExW(0, w("SysListView32").as_ptr(), null(), WS_CHILD | WS_VISIBLE | LVS_REPORT | LVS_OWNERDATA, 0, 0, 900, 600, owner, null_mut(), null_mut(), null());
        SendMessageW(list, LVM_SETITEMCOUNT, names.len(), 0);
        crate::ST.with_borrow_mut(|st| {
            st.list = list;
            st.dir = dir.clone();
            st.rows = names.iter().map(|n| crate::Row { display_date: None, name: n.clone(), dir: dir.join(n).is_dir(), size: 0, time: 0, icon: -1, thumb: -2, hdr: false, grp: -1 }).collect();
        });
        let select = |i: isize, on: bool| {
            let it = LVITEMW { stateMask: LVIS_SELECTED | LVIS_FOCUSED, state: if on { LVIS_SELECTED | LVIS_FOCUSED } else { 0 }, ..zeroed() };
            SendMessageW(list, LVM_SETITEMSTATE, i as usize, &it as *const _ as isize);
        };
        let pump = |until: &dyn Fn() -> bool| {
            let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
            let mut m: MSG = zeroed();
            while !until() && std::time::Instant::now() < end {
                while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 { DispatchMessageW(&m); }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert!(until());
        };
        toggle(owner);
        assert_eq!(WND.get(), 0, "nothing is selected");
        LAST.set(0);
        select(0, true);
        toggle(owner);
        let h = WND.get() as HWND;
        assert!(!h.is_null());
        toggle(owner);
        assert_eq!(WND.get() as HWND, h, "a held key counts once");
        for (i, name) in names.iter().enumerate() {
            select(-1, false);
            select(i as isize, true); // as an arrow key does
            let t = std::time::Instant::now();
            pump(&|| SHOWN.with_borrow(|s| s.as_ref().is_some_and(|s| s.path == dir.join(name))));
            let (size, kind) = SHOWN.with_borrow(|s| { let s = s.as_ref().unwrap(); (s.card.size, match &s.got.body { load::Body::Picture(..) => "picture", load::Body::Text(..) => "text", load::Body::Icon(..) => "icon" }) });
            println!("{name}: {kind} {size:?} after {:?}", t.elapsed());
            let (mut r, a): (RECT, _) = (zeroed(), work(h));
            GetWindowRect(h, &mut r);
            assert!(r.left >= a.left && r.top >= a.top && r.right <= a.right && r.bottom <= a.bottom, "{name}");
            if SHOWN.with_borrow(|s| s.as_ref().unwrap().got.video) {
                let at = || video::at().map_or(0, |t| t.0);
                pump(&|| at() > 200);
                video::seek(0.5);
                pump(&|| at() > video::at().unwrap().1 / 2);
                video::toggle();
                pump(&|| { let was = at(); std::thread::sleep(std::time::Duration::from_millis(250)); at() == was });
                println!("video stands at {:?}", video::at());
                video::toggle();
                let was = at();
                pump(&|| at() > was);
            }
            if let Some(out) = std::env::var_os("QUICK_SHOT") {
                let c = SHOWN.with_borrow(|s| render(s.as_ref().unwrap())).unwrap();
                let mut file = Vec::from(*b"BM");
                let px = c.s.pixels();
                for v in [54 + 4 * px.len() as u32, 0, 54, 40, c.s.w as u32, (-c.s.h) as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { file.extend(v.to_le_bytes()); }
                px.iter().for_each(|p| file.extend(p.to_le_bytes()));
                std::fs::write(PathBuf::from(out).join(format!("{i}.bmp")), file).unwrap();
            }
            if kind == "text" {
                SendMessageW(h, WM_MOUSEWHEEL, (-120i32 as usize & 0xFFFF) << 16, 0);
                let (first, all, rows) = SHOWN.with_borrow(|s| { let s = s.as_ref().unwrap(); (s.first, if let load::Body::Text(l) = &s.got.body { l.len() } else { 0 }, s.card.rows) });
                assert_eq!(first, all.saturating_sub(rows).min(3));
            }
        }
        pump(&|| ALPHA.get() == 255);
        LAST.set(0);
        toggle(owner);
        assert_eq!(WND.get(), 0);
        pump(&|| IsWindow(h) == 0);
        assert!(SHOWN.with_borrow(|s| s.is_none()));
        // nothing selected any more, as after going to another folder: it closes by itself
        LAST.set(0);
        toggle(owner);
        select(-1, false);
        pump(&|| WND.get() == 0);
        assert!(!close());
        DestroyWindow(owner);
    }
}
