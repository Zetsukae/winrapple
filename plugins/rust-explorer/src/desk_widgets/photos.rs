//! The photo card: the pictures of one folder, another one now and then. They are read on a thread, as the shell shows them
//! (turned the right way), and never fetched from a cloud.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{canvas::Canvas, draw, music::NEWS};
use std::{cell::Cell, os::windows::fs::MetadataExt, path::{Path, PathBuf}, sync::{Mutex, atomic::AtomicBool}};
use windows_sys::Win32::{Foundation::HWND, Graphics::Gdi::DT_CENTER, UI::WindowsAndMessaging::PostMessageW};
use winrust_common::{desk_widgets::{Kind, Size}, style, t, work};

/// Seconds a picture stays.
const STAY: u32 = 600;
/// The longer side of what is kept, in px.
const PX: i32 = 1100;

/// `count` goes up with every picture, so the card notices.
struct Shot { folder: String, at: usize, count: u32, px: (i32, i32, Vec<u32>) }
static SHOT: Mutex<Shot> = Mutex::new(Shot { folder: String::new(), at: 0, count: 0, px: (0, 0, vec![]) });

thread_local! {
    static AGE: Cell<u32> = const { Cell::new(0) };
}

pub(super) fn count() -> u32 {
    SHOT.lock().map_or(0, |s| s.count)
}

fn files(folder: &str) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().filter(|f| {
        // RECALL_ON_DATA_ACCESS, RECALL_ON_OPEN, OFFLINE: only in the cloud
        f.metadata().is_ok_and(|m| m.is_file() && m.file_attributes() & 0x0044_1000 == 0) && crate::is_pic(&f.path())
    }).map(|f| f.path()).collect();
    all.sort_unstable();
    all
}

/// The first picture from `at` on that can be read; a few broken files are passed over.
unsafe fn read(all: &[PathBuf], at: usize) -> Option<(i32, i32, Vec<u32>)> {
    (0..all.len().min(8)).find_map(|i| crate::quick_look::picture(&all[(at + i) % all.len()], PX))
}

/// The next picture, on a thread of its own; `h` gets NEWS.
pub(super) fn next(h: HWND) {
    static BUSY: AtomicBool = AtomicBool::new(false);
    AGE.set(0);
    let (h, folder) = (h as isize, super::kept(Kind::Photos));
    work::spawn_one(&BUSY, move || {
        let all = if folder.is_empty() { vec![] } else { files(&folder) };
        // begins anywhere, then goes on in order
        let start = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as usize);
        let at = SHOT.lock().ok().filter(|s| s.folder == folder).map_or_else(start, |s| s.at + 1);
        let px = unsafe { read(&all, at) }.unwrap_or_default();
        if let Ok(mut s) = SHOT.lock() {
            *s = Shot { folder, at, count: s.count + 1, px };
        }
        unsafe { PostMessageW(h as HWND, NEWS, 0, 0) };
    });
}

/// Counts a second.
pub(super) fn beat(h: HWND) {
    AGE.set(AGE.get() + 1);
    if AGE.get() >= STAY { next(h); }
}

/// The middle of a picture in the shape of `w` by `h`.
fn middle((pw, ph, px): (i32, i32, &[u32]), w: i32, h: i32) -> (i32, i32, Vec<u32>) {
    let (cw, ch) = if pw * h > ph * w { ((ph * w / h).max(1), ph) } else { (pw, (pw * h / w).max(1)) };
    let (x, y) = ((pw - cw) / 2, (ph - ch) / 2);
    (cw, ch, (y..y + ch).flat_map(|row| &px[(row * pw + x) as usize..(row * pw + x + cw) as usize]).copied().collect())
}

pub(super) unsafe fn paint(c: &Canvas, size: Size, dim: u32, folder: &str) {
    let (w, h) = draw::size(size);
    if let Ok(s) = SHOT.lock() && !s.px.2.is_empty() && !folder.is_empty() {
        let (cw, ch, px) = middle((s.px.0, s.px.1, &s.px.2), w, h);
        return c.picture((cw, ch, &px), [0.0, 0.0, w as f32, h as f32], draw::RADIUS);
    }
    let (mid, w) = (h as f32 / 2.0, w as f32);
    c.line_of("\u{E91B}", [0.0, mid - 40.0, w, 44.0], (38, 400, style::icon_face()), dim, DT_CENTER);
    let text = if folder.is_empty() { choose() } else if Path::new(folder).is_dir() {
        t!("Нет изображений", "No pictures here", ar: "لا توجد صور هنا", ja: "画像がありません", pt: "Sem imagens aqui", zh: "这里没有图片", cs: "Žádné obrázky", es: "No hay imágenes", de: "Keine Bilder", fr: "Aucune image", tr: "Resim yok", tw: "這裡沒有圖片", ko: "사진 없음", uk: "Немає зображень", pl: "Brak obrazów")
    } else {
        t!("Папка не найдена", "Folder not found", ar: "المجلد غير موجود", ja: "フォルダーが見つかりません", pt: "Pasta não encontrada", zh: "找不到文件夹", cs: "Složka nenalezena", es: "Carpeta no encontrada", de: "Ordner nicht gefunden", fr: "Dossier introuvable", tr: "Klasör bulunamadı", tw: "找不到資料夾", ko: "폴더를 찾을 수 없음", uk: "Папку не знайдено", pl: "Nie znaleziono folderu")
    };
    c.text(text, [8.0, mid + 10.0, w - 16.0, 20.0], (13, 600), dim, DT_CENTER);
}

pub(super) fn choose() -> &'static str {
    t!("Выбрать папку…", "Choose folder…", ar: "اختيار مجلد…", ja: "フォルダーを選択…", pt: "Escolher pasta…", zh: "选择文件夹…", cs: "Vybrat složku…", es: "Elegir carpeta…", de: "Ordner wählen …", fr: "Choisir un dossier…", tr: "Klasör seç…", tw: "選擇資料夾…", ko: "폴더 선택…", uk: "Вибрати папку…", pl: "Wybierz folder…")
}

/// Asks for the folder; `desk`: the desktop's window.
#[cfg(not(test))]
pub(super) unsafe fn ask(desk: HWND, h: HWND) {
    if windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(desk) == 0 { return; } // its window is open already
    if let Some(folder) = crate::fences::pick_folder(desk) {
        super::keep(Kind::Photos, &folder);
        next(h);
    }
}
#[cfg(test)]
pub(super) unsafe fn ask(_: HWND, _: HWND) {}

/// Reads a picture right here, for tests.
#[cfg(test)]
pub(super) unsafe fn invent(folder: &str) {
    let px = read(&files(folder), 0).unwrap_or_default();
    *SHOT.lock().unwrap() = Shot { folder: folder.into(), at: 0, count: 1, px };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_of_a_picture_fills_the_card() {
        let wide: Vec<u32> = (0..6).chain(10..16).collect(); // 6 by 2
        assert_eq!(middle((6, 2, &wide), 100, 100), (2, 2, vec![2, 3, 12, 13]));
        assert_eq!(middle((2, 6, &wide), 200, 100), (2, 1, vec![4, 5]));
        assert_eq!(middle((1, 1, &[7]), 341, 164), (1, 1, vec![7]));
    }
}
