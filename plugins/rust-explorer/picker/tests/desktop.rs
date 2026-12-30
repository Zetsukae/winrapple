//! Actual window on a private, never switched-to desktop. Only a test fixture is ever opened.
#![allow(unsafe_op_in_unsafe_fn)]
use std::{env,fs,ptr::{null,null_mut},thread,time::{Instant,Duration}};
use windows_sys::{core::w, Win32::{Foundation::*,System::{ProcessStatus::*,StationsAndDesktops::*,Threading::*},UI::WindowsAndMessaging::*}};
use winrust_picker::{Choice,folder,open,save};

#[link(name="user32")]
unsafe extern "system" { fn GetGuiResources(h: HANDLE, kind:u32)->u32; }

#[test]
#[ignore="creates an isolated Windows desktop"]
fn native_open() {
    let root=env::temp_dir().join(format!("winrust-picker-{}-files",std::process::id()));
    fs::create_dir(&root).unwrap();
    let n=env::var("PICKER_FILES").ok().and_then(|s|s.parse::<usize>().ok()).unwrap_or(24);
    let count=env::var("PICKER_RUNS").ok().and_then(|s|s.parse::<usize>().ok()).unwrap_or(16);
    let (ext,spec)=match env::var("PICKER_FILTER").as_deref() {
        Ok("programs")=>("exe","Programs|*.exe;*.bat;*.cmd;*.com;*.lnk|All|*.*|"),
        Ok("images")=>("jpg","Images|*.jpg;*.jpeg;*.png;*.bmp;*.gif;*.tif;*.tiff;*.webp|"),
        Ok("media")=>("wav","Media|*.mp3;*.wav;*.wma;*.m4a;*.aac;*.flac;*.ogg;*.opus;*.mp4;*.m4v;*.mkv;*.avi;*.wmv;*.3gp|*.*|*.*|"),
        Ok("registry")=>("reg","*.reg|*.reg|"),
        Ok("subtitles")=>("srt","*.srt|*.srt|"),
        Ok("video")=>("mp4","Video\0*.mp4;*.m4v;*.mov;*.wmv"),
        Ok("exe")=>("exe","Programs (*.exe)|*.exe|"),
        _=>("txt","Text (*.txt)|*.txt|All files|*.*|"),
    };
    for i in 1..=n { fs::write(root.join(format!("File {i:02}.{ext}")),b"sample").unwrap(); }
    let target=root.join(format!("File 02.{ext}"));
    fs::write(root.join("not-a-match.bin"),b"sample").unwrap();
    unsafe {
        let name:Vec<u16>=format!("PickerTest{}\0",std::process::id()).encode_utf16().collect();
        let desk=CreateDesktopW(name.as_ptr(),null(),null(),0,GENERIC_ALL,null());
        assert!(!desk.is_null());
        let saved=GetThreadDesktop(GetCurrentThreadId());
        assert_ne!(SetThreadDesktop(desk),0);
        let owner=CreateWindowExW(0,w!("STATIC"),w!("Test"),WS_POPUP|WS_VISIBLE,0,0,400,400,null_mut(),null_mut(),null_mut(),null());
        assert!(!owner.is_null());
        let desktop=desk as isize;
        println!("index,ready_ms,listed_ms,closed_ms,handles,gdi,user,peak_kib");
        for i in 0..count {
            let (tx,rx)=std::sync::mpsc::channel::<Instant>();
            let test=thread::spawn(move ||{
                assert_ne!(SetThreadDesktop(desktop as _),0);
                let t=rx.recv().unwrap();
                let h=loop {
                    let h=FindWindowW(w!("WinRust.OpenPicker"),null());
                    if !h.is_null() && IsWindowVisible(h)!=0 { break h; }
                    if t.elapsed().as_secs()>=5 { return None; }
                    thread::sleep(Duration::from_millis(1));
                };
                SendMessageW(h,WM_NULL,0,0);
                let ready=t.elapsed();
                let rows=GetDlgItem(h,1003);
                while SendMessageW(rows,LB_GETCOUNT,0,0)!=n as isize {
                    if t.elapsed().as_secs()>=8 { PostMessageW(h,WM_CLOSE,0,0);return None; }
                    thread::sleep(Duration::from_millis(1));
                }
                let listed=t.elapsed();
                match i%4 {
                    0=>{PostMessageW(h,WM_COMMAND,IDCANCEL as _,0);}
                    1=>{PostMessageW(h,WM_COMMAND,1007,0);}
                    2=>{
                        SendMessageW(rows,LB_SETCURSEL,1,0);
                        PostMessageW(h,WM_COMMAND,1003|((LBN_DBLCLK as usize)<<16),rows as _);
                    }
                    _=>{
                        let name:Vec<u16>=format!("File 02.{ext}\0").encode_utf16().collect();
                        SendDlgItemMessageW(h,1004,WM_SETTEXT,0,name.as_ptr() as _);
                        PostMessageW(h,WM_COMMAND,IDOK as _,0);
                    }
                }
                Some((ready,listed))
            });
            let t=Instant::now();
            tx.send(t).unwrap();
            let result=open(owner,Some(&root),spec,false);
            let elapsed=t.elapsed();
            let (ready,listed)=test.join().unwrap().expect("dialog ready and filtered");
            assert_eq!(result,match i%4 {0=>Choice::Cancel,1=>Choice::Windows,_=>Choice::File(target.clone())});
            let p=GetCurrentProcess();
            let mut handles=0;
            GetProcessHandleCount(p,&mut handles);
            let mut mem=PROCESS_MEMORY_COUNTERS::default();
            GetProcessMemoryInfo(p,&mut mem,size_of::<PROCESS_MEMORY_COUNTERS>() as u32);
            println!("{i},{:.3},{:.3},{:.3},{handles},{},{},{}",ready.as_secs_f64()*1e3,listed.as_secs_f64()*1e3,elapsed.as_secs_f64()*1e3,GetGuiResources(p,0),GetGuiResources(p,1),mem.PeakWorkingSetSize/1024);
        }
        DestroyWindow(owner);
        SetThreadDesktop(saved);
        CloseDesktop(desk);
    }
    fs::remove_dir_all(root).unwrap();
}

