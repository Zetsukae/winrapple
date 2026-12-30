//! What a file shows in Quick Look, read away from the window's thread.
#![allow(unsafe_op_in_unsafe_fn)]
use std::{fs, io::Read, os::windows::fs::MetadataExt, path::{Path, PathBuf}, sync::{OnceLock, atomic::{AtomicU32, Ordering::Relaxed}, mpsc}};
use windows_sys::Win32::{Foundation::HWND, Graphics::Gdi::*};

/// So much of a text is read.
const TEXT: u64 = 256 * 1024;
/// Characters in a line of the card; longer ones go on in the next.
pub(super) const COLUMNS: usize = 84;

pub(super) enum Body {
    /// Width, height and premultiplied pixels.
    Picture(i32, i32, Vec<u32>),
    Text(Vec<String>),
    /// Only its icon, square, premultiplied.
    Icon(i32, Vec<u32>),
}

pub(crate) struct Loaded {
    pub(super) seq: u32,
    pub(super) path: PathBuf,
    /// None: the file is gone.
    pub(super) found: Option<Found>,
}

pub(super) struct Found {
    pub(super) dir: bool,
    /// The picture is one of a video that can be played.
    pub(super) video: bool,
    pub(super) body: Body,
    pub(super) size: u64,
    pub(super) time: u64,
}

struct Ask { seq: u32, hwnd: isize, path: PathBuf, picture: i32, icon: i32 }

/// The last request; older ones are dropped.
static SEQ: AtomicU32 = AtomicU32::new(0);

/// Loads `path` for the window `h`: a picture at most `picture` px on a side, an icon of `icon` px.
pub(super) fn ask(h: HWND, path: PathBuf, picture: i32, icon: i32) {
    static TO: OnceLock<mpsc::Sender<Ask>> = OnceLock::new();
    let seq = SEQ.fetch_add(1, Relaxed) + 1;
    let to = TO.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Ask>();
        std::thread::spawn(move || {
            use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }; // for the shell's icons
            for a in rx {
                if !live(a.seq) { continue; }
                let found = found(&a);
                let _ = crate::wm::QUICK_LOOK.post(a.hwnd, Loaded { seq: a.seq, path: a.path, found });
            }
        });
        tx
    });
    let _ = to.send(Ask { seq, hwnd: h as isize, path, picture, icon });
}

pub(super) fn live(seq: u32) -> bool {
    seq == SEQ.load(Relaxed)
}

/// Nothing that is still on its way is wanted any more.
pub(super) fn forget() {
    SEQ.fetch_add(1, Relaxed);
}

fn found(a: &Ask) -> Option<Found> {
    let m = fs::metadata(&a.path).ok()?;
    // reading a file that is only in the cloud would download it
    let here = m.file_attributes() & 0x0044_1000 == 0; // RECALL_ON_DATA_ACCESS, RECALL_ON_OPEN, OFFLINE
    let body = (m.is_file() && here).then(|| {
        text(&a.path).map(Body::Text).or_else(|| {
            let (w, h, px) = unsafe { picture(&a.path, a.picture)? };
            Some(Body::Picture(w, h, px))
        })
    }).flatten();
    let body = body.unwrap_or_else(|| {
        let px = unsafe { crate::desk_icons::icon_pixels(crate::icon_of(&a.path, m.is_dir()), a.icon) };
        Body::Icon(a.icon, px.map_or_else(|| vec![0; (a.icon * a.icon) as usize], |p| p.into_vec()))
    });
    let video = matches!(body, Body::Picture(..)) && crate::preview::is_video(&a.path);
    Some(Found { dir: m.is_dir(), video, body, size: m.len(), time: m.last_write_time() })
}

fn text(path: &Path) -> Option<Vec<String>> {
    if crate::is_pic(path) { return None; } // an .svg is one too
    let mut b = vec![];
    fs::File::open(path).ok()?.take(TEXT).read_to_end(&mut b).ok()?;
    lines(&b)
}

