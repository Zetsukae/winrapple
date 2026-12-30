//! The music card: cover, track, where it is, and back / play or pause / on. Not there while nothing plays.
//! Drawn in units of 1/96 inch from the card's corner, as in draw.rs.
#![allow(unsafe_op_in_unsafe_fn)]
use super::canvas::Canvas;
use std::{cell::Cell, ptr::null_mut, result::Result::Ok /* GDI+ has one too */, sync::{Mutex, atomic::AtomicBool}};
use windows_sys::Win32::{Foundation::HWND, Graphics::{Gdi::{DT_CENTER, DT_LEFT, DT_RIGHT}, GdiPlus::*}, UI::WindowsAndMessaging::{PostMessageW, WM_APP}};
use winrust_common::{desk_widgets::Size, media::{self, cover}, style, work};

/// From the reading thread to the card: something may be new.
pub(super) const NEWS: u32 = WM_APP + 1;
/// Seconds without music until the card goes; a paused track can be started again so long.
const LINGER: u32 = 30;

/// The cover is kept as a square of so many px.
const PX: i32 = 400;
const STEP: f32 = 48.0;
/// Where things are on a card of one size: the texts, the line and the buttons share `left` and `wide`.
struct Plan { cover: [f32; 4], left: f32, wide: f32, title: f32, line: f32, row: f32 }

fn plan(size: Size) -> Plan {
    match size {
        Size::Small => Plan { cover: [16.0, 16.0, 78.0, 78.0], left: 16.0, wide: 132.0, title: 103.0, line: -99.0, row: 55.0 },
        Size::Medium => Plan { cover: [16.0, 16.0, 132.0, 132.0], left: 166.0, wide: 157.0, title: 22.0, line: 80.0, row: 125.0 },
        Size::Large => Plan { cover: [73.0, 20.0, 195.0, 195.0], left: 24.0, wide: 293.0, title: 224.0, line: 272.0, row: 311.0 },
    }
}

const TRIES: u32 = 4; // a player may name the track before it has its cover

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Part { Button(u8), Line, Rest }

#[derive(Clone, PartialEq, Debug)]
struct Track { title: String, artist: String, playing: bool, now: i64, len: i64 }

/// What the card shows: the track, which cover, and where the pointer is.
#[derive(Clone, PartialEq, Default, Debug)]
pub(super) struct Song { track: Option<Track>, cover: u32, hot: Option<Part> }

struct Art { key: String, tries: u32, count: u32, px: Vec<u32> }
static ART: Mutex<Art> = Mutex::new(Art { key: String::new(), tries: 0, count: 0, px: vec![] });

thread_local! {
    static HOT: Cell<Option<Part>> = const { Cell::new(None) };
    static GONE: Cell<u32> = const { Cell::new(LINGER) }; // seconds without music
    #[cfg(test)]
    pub(super) static SENT: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(vec![]) }; // tests press no real player's buttons
}

fn track() -> Option<Track> {
    let m = media::MEDIA.lock().ok()?.clone()?;
    // to the second: more often there is nothing new to draw
    let now = if m.len > 0 { media::position(m.playing, m.pos, m.len, m.at, media::wall_ms()) / 1000 * 1000 } else { 0 };
    Some(Track { title: m.title, artist: m.artist, playing: m.playing, now, len: m.len })
}

pub(super) fn song() -> Song {
    Song { track: track(), cover: ART.lock().map_or(0, |a| a.count), hot: HOT.get() }
}

/// A new card; whether it shows itself before there is music.
pub(super) fn begin(asked_for: bool) -> bool {
    GONE.set(if asked_for { 0 } else { LINGER });
    asked_for
}

/// Counts a second; whether the card is there.
pub(super) fn stays() -> bool {
    GONE.set(after(GONE.get(), track().is_some_and(|t| t.playing), HOT.get().is_some()));
    GONE.get() < LINGER
}

/// `gone` a second later. Under the pointer the card does not go, but a pointer does not bring it back either.
fn after(gone: u32, playing: bool, pointed: bool) -> u32 {
    if playing || pointed && gone < LINGER { 0 } else { (gone + 1).min(LINGER) }
}

/// Asks the players on a thread of its own; `h` gets NEWS.
pub(super) fn ask(h: HWND) {
    if cfg!(test) { return; }
    static BUSY: AtomicBool = AtomicBool::new(false);
    let h = h as isize;
    work::spawn_one(&BUSY, move || {
        media::read_media();
        read_cover();
        unsafe { PostMessageW(h as HWND, NEWS, 0, 0) };
    });
}

