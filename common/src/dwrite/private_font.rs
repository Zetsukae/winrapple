//! DirectWrite knows only the fonts installed in Windows. Inter is loaded by each program for itself, so it is handed over here.
use crate::style::inter;
use windows::Win32::Graphics::DirectWrite::{IDWriteFactory, IDWriteFactory5, IDWriteFontCollection};
use windows::core::{HSTRING, Interface, Result};

/// The collection `face` is in: None is Windows' own.
pub(super) fn collection(dw: &IDWriteFactory, face: &str) -> Option<IDWriteFontCollection> {
    if face != inter::FACE {
        return None;
    }
    let file = inter::file()?;
    thread_local! { static INTER: std::cell::OnceCell<Option<IDWriteFontCollection>> = const { std::cell::OnceCell::new() }; }
    let load = || -> Result<IDWriteFontCollection> {
        unsafe {
            let dw: IDWriteFactory5 = dw.cast()?;
            let set = dw.CreateFontSetBuilder()?;
            set.AddFontFile(&dw.CreateFontFileReference(&HSTRING::from(file.as_path()), None)?)?;
            dw.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)?.cast()
        }
    };
    INTER.with(|c| c.get_or_init(|| load().ok()).clone())
}
