//! The buttons an app put on its message and the reply field: what a click does, and typing. The cards never take the
//! keyboard by themselves, only when somebody clicks "Reply" or the field, and give it back afterwards.

use super::*;
use super::draft::Draft;
use super::model::{ToastCard, ToastSource};
use super::wnd::{HOST, allow_card, present_card, tick_and_render};
use crate::toast_acts::{Kind, press};
use std::time::{Duration, SystemTime};
use windows_sys::Win32::UI::Input::Ime::{CFS_POINT, COMPOSITIONFORM, ImmGetContext, ImmReleaseContext, ImmSetCompositionWindow};

thread_local! {
    /// The card being typed on, and the window that had the keyboard before.
    static TYPING: Cell<Option<(u64, HWND)>> = const { Cell::new(None) };
    static SNOOZED: RefCell<Vec<(SystemTime, ToastCard)>> = const { RefCell::new(Vec::new()) };
}

unsafe fn redraw(hwnd: HWND) {
    HOST.with_borrow_mut(|h| h.dirty = true);
    tick_and_render(hwnd);
}

fn with_card<R>(uid: u64, f: impl FnOnce(&mut ToastCard) -> R) -> Option<R> {
    HOST.with_borrow_mut(|h| h.queue.visible.iter_mut().find(|c| c.uid == uid && !c.leaving).map(f))
}

fn with_draft<R>(uid: u64, f: impl FnOnce(&mut Draft) -> R) -> Option<R> {
    with_card(uid, |c| c.draft.as_mut().map(f)).flatten()
}

/// "Reply" or the field was clicked: the keyboard goes to the card.
pub(super) unsafe fn begin(hwnd: HWND, uid: u64) {
    if with_card(uid, |c| { c.feedback = None; c.draft.get_or_insert_default(); }).is_none() {
        return;
    }
    let before = match TYPING.get() {
        Some((_, w)) => w,
        None => GetForegroundWindow(),
    };
    TYPING.set(Some((uid, before)));
    redraw(hwnd);
    if GetForegroundWindow() != hwnd {
        winrust_common::fg::force(hwnd);
    }
}

/// Puts the caret where the field was clicked.
pub(super) unsafe fn point(hwnd: HWND, uid: u64, sx: i32) {
    let scale = SCALE.get().max(0.5);
    let at = HOST.with_borrow(|h| {
        let (c, slot) = h.queue.visible.iter().zip(h.last_layout.as_ref()?.cards.iter()).find(|(c, _)| c.uid == uid)?;
        let (_, m) = h.measures.get(&uid)?;
        super::field::caret_at(c.draft.as_ref()?, m, slot.target, sx, scale)
    });
    if let Some(at) = at {
        with_draft(uid, |d| d.point(at));
        redraw(hwnd);
    }
}

/// The keyboard goes back to where it was, unless another window took it already.
unsafe fn give_back(hwnd: HWND) {
    if let Some((_, before)) = TYPING.take() && GetForegroundWindow() == hwnd && IsWindow(before) != 0 {
        SetForegroundWindow(before);
    }
}

unsafe fn close(hwnd: HWND, uid: u64) {
    with_card(uid, |c| c.draft = None);
    give_back(hwnd);
    redraw(hwnd);
}

pub(super) unsafe fn send(hwnd: HWND, uid: u64) {
    let Some((button, text)) = with_card(uid, |c| Some((c.acts.reply.as_ref()?.button, c.draft.as_ref()?.text.trim().to_string()))).flatten() else { return };
    if !text.is_empty() && tell(uid, button, Some(text)) {
        give_back(hwnd);
        redraw(hwnd);
    }
}

/// False when the card still waits for the app's answer to the click before.
unsafe fn tell(uid: u64, button: usize, text: Option<String>) -> bool {
    let Some(card) = with_card(uid, |c| (!std::mem::replace(&mut c.busy, true)).then(|| c.clone())).flatten() else { return false };
    let ToastSource::App { notif_id, aumid } = &card.source else { return false };
    press(uid, *notif_id, aumid, &card.acts, button, text);
    true
}

