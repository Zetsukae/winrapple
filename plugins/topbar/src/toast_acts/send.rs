//! Tells an app that a button on its message was pressed, the way Windows does it: through the class the app registered
//! (INotificationActivationCallback).
//!
//! The bar may run elevated, and a class started from there would be elevated too. The bar then starts itself with the
//! user's own rights (`topbar --toast-act <pipe>`) and gives that copy the click through a pipe. A reply is never put on a
//! command line, where other programs could read it. Both ends make sure the other one is this very program.

use super::{Acts, Kind, parse};
use crate::agent::pipe;
use crate::notif_activate::{ACT_LAUNCH_FAILED, ACT_OK, ACTIVATE_DONE, com_guard, find_start_lnk};
use std::io::{Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::sync::{Mutex, atomic::{AtomicU32, Ordering::Relaxed}};
use std::time::{Duration, Instant};
use windows::{
    Win32::{
        System::Com::{CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, CoAllowSetForegroundWindow, CoCreateInstance},
        UI::Notifications::{INotificationActivationCallback, NOTIFICATION_USER_INPUT_DATA},
    },
    core::{GUID, HSTRING, PCWSTR},
};
use windows_sys::Win32::{
    Foundation::{ERROR_PIPE_CONNECTED, GetLastError, HANDLE, INVALID_HANDLE_VALUE, LocalFree},
    Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX},
    System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId, PIPE_NOWAIT, PIPE_REJECT_REMOTE_CLIENTS, PIPE_WAIT, SetNamedPipeHandleState},
    UI::WindowsAndMessaging::{AllowSetForegroundWindow, PostMessageW},
};

/// An app that is not running has to start first.
const ANSWER: Duration = Duration::from_secs(25);
const CONNECT: Duration = Duration::from_secs(6);
const MAX: usize = 1 << 16;
const LOOK_AGAIN: Duration = Duration::from_secs(600);

/// The class that takes the clicks on an app's messages. May look through the Start menu, so not on the bar's thread.
pub(super) fn activator(aumid: &str) -> Option<String> {
    type Known = Vec<(String, Option<String>, Instant)>;
    static KNOWN: Mutex<Known> = Mutex::new(Vec::new());
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    known.retain(|(_, c, at)| c.is_some() || at.elapsed() < LOOK_AGAIN); // an app may register its class later
    if let Some((_, c, _)) = known.iter().find(|(a, ..)| a.eq_ignore_ascii_case(aumid)) {
        return c.clone();
    }
    drop(known);
    let found = find_activator(aumid);
    KNOWN.lock().unwrap_or_else(|e| e.into_inner()).push((aumid.to_string(), found.clone(), Instant::now()));
    found
}

fn find_activator(aumid: &str) -> Option<String> {
    let id = aumid.trim().to_string();
    if id.is_empty() {
        return None;
    }
    // shortcuts want an apartment of their own, and the reading thread is in another kind
    let found = std::thread::spawn(move || {
        let _com = com_guard(COINIT_APARTMENTTHREADED);
        registered(&id).or_else(|| match id.split_once('!') {
            Some((family, app)) => {
                let dir = unsafe { crate::apps::package_dir(family) }?;
                parse::manifest_activator(&std::fs::read_to_string(dir.join("AppxManifest.xml")).ok()?, app)
            }
            None => unsafe { crate::apps::lnk_toast_class(&crate::wide(&find_start_lnk(&id)?.0.to_string_lossy())) },
        })
    }).join().ok().flatten()?;
    let clsid = format!("{{{}}}", found.trim().trim_matches(['{', '}']));
    guid(&clsid).map(|_| clsid)
}

fn registered(aumid: &str) -> Option<String> {
    if aumid.contains(['/', '\\']) && !aumid.starts_with('{') {
        return None; // would name another key
    }
    ["HKCU", "HKLM"].iter().find_map(|root| winrust_common::reg::get_text(&format!(r"{root}\Software\Classes\AppUserModelId\{aumid}"), "CustomActivator")).filter(|c| !c.is_empty())
}

