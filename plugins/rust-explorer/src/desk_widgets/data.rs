//! What the widgets show: the local time and how busy the PC is.
#![allow(unsafe_op_in_unsafe_fn)]
use std::{cell::Cell, mem::zeroed, ptr::null_mut};
use windows_sys::Win32::{Foundation::FILETIME, Globalization::GetLocaleInfoW, Storage::FileSystem::GetDiskFreeSpaceExW, System::{SystemInformation::{GetLocalTime, GlobalMemoryStatusEx, MEMORYSTATUSEX}, Threading::GetSystemTimes}};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Now {
    pub(super) date: [i32; 3],
    pub(super) time: [i32; 3],
    /// The first day of a week, 0 = Monday.
    pub(super) first_day: i32,
}

/// Used, in percent.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) struct Load {
    pub(super) cpu: u32,
    pub(super) memory: u32,
    pub(super) disk: u32,
}

pub(super) unsafe fn now() -> Now {
    let mut t = zeroed();
    GetLocalTime(&mut t);
    let mut b = [0u16; 2];
    GetLocaleInfoW(0x400, 0x100C, b.as_mut_ptr(), 2); // LOCALE_USER_DEFAULT, LOCALE_IFIRSTDAYOFWEEK
    Now { date: [t.wYear, t.wMonth, t.wDay].map(i32::from), time: [t.wHour, t.wMinute, t.wSecond].map(i32::from), first_day: (i32::from(b[0]) - 48).clamp(0, 6) }
}

/// Busy percent between two looks at (idle, all) processor time.
fn busy((idle0, all0): (u64, u64), (idle, all): (u64, u64)) -> u32 {
    let (idle, all) = (idle.saturating_sub(idle0), all.saturating_sub(all0));
    if all == 0 { 0 } else { (100 * all.saturating_sub(idle) / all) as u32 }
}

pub(super) unsafe fn load() -> Load {
    thread_local!(static LAST: Cell<(u64, u64)> = const { Cell::new((0, 0)) });
    let [mut idle, mut kernel, mut user]: [FILETIME; 3] = zeroed();
    GetSystemTimes(&mut idle, &mut kernel, &mut user);
    let n = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
    let times = (n(idle), n(kernel) + n(user)); // the kernel time holds the idle time
    let cpu = busy(LAST.replace(times), times);
    let mut m: MEMORYSTATUSEX = zeroed();
    m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    GlobalMemoryStatusEx(&mut m);
    let (mut all, mut free) = (0u64, 0u64);
    let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    GetDiskFreeSpaceExW(crate::w(&format!("{drive}\\")).as_ptr(), null_mut(), &mut all, &mut free);
    Load { cpu, memory: m.dwMemoryLoad, disk: if all == 0 { 0 } else { (100 * (all - free.min(all)) / all) as u32 } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busy_is_the_share_of_time_that_was_not_idle() {
        assert_eq!(busy((100, 200), (150, 300)), 50);
        assert_eq!(busy((100, 200), (100, 200)), 0); // looked twice in the same moment
        assert_eq!(busy((0, 0), (0, 80)), 100);
        let l = unsafe { load() };
        assert!(l.cpu <= 100 && (1..=100).contains(&l.memory) && l.disk <= 100, "{l:?}");
    }
}
