//! The desktops on invented windows, on a Windows desktop of their own: nobody's windows are touched.
use super::*;
use windows_sys::Win32::System::{StationsAndDesktops::*, Threading::GetCurrentThreadId};
use windows_sys::Win32::UI::Input::Ime::ImmDisableIME;

#[test]
fn closing_a_desktop_moves_its_windows_next_door() {
    assert_eq!([0, 1, 2, 3].map(|d| after_close(2, d)), [0, 1, 1, 2]);
    assert_eq!([0, 1, 2].map(|d| after_close(0, d)), [0, 0, 1]);
}

/// Windows of a program with a thread of its own, as real ones are: they obey a little later. `slow` holds it up.
struct App { wins: Vec<HWND>, thread: u32 }

const SLOW: u32 = WM_APP + 1;

fn app(desk: usize, titles: &'static [&'static str], dialog: bool) -> App {
    let (tx, rx) = std::sync::mpsc::channel();
    thread::spawn(move || unsafe {
        assert_ne!(SetThreadDesktop(desk as _), 0);
        ImmDisableIME(GetCurrentThreadId());
        let hi = GetModuleHandleW(null());
        let make = |title: &str, owner: HWND| CreateWindowExW(0, wide("STATIC").as_ptr(), wide(title).as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 50, 50, 500, 400, owner, null_mut(), hi, null());
        let mut wins: Vec<usize> = titles.iter().map(|t| make(t, null_mut()) as usize).collect();
        if dialog { wins.push(make("dialog", wins[0] as HWND) as usize); }
        tx.send((wins, GetCurrentThreadId())).unwrap();
        let mut m: MSG = zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            if m.message == SLOW { thread::sleep(std::time::Duration::from_millis(m.wParam as u64)); }
            DispatchMessageW(&m);
        }
    });
    let (wins, thread): (Vec<usize>, u32) = rx.recv().unwrap();
    App { wins: wins.into_iter().map(|w| w as HWND).collect(), thread }
}

unsafe fn seen(wins: &[HWND]) -> Vec<bool> { wins.iter().map(|&w| IsWindowVisible(w) != 0).collect() }

unsafe fn wait(wins: &[HWND], want: &[bool], what: &str) {
    let start = std::time::Instant::now();
    while seen(wins) != want && start.elapsed().as_secs() < 5 { thread::sleep(std::time::Duration::from_millis(5)); }
    assert_eq!(seen(wins), want, "{what}");
}

fn settled() { MOVED.set(0); }

/// Runs `test` on a thread whose windows are on a Windows desktop nobody sees.
fn alone(name: &str, test: impl FnOnce(usize) + Send + 'static) {
    let name = wide(&format!("winrapple-{name}-{}", std::process::id()));
    thread::spawn(move || unsafe {
        let desk = CreateDesktopW(name.as_ptr(), null(), null(), 0, DESKTOP_CREATEWINDOW | DESKTOP_READOBJECTS | DESKTOP_WRITEOBJECTS | DESKTOP_ENUMERATE, null());
        assert!(!desk.is_null());
        assert_ne!(SetThreadDesktop(desk), 0);
        test(desk as usize);
    }).join().unwrap();
}

#[test]
fn windows_come_and_go_with_their_desktop() {
    alone("switch", |desk| unsafe {
        let a = app(desk, &["one", "two"], true); // the third is a dialog of "one"
        let w = &a.wins;
        assert_eq!((add(), at()), (1, (0, 2)));
        go(1);
        wait(w, &[false; 3], "an empty desktop hides all, dialogs too");
        let b = app(desk, &["three"], false);
        settled();
        go(0);
        wait(w, &[true; 3], "back");
        wait(&b.wins, &[false], "the other desktop's window went");
        settled();
        ShowWindow(w[1], SW_SHOWMINNOACTIVE);
        go(1);
        wait(w, &[false; 3], "a minimized one is hidden as well");
        settled();
        go(0);
        wait(w, &[true; 3], "back again");
        assert_eq!((IsIconic(w[1]), IsIconic(w[0])), (1, 0), "still minimized");
        settled();
        send(w[0], 1);
        wait(w, &[false, true, false], "sent away with its dialog");
        settled();
        close(1);
        wait(&[w[0], w[1], w[2], b.wins[0]], &[true; 4], "a closed desktop loses no window");
        assert_eq!(at(), (0, 1));
        close(0);
        assert_eq!(at(), (0, 1), "never the last");
        assert!(w.iter().all(|&h| mark(h).is_none()));
    });
}

#[test]
fn quick_switching_and_busy_programs_lose_no_window() {
    alone("quick", |desk| unsafe {
        let (a, b) = (app(desk, &["a1", "a2"], false), app(desk, &["b1"], false));
        let all: Vec<HWND> = a.wins.iter().chain(&b.wins).copied().collect();
        add();
        add();
        PostThreadMessageW(a.thread, SLOW, 400, 0); // busy: it learns of all this later
        for k in 0..30 { go([1, 2, 0][k % 3]); }
        assert_eq!(at().0, 0);
        wait(&all, &[true; 3], "all back on the first one");
        go(2);
        go(1);
        wait(&all, &[false; 3], "and gone from the others");
        for &w in &all { SendMessageW(w, WM_NULL, 0, 0); } // the busy one has caught up, or a window may show for a moment
        assert_eq!(seen(&all), [false; 3], "and it stays so");
        settled();
        assert_eq!(away(&windows()).iter().filter(|(_, d)| *d == 0).count(), 3);
        go(0);
        wait(&all, &[true; 3], "and back");
    });
}

#[test]
fn a_bar_that_died_leaves_no_window_hidden() {
    alone("crash", |desk| unsafe {
        let a = app(desk, &["one", "two"], true);
        add();
        go(1);
        wait(&a.wins, &[false; 3], "hidden");
        set_at((0, 1)); // a new bar knows nothing of the old one
        MOVED.set(0);
        release();
        wait(&a.wins, &[true; 3], "found by their mark");
        assert!(a.wins.iter().all(|&w| mark(w).is_none()));
    });
}

#[test]
fn a_window_its_program_shows_stays_on_this_desktop() {
    alone("shown", |desk| unsafe {
        let a = app(desk, &["one"], false);
        add();
        go(1);
        wait(&a.wins, &[false], "hidden");
        assert_eq!(mark(a.wins[0]), Some(0));
        settled();
        ShowWindow(a.wins[0], SW_SHOWNA); // the program itself
        assert!(away(&windows()).is_empty());
        go(0);
        wait(&a.wins, &[false], "it was on the second desktop");
        settled();
        assert!(visit(a.wins[0]));
        wait(&a.wins, &[true], "visited");
        assert_eq!(at().0, 1);
        // the desktop and windows Alt+Tab does not list are never touched
        let tool = CreateWindowExW(WS_EX_TOOLWINDOW, wide("STATIC").as_ptr(), wide("widget").as_ptr(), WS_POPUP | WS_VISIBLE, 0, 0, 300, 300, null_mut(), null_mut(), GetModuleHandleW(null()), null());
        go(0);
        assert_ne!(IsWindowVisible(tool), 0);
        assert!(mark(tool).is_none());
        DestroyWindow(tool);
    });
}