fn guid(s: &str) -> Option<GUID> {
    let hex: String = s.trim_matches(['{', '}']).split('-').collect();
    (hex.len() == 32 && hex.is_ascii()).then(|| u128::from_str_radix(&hex, 16).ok()).flatten().map(GUID::from_u128)
}

/// One click, as it travels to the helper.
#[derive(Debug, PartialEq)]
struct Click {
    clsid: String,
    aumid: String,
    args: String,
    inputs: Vec<(String, String)>,
}

impl Click {
    fn line(&self) -> String {
        let inputs: Vec<_> = self.inputs.iter().map(|(k, v)| serde_json::json!([k, v])).collect();
        serde_json::json!({ "clsid": self.clsid, "aumid": self.aumid, "args": self.args, "inputs": inputs }).to_string() + "\n"
    }

    fn read(line: &str) -> Option<Self> {
        let v: serde_json::Value = serde_json::from_str(line).ok()?;
        let s = |k: &str| v.get(k)?.as_str().map(String::from);
        let inputs = v.get("inputs")?.as_array()?.iter().filter_map(|p| Some((p.get(0)?.as_str()?.to_string(), p.get(1)?.as_str()?.to_string()))).collect();
        Some(Self { clsid: s("clsid")?, aumid: s("aumid")?, args: s("args")?, inputs })
    }

    /// Calls the app with this process's own rights.
    fn deliver(&self) -> bool {
        let Some(clsid) = guid(&self.clsid) else { return false };
        let _com = com_guard(COINIT_APARTMENTTHREADED);
        let texts: Vec<(HSTRING, HSTRING)> = self.inputs.iter().map(|(k, v)| (k.into(), v.into())).collect();
        let data: Vec<_> = texts.iter().map(|(k, v)| NOTIFICATION_USER_INPUT_DATA { Key: PCWSTR(k.as_ptr()), Value: PCWSTR(v.as_ptr()) }).collect();
        unsafe {
            let Ok(app) = CoCreateInstance::<_, INotificationActivationCallback>(&clsid, None, CLSCTX_LOCAL_SERVER) else { return false };
            let _ = CoAllowSetForegroundWindow(&app, None);
            app.Activate(&HSTRING::from(&self.aumid), &HSTRING::from(&self.args), &data).is_ok()
        }
    }
}

/// A button was pressed: tells the app on another thread, and the card (`uid`) how it went. `text` is the reply.
pub(crate) unsafe fn press(uid: u64, id: u32, aumid: &str, acts: &Acts, button: usize, text: Option<String>) {
    let Some(b) = acts.buttons.get(button) else { return };
    let done = move |ok: bool| {
        if ok && id != 0 {
            crate::notif::dismiss(id);
        }
        let bar = crate::BAR.load(Relaxed) as windows_sys::Win32::Foundation::HWND;
        if !bar.is_null() {
            unsafe { PostMessageW(bar, ACTIVATE_DONE, uid as usize, if ok { ACT_OK } else { ACT_LAUNCH_FAILED }) };
        }
    };
    if b.kind == Kind::Link {
        crate::open(&crate::wide(&b.args));
        return done(true);
    }
    let mut inputs = acts.inputs.clone();
    if let (Some(text), Some(r)) = (text, &acts.reply) && let Some(field) = inputs.iter_mut().find(|(k, _)| *k == r.id) {
        field.1 = text;
    }
    let click = Click { clsid: acts.clsid.clone(), aumid: aumid.to_string(), args: b.args.clone(), inputs };
    AllowSetForegroundWindow(u32::MAX); // the app may want to come to the front, and the click was ours
    if !crate::shared::spawn(move || done(if winrust_common::proc::elevated() { by_helper(&click).unwrap_or(false) } else { click.deliver() })) {
        done(false);
    }
}

