use super::*;

unsafe extern "system" fn plain(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, wp, lp) }
}

fn has_region(h: HWND) -> bool {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetWindowRgnBox(h, &mut r) != 0 }
}

#[test]
fn a_window_is_round_then_square_when_maximized_and_leaves_nothing_behind() {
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
        // maximized: square, without rim and shadow, the title bar still ours
        let (now, p) = (get(h).unwrap(), place(h));
        assert!(now.on && has_region(h) && !now.edge.is_shown());
        assert_eq!((now.cut.2, p.seen.top), (0, p.seen.left));
        ShowWindow(h, SW_SHOWNOACTIVATE);
        assert!(has_region(h) && get(h).unwrap().edge.is_shown());
        // full screen takes the title bar away
        SetWindowLongW(h, GWL_STYLE, (WS_POPUP | WS_VISIBLE) as i32);
        assert!(!has_region(h));
        DestroyWindow(h);
        assert!(get(h).is_none());
    }
}

/// Draws its own top, as Settings does.
unsafe extern "system" fn own_top(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_NCCALCSIZE && wp != 0 && IsZoomed(h) == 0 {
            let p = &mut *(lp as *mut NCCALCSIZE_PARAMS);
            let top = p.rgrc[0].top;
            DefWindowProcW(h, m, wp, lp);
            p.rgrc[0].top = top;
            return 0;
        }
        DefWindowProcW(h, m, wp, lp)
    }
}

#[test]
fn windows_old_title_bar_never_covers_a_round_window() {
    if crate::windows_build() < 22000 || crate::style::high_contrast() {
        return;
    }
    const BACK: u32 = 0x326496;
    unsafe {
        for (name, f) in [(windows_sys::w!("rounded-own"), own_top as unsafe extern "system" fn(_, _, _, _) -> _), (windows_sys::w!("rounded-bar"), plain)] {
            let mut c: WNDCLASSW = std::mem::zeroed();
            (c.lpfnWndProc, c.hbrBackground) = (Some(f), CreateSolidBrush(BACK));
            c.lpszClassName = name;
            RegisterClassW(&c);
            let h = CreateWindowExW(WS_EX_NOACTIVATE, name, windows_sys::w!(""), WS_OVERLAPPEDWINDOW, 50, 50, 500, 300, null_mut(), null_mut(), null_mut(), null());
            round_window(h, BACK, 0, true);
            ShowWindow(h, SW_SHOWNOACTIVATE);
            let look = |what: &str| {
                let mut m: MSG = std::mem::zeroed();
                while PeekMessageW(&mut m, h, 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&m);
                }
                UpdateWindow(h);
                let dc = GetWindowDC(h);
                for y in [3, 12, 22, 60] {
                    assert_eq!(GetPixel(dc, 200, y) & 0xFFFFFF, BACK, "{what}, row {y}");
                }
                ReleaseDC(h, dc);
            };
            look("shown");
            for k in 0..6 {
                SetWindowPos(h, null_mut(), 0, 0, 500 - k * 9, 300 + k * 9, SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER);
                look("resized");
            }
            for on in [1, 0, 1] {
                SendMessageW(h, WM_NCACTIVATE, on, 0);
                look("focus");
                windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(h, on as i32);
                look("enabled");
            }
            SetWindowTextW(h, windows_sys::w!(" "));
            look("title");
            SetWindowPos(h, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER | SWP_FRAMECHANGED);
            look("frame");
            RedrawWindow(h, null(), null_mut(), RDW_FRAME | RDW_INVALIDATE | RDW_UPDATENOW);
            look("redrawn");
            for away in [SW_MAXIMIZE, SW_SHOWMINNOACTIVE] {
                ShowWindow(h, away);
                ShowWindow(h, SW_SHOWNOACTIVATE);
                look("back");
            }
            DestroyWindow(h);
        }
    }
}
