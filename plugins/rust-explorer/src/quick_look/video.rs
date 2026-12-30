//! The video on the card, played by Windows (MFPlay, like in winrapple Player) in a window of its own over the still picture:
//! the card is one drawn picture and can hold no other window. A click stops it and goes on, the card's line shows and moves the place.
#![allow(unsafe_op_in_unsafe_fn)]
use crate::{ui::sc, w};
use std::{cell::RefCell, ffi::c_void, mem::zeroed, path::Path, ptr::{null, null_mut}};
use windows::{Win32::{Media::MediaFoundation::*, System::Com::StructuredStorage::PROPVARIANT}, core::{BOOL, HRESULT, Interface, PCWSTR}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::*, UI::WindowsAndMessaging::*};

type Create = unsafe extern "system" fn(PCWSTR, BOOL, MFP_CREATION_OPTIONS, *mut c_void, windows::Win32::Foundation::HWND, *mut *mut c_void) -> HRESULT;

struct Playing { screen: isize, player: IMFPMediaPlayer, began: bool, at: (i64, i64) }
impl Drop for Playing {
    fn drop(&mut self) {
        unsafe {
            let _ = self.player.Shutdown();
            DestroyWindow(self.screen as HWND);
        }
    }
}

thread_local!(static NOW: RefCell<Option<Playing>> = const { RefCell::new(None) });

/// Windows without its media parts has no mfplay.dll: then the picture stays still.
unsafe fn create() -> Option<Create> {
    let dll = LoadLibraryExW(w("mfplay.dll").as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
    if dll.is_null() { return None; }
    GetProcAddress(dll, c"MFPCreateMediaPlayer".as_ptr() as *const u8).map(|p| std::mem::transmute::<unsafe extern "system" fn() -> isize, Create>(p))
}

/// Plays `path` over the card `card`, at `r` of the screen.
pub(super) unsafe fn start(card: HWND, path: &Path, r: RECT) {
    stop();
    let Some(create) = create() else { return };
    let (inst, class) = (GetModuleHandleW(null()), w("WinRappleQuickLookVideo"));
    let wc = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: inst, hCursor: LoadCursorW(null_mut(), IDC_ARROW), hbrBackground: GetStockObject(BLACK_BRUSH), lpszClassName: class.as_ptr(), ..zeroed() };
    RegisterClassW(&wc);
    let top = GetWindowLongW(card, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST;
    let (wide, high) = (r.right - r.left, r.bottom - r.top);
    let screen = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | top, class.as_ptr(), null(), WS_POPUP, r.left, r.top, wide, high, card, null_mut(), inst, null());
    if screen.is_null() { return; }
    SetWindowRgn(screen, CreateRoundRectRgn(0, 0, wide + 1, high + 1, sc(18), sc(18)), 0);
    let (url, mut raw) = (w(&path.to_string_lossy()), null_mut());
    let made = create(PCWSTR(url.as_ptr()), true.into(), MFP_OPTION_NONE, null_mut(), windows::Win32::Foundation::HWND(screen as _), &mut raw);
    if made.is_err() || raw.is_null() { DestroyWindow(screen); return; }
    let player = IMFPMediaPlayer::from_raw(raw);
    #[cfg(test)]
    let _ = player.SetMute(true);
    NOW.set(Some(Playing { screen: screen as isize, player, began: false, at: (0, 0) }));
}

pub(super) fn stop() { drop(NOW.take()); }

/// The card is at another place: `r` of the screen.
pub(super) unsafe fn place(r: RECT) {
    NOW.with_borrow(|n| if let Some(n) = n { SetWindowPos(n.screen as HWND, null_mut(), r.left, r.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); });
}

/// Looks at the player; whether the card has to be drawn again.
pub(super) unsafe fn tick() -> bool {
    NOW.with_borrow_mut(|n| {
        let Some(n) = n else { return false };
        let time = |v: windows::core::Result<PROPVARIANT>| v.ok().and_then(|v| i64::try_from(&v).ok()).unwrap_or(0);
        let at = (time(n.player.GetPosition(&MFP_POSITIONTYPE_100NS)), time(n.player.GetDuration(&MFP_POSITIONTYPE_100NS)));
        let state = n.player.GetState().unwrap_or(MFP_MEDIAPLAYER_STATE_EMPTY);
        if state == MFP_MEDIAPLAYER_STATE_PLAYING && at.0 > 0 && !n.began {
            n.began = true;
            ShowWindow(n.screen as HWND, SW_SHOWNOACTIVATE); // not earlier: it is black until the first picture
        } else if state == MFP_MEDIAPLAYER_STATE_STOPPED && n.began {
            n.began = false; // the end: the still picture again, a click starts anew
            ShowWindow(n.screen as HWND, SW_HIDE);
        }
        std::mem::replace(&mut n.at, at) != at
    })
}

/// A click on the picture.
pub(super) unsafe fn toggle() {
    NOW.with_borrow(|n| if let Some(n) = n {
        let _ = if n.player.GetState() == Ok(MFP_MEDIAPLAYER_STATE_PLAYING) { n.player.Pause() } else { n.player.Play() };
    });
}

/// Goes to the part `f` (0..1) of the video.
pub(super) unsafe fn seek(f: f32) {
    NOW.with_borrow(|n| if let Some(n) = n && n.at.1 > 0 {
        let to = (n.at.1 as f64 * f64::from(f.clamp(0.0, 1.0))) as i64;
        let _ = n.player.SetPosition(&MFP_POSITIONTYPE_100NS, &PROPVARIANT::from(to));
    });
}

/// Where it is and how long it is, in ms. None: nothing plays, or its length is not known.
pub(super) fn at() -> Option<(i64, i64)> {
    NOW.with_borrow(|n| n.as_ref().filter(|n| n.at.1 > 0).map(|n| (n.at.0.min(n.at.1) / 10_000, n.at.1 / 10_000)))
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_LBUTTONUP => { toggle(); 0 }
        WM_LBUTTONDBLCLK => { PostMessageW(GetWindow(h, GW_OWNER), super::WM_OPEN, 0, 0); 0 }
        WM_PAINT => {
            // the player draws the picture it stands at; a plain paint would leave it black
            NOW.with(|n| if let Ok(n) = n.try_borrow() && let Some(n) = n.as_ref() { let _ = n.player.UpdateVideo(); });
            ValidateRect(h, null());
            0
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