/// One of the app's buttons was clicked.
pub(super) unsafe fn button(hwnd: HWND, uid: u64, i: usize) {
    let Some(card) = with_card(uid, |c| c.clone()) else { return };
    let Some(b) = card.acts.buttons.get(i) else { return };
    if matches!(b.kind, Kind::App | Kind::Link) {
        tell(uid, i, None);
        return;
    }
    if b.kind == Kind::Snooze {
        let due = SystemTime::now() + Duration::from_secs(card.acts.snooze_min as u64 * 60);
        SNOOZED.with_borrow_mut(|s| s.push((due, snoozed(&card))));
    }
    if let ToastSource::App { notif_id: id @ 1.., .. } = card.source {
        notif::dismiss(id);
    }
    HOST.with_borrow_mut(|h| h.queue.begin_dismiss(uid));
    redraw(hwnd);
}

/// The card as it comes back. Its message is gone from Windows' list by then, so it has no number any more.
fn snoozed(card: &ToastCard) -> ToastCard {
    let source = match &card.source {
        ToastSource::App { aumid, .. } => ToastSource::App { notif_id: 0, aumid: aumid.clone() },
        s => s.clone(),
    };
    let mut c = ToastCard::new(source, card.app.clone(), card.title.clone(), card.body.clone(), card.time.clone(), card.timeout_ms);
    c.acts = card.acts.clone();
    c
}

/// Whether the app took back the message of a card that waits for an answer (a call that ended, answered on the phone).
fn withdrawn(card: &ToastCard, listed: &[u32]) -> bool {
    matches!(card.source, ToastSource::App { notif_id: 1.., .. }) && !card.acts.buttons.is_empty() && !card.leaving && !card.busy && card.draft.is_none()
        && !matches!(card.source, ToastSource::App { notif_id, .. } if listed.contains(&notif_id))
}

/// Once a second: snoozed cards come back, and cards of messages that are gone leave.
pub(crate) unsafe fn second() {
    let now = SystemTime::now();
    let due = SNOOZED.with_borrow_mut(|s| {
        let (due, later) = std::mem::take(s).into_iter().partition::<Vec<_>, _>(|(at, c)| *at <= now && allow_card(c)); // else it waits for the end of the game or film
        *s = later;
        due
    });
    for (_, card) in due {
        present_card(card);
    }
    if !HOST.with_borrow(|h| h.queue.visible.iter().any(|c| !c.acts.buttons.is_empty())) {
        return;
    }
    let Some(listed) = notif::LIST.try_lock().ok().and_then(|l| Some(l.as_ref()?.iter().map(|n| n.id).collect::<Vec<_>>())) else { return };
    let (hwnd, gone) = HOST.with_borrow_mut(|h| {
        let mut gone = false;
        for c in h.queue.visible.iter_mut().filter(|c| withdrawn(c, &listed)) {
            (c.leaving, c.hovered, gone) = (true, false, true);
        }
        (h.hwnd, gone)
    });
    if gone {
        redraw(hwnd);
    }
}

unsafe fn key(hwnd: HWND, uid: u64, vk: u16) {
    let ctrl = GetKeyState(VK_CONTROL as i32) < 0 && GetKeyState(VK_MENU as i32) >= 0; // AltGr types characters
    let shift = GetKeyState(VK_SHIFT as i32) < 0;
    match vk {
        VK_ESCAPE => return close(hwnd, uid),
        VK_RETURN => return send(hwnd, uid),
        _ => {}
    }
    match (ctrl, vk as u8) {
        (true, b'A') => { with_draft(uid, Draft::select_all); }
        (true, b'C' | b'X') => {
            let text = with_draft(uid, |d| d.selected().to_string()).unwrap_or_default();
            if !text.is_empty() && hist::set_text(hwnd, &text) && vk as u8 == b'X' {
                with_draft(uid, |d| d.insert(""));
            }
        }
        (true, b'V') => {
            if let Some(text) = hist::get_text_capped(hwnd, 2000) {
                with_draft(uid, |d| d.insert(&text));
            }
        }
        _ => {
            if with_draft(uid, |d| d.key(vk, ctrl, shift)) != Some(true) {
                return;
            }
        }
    }
    redraw(hwnd);
}

