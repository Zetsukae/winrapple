//! The slide with invented pictures and windows, off the screen.
use super::*;

#[test]
fn the_old_desktop_leaves_and_the_new_one_ends_where_it_belongs() {
    let ends = |next| (shown_at(0.0, 100, next), shown_at(1.0, 100, next));
    assert_eq!(ends(true), (0, 100 + GAP));
    assert_eq!(ends(false), (100 + GAP, 0));
    for next in [true, false] {
        let way: Vec<i32> = (0..=20).map(|i| shown_at(i as f32 / 20.0, 100, next)).collect();
        assert!(way.windows(2).all(|p| if next { p[0] <= p[1] } else { p[0] >= p[1] }), "never back");
        assert_eq!((shown_at(0.0, 100, next), shown_at(1.0, 100, next)), halves(100, next));
    }
}

#[test]
fn each_screen_gets_its_own_part_of_the_picture() {
    // two screens as on a desk: the second is higher up and upright
    let all = RECT { left: 0, top: -2, right: 6, bottom: 4 };
    let px: Vec<u32> = (0..36).collect();
    let second = RECT { left: 4, top: -2, right: 6, bottom: 4 };
    let mut strip = vec![0; 7 * 6];
    lay(&px, &all, &second, &mut strip, 7, 5);
    assert_eq!(strip[5..7], [0xFF00_0004, 0xFF00_0005]);
    assert_eq!(strip[40..42], [0xFF00_0022, 0xFF00_0023]);
    assert!(strip[..5].iter().all(|&p| p == 0));
    let first = RECT { left: 0, top: 0, right: 4, bottom: 3 };
    lay(&px, &all, &first, &mut strip, 7, 0);
    assert_eq!(strip[0], 0xFF00_0000 | 12);
}

fn turn() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    lock(&TURN)
}

#[test]
fn a_picture_is_known_by_the_windows_in_it() {
    let _turn = turn();
    let all = RECT { left: 0, top: 0, right: 2, bottom: 1 };
    remember(&[7, 5], all, Arc::new(vec![1, 1]));
    remember(&[5, 7], all, Arc::new(vec![2, 2]));
    assert_eq!(remembered(&[7, 5], &all).unwrap()[0], 2);
    assert!(remembered(&[7], &all).is_none(), "a window went elsewhere");
    (10..14).for_each(|w| remember(&[w], all, Arc::new(vec![3, 3])));
    assert!(remembered(&[5, 7], &all).is_none() && lock(&SHOTS).len() == SHOTS_KEPT);
    assert!(remembered(&[13], &RECT { right: 3, ..all }).is_none(), "other screens");
}

#[test]
fn a_blinking_cursor_is_no_change_but_a_missing_window_is() {
    let all = RECT { left: 0, top: 0, right: 100, bottom: 100 };
    let window = RECT { left: 50, top: 50, right: 150, bottom: 90 }; // partly off the screen
    let desk = vec![0x0020_4060u32; 10_000];
    let mut app = desk.clone();
    (50..90).for_each(|y| app[y * 100 + 50..(y + 1) * 100].fill(0x00F0_F0F0));
    let mut blink = app.clone();
    blink[60 * 100 + 60..][..5].fill(0);
    assert!(alike(&app, &blink, &all, &[window]) && !alike(&desk, &app, &all, &[window]));
    assert!(alike(&desk, &app, &all, &[]) && alike(&desk, &app, &all, &[RECT { left: 200, right: 300, ..window }]));
}

/// The program shows its window at once but paints it only after 900 ms, as a browser may.
#[test]
fn it_holds_the_picture_until_a_slow_program_has_painted() {
    if !motion::enabled() { return; }
    let _turn = turn();
    let at = RECT { left: 0, top: 0, right: 400, bottom: 300 };
    let w = unsafe { CreateWindowExW(0, wide("STATIC").as_ptr(), null(), WS_POPUP | WS_VISIBLE, 40, 40, 300, 200, null_mut(), null_mut(), null_mut(), null()) };
    let painted = Arc::new(Mutex::new(Instant::now()));
    let go = |leave: Vec<usize>, come: Vec<usize>| {
        let (tx, end) = channel();
        let (painted, id) = (painted.clone(), w as usize);
        let copy = move |_| {
            let there = unsafe { IsWindowVisible(id as HWND) } != 0 && *painted.lock().unwrap() <= Instant::now();
            Some(vec![if there { 0x00F0_F0F0 } else { 0x0020_4060 }; 400 * 300])
        };
        let t = Instant::now();
        let covered = slide(vec![(at, 0)], Change { next: true, closes: false, leave, come }, copy, move || _ = tx.send(Instant::now()));
        assert!(covered, "gave up after {:?}, animations {}", t.elapsed(), motion::enabled());
        end
    };
    let end = go(vec![w as usize], vec![]);
    unsafe { ShowWindow(w, SW_HIDE) };
    end.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(remembered(&[w as usize], &at).unwrap()[0], 0x00F0_F0F0);

    let when = Instant::now() + Duration::from_millis(900);
    *painted.lock().unwrap() = when;
    let end = go(vec![], vec![w as usize]);
    unsafe { ShowWindow(w, SW_SHOWNOACTIVATE) };
    assert!(end.recv_timeout(Duration::from_secs(10)).unwrap() >= when, "the bare desktop would have been seen");
    assert_eq!(remembered(&[], &at).unwrap()[0], 0x0020_4060);
    unsafe { DestroyWindow(w) };
}