/// The lines of a text file, cut at COLUMNS; None when it is no text. An empty file is none either.
fn lines(b: &[u8]) -> Option<Vec<String>> {
    let wide = |of: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| of([c[0], c[1]])).collect::<Vec<_>>());
    let s = match b {
        [] => return None,
        _ if b.starts_with(b"%PDF") => return None,
        [0xFF, 0xFE, ..] => wide(u16::from_le_bytes),
        [0xFE, 0xFF, ..] => wide(u16::from_be_bytes),
        _ => match std::str::from_utf8(b) {
            Ok(s) => s.trim_start_matches('\u{FEFF}').to_string(),
            // the end of what was read can lie inside a letter
            Err(e) if e.error_len().is_none() => String::from_utf8_lossy(&b[..e.valid_up_to()]).into_owned(),
            // shortcut: an old text in another code page is read as Western European, look at the bytes when someone needs more
            Err(_) => b.iter().map(|&c| c as char).collect(),
        },
    };
    if s.chars().any(|c| c < ' ' && !matches!(c, '\t' | '\r' | '\n' | '\u{C}' | '\u{1B}')) { return None; }
    let mut out = vec![];
    for line in s.lines() {
        let chars: Vec<char> = line.replace('\t', "    ").chars().filter(|c| *c >= ' ').collect();
        if chars.is_empty() { out.push(String::new()); }
        out.extend(chars.chunks(COLUMNS).map(|c| c.iter().collect::<String>()));
    }
    Some(out)
}

/// The picture of a file, at most `size` px on a side. Slow: not for a window's thread.
pub(crate) unsafe fn picture(path: &PathBuf, size: i32) -> Option<(i32, i32, Vec<u32>)> {
    pixels(crate::sh::thumbnail(path, size)?)
}

/// The premultiplied pixels of a bitmap, which is deleted.
unsafe fn pixels(bmp: isize) -> Option<(i32, i32, Vec<u32>)> {
    let bmp = bmp as HBITMAP;
    let mut bm: BITMAP = std::mem::zeroed();
    GetObjectW(bmp as _, size_of::<BITMAP>() as i32, &mut bm as *mut _ as _);
    let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
    let mut px = vec![0u32; (w * h) as usize];
    let mut bi: BITMAPINFO = std::mem::zeroed();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
    let dc = GetDC(std::ptr::null_mut());
    let got = GetDIBits(dc, bmp, 0, h as u32, px.as_mut_ptr() as _, &mut bi, DIB_RGB_COLORS);
    ReleaseDC(std::ptr::null_mut(), dc);
    DeleteObject(bmp as _);
    if got == 0 || w == 0 { return None; }
    premultiply(&mut px);
    Some((w, h, px))
}

/// The shell gives a see-through picture with its colours multiplied by the alpha or not, and does not tell which.
fn premultiply(px: &mut [u32]) {
    let part = |p: u32, s: u32| p >> s & 255;
    if px.iter().all(|&p| p >> 24 == 0) {
        px.iter_mut().for_each(|p| *p |= 0xFF00_0000); // no alpha at all
    } else if px.iter().any(|&p| [0, 8, 16].iter().any(|&s| part(p, s) > p >> 24)) {
        for p in px {
            let a = *p >> 24;
            *p = [0, 8, 16].iter().fold(a << 24, |to, &s| to | (part(*p, s) * a / 255) << s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_never_outshine_their_alpha() {
        let done = |mut p: [u32; 2]| { premultiply(&mut p); p };
        assert_eq!(done([0x0012_3456, 0]), [0xFF12_3456, 0xFF00_0000]);
        assert_eq!(done([0x80FF_0000, 0xFF01_0203]), [0x8080_0000, 0xFF01_0203]);
        assert_eq!(done([0x8080_4000, 0]), [0x8080_4000, 0]); // is already
    }

    #[test]
    fn text_is_told_from_other_files() {
        assert_eq!(lines(b"one\r\n\r\n\ttwo\n").unwrap(), ["one", "", "    two"]);
        assert_eq!(lines("\u{FEFF}é".as_bytes()).unwrap(), ["é"]);
        assert_eq!(lines(b"\xFF\xFEa\0b\0").unwrap(), ["ab"]);
        assert_eq!(lines(b"caf\xE9 noir").unwrap(), ["café noir"]);
        assert_eq!(lines(&"aé".as_bytes()[..2]).unwrap(), ["a"]); // cut inside a letter
        assert_eq!(lines(b"\x89PNG\r\n\x1a\n\0\0"), None);
        assert_eq!(lines(b""), None);
        let long = lines("é".repeat(COLUMNS + 5).as_bytes()).unwrap();
        assert_eq!(long.iter().map(|l| l.chars().count()).collect::<Vec<_>>(), [COLUMNS, 5]);
    }
}
