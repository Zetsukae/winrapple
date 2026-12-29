//! Inter, the font of the Apple style. It is not installed in Windows: each program loads the file for itself.
use std::{path::PathBuf, sync::OnceLock};

pub const FILE: &str = "InterVariable.ttf";
/// The family name of the file's text cut, the same in GDI and in DirectWrite.
pub const FACE: &str = "Inter Variable Text";

/// Next to the program (a build), else in winrapple's own folder, where the installer puts it.
pub fn file() -> Option<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join(FILE)));
    [beside, Some(installed_file())].into_iter().flatten().find(|f| f.is_file())
}

pub fn installed_file() -> PathBuf {
    crate::install::home().join(FILE)
}

static FROM_MEMORY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// For the installer, which carries the font: its window shows it before anything is installed. Call it before the first text.
pub fn load_from(font: &'static [u8]) {
    let n = 0u32;
    let h = unsafe { windows_sys::Win32::Graphics::Gdi::AddFontMemResourceEx(font.as_ptr().cast(), font.len() as u32, std::ptr::null(), &n) };
    FROM_MEMORY.store(!h.is_null() && n > 0, std::sync::atomic::Ordering::Relaxed);
}

/// Loads the font for this process, once. False when there is no file.
pub fn load() -> bool {
    if FROM_MEMORY.load(std::sync::atomic::Ordering::Relaxed) {
        return true;
    }
    use windows_sys::Win32::Graphics::Gdi::{AddFontResourceExW, FR_PRIVATE};
    static LOADED: OnceLock<bool> = OnceLock::new();
    *LOADED.get_or_init(|| {
        let Some(f) = file() else { return false };
        let w: Vec<u16> = f.to_string_lossy().encode_utf16().chain([0]).collect();
        unsafe { AddFontResourceExW(w.as_ptr(), FR_PRIVATE, std::ptr::null()) > 0 }
    })
}
