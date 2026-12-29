//! One message out of the list Windows keeps (wpndatabase.db), read only, with the SQLite that is part of Windows.

use std::ffi::{CStr, c_char, c_int, c_void};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};

const OPEN_READONLY: c_int = 1;
const ROW: c_int = 100;
/// Windows takes messages up to 5 KB; more than this is not one.
const MAX: usize = 256 * 1024;

type Open = unsafe extern "system" fn(*const c_char, *mut *mut c_void, c_int, *const c_char) -> c_int;
type Prepare = unsafe extern "system" fn(*mut c_void, *const c_char, c_int, *mut *mut c_void, *mut *const c_char) -> c_int;
type BindInt64 = unsafe extern "system" fn(*mut c_void, c_int, i64) -> c_int;
type BusyTimeout = unsafe extern "system" fn(*mut c_void, c_int) -> c_int;
type Column = unsafe extern "system" fn(*mut c_void, c_int) -> *const c_void;
type ColumnLen = unsafe extern "system" fn(*mut c_void, c_int) -> c_int;
type One = unsafe extern "system" fn(*mut c_void) -> c_int;

struct Api { open: Open, busy: BusyTimeout, prepare: Prepare, bind: BindInt64, step: One, blob: Column, len: ColumnLen, finalize: One, close: One }

/// None on a Windows without it: the cards then simply have no buttons.
fn api() -> Option<&'static Api> {
    static API: std::sync::OnceLock<Option<Api>> = std::sync::OnceLock::new();
    API.get_or_init(|| unsafe {
        let dll = LoadLibraryExW(crate::wide("winsqlite3.dll").as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if dll.is_null() {
            return None;
        }
        let f = |name: &CStr| GetProcAddress(dll, name.as_ptr().cast());
        use std::mem::transmute as t;
        type Raw = unsafe extern "system" fn() -> isize;
        Some(Api {
            open: t::<Raw, Open>(f(c"sqlite3_open_v2")?), busy: t::<Raw, BusyTimeout>(f(c"sqlite3_busy_timeout")?),
            prepare: t::<Raw, Prepare>(f(c"sqlite3_prepare_v2")?), bind: t::<Raw, BindInt64>(f(c"sqlite3_bind_int64")?),
            step: t::<Raw, One>(f(c"sqlite3_step")?), blob: t::<Raw, Column>(f(c"sqlite3_column_blob")?),
            len: t::<Raw, ColumnLen>(f(c"sqlite3_column_bytes")?), finalize: t::<Raw, One>(f(c"sqlite3_finalize")?),
            close: t::<Raw, One>(f(c"sqlite3_close")?),
        })
    }).as_ref()
}

/// The XML of the message with this number, and of no other.
pub(super) fn payload(id: u32) -> Option<String> {
    let root = std::env::var_os("LOCALAPPDATA")?;
    read(&std::path::Path::new(&root).join(r"Microsoft\Windows\Notifications\wpndatabase.db"), id)
}

fn read(file: &std::path::Path, id: u32) -> Option<String> {
    let api = api()?;
    let path = std::ffi::CString::new(file.to_str()?).ok()?;
    let (mut db, mut row, mut out) = (std::ptr::null_mut(), std::ptr::null_mut(), None);
    unsafe {
        if (api.open)(path.as_ptr(), &mut db, OPEN_READONLY, std::ptr::null()) == 0 {
            (api.busy)(db, 150);
            let sql = c"SELECT Payload FROM Notification WHERE Id = ?1 AND Type = 'toast' AND PayloadType = 'Xml'";
            if (api.prepare)(db, sql.as_ptr(), -1, &mut row, std::ptr::null_mut()) == 0 && (api.bind)(row, 1, id as i64) == 0 && (api.step)(row) == ROW {
                let (p, n) = ((api.blob)(row, 0), (api.len)(row, 0).max(0) as usize);
                if !p.is_null() && n <= MAX {
                    out = Some(String::from_utf8_lossy(std::slice::from_raw_parts(p.cast::<u8>(), n)).into_owned());
                }
            }
            (api.finalize)(row);
        }
        (api.close)(db); // also after a failed open; None is allowed
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_list_gives_nothing_and_is_not_made() {
        let file = std::env::temp_dir().join(format!("winrapple-no-such-{}.db", std::process::id()));
        assert_eq!(read(&file, 1), None);
        assert!(!file.exists(), "opened to read only");
    }

    /// A small list of its own, with the columns of the real one.
    #[test]
    fn only_the_message_asked_for_is_read() {
        let file = std::env::temp_dir().join(format!("winrapple-toasts-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let path = std::ffi::CString::new(file.to_str().unwrap()).unwrap();
        let api = api().expect("part of Windows 10 and 11");
        unsafe {
            let mut db = std::ptr::null_mut();
            assert_eq!((api.open)(path.as_ptr(), &mut db, 2 | 4, std::ptr::null()), 0);
            for sql in [c"CREATE TABLE Notification(Id INTEGER, Type TEXT, Payload BLOB, PayloadType TEXT)",
                c"INSERT INTO Notification VALUES (7,'toast',CAST('<toast>\xC3\xA9</toast>' AS BLOB),'Xml'),(8,'toast','other','Xml'),(9,'tile','t','Xml')"] {
                let mut row = std::ptr::null_mut();
                assert_eq!((api.prepare)(db, sql.as_ptr(), -1, &mut row, std::ptr::null_mut()), 0);
                (api.step)(row);
                (api.finalize)(row);
            }
            (api.close)(db);
        }
        assert_eq!(read(&file, 7).as_deref(), Some("<toast>é</toast>"));
        assert_eq!((read(&file, 9), read(&file, 10)), (None, None));
        std::fs::remove_file(&file).unwrap();
    }
}
