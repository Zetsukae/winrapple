//! Windows' "Animation effects" switch (Settings -> Accessibility -> Visual effects), read through
//! SPI_GETCLIENTAREAANIMATION. Every self-drawn WinRust animation follows it, as wintools always did: when it is off,
//! hover and press highlights, slides, fades and the island's spring jump straight to their end state. Settings has a switch
//! of its own next to it (%ProgramData%\WinRust\animations.txt), which leaves Windows and the other programs as they are.
//!
//! The value is cached for about a second, like the language file: painters may ask once per frame and button without
//! a system call each time, and a change in Settings shows up on the next frames.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

static ON: AtomicBool = AtomicBool::new(true);
static READ_AT: AtomicU64 = AtomicU64::new(0);

/// Whether animations are on, in Windows and in Settings.
pub fn enabled() -> bool {
    use windows_sys::Win32::System::SystemInformation::GetTickCount64;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};
    let now = unsafe { GetTickCount64() };
    let at = READ_AT.load(Relaxed);
    if at == 0 || now.saturating_sub(at) >= 1000 {
        let mut on = 1i32;
        unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&mut on as *mut i32).cast(), 0) };
        ON.store(on != 0 && wanted(), Relaxed);
        READ_AT.store(now, Relaxed);
    }
    ON.load(Relaxed)
}

const FILE: &str = "animations.txt";

/// The switch in Settings: on unless it was turned off.
pub fn wanted() -> bool {
    crate::style::read_file(FILE).is_none_or(|s| s.trim() != "0")
}

pub fn set_wanted(on: bool) -> std::io::Result<()> {
    crate::style::write_file(FILE, if on { "1" } else { "0" })?;
    READ_AT.store(0, Relaxed);
    Ok(())
}

// ---- one feel for every program: how fast a highlight comes and goes, and what a held button looks like ----

pub const HOVER_IN_MS: f32 = 80.0;
pub const HOVER_OUT_MS: f32 = 160.0;
/// A released button lets go of its darker look in this time.
pub const RELEASE_MS: f32 = 180.0;

/// A hover value `v` (0..1) `dt` ms later, on its way to `on`.
pub fn hover_toward(v: f32, on: bool, dt: f32) -> f32 {
    if on { (v + dt / HOVER_IN_MS).min(1.0) } else { (v - dt / HOVER_OUT_MS).max(0.0) }
}

/// Fast start, soft landing.
pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Whether the left button is down, as far as this thread's messages say.
pub fn held() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_LBUTTON};
    unsafe { GetKeyState(VK_LBUTTON as i32) < 0 }
}

/// How pressed a button still looks `ms` after it was let go: 1 to 0.
pub fn release(ms: f32) -> f32 {
    if enabled() { 1.0 - ease_out(ms / RELEASE_MS) } else { 0.0 }
}

/// The fill of a button that is held (`p` 1) or was just let go: darker.
pub fn pressed(fill: u32, p: f32) -> u32 {
    let k = if crate::style::style().light() { 0.12 } else { 0.24 };
    crate::style::mix(fill, 0, k * p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_highlight_comes_faster_than_it_goes_and_never_overshoots() {
        assert_eq!((hover_toward(0.0, true, 40.0), hover_toward(1.0, false, 40.0)), (0.5, 0.75));
        assert_eq!((hover_toward(0.9, true, 50.0), hover_toward(0.1, false, 50.0)), (1.0, 0.0));
    }

    #[test]
    fn a_held_button_is_darker() {
        assert_eq!(pressed(0x808080, 0.0), 0x808080);
        assert!(pressed(0x808080, 1.0) & 0xFF < 0x78);
        assert_eq!(release(RELEASE_MS), 0.0);
    }
}
