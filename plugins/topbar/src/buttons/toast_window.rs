//! Keeps Windows' own notification pop-up out of sight while the cards of the Apple look take its place.
//!
//! Windows shows that window (ShellExperienceHost) for every message. The first time it is uncloaked and drawn into a
//! moment later; when more messages wait, it is shown again while it is still open, without being uncloaked. Hidden at
//! both moments, nothing of it is seen. No setting is changed and nothing has to be put back: Windows makes the window
//! visible again by itself for the next message, so without the bar its pop-ups are simply there.

use super::*;
use std::sync::atomic::AtomicIsize;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows_sys::Win32::UI::WindowsAndMessaging::{EVENT_OBJECT_DESTROY, EVENT_OBJECT_SHOW, EVENT_OBJECT_UNCLOAKED, OBJID_WINDOW, ShowWindowAsync, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS};

const HOST: &str = "ShellExperienceHost.exe";
const CLASS: &str = "Windows.UI.Core.CoreWindow";

/// Whether the pop-up is to be hidden now: the watching thread cannot read the bar's settings itself.
static WANTED: AtomicBool = AtomicBool::new(false);
/// The pop-up, once it was recognised: it is used again for the next messages.
static POPUP: AtomicIsize = AtomicIsize::new(0);

/// Whether our cards take the place of Windows' own: the Apple look, unless they are switched off.
pub(crate) fn ours(apple: bool, mode: ToastMode) -> bool {
    apple && mode != ToastMode::Off
}

/// Whether a window of the host is the pop-up: narrow, low and at a lower corner of the screen. Its name is in the
/// language of Windows, so it only counts where it is English. The host's other windows (the notification centre) are
/// as high as the screen, or a single pixel.
fn is_popup(title: &str, r: [i32; 4], mon: [i32; 4]) -> bool {
    let (w, h, mw, mh) = (r[2] - r[0], r[3] - r[1], mon[2] - mon[0], mon[3] - mon[1]);
    let narrow = w >= 200 && w * 2 < mw.max(1000);
    let low = h * 10 < mh * 6 && r[3] * 2 > mon[1] + mon[3] && r[3] <= mon[3] + 1;
    title == "New notification" || (narrow && low && (r[2] == mon[2] || r[0] == mon[0]))
}

unsafe fn recognised(hwnd: HWND) -> bool {
    let mut name = [0u16; 64];
    let n = GetClassNameW(hwnd, name.as_mut_ptr(), 64).max(0) as usize;
    if !name[..n].iter().copied().eq(CLASS.encode_utf16()) {
        return false;
    }
    if POPUP.load(Relaxed) == hwnd as isize {
        return true;
    }
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if !winrust_common::proc::exe_name(pid).is_some_and(|exe| exe.eq_ignore_ascii_case(HOST)) {
        return false;
    }
    let n = GetWindowTextW(hwnd, name.as_mut_ptr(), 64).max(0) as usize;
    let (mut r, mut mi): (RECT, MONITORINFO) = (zeroed(), zeroed());
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    GetWindowRect(hwnd, &mut r);
    GetMonitorInfoW(MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST), &mut mi);
    let sides = |r: RECT| [r.left, r.top, r.right, r.bottom];
    let yes = is_popup(&String::from_utf16_lossy(&name[..n]), sides(r), sides(mi.rcMonitor));
    if yes {
        POPUP.store(hwnd as isize, Relaxed);
    }
    yes
}

unsafe extern "system" fn shown(_: HWINEVENTHOOK, event: u32, hwnd: HWND, object: i32, _: i32, _: u32, _: u32) {
    if object != OBJID_WINDOW || hwnd.is_null() || !WANTED.load(Relaxed) {
        return;
    }
    // a window number is given out again after its window is gone
    if event == EVENT_OBJECT_DESTROY {
        let _ = POPUP.compare_exchange(hwnd as isize, 0, Relaxed, Relaxed);
    } else if recognised(hwnd) {
        ShowWindowAsync(hwnd, SW_HIDE); // never waits for the other program
    }
}

/// Called once a second by the bar: starts watching when our cards are the ones to show, on a thread of its own, so
/// that a busy bar does not leave the pop-up on the screen.
pub(crate) unsafe fn watch() {
    static ON: AtomicBool = AtomicBool::new(false);
    let wanted = ours(mac(), toast_mode_from_opt(opt(Opt::NoToasts))) && notif::readable();
    WANTED.store(wanted, Relaxed);
    crate::toast_acts::set_wanted(wanted);
    if !wanted || ON.swap(true, Relaxed) {
        return;
    }
    let started = crate::shared::spawn(|| unsafe {
        for e in [EVENT_OBJECT_DESTROY, EVENT_OBJECT_SHOW, EVENT_OBJECT_UNCLOAKED] {
            SetWinEventHook(e, e, null_mut(), Some(shown), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        }
        let mut m: MSG = zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&m);
        }
    });
    if !started {
        ON.store(false, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_popup_of_windows_is_hidden() {
        let mon = [0, 0, 2560, 1440];
        // as it was seen: empty, half open, open, and moved up for the next message
        for r in [[2164, 1440, 2560, 1440], [2164, 1397, 2560, 1397], [2164, 1397, 2560, 1440], [2164, 1288, 2560, 1440], [2164, 1233, 2560, 1385]] {
            for title in ["New notification", "Nouvelle notification", ""] {
                assert!(is_popup(title, r, mon), "{title} {r:?}");
            }
        }
        assert!(!is_popup("Notification Center", [2164, 0, 2560, 1440], mon));
        assert!(!is_popup("Windows Shell Experience Host", [0, 0, 1, 1], mon));
        assert!(!is_popup("Start", [0, 1440, 2560, 1440], mon));
        assert!(!is_popup("", [900, 1300, 1300, 1440], mon));
        assert!(!is_popup("", [2164, 0, 2560, 200], mon));
    }

    #[test]
    fn our_cards_take_over_only_in_the_apple_look_and_unless_switched_off() {
        assert!(ours(true, ToastMode::Auto) && ours(true, ToastMode::Always));
        assert!(!ours(true, ToastMode::Off) && !ours(false, ToastMode::Auto) && !ours(false, ToastMode::Always));
    }
}
