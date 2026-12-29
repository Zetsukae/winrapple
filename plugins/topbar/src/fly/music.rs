//! The dock's music controls: the cover, the track, where it is, and previous / play or pause / next. The icon that opens
//! them, and when they open by themselves, is in mac/music.rs.

use super::*;
use windows_sys::Win32::Graphics::GdiPlus::{GdipCreateBitmapFromStream, GdipDisposeImage, GpBitmap, GpImage};

const W: i32 = 316;
const PAD: i32 = 14;
const COVER: i32 = 64;
const LINE: i32 = PAD + COVER + 10; // the box one can click to jump, 16 high
const ROW: i32 = LINE + 18; // the buttons, the times beside them
const PLAY: i32 = 44;
const SKIP: i32 = 38;
const TRIES: u32 = 4; // a player may name the track before it has its cover

struct Art { key: String, img: *mut GpImage, tries: u32, at: u64 }
thread_local! { static ART: RefCell<Art> = const { RefCell::new(Art { key: String::new(), img: null_mut(), tries: 0, at: 0 }) }; }

pub(super) fn size() -> (i32, i32) { (W, ROW + PLAY + 10) }

fn cover_box() -> RECT { r(PAD, PAD, PAD + COVER, PAD + COVER) }
fn line_box() -> RECT { r(PAD, LINE, W - PAD, LINE + 16) }

fn rects_of(long: bool) -> Vec<(RECT, Act)> {
    let (mid, y) = (W / 2, ROW + PLAY / 2);
    let button = |cx: i32, s: i32, i: u8| (r(cx - s / 2, y - s / 2, cx + s / 2, y + s / 2), Act::Media(i));
    let mut v = vec![(r(PAD, PAD, W - PAD, PAD + COVER), Act::Player), button(mid - 54, SKIP, 0), button(mid, PLAY, 1), button(mid + 54, SKIP, 2)];
    if long { v.push((line_box(), Act::Seek)); }
    v
}

pub(super) fn rects() -> Vec<(RECT, Act)> {
    match crate::quick::MEDIA.lock().ok().and_then(|m| m.as_ref().map(|m| m.len > 0)) {
        Some(long) => rects_of(long),
        None => vec![],
    }
}

/// The part of the track that lies left of `x` (panel px).
pub(super) fn part(x: i32) -> f32 {
    let b = line_box();
    ((x - b.left) as f32 / (b.right - b.left) as f32).clamp(0.0, 1.0)
}