unsafe fn picture(h:HWND,file:&std::path::Path) {
    use windows_sys::Win32::Graphics::Gdi::*;
    let mut r=RECT::default();
    GetWindowRect(h,&mut r);
    let (w,hh)=(r.right-r.left,r.bottom-r.top);
    let screen=GetDC(null_mut());
    let dc=CreateCompatibleDC(screen);
    let bmp=CreateCompatibleBitmap(screen,w,hh);
    let old=SelectObject(dc,bmp);
    windows_sys::Win32::Storage::Xps::PrintWindow(h,dc,2);
    SelectObject(dc,old);
    let mut info=BITMAPINFO::default();
    info.bmiHeader=BITMAPINFOHEADER { biSize:40,biWidth:w,biHeight:-hh,biPlanes:1,biBitCount:32,..Default::default() };
    let mut px=vec![0u8;(w*hh*4) as usize];
    GetDIBits(dc,bmp,0,hh as u32,px.as_mut_ptr().cast(),&mut info,0);
    DeleteObject(bmp);
    DeleteDC(dc);
    ReleaseDC(null_mut(),screen);
    fs::write(file,[&w.to_le_bytes()[..],&hh.to_le_bytes()[..],&px[..]].concat()).unwrap();
}

unsafe fn until<T>(what:&str,f:impl Fn()->Option<T>) -> T {
    let t=Instant::now();
    loop {
        if let Some(x)=f() { return x; }
        assert!(t.elapsed().as_secs()<8,"{what}");
        thread::sleep(Duration::from_millis(5));
    }
}

