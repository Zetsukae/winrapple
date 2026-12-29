//! Keeps Windows' own notification pop-up out of sight while the cards of the Apple look take its place.
//!
//! Windows shows that window (ShellExperienceHost) empty for every message and draws into it a tenth of a second later:
//! hidden at that moment, nothing of it is ever seen. No setting is changed and nothing has to be put back: Windows
//! makes the window visible again by itself for the next message, so without the bar its pop-ups are simply there.

use super::*;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows_sys::Win32::UI::WindowsAndMessaging::{EVENT_OBJECT_UNCLOAKED, OBJID_WINDOW, ShowWindowAsync, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS};

const HOST: &str = "ShellExperienceHost.exe";
const CLASS: &str = "Windows.UI.Core.CoreWindow";

/// Whether our cards take the place of Windows' own: the Apple look, unless they are switched off.
pub(crate) fn ours(apple: bool, mode: ToastMode) -> bool {
    apple && mode != ToastMode::Off
}

/// Whether a window of the host is the pop-up: as Windows opens it, a line without height along the lower edge of the
/// screen. Its name is in the language of Windows, so it only counts where it is English. The host's other windows
/// (the notification centre, the calendar) have their full height from the start.
fn is_popup(title: &str, r: [i32; 4], mon: [i32; 4], work: [i32; 4]) -> bool {
    let (w, h) = (r[2] - r[0], r[3] - r[1]);
    let wide = w >= 200 && w * 2 < (mon[2] - mon[0]).max(1000);
    let low = r[3] >= work[3] - 1 && r[3] <= mon[3] + 1;
    title == "New notification" || (h == 0 && wide && low && (r[2] == mon[2] || r[0] == mon[0]))
}

unsafe extern "system" fn shown(_: HWINEVENTHOOK, _: u32, hwnd: HWND, object: i32, _: i32, _: u32, _: u32) {
    if object != OBJID_WINDOW || hwnd.is_null() || !ours(mac(), toast_mode_from_opt(opt(Opt::NoToasts))) || !notif::readable() {
        return;
    }
    let mut name = [0u16; 64];
    let n = GetClassNameW(hwnd, name.as_mut_ptr(), 64).max(0) as usize;
    if String::from_utf16_lossy(&name[..n]) != CLASS {
        return;
    }
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if !winrust_common::proc::exe_name(pid).is_some_and(|exe| exe.eq_ignore_ascii_case(HOST)) {
        return;
    }
    let n = GetWindowTextW(hwnd, name.as_mut_ptr(), 64).max(0) as usize;
    let (mut r, mut mi): (RECT, MONITORINFO) = (zeroed(), zeroed());
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    GetWindowRect(hwnd, &mut r);
    GetMonitorInfoW(MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST), &mut mi);
    let sides = |r: RECT| [r.left, r.top, r.right, r.bottom];
    if is_popup(&String::from_utf16_lossy(&name[..n]), sides(r), sides(mi.rcMonitor), sides(mi.rcWork)) {
        ShowWindowAsync(hwnd, SW_HIDE); // never waits for the other program
    }
}

/// Starts watching for the pop-up, once. On the bar's thread: the calls arrive through its messages.
pub(crate) unsafe fn watch() {
    thread_local!(static ON: Cell<bool> = const { Cell::new(false) });
    if ON.get() || !ours(mac(), toast_mode_from_opt(opt(Opt::NoToasts))) {
        return;
    }
    let hook = SetWinEventHook(EVENT_OBJECT_UNCLOAKED, EVENT_OBJECT_UNCLOAKED, null_mut(), Some(shown), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
    ON.set(!hook.is_null());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_popup_of_windows_is_hidden() {
        let (mon, work) = ([0, 0, 2560, 1440], [0, 0, 2560, 1440]);
        let line = [2164, 1440, 2560, 1440];
        assert!(is_popup("New notification", line, mon, work));
        assert!(is_popup("Nouvelle notification", line, mon, work));
        assert!(is_popup("Neue Benachrichtigung", [2164, 1360, 2560, 1360], mon, [0, 0, 2560, 1360]));
        assert!(!is_popup("Notification Center", [2164, 0, 2560, 1440], mon, work));
        assert!(!is_popup("Windows Shell Experience Host", [0, 0, 1, 1], mon, work));
        assert!(!is_popup("Start", [0, 1440, 2560, 1440], mon, work));
        assert!(!is_popup("", [900, 1440, 1300, 1440], mon, work));
    }

    #[test]
    fn our_cards_take_over_only_in_the_apple_look_and_unless_switched_off() {
        assert!(ours(true, ToastMode::Auto) && ours(true, ToastMode::Always));
        assert!(!ours(true, ToastMode::Off) && !ours(false, ToastMode::Auto) && !ours(false, ToastMode::Always));
    }
}
