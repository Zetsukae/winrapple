//! The picture of the track that plays, as the player gives it to Windows.

use super::session;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

/// Of which track (`key`), and the picture file's bytes: empty when it has none.
static COVER: Mutex<Option<(String, Vec<u8>)>> = Mutex::new(None);
const MOST: u32 = 16 << 20;

/// What tells one track from the next.
pub fn key() -> Option<String> {
    super::MEDIA.lock().ok()?.as_ref().map(|m| format!("{}\n{}\n{}", m.app_id, m.title, m.artist))
}

/// The cover read for the track `key`, when it has been.
pub fn cover(key: &str) -> Option<Vec<u8>> {
    COVER.lock().ok()?.as_ref().filter(|c| c.0 == key).map(|c| c.1.clone())
}

/// The picture file of the track that plays now. Blocks.
pub fn read() -> windows::core::Result<Vec<u8>> {
    use windows::{Storage::Streams::DataReader, Win32::Foundation::E_FAIL};
    let s = session().ok_or(windows::core::Error::from(E_FAIL))?;
    let stream = s.TryGetMediaPropertiesAsync()?.join()?.Thumbnail()?.OpenReadAsync()?.join()?;
    let size = stream.Size()?.min(MOST as u64) as u32;
    let r = DataReader::CreateDataReader(&stream)?;
    r.LoadAsync(size)?.join()?;
    let mut bytes = vec![0; r.UnconsumedBufferLength()? as usize];
    r.ReadBytes(&mut bytes)?;
    Ok(bytes)
}

/// Reads the cover of the track `key` on a thread of its own; `done` runs there when it is known.
pub fn load(key: String, done: impl FnOnce() + Send + 'static) {
    static BUSY: AtomicBool = AtomicBool::new(false);
    crate::work::spawn_one(&BUSY, move || {
        let bytes = read().unwrap_or_default();
        if let Ok(mut c) = COVER.lock() {
            *c = Some((key, bytes));
        }
        done();
    });
}