/// The whole way with invented pictures, on a Windows desktop nobody sees.
#[test]
fn it_covers_first_and_a_new_slide_cuts_the_old_one_short() {
    use std::sync::atomic::AtomicUsize;
    let _turn = turn();
    let at = RECT { left: 0, top: 0, right: 64, bottom: 48 };
    let (copies, ends) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    // the dock's thread waits for the slide meanwhile: nothing here may need an answer from it
    let class = wide("STATIC");
    let dock = unsafe { CreateWindowExW(WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TOOLWINDOW, class.as_ptr(), null(), WS_POPUP, 0, 0, 9, 9, null_mut(), null_mut(), null_mut(), null()) } as usize;
    unsafe { ShowWindow(dock as HWND, SW_SHOWNOACTIVATE) };
    let go = |works: bool| {
        let (copies, ends) = (copies.clone(), ends.clone());
        let copy = move |r: RECT| {
            copies.fetch_add(1, Relaxed);
            unsafe {
                SetWindowDisplayAffinity(dock as HWND, WDA_EXCLUDEFROMCAPTURE);
                SetWindowDisplayAffinity(dock as HWND, 0);
            }
            works.then(|| vec![0x0033_6699; ((r.right - r.left) * (r.bottom - r.top)) as usize])
        };
        slide(vec![(at, dock)], Change { next: true, closes: false, leave: vec![], come: vec![] }, copy, move || _ = ends.fetch_add(1, Relaxed))
    };
    if !motion::enabled() {
        return assert!(!go(true));
    }
    assert!(!go(false), "no picture: no slide");
    assert!(go(true) && playing());
    assert_eq!(ends.load(Relaxed), 0);
    assert!(go(true));
    let t = Instant::now();
    while (playing() || ends.load(Relaxed) == 0) && t.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(ends.load(Relaxed), 1, "the first one was cut short");
    assert!(!playing());
    unsafe { DestroyWindow(dock as HWND) };
}

/// SLIDE_SHOT=<folder>: times the parts at the size of a real desk and leaves some frames as raw pixels.
#[test]
#[ignore = "measures, checks nothing"]
fn times_and_frames() {
    let Ok(dir) = std::env::var("SLIDE_SHOT") else { return };
    let all = RECT { left: 0, top: -256, right: 3640, bottom: 1664 };
    let at = [RECT { left: 0, top: 0, right: 2560, bottom: 1440 }, RECT { left: 2560, top: -256, right: 3640, bottom: 1664 }];
    let picture = |c: u32| (0..3640 * 1920u32).map(|i| c + ((i % 3640 / 20 % 128) << 8) + (i / 3640 / 15 % 128)).collect::<Vec<_>>();
    let (old, new) = (picture(0x0080_2010), picture(0x0010_2080));
    let t = Instant::now();
    let mut strips: Vec<Strip> = at.iter().map(|&r| Strip::new(r, null_mut(), true).unwrap()).collect();
    println!("made {:?}", t.elapsed());
    for (px, new) in [(&old, false), (&new, true)] {
        let t = Instant::now();
        strips.iter_mut().for_each(|s| s.picture(px, &all, new));
        println!("laid {:?}", t.elapsed());
    }
    strips.iter().for_each(|s| s.show(0.0));
    let t = Instant::now();
    (0..100).for_each(|i| strips.iter().for_each(|s| s.show(i as f32 / 100.0)));
    println!("one frame {:?}", t.elapsed() / 100);
    for (i, t) in [0.0, 0.1, 0.4, 1.0].into_iter().enumerate() {
        for (k, s) in strips.iter_mut().enumerate() {
            let (w, h) = (s.size().cx as usize, s.size().cy as usize);
            let (x, wide) = (shown_at(t, w as i32, true) as usize, 2 * w + GAP as usize);
            let px = s.pixels();
            let part: Vec<u8> = (0..h).flat_map(|y| &px[y * wide + x..][..w]).flat_map(|p| p.to_le_bytes()).collect();
            std::fs::write(format!("{dir}/{i}_{k}_{w}x{h}.raw"), part).unwrap();
        }
    }
}