fn clock(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// Where a track is `now` (ms since 1970) that was at `pos` of `len` at the time `at`.
fn position(playing: bool, pos: i64, len: i64, at: u64, now: u64) -> i64 {
    (pos + if playing { now.saturating_sub(at) as i64 } else { 0 }).clamp(0, len)
}

/// Opens the controls over the icon of `dock` (the main one or another monitor's) without taking the focus.
pub(crate) unsafe fn peek_music(dock: HWND) {
    if is_open(Kind::Music) { return; }
    aim();
    open::show_without_focus(Kind::Music);
    to_dock(dock);
}

unsafe fn aim() {
    let bar = crate::BAR.load(Relaxed) as HWND;
    MENU_X.set(crate::tip_cx(&crate::bar_layout(bar), crate::MUSIC));
}

unsafe fn to_dock(dock: HWND) {
    if crate::second::is_bar(dock) {
        move_music(crate::second::music_cx(dock), dock, crate::at_top());
    }
}

pub(crate) unsafe fn toggle_music() {
    aim();
    toggle_click(Kind::Music);
}

/// Controls that opened for the pointer now stay until the next click elsewhere.
pub(crate) unsafe fn hold_music() { force_fg(FH.get()); }

/// The cover's picture, asked for when the track is new.
unsafe fn art() -> *mut GpImage {
    let Some(key) = crate::quick::cover::key() else { return null_mut() };
    ART.with_borrow_mut(|a| {
        if a.key != key {
            if !a.img.is_null() { GdipDisposeImage(a.img); }
            *a = Art { key: key.clone(), img: null_mut(), tries: 0, at: 0 };
        }
        if a.img.is_null() {
            if let Some(bytes) = crate::quick::cover::cover(&key).filter(|b| !b.is_empty()) {
                a.img = decode(&bytes);
            }
        }
        if a.img.is_null() && a.tries < TRIES && now_ms().saturating_sub(a.at) > 700 && !PREVIEW.load(Relaxed) {
            (a.tries, a.at) = (a.tries + 1, now_ms());
            let hw = FH.get() as isize;
            crate::quick::cover::load(key, move || _ = InvalidateRect(hw as HWND, null(), 0));
        }
        a.img
    })
}

unsafe fn decode(bytes: &[u8]) -> *mut GpImage {
    use windows::core::Interface;
    let mut img: *mut GpBitmap = null_mut();
    if let Some(stream) = windows::Win32::UI::Shell::SHCreateMemStream(Some(bytes)) {
        // the picture keeps its own hold on the stream
        if GdipCreateBitmapFromStream(stream.as_raw() as _, &mut img) != 0 { return null_mut(); }
    }
    img as *mut GpImage
}

#[cfg(test)]
pub(super) unsafe fn invent(file: Option<std::ffi::OsString>) {
    let m = crate::quick::Media { title: "Clair de lune".into(), artist: "Claude Debussy".into(), playing: true, app_id: "Player".into(), pos: 102_000, len: 304_000, at: crate::quick::wall_ms() };
    *crate::quick::MEDIA.lock().unwrap() = Some(m);
    let bytes = file.and_then(|f| std::fs::read(f).ok()).unwrap_or_default();
    ART.set(Art { key: crate::quick::cover::key().unwrap(), img: decode(&bytes), tries: TRIES, at: 0 });
}

pub(super) unsafe fn paint(dc: HDC, hot: &dyn Fn(Act) -> bool, [f_small, f_glyph, f_semi, f_tiny]: [HFONT; 4]) {
    use crate::mac::{fill_round, wash};
    let Some(m) = crate::quick::MEDIA.lock().ok().and_then(|m| m.clone()) else {
        SelectObject(dc, f_semi);
        let (w, h) = size();
        return text(dc, t!("Ничего не воспроизводится", "Nothing playing", ar: "لا شيء قيد التشغيل", ja: "再生中のメディアはありません", pt: "Nada em reprodução", zh: "没有正在播放的内容", cs: "Nic se nepřehrává", es: "Nada en reproducción", tw: "目前沒有播放任何內容", ko: "재생 중인 항목 없음", uk: "Нічого не відтворюється", fr: "Aucune lecture en cours", de: "Keine Wiedergabe", tr: "Çalan bir şey yok", pl: "Nic nie jest odtwarzane"), r(PAD, 0, w - PAD, h), pal().dim, DT_CENTER);
    };
    if hot(Act::Player) { wash(dc, r(PAD - 6, PAD - 6, W - PAD + 6, PAD + COVER + 6), 0.1, sc(16)); }
    let (cover, img) = (cover_box(), art());
    if img.is_null() {
        wash(dc, cover, 0.14, sc(11));
        SelectObject(dc, f_glyph);
        text(dc, "\u{EC4F}", cover, pal().dim, DT_CENTER);
    } else {
        crate::mac::draw_cover(dc, img, cover, sc(11) as f32);
    }
    let left = PAD + COVER + 13;
    let named = !m.artist.is_empty();
    let title = if m.title.is_empty() { t!("Без названия", "Untitled", ar: "بلا عنوان", ja: "タイトルなし", pt: "Sem título", zh: "无标题", cs: "Bez názvu", es: "Sin título", tw: "未命名", ko: "제목 없음", uk: "Без назви", fr: "Sans titre", de: "Ohne Titel", tr: "Adsız", pl: "Bez tytułu") } else { m.title.as_str() };
    SelectObject(dc, f_semi);
    text(dc, title, r(left, if named { PAD + 11 } else { PAD }, W - PAD, if named { PAD + 33 } else { PAD + COVER }), pal().text, DT_LEFT | DT_END_ELLIPSIS);
    SelectObject(dc, f_small);
    text(dc, &m.artist, r(left, PAD + 33, W - PAD, PAD + 53), pal().dim, DT_LEFT | DT_END_ELLIPSIS);

    if m.len > 0 {
        let now = position(m.playing, m.pos, m.len, m.at, crate::quick::wall_ms());
        let b = line_box();
        let (x, w, thick) = (b.left as f32, (b.right - b.left) as f32, sc(if hot(Act::Seek) { 7 } else { 5 }) as f32);
        let y = (b.top + b.bottom) as f32 / 2.0 - thick / 2.0;
        wash(dc, RECT { top: y as i32, bottom: (y + thick) as i32, ..b }, 0.2, (thick / 2.0) as i32);
        fill_round(dc, x, y.floor(), (w * now as f32 / m.len as f32).max(thick), thick, thick / 2.0, pal().text, 0.85);
        SelectObject(dc, f_tiny);
        text(dc, &clock(now), r(PAD, LINE + 16, PAD + 60, LINE + 34), pal().dim, DT_LEFT);
        text(dc, &format!("-{}", clock(m.len - now)), r(W - PAD - 60, LINE + 16, W - PAD, LINE + 34), pal().dim, DT_RIGHT);
    }
    for (rc, a) in rects_of(false) {
        let Act::Media(i) = a else { continue };
        if hot(a) { wash(dc, rc, 0.16, (rc.right - rc.left) / 2); }
        crate::mac::draw_transport(dc, rc, i, m.playing, icon_ink());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_lies_in_the_panel_and_apart() {
        let (w, h) = size();
        for long in [false, true] {
            let all = rects_of(long);
            assert_eq!(all.len(), 4 + long as usize);
            for (i, (a, _)) in all.iter().enumerate() {
                assert!(a.left >= 0 && a.top >= 0 && a.right <= sc(w) && a.bottom <= sc(h));
                assert!(all[i + 1..].iter().all(|(b, _)| a.bottom <= b.top || b.bottom <= a.top || a.right <= b.left || b.right <= a.left));
            }
        }
    }

    #[test]
    fn the_line_follows_the_track() {
        assert_eq!(position(true, 1000, 9000, 50, 2050), 3000);
        assert_eq!(position(false, 1000, 9000, 50, 2050), 1000);
        assert_eq!(position(true, 8000, 9000, 50, 99_050), 9000, "never past its end");
        assert_eq!([clock(0), clock(65_000), clock(3_725_000)], ["0:00", "1:05", "1:02:05"]);
        let b = line_box();
        assert_eq!([part(b.left - 5), part(b.right + 5)], [0.0, 1.0]);
        assert!((part((b.left + b.right) / 2) - 0.5).abs() < 0.01);
    }
}