/// A whole walk through saving, with pictures on the way.
#[test]
#[ignore="opens the window; run it on a desktop of its own"]
fn save_pictures() {
    let out=std::path::PathBuf::from(env::var_os("PICKER_PICTURES").expect("PICKER_PICTURES"));
    let root=env::temp_dir().join(format!("winrust-picker-{}-save",std::process::id()));
    fs::create_dir(&root).unwrap();
    for d in ["Holiday","Music","Work"] { fs::create_dir(root.join(d)).unwrap(); }
    for (f,n) in [("Budget.txt",2300),("Letter to Sam.txt",812),("Notes.txt",48_000)] { fs::write(root.join(f),vec![b' ';n]).unwrap(); }
    let base=root.clone();
    let test=thread::spawn(move || unsafe {
        let h=until("window",|| { let h=FindWindowW(w!("WinRust.OpenPicker"),null());(!h.is_null() && IsWindowVisible(h)!=0).then_some(h) });
        let read=|id:i32| { let mut b=[0u16;600];let n=SendDlgItemMessageW(h,id,WM_GETTEXT,600,b.as_mut_ptr() as _);String::from_utf16_lossy(&b[..n as usize]) };
        let typed=|id:i32,s:&str| { let s:Vec<u16>=s.encode_utf16().chain([0]).collect();SendDlgItemMessageW(h,id,WM_SETTEXT,0,s.as_ptr() as _); };
        let press=|id:i32| { PostMessageW(h,WM_COMMAND,id as _,0); };
        let list=GetDlgItem(h,1003);
        let rows=|n:isize| until("rows",|| (SendMessageW(list,LB_GETCOUNT,0,0)==n && windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(list)!=0).then_some(()));
        let question=|| until("question",|| {
            let mut q=null_mut();
            loop {
                q=FindWindowExW(null_mut(),q,w!("#32770"),null());
                if q.is_null() { return None; }
                if GetWindow(q,GW_OWNER)==h && IsWindowVisible(q)!=0 { return Some(q); }
            }
        });
        rows(6);
        thread::sleep(Duration::from_millis(500));
        SendMessageW(h,WM_NCACTIVATE,1,0);
        assert_eq!(read(1004),"Notes.txt");
        picture(h,&out.join("save.raw"));
        // a name no file can have, then a folder typed as the name
        let status=read(1006);
        typed(1004,"a?b");
        press(IDOK);
        until("refused",|| (read(1006)!=status).then_some(()));
        typed(1004,"Work");
        press(IDOK);
        until("in the folder",|| read(1001).ends_with("Work").then_some(()));
        assert_eq!(read(1004),"Notes.txt");
        press(1000);
        rows(6);
        // a new folder: another row is clicked while its name is typed, and the right one gets it
        press(1015);
        until("box",|| (!GetDlgItem(h,1016).is_null()).then_some(()));
        thread::sleep(Duration::from_millis(200));
        picture(h,&out.join("folder.raw"));
        typed(1016,"Trip");
        SendMessageW(list,LB_SETCURSEL,0,0);
        PostMessageW(h,WM_COMMAND,1016|((EN_KILLFOCUS as usize)<<16),0);
        until("named",|| base.join("Trip").is_dir().then_some(()));
        rows(7);
        assert!(base.join("Holiday").is_dir());
        assert_eq!(read(1004),"Notes.txt");
        press(1015);
        let edit=until("box",|| { let e=GetDlgItem(h,1016);(!e.is_null()).then_some(e) });
        typed(1016,"Rome");
        PostMessageW(edit,WM_KEYDOWN,13,1);
        until("entered",|| read(1001).ends_with("Rome").then_some(()));
        press(1000);
        rows(8);
        // the file is there: no, then yes
        press(IDOK);
        let q=question();
        thread::sleep(Duration::from_millis(400));
        picture(q,&out.join("replace.raw"));
        PostMessageW(q,WM_COMMAND,2,0);
        until("back",|| (IsWindow(q)==0).then_some(()));
        rows(8);
        assert!(IsWindow(h)!=0);
        press(IDOK);
        PostMessageW(question(),WM_COMMAND,101,0);
    });
    assert_eq!(save(null_mut(),Some(&root),"Text (*.txt)|*.txt|All files|*.*|","Notes.txt"),Choice::File(root.join("Notes.txt")));
    test.join().unwrap();
    assert_eq!(fs::metadata(root.join("Notes.txt")).unwrap().len(),48_000); // the caller writes, not the window
    // a new name closes at once, with its type
    let test=thread::spawn(|| unsafe {
        let h=until("window",|| { let h=FindWindowW(w!("WinRust.OpenPicker"),null());(!h.is_null() && IsWindowVisible(h)!=0).then_some(h) });
        until("rows",|| (SendDlgItemMessageW(h,1003,LB_GETCOUNT,0,0)==8).then_some(()));
        SendDlgItemMessageW(h,1004,WM_SETTEXT,0,w!("Plan") as _);
        PostMessageW(h,WM_COMMAND,IDOK as _,0);
    });
    assert_eq!(save(null_mut(),Some(&root),"Text (*.txt)|*.txt|","Notes.txt"),Choice::File(root.join("Plan.txt")));
    test.join().unwrap();
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore="opens the window; run it on a desktop of its own"]
fn folder_pictures() {
    let out=std::path::PathBuf::from(env::var_os("PICKER_PICTURES").expect("PICKER_PICTURES"));
    let root=env::temp_dir().join(format!("winrust-picker-{}-folder",std::process::id()));
    fs::create_dir(&root).unwrap();
    for d in ["Holiday","Music","Work"] { fs::create_dir(root.join(d)).unwrap(); }
    for (f,n) in [("Beach.jpg",2_300_000),("Sunset.jpg",812_000)] { fs::write(root.join(f),vec![b' ';n]).unwrap(); }
    // what is done in the window once its five rows are there, and what it answers
    let walk=|act: fn(HWND,&std::path::Path,&dyn Fn(isize))| {
        let out=out.clone();
        let test=thread::spawn(move || unsafe {
            let h=until("window",|| { let h=FindWindowW(w!("WinRust.OpenPicker"),null());(!h.is_null() && IsWindowVisible(h)!=0).then_some(h) });
            let list=GetDlgItem(h,1003);
            let rows=|n:isize| until("rows",|| (SendMessageW(list,LB_GETCOUNT,0,0)==n && windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(list)!=0).then_some(()));
            rows(5);
            act(h,&out,&rows);
        });
        let answer=folder(null_mut(),Some(&root));
        test.join().unwrap();
        answer
    };
    unsafe fn select(h:HWND,row:usize) { unsafe {
        SendDlgItemMessageW(h,1003,LB_SETCURSEL,row,0);
        SendMessageW(h,WM_COMMAND,1003|((LBN_SELCHANGE as usize)<<16),0);
    } }
    // nothing chosen: the folder that is open
    assert_eq!(walk(|h,_,_| unsafe { PostMessageW(h,WM_COMMAND,IDOK as _,0); }),Choice::File(root.clone()));
    // a file cannot be chosen, the row of a folder can
    assert_eq!(walk(|h,out,_| unsafe {
        thread::sleep(Duration::from_millis(500));
        SendMessageW(h,WM_NCACTIVATE,1,0);
        select(h,4);
        until("no file",|| (SendDlgItemMessageW(h,1003,LB_GETCURSEL,0,0)==-1).then_some(()));
        select(h,0);
        thread::sleep(Duration::from_millis(100));
        picture(h,&out.join("choose.raw"));
        let (mut r,mut l)=(RECT::default(),RECT::default());
        GetWindowRect(h,&mut r);
        MoveWindow(h,20,20,300,300,1);
        thread::sleep(Duration::from_millis(200));
        picture(h,&out.join("choose-small.raw"));
        // no drive's button reaches the line under the list
        GetWindowRect(GetDlgItem(h,1006),&mut l);
        for id in 1030..1056 { let b=GetDlgItem(h,id); if !b.is_null() && IsWindowVisible(b)!=0 { GetWindowRect(b,&mut r);assert!(r.bottom<=l.top); } }
        PostMessageW(h,WM_COMMAND,IDOK as _,0);
    }),Choice::File(root.join("Holiday")));
    // into a folder with a double click, and to a drive
    assert_eq!(walk(|h,_,rows| unsafe {
        select(h,2);
        SendMessageW(h,WM_COMMAND,1003|((LBN_DBLCLK as usize)<<16),0);
        rows(0);
        PostMessageW(h,WM_COMMAND,IDOK as _,0);
    }),Choice::File(root.join("Work")));
    assert_eq!(walk(|h,_,_| unsafe {
        PostMessageW(h,WM_COMMAND,1032,0);
        until("the drive",|| { let mut b=[0u16;64];let n=SendDlgItemMessageW(h,1001,WM_GETTEXT,64,b.as_mut_ptr() as _);(String::from_utf16_lossy(&b[..n as usize])==r"C:\").then_some(()) });
        PostMessageW(h,WM_COMMAND,IDOK as _,0);
    }),Choice::File(r"C:\".into()));
    fs::remove_dir_all(root).unwrap();
}

/// Pictures of the window as raw pixels, for the eye: `PICKER_PICTURES` names their folder.
#[test]
#[ignore="opens the window; run it on a desktop of its own"]
fn pictures() {
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    let out=std::path::PathBuf::from(env::var_os("PICKER_PICTURES").expect("PICKER_PICTURES"));
    let root=env::temp_dir().join(format!("winrust-picker-{}-pictures",std::process::id()));
    fs::create_dir(&root).unwrap();
    for d in ["Holiday","Music","Work"] { fs::create_dir(root.join(d)).unwrap(); }
    for (f,n) in [("Budget.txt",2300),("Letter to Sam.txt",812),("Notes.txt",48_000),("Recipes.txt",1_900_000)] { fs::write(root.join(f),vec![b' ';n]).unwrap(); }
    let test=thread::spawn(move || unsafe {
        let h=loop {
            let h=FindWindowW(w!("WinRust.OpenPicker"),null());
            if !h.is_null() && IsWindowVisible(h)!=0 { break h; }
            thread::sleep(Duration::from_millis(5));
        };
        thread::sleep(Duration::from_millis(800));
        let shot=|name:&str| picture(h,&out.join(name));
        SendMessageW(h,WM_NCACTIVATE,1,0);
        SendMessageW(GetDlgItem(h,1003),LB_SETCURSEL,4,0);
        shot("open.raw");
        if winrust_common::style::one_bar() {
            let hit=|x:i32,y:i32| {
                let mut p=POINT { x,y };
                ClientToScreen(h,&mut p);
                SendMessageW(h,WM_NCHITTEST,0,((p.y<<16)|(p.x&0xffff)) as isize) as u32
            };
            let mut r=RECT::default();
            GetClientRect(h,&mut r);
            assert_eq!([hit(r.right-20,26),hit(300,2),hit(300,48),hit(r.right-60,26),hit(300,100)],[HTCLOSE,HTTOP,HTCAPTION,HTCAPTION,HTCLIENT]);
        }
        MoveWindow(h,20,20,300,300,1);
        thread::sleep(Duration::from_millis(300));
        shot("narrow.raw");
        if winrust_common::style::one_bar() {
            SendMessageW(h,WM_NCLBUTTONDOWN,HTCLOSE as usize,0);
            SendMessageW(h,WM_NCLBUTTONUP,HTCLOSE as usize,0);
        } else { PostMessageW(h,WM_CLOSE,0,0); }
    });
    assert_eq!(open(null_mut(),Some(&root),"Text (*.txt)|*.txt|All files|*.*|",false),Choice::Cancel);
    test.join().unwrap();
    fs::remove_dir_all(root).unwrap();
}
