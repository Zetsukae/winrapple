//! Windows' own snapping of a window dragged to an edge. While ours does it, that one is off: a window dragged by its title
//! had two previews. Only this part of Windows' snapping, and only for this session: the user's own choice stays in the
//! registry, untouched, and is what comes back.

use super::*;

const ACTIVE: u32 = 0x0090; // SPI_GETDOCKMOVING; the next number sets it, from uiParam

unsafe fn is_on() -> Option<bool> {
    let mut on = 0i32;
    (SystemParametersInfoW(ACTIVE, 0, (&raw mut on).cast(), 0) != 0).then_some(on != 0)
}

unsafe fn switch(on: bool) {
    if is_on().is_some_and(|now| now != on) {
        SystemParametersInfoW(ACTIVE + 1, on as u32, null_mut(), 0); // 0: nothing is saved
    }
}

fn chosen(saved: Option<String>) -> bool {
    saved.is_none_or(|s| s.trim() != "0")
}

/// Once a second: the switches in our settings can change, and Windows can read its own again.
pub(crate) unsafe fn sync() {
    if !super::window::drag_snap_off() {
        OURS.set(true);
        switch(false);
    } else if OURS.replace(false) {
        give_back();
    }
}

/// Back to what the user chose in Windows. Also for a bar that was killed (`--restore`).
pub(crate) unsafe fn give_back() {
    switch(chosen(winrust_common::reg::get_text(r"HKCU\Control Panel\Desktop", "DockMoving")));
}

thread_local! {
    static OURS: Cell<bool> = const { Cell::new(false) };
}

#[cfg(test)]
mod tests {
    #[test]
    fn windows_snapping_comes_back_unless_the_user_had_it_off() {
        assert!(super::chosen(None) && super::chosen(Some("1".into())));
        assert!(!super::chosen(Some("0".into())));
    }
}