fn by_helper(click: &Click) -> Option<bool> {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    let exe = std::env::current_exe().ok()?;
    let name = format!(r"\\.\pipe\winrapple-toast-{}-{}", std::process::id(), NEXT.fetch_add(1, Relaxed));
    let mut end = server(&name)?;
    if !winrust_common::launch::executable_args(&exe, &["--toast-act", &name]) || !connected(&end) {
        return None;
    }
    end.write_all(click.line().as_bytes()).ok()?;
    let until = Instant::now() + ANSWER;
    while pipe::waiting(&end)? == 0 {
        if Instant::now() > until {
            return None;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut word = [0u8; 1];
    end.read_exact(&mut word).ok()?;
    Some(word[0] == b'1')
}

fn server(name: &str) -> Option<std::fs::File> {
    let sa = pipe::security()?;
    unsafe {
        let h = CreateNamedPipeW(crate::wide(name).as_ptr(), PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS, 1, MAX as u32, 64, 0, &sa);
        LocalFree(sa.lpSecurityDescriptor);
        (h != INVALID_HANDLE_VALUE).then(|| std::fs::File::from_raw_handle(h as _))
    }
}

/// Waits for our helper; any other program at the other end gets nothing.
fn connected(end: &std::fs::File) -> bool {
    let h = end.as_raw_handle() as HANDLE;
    let until = Instant::now() + CONNECT;
    unsafe {
        while ConnectNamedPipe(h, std::ptr::null_mut()) == 0 && GetLastError() != ERROR_PIPE_CONNECTED {
            if Instant::now() > until {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut pid = 0;
        GetNamedPipeClientProcessId(h, &mut pid) != 0 && pipe::is_us(pid) && SetNamedPipeHandleState(h, &PIPE_WAIT, std::ptr::null(), std::ptr::null()) != 0
    }
}

/// `topbar --toast-act <pipe>`: the short-lived copy with the user's rights.
pub(crate) fn helper(argv: &[String]) -> bool {
    if argv.get(1).is_none_or(|a| a != "--toast-act") {
        return false;
    }
    if let Some(name) = argv.get(2).filter(|n| n.starts_with(r"\\.\pipe\winrapple-toast-")) {
        let _ = answer(name, Click::deliver);
    }
    true
}

fn answer(name: &str, deliver: impl FnOnce(&Click) -> bool) -> Option<()> {
    use std::os::windows::fs::OpenOptionsExt;
    let mut end = std::fs::OpenOptions::new().read(true).write(true).security_qos_flags(windows_sys::Win32::Storage::FileSystem::SECURITY_IDENTIFICATION).open(name).ok()?;
    if !pipe::served_by_us(end.as_raw_handle() as HANDLE) {
        return None;
    }
    let click = Click::read(&pipe::read_line(&mut end)?)?;
    end.write_all(if deliver(&click) { b"1" } else { b"0" }).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn click() -> Click {
        Click { clsid: "{71E3DFFE-A4AD-4A16-A15B-7C85A2111AD8}".into(), aumid: "a!b".into(), args: "x=\"1\"&y".into(), inputs: vec![("box".into(), "Ça va?\n\"oui\" 🙂".into())] }
    }

    #[test]
    fn class_names_are_read_with_and_without_braces() {
        let want = GUID::from_u128(0x71E3DFFE_A4AD_4A16_A15B_7C85A2111AD8);
        assert_eq!(guid(&click().clsid), Some(want));
        assert_eq!(guid("71e3dffe-a4ad-4a16-a15b-7c85a2111ad8"), Some(want));
        assert_eq!((guid("{}"), guid("71E3DFFE"), guid("")), (None, None, None));
        assert_eq!(registered(r"..\..\CLSID"), None);
    }

    /// A stand-in app: what `deliver` calls, without anything being registered on the PC.
    #[windows_core::implement(INotificationActivationCallback)]
    struct App(std::sync::mpsc::Sender<(String, String, Vec<(String, String)>)>);
    impl windows::Win32::UI::Notifications::INotificationActivationCallback_Impl for App_Impl {
        fn Activate(&self, id: &PCWSTR, args: &PCWSTR, data: *const NOTIFICATION_USER_INPUT_DATA, n: u32) -> windows::core::Result<()> {
            unsafe {
                let inputs = (0..n as usize).map(|i| ((*data.add(i)).Key.to_string().unwrap(), (*data.add(i)).Value.to_string().unwrap())).collect();
                let _ = self.0.send((id.to_string()?, args.to_string()?, inputs));
            }
            Ok(())
        }
    }
    #[windows_core::implement(windows::Win32::System::Com::IClassFactory)]
    struct Factory(std::sync::mpsc::Sender<(String, String, Vec<(String, String)>)>);
    impl windows::Win32::System::Com::IClassFactory_Impl for Factory_Impl {
        fn CreateInstance(&self, _: windows::core::Ref<windows::core::IUnknown>, iid: *const GUID, out: *mut *mut std::ffi::c_void) -> windows::core::Result<()> {
            use windows::core::Interface;
            let app: INotificationActivationCallback = App(self.0.clone()).into();
            unsafe { app.query(iid, out).ok() }
        }
        fn LockServer(&self, _: windows::core::BOOL) -> windows::core::Result<()> { Ok(()) }
    }

    #[test]
    fn an_app_gets_the_button_and_the_reply() {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoRegisterClassObject, CoRevokeClassObject, REGCLS_MULTIPLEUSE};
        let _com = com_guard(COINIT_MULTITHREADED);
        let id = GUID::from_u128(0x5A1D7C30_41B2_4E0E_9E55_0C1F6B7A9D11);
        let (tx, rx) = std::sync::mpsc::channel();
        let factory: windows::Win32::System::Com::IClassFactory = Factory(tx).into();
        let reg = unsafe { CoRegisterClassObject(&id, &factory, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE) }.unwrap();
        let sent = Click { clsid: "{5A1D7C30-41B2-4E0E-9E55-0C1F6B7A9D11}".into(), ..click() };
        let ok = std::thread::spawn(move || sent.deliver()).join().unwrap();
        unsafe { CoRevokeClassObject(reg) }.unwrap();
        assert!(ok);
        assert_eq!(rx.try_recv().unwrap(), (click().aumid, click().args, click().inputs));
    }

    /// By hand: which class takes the clicks of these apps (`TOAST_APPS=a;b`), and the buttons of message `TOAST_ID`. Only reads.
    #[test]
    #[ignore = "looks at this PC"]
    fn what_this_pc_has() {
        for a in std::env::var("TOAST_APPS").unwrap_or_default().split(';').filter(|a| !a.is_empty()) {
            let t = Instant::now();
            println!("{a}: {:?} in {:?}", activator(a), t.elapsed());
        }
        if let Some(id) = std::env::var("TOAST_ID").ok().and_then(|i| i.parse().ok()) {
            let t = Instant::now();
            let acts = super::super::store::payload(id).and_then(|x| parse::parse(&x));
            println!("{acts:?} in {:?}", t.elapsed());
        }
    }

    /// The real pipe, both ends in this process: the reply arrives whole and the answer comes back.
    #[test]
    fn a_reply_goes_through_the_pipe_whole() {
        assert_eq!(Click::read(&click().line()), Some(click()));
        assert_eq!(click().line().matches('\n').count(), 1, "one line");
        let name = format!(r"\\.\pipe\winrapple-toast-test-{}", std::process::id());
        let mut end = server(&name).unwrap();
        let n = name.clone();
        let other = std::thread::spawn(move || {
            let mut got = false;
            answer(&n, |c| { got = *c == click(); got }).is_some() && got
        });
        assert!(connected(&end));
        end.write_all(click().line().as_bytes()).unwrap();
        assert!(other.join().unwrap());
        let mut word = [0u8; 1];
        end.read_exact(&mut word).unwrap();
        assert_eq!(&word, b"1");
    }
}