fn read_cover() {
    let Some(key) = cover::key() else { return };
    {
        let Ok(mut a) = ART.lock() else { return };
        if a.key != key { *a = Art { key: key.clone(), tries: 0, count: a.count + 1, px: vec![] }; }
        if !a.px.is_empty() || a.tries >= TRIES { return; }
        a.tries += 1;
    }
    let px = cover::read().ok().and_then(|b| unsafe { decode(&b) }); // not under the lock: the player may be slow
    if let (Some(px), Ok(mut a)) = (px, ART.lock()) && a.key == key {
        (a.px, a.count) = (px, a.count + 1);
    }
}

/// The middle square of a picture file.
unsafe fn decode(file: &[u8]) -> Option<Vec<u32>> {
    use windows::{Win32::UI::Shell::SHCreateMemStream, core::Interface};
    let stream = SHCreateMemStream(Some(file))?;
    let mut img = null_mut();
    if GdipCreateBitmapFromStream(stream.as_raw() as _, &mut img) != 0 || img.is_null() { return None; }
    let (mut w, mut h) = (0, 0);
    GdipGetImageWidth(img as *mut GpImage, &mut w);
    GdipGetImageHeight(img as *mut GpImage, &mut h);
    let (w, h, side) = (w as i32, h as i32, w.min(h) as i32);
    let mut px = vec![0u32; (PX * PX) as usize];
    let (mut to, mut g) = (null_mut(), null_mut());
    GdipCreateBitmapFromScan0(PX, PX, PX * 4, 0x000E_200B, px.as_mut_ptr() as *const u8, &mut to); // PixelFormat32bppPARGB
    GdipGetImageGraphicsContext(to as *mut GpImage, &mut g);
    let mut done = false;
    if !g.is_null() {
        GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
        GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
        done = GdipDrawImageRectRectI(g, img as *mut GpImage, 0, 0, PX, PX, (w - side) / 2, (h - side) / 2, side, side, UnitPixel, null_mut(), 0, null_mut()) == 0;
        GdipFlush(g, FlushIntentionSync);
        GdipDeleteGraphics(g);
    }
    GdipDisposeImage(to as *mut GpImage);
    GdipDisposeImage(img as *mut GpImage);
    done.then_some(px)
}

/// The small card has room for one button only, beside the cover.
fn buttons(size: Size) -> std::ops::Range<u8> {
    if size == Size::Small { 1..2 } else { 0..3 }
}

fn button(size: Size, i: u8) -> f32 {
    let p = plan(size);
    if size == Size::Small { 122.0 } else { p.left + p.wide / 2.0 + (i as f32 - 1.0) * STEP }
}

fn part((x, y): (f32, f32), long: bool, size: Size) -> Part {
    let p = plan(size);
    if let Some(i) = buttons(size).find(|&i| (x - button(size, i)).powi(2) + (y - p.row).powi(2) <= 21.0 * 21.0) { return Part::Button(i); }
    if long && (p.left - 4.0..=p.left + p.wide + 4.0).contains(&x) && (y - p.line).abs() <= 8.0 { Part::Line } else { Part::Rest }
}

/// The pointer is there, or gone; whether that changes the picture.
pub(super) fn point(at: Option<(f32, f32)>, size: Size) -> bool {
    let hot = at.map(|p| part(p, track().is_some_and(|t| t.len > 0), size));
    HOT.replace(hot) != hot
}

/// A click; false when it was on no control: it is for the player's window then.
pub(super) fn press(at: (f32, f32), size: Size) -> bool {
    let Some(t) = track() else { return true }; // nothing to control or to show
    match part(at, t.len > 0, size) {
        #[cfg(test)]
        Part::Button(i) => SENT.with_borrow_mut(|s| s.push(i)),
        #[cfg(test)]
        Part::Line => SENT.with_borrow_mut(|s| s.push(9)),
        #[cfg(not(test))]
        Part::Button(i) => media::media(i),
        #[cfg(not(test))]
        Part::Line => { let p = plan(size); media::seek(((at.0 - p.left) / p.wide).clamp(0.0, 1.0)) }
        Part::Rest => return false,
    }
    true
}

