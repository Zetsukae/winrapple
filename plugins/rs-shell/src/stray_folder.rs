//! Windows starts Explorer at sign-in although we replace it. Finding our desktop there already, it does not become the shell
//! but shows a folder window, as if somebody had opened it. That one window goes; folder windows opened later stay.
use crate::shell::{log, wide};
use std::{ptr, thread, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};

/// Only for a fresh sign-in: later nobody but the user opens such a window.
pub(crate) fn watch() {
    thread::spawn(|| {
        let explorers = |pid| winrust_common::proc::pids("explorer.exe").contains(&pid);
        if let Some(gone) = close_first("CabinetWClass", explorers, Duration::from_secs(30)) { log(&format!("folder window of the sign-in Explorer closed: {gone}")); }
    });
}

/// Closes the first window of `class` that comes within `time` in a process of `ours`. None: none came; false: it stayed.
fn close_first(class: &str, ours: impl Fn(u32) -> bool, time: Duration) -> Option<bool> {
    let (class, end) = (wide(class), Instant::now() + time);
    let mut found: HWND = ptr::null_mut();
    let mut asked: Option<Instant> = None;
    while Instant::now() < end {
        unsafe {
            if found.is_null() {
                let mut h = ptr::null_mut();
                loop {
                    h = FindWindowExW(ptr::null_mut(), h, class.as_ptr(), ptr::null());
                    let mut pid = 0;
                    if h.is_null() || { GetWindowThreadProcessId(h, &mut pid); ours(pid) } { break; }
                }
                found = h;
            }
            if !found.is_null() {
                if IsWindow(found) == 0 { return Some(true); }
                if IsWindowVisible(found) != 0 { ShowWindowAsync(found, SW_HIDE); } // at once, closing takes it a moment
                // still loading it may miss the first one
                if asked.is_none_or(|t| t.elapsed() >= Duration::from_millis(300)) { PostMessageW(found, WM_CLOSE, 0, 0); asked = Some(Instant::now()); }
            }
        }
        thread::sleep(Duration::from_millis(15));
    }
    if found.is_null() { return None; }
    unsafe { ShowWindowAsync(found, SW_SHOWNA) }; // it would not go: better seen than hidden for good
    Some(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_first_window_goes() {
        let class = format!("RsShellStray{}", std::process::id());
        let name = class.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        thread::spawn(move || unsafe {
            let name = wide(&name);
            let wc = WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), lpszClassName: name.as_ptr(), ..std::mem::zeroed() };
            RegisterClassW(&wc);
            // off every screen and never active
            let open = || CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, name.as_ptr(), ptr::null(), WS_POPUP | WS_VISIBLE, -30000, -30000, 50, 50, ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), ptr::null());
            thread::sleep(Duration::from_millis(60));
            let first = open();
            let mut m: MSG = std::mem::zeroed();
            while IsWindow(first) != 0 && winrust_common::msg::next(&mut m) { DispatchMessageW(&m); }
            tx.send(open() as isize).unwrap();
            while winrust_common::msg::next(&mut m) { DispatchMessageW(&m); }
        });
        assert_eq!(close_first(&class, |pid| pid == std::process::id(), Duration::from_secs(10)), Some(true));
        let second = rx.recv_timeout(Duration::from_secs(5)).unwrap() as HWND;
        thread::sleep(Duration::from_millis(500));
        assert!(unsafe { IsWindowVisible(second) } != 0, "one opened later stays");
        assert_eq!(close_first(&class, |_| false, Duration::from_millis(100)), None, "another program's window");
        assert!(unsafe { IsWindowVisible(second) } != 0);
    }
}
