use super::*;

unsafe extern "system" fn plain(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, wp, lp) }
}

fn has_region(h: HWND) -> bool {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetWindowRgnBox(h, &mut r) != 0 }
}

#[test]
fn a_window_is_round_until_it_is_maximized_and_leaves_nothing_behind() {
    if crate::windows_build() < 22000 || crate::style::high_contrast() {
        return;
    }
    unsafe {
        let name = windows_sys::w!("rounded-test");
        let mut c: WNDCLASSW = std::mem::zeroed();
        c.lpfnWndProc = Some(plain);
        c.lpszClassName = name;
        RegisterClassW(&c);
        let h = CreateWindowExW(WS_EX_NOACTIVATE, name, name, WS_OVERLAPPEDWINDOW, 50, 50, 500, 300, null_mut(), null_mut(), null_mut(), null());
        round_window(h, 0xF7F5F5, 0, true);
        ShowWindow(h, SW_SHOWNOACTIVATE);
        assert!(has_region(h) && get(h).unwrap().edge.is_shown());
        assert_eq!(PtInRegion(edge::region(&place(h).seen, 18), 8, 1), 0);
        SetWindowPos(h, null_mut(), 60, 60, 640, 420, SWP_NOACTIVATE | SWP_NOZORDER);
        assert_eq!((get(h).unwrap().cut.0, get(h).unwrap().cut.1), (640, 420));
        // hiding the caption's own repaint must not hide the window
        SetWindowTextW(h, windows_sys::w!("new"));
        assert!(IsWindowVisible(h) != 0);
        ShowWindow(h, SW_MAXIMIZE);
        assert!(!has_region(h) && !get(h).unwrap().on);
        ShowWindow(h, SW_SHOWNOACTIVATE);
        assert!(has_region(h));
        // full screen takes the title bar away
        SetWindowLongW(h, GWL_STYLE, (WS_POPUP | WS_VISIBLE) as i32);
        assert!(!has_region(h));
        DestroyWindow(h);
        assert!(get(h).is_none());
    }
}
