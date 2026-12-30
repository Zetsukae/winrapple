//! Dragging icons in the Apple look: our picture under the pointer, and no caption beside it.
use std::{ffi::c_void, path::PathBuf};
use windows::{Win32::{Foundation::*, Graphics::Gdi::{DeleteObject, HBITMAP}, System::{Com::*, Ole::*, SystemServices::{MK_LBUTTON, MK_RBUTTON, MODIFIERKEYS_FLAGS}}, UI::{Shell::*, WindowsAndMessaging::{IDC_ARROW, LoadCursorW, SetCursor}}}, core::*};
use crate::desk::carry::Picture;

/// Holds what is dragged for as long as this button is down.
#[implement(IDropSource)]
struct Hand(MODIFIERKEYS_FLAGS);

impl IDropSource_Impl for Hand_Impl {
    fn QueryContinueDrag(&self, esc: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        let other = if self.0 == MK_LBUTTON { MK_RBUTTON } else { MK_LBUTTON };
        if esc.as_bool() || keys.contains(other) { DRAGDROP_S_CANCEL } else if keys.contains(self.0) { S_OK } else { DRAGDROP_S_DROP }
    }

    fn GiveFeedback(&self, effect: DROPEFFECT) -> HRESULT {
        if effect != DROPEFFECT_MOVE { return DRAGDROP_S_USEDEFAULTCURSORS; }
        unsafe { SetCursor(LoadCursorW(None, IDC_ARROW).ok()) };
        S_OK
    }
}

/// `drag` with `picture` under the pointer, `right`: with the right button. Not through SHDoDragDrop: that adds a caption.
pub fn carry(h: *mut c_void, picture: Picture, paths: &[PathBuf], right: bool) -> Result<()> {
    unsafe {
        let data = super::drop_util::drag_data(HWND(h), paths);
        let shown = data.as_ref().map_err(Clone::clone).and_then(|d| show(d, &picture));
        if shown.is_err() { let _ = DeleteObject(HBITMAP(picture.bmp).into()); } // else it is the helper's
        let mut done = DROPEFFECT_NONE;
        DoDragDrop(&data?, &IDropSource::from(Hand(if right { MK_RBUTTON } else { MK_LBUTTON })), DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK, &mut done).ok()
    }
}

unsafe fn show(data: &IDataObject, p: &Picture) -> Result<()> {
    unsafe {
        let helper: IDragSourceHelper = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER)?;
        let image = SHDRAGIMAGE { sizeDragImage: SIZE { cx: p.side, cy: p.side }, ptOffset: POINT { x: p.hand.0, y: p.hand.1 }, hbmpDragImage: HBITMAP(p.bmp), crColorKey: COLORREF(u32::MAX) };
        helper.InitializeFromBitmap(&image, data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letting_go_drops_and_esc_or_the_other_button_cancels() {
        let s = IDropSource::from(Hand(MK_LBUTTON));
        let ask = |esc: bool, keys| unsafe { s.QueryContinueDrag(esc, keys) };
        assert_eq!(ask(false, MK_LBUTTON), S_OK);
        assert_eq!(ask(false, MODIFIERKEYS_FLAGS(0)), DRAGDROP_S_DROP);
        assert_eq!([ask(true, MK_LBUTTON), ask(false, MK_LBUTTON | MK_RBUTTON)], [DRAGDROP_S_CANCEL; 2]);
        let r = IDropSource::from(Hand(MK_RBUTTON));
        let ask_right = |keys| unsafe { r.QueryContinueDrag(false, keys) };
        assert_eq!([ask_right(MK_RBUTTON), ask_right(MODIFIERKEYS_FLAGS(0)), ask_right(MK_LBUTTON | MK_RBUTTON)], [S_OK, DRAGDROP_S_DROP, DRAGDROP_S_CANCEL]);
        assert_eq!(unsafe { s.GiveFeedback(DROPEFFECT_COPY) }, DRAGDROP_S_USEDEFAULTCURSORS, "a copy keeps its plus");
    }

    #[test]
    fn windows_takes_the_picture() {
        unsafe {
            OleInitialize(None).unwrap();
            let file = std::env::temp_dir().join(format!("wr-carry-{}.txt", std::process::id()));
            std::fs::write(&file, b"x").unwrap();
            let data = super::super::drop_util::drag_data(HWND::default(), std::slice::from_ref(&file)).unwrap();
            let bmp = crate::desk_icons::pixels_to_hbitmap(&vec![0x8080_0000; 64 * 64], 64);
            let shown = show(&data, &Picture { bmp, side: 64, hand: (30, 40) });
            drop(data);
            std::fs::remove_file(file).unwrap();
            OleUninitialize();
            shown.unwrap();
        }
    }
}
