//! How app icons look on the desktop: without the shortcut arrow (also in folder windows, #3949) and, in the Apple style, all
//! with the same rounded shape. Both are on unless a marker file says no. File Explorer's menus and Settings switch them.
use std::{fs, path::{Path, PathBuf}, sync::OnceLock};
use windows_sys::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, PostMessageW, RegisterWindowMessageW};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look {
    NoArrows,
    Rounded,
}

/// The file that is there while the choice is off.
fn marker(look: Look) -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default())
        .join("rust-explorer")
        .join(if look == Look::NoArrows { "show-shortcut-arrows" } else { "own-icon-shapes" })
}

fn set_in(path: &Path, on: bool) -> bool {
    if on {
        return fs::remove_file(path).map_or_else(|e| e.kind() == std::io::ErrorKind::NotFound, |()| true);
    }
    path.parent().is_none_or(|d| fs::create_dir_all(d).is_ok()) && fs::write(path, "1").is_ok()
}

pub fn on(look: Look) -> bool {
    !marker(look).exists()
}

/// The message that makes every open File Explorer window and the desktop read the choices again.
pub fn msg() -> u32 {
    static MSG: OnceLock<u32> = OnceLock::new();
    *MSG.get_or_init(|| unsafe { RegisterWindowMessageW(windows_sys::w!("WinRustShortcutArrowsChanged")) })
}

/// Turns the choice over and tells the other windows; `from` is the window that repaints itself, or 0.
pub fn flip(look: Look, from: usize) -> bool {
    let done = set_in(&marker(look), !on(look));
    if done && msg() != 0 {
        unsafe { PostMessageW(HWND_BROADCAST, msg(), from, 0) };
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_is_on_until_its_marker_is_there() {
        assert_ne!(marker(Look::NoArrows), marker(Look::Rounded));
        let dir = std::env::temp_dir().join(format!("wr-desk-look-{}", std::process::id()));
        let path = dir.join("off");
        assert!(set_in(&path, true)); // nothing to remove is fine
        assert!(set_in(&path, false) && path.exists());
        assert!(set_in(&path, true) && !path.exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