/// The window of an input method (Chinese, Japanese) belongs at the caret.
unsafe fn place_input_method(hwnd: HWND, uid: u64) {
    let scale = SCALE.get().max(0.5);
    let at = HOST.with_borrow(|h| {
        let layout = h.last_layout.as_ref()?;
        let (c, slot) = h.queue.visible.iter().zip(layout.cards.iter()).find(|(c, _)| c.uid == uid)?;
        let (_, m) = h.measures.get(&uid)?;
        let (x, y) = super::field::caret_pos(c.draft.as_ref()?, m, slot.target, scale);
        Some(POINT { x: x - layout.bounds[0], y: y - layout.bounds[1] })
    });
    let ctx = ImmGetContext(hwnd);
    if let Some(at) = at && !ctx.is_null() {
        ImmSetCompositionWindow(ctx, &COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: at, rcArea: zeroed() });
    }
    if !ctx.is_null() {
        ImmReleaseContext(hwnd, ctx);
    }
}

/// The messages of the cards' window that belong to the reply. None: not ours.
pub(super) unsafe fn message(hwnd: HWND, msg: u32, wp: WPARAM) -> Option<LRESULT> {
    if msg == WM_SETCURSOR {
        let on_text = HOST.with_borrow(|h| matches!(h.hot, Some((_, super::model::CardAction::Field))));
        return on_text.then(|| { SetCursor(LoadCursorW(null_mut(), IDC_IBEAM)); 1 });
    }
    let (uid, _) = TYPING.get()?;
    match msg {
        WM_KEYDOWN => key(hwnd, uid, wp as u16),
        WM_CHAR => {
            // Ctrl+C and the like come as control characters too
            if wp >= 32 && wp != 127 {
                with_draft(uid, |d| d.character(wp as u16));
                redraw(hwnd);
            }
        }
        WM_IME_STARTCOMPOSITION => {
            place_input_method(hwnd, uid);
            return None;
        }
        WM_KILLFOCUS => {
            TYPING.set(None);
            // a text somebody began stays; an empty field makes room for the buttons again
            with_card(uid, |c| if c.draft.as_ref().is_some_and(|d| d.text.trim().is_empty()) { c.draft = None });
            redraw(hwnd);
        }
        _ => return None,
    }
    Some(0)
}

/// Whether the keyboard is on this card: only then its caret is drawn.
pub(super) fn typing(uid: u64) -> bool {
    TYPING.get().is_some_and(|(u, _)| u == uid)
}

#[cfg(test)]
pub(super) fn type_on(uid: u64) {
    TYPING.set(Some((uid, null_mut())));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toast_acts::{Acts, Button};

    fn card(id: u32) -> ToastCard {
        let mut c = ToastCard::new(ToastSource::App { notif_id: id, aumid: "a".into() }, "App".into(), "Call".into(), "Sam".into(), String::new(), 3_600_000);
        c.acts = Acts { buttons: vec![Button { label: "Answer".into(), args: "y".into(), kind: Kind::App }], ..Acts::default() };
        c
    }

    #[test]
    fn a_card_leaves_with_its_message_but_never_under_somebodys_hands() {
        assert!(!withdrawn(&card(5), &[4, 5]) && withdrawn(&card(5), &[4]));
        let mut c = card(5);
        c.draft = Some(Draft::default());
        assert!(!withdrawn(&c, &[]), "somebody is typing");
        let mut c = card(5);
        c.busy = true;
        assert!(!withdrawn(&c, &[]), "the click is on its way");
        let mut c = card(5);
        c.acts = Acts::default();
        assert!(!withdrawn(&c, &[]), "a plain card has its own time");
    }

    #[test]
    fn a_snoozed_card_comes_back_with_its_buttons_and_stays() {
        let mut c = card(5);
        (c.leaving, c.remaining_ms) = (true, 3.0);
        let back = snoozed(&c);
        assert_eq!((back.acts.buttons.len(), back.leaving, back.remaining_ms), (1, false, 3_600_000.0));
        assert!(!withdrawn(&back, &[]), "it is not in the list of Windows any more");
    }
}