pub(super) unsafe fn paint(c: &Canvas, size: Size, light: bool, [ink, dim]: [u32; 2], song: &Song) {
    let (Plan { cover, left, wide, title: top, line, row }, large) = (plan(size), size == Size::Large);
    let (align, round) = if large { (DT_CENTER, 18.0) } else { (DT_LEFT, 14.0) };
    let wash = |part: u32| ink & 0x00FF_FFFF | part << 24;
    {
        // held while it is drawn: the reading thread waits that long
        let art = ART.lock().ok().filter(|a| song.track.is_some() && !a.px.is_empty());
        if let Some(a) = art {
            c.picture((PX, PX, &a.px), cover, round);
        } else {
            let [x, y, w, h] = cover;
            c.round(x, y, w, h, round, wash(if light { 0x12 } else { 0x1E }));
            c.line_of("\u{EC4F}", cover, ((w / 3.0) as i32, 400, style::icon_face()), dim, DT_CENTER);
        }
    }
    let Some(t) = &song.track else {
        return c.text(media::nothing(), [left, if size == Size::Medium { 60.0 } else { top }, wide, 44.0], (14, 600), dim, align);
    };
    let title = if t.title.is_empty() { media::untitled() } else { &t.title };
    c.text(title, [left, top + if t.artist.is_empty() { 11.0 } else { 0.0 }, wide, 22.0], (if large { 17 } else { 15 }, 600), ink, align);
    c.text(&t.artist, [left, top + 21.0, wide, 18.0], (if large { 14 } else { 13 }, 400), dim, align);
    if t.len > 0 && size != Size::Small {
        let thick = if song.hot == Some(Part::Line) { 6.0 } else { 4.0 };
        let y = line - thick / 2.0;
        c.round(left, y, wide, thick, thick / 2.0, wash(0x26));
        c.round(left, y, (wide * t.now as f32 / t.len as f32).max(thick), thick, thick / 2.0, wash(0xD9));
        c.text(&media::clock(t.now), [left, line + 6.0, 60.0, 14.0], (10, 500), dim, DT_LEFT);
        c.text(&format!("-{}", media::clock(t.len - t.now)), [left + wide - 60.0, line + 6.0, 60.0, 14.0], (10, 500), dim, DT_RIGHT);
    }
    for i in buttons(size) {
        let x = button(size, i);
        if song.hot == Some(Part::Button(i)) { c.dot(x, row, 20.0, wash(0x1C)); }
        if i == 1 && t.playing {
            c.round(x - 8.0, row - 9.5, 5.6, 19.0, 1.8, ink);
            c.round(x + 2.4, row - 9.5, 5.6, 19.0, 1.8, ink);
            continue;
        }
        // from the flat side to the tip, a little inside: the soft corners add the rest
        let heads: &[(f32, f32, f32)] = match i { 0 => &[(-0.5, -9.5, 5.5), (10.5, 1.5, 5.5)], 1 => &[(-6.0, 9.0, 9.0)], _ => &[(-10.5, -1.5, 5.5), (0.5, 9.5, 5.5)] };
        for &(flat, tip, half) in heads {
            c.shape(&[(x + flat, row - half), (x + tip, row), (x + flat, row + half)], ink);
        }
    }
}

/// A track for tests, with the picture of `file` as its cover.
#[cfg(test)]
pub(super) unsafe fn invent(file: Option<std::ffi::OsString>) -> Song {
    *media::MEDIA.lock().unwrap() = Some(media::Media { title: "Clair de lune".into(), artist: "Claude Debussy".into(), playing: true, app_id: "Player".into(), pos: 102_000, len: 304_000, at: media::wall_ms() });
    let px = file.and_then(|f| decode(&std::fs::read(f).unwrap())).unwrap_or_default();
    *ART.lock().unwrap() = Art { key: cover::key().unwrap(), tries: TRIES, count: 1, px };
    song()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_outlives_a_pause_and_then_goes() {
        let mut gone = after(LINGER, true, false);
        for _ in 1..LINGER {
            gone = after(gone, false, false);
            assert!(gone < LINGER);
        }
        assert_eq!(after(gone, false, true), 0, "not under the pointer");
        assert_eq!(after(gone, false, false), LINGER);
        assert_eq!(after(LINGER, false, true), LINGER, "a pointer does not bring it");
        assert_eq!(after(LINGER, true, false), 0);
    }

    #[test]
    fn each_place_has_its_control() {
        for s in [Size::Medium, Size::Large] { assert_eq!([0, 1, 2].map(|i| part((button(s, i), plan(s).row), true, s)), [0, 1, 2].map(Part::Button)); }
        let at = |x, y, long| part((x, y), long, Size::Medium);
        assert_eq!([at(166.0, 80.0, true), at(166.0, 80.0, false), at(80.0, 80.0, true)], [Part::Line, Part::Rest, Part::Rest]);
        assert!(button(Size::Medium, 2) + 21.0 < 341.0 - 10.0);
        // a small card: play or pause, and the rest is for the player's window
        assert_eq!([(122.0, 55.0), (50.0, 55.0), (60.0, 120.0)].map(|p| part(p, true, Size::Small)), [Part::Button(1), Part::Rest, Part::Rest]);
        assert!(button(Size::Small, 1) - 21.0 > 16.0 + 78.0, "not over the cover");
    }
}
