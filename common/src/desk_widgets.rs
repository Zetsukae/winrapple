//! Which widgets stand on the desktop and where. The desktop (rust-explorer) shows them; its menu and Settings switch them.
//! `%APPDATA%\WinRust\widgets.txt`: a line per widget, `clock<tab>on<tab>x<tab>y`; one that is off keeps its last place.
use std::{fs, path::PathBuf, sync::OnceLock};
use windows_sys::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, PostMessageW, RegisterWindowMessageW};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Clock,
    Today,
    Month,
    System,
    Music,
}

pub const ALL: [Kind; 5] = [Kind::Clock, Kind::Today, Kind::Month, Kind::System, Kind::Music];

impl Kind {
    fn key(self) -> &'static str {
        ["clock", "today", "month", "system", "music"][self as usize]
    }
    pub fn name(self) -> &'static str {
        match self {
            Kind::Clock => crate::t!("Часы", "Clock", ar: "الساعة", ja: "時計", pt: "Relógio", zh: "时钟", cs: "Hodiny", es: "Reloj", de: "Uhr", fr: "Horloge", tr: "Saat", tw: "時鐘", ko: "시계", uk: "Годинник", pl: "Zegar"),
            Kind::Today => crate::t!("Сегодня", "Today", ar: "اليوم", ja: "今日", pt: "Hoje", zh: "今天", cs: "Dnes", es: "Hoy", de: "Heute", fr: "Aujourd’hui", tr: "Bugün", tw: "今天", ko: "오늘", uk: "Сьогодні", pl: "Dzisiaj"),
            Kind::Month => crate::t!("Месяц", "Month", ar: "الشهر", ja: "月", pt: "Mês", zh: "月历", cs: "Měsíc", es: "Mes", de: "Monat", fr: "Mois", tr: "Ay", tw: "月曆", ko: "월", uk: "Місяць", pl: "Miesiąc"),
            Kind::System => crate::t!("Система", "System", ar: "النظام", ja: "システム", pt: "Sistema", zh: "系统", cs: "Systém", es: "Sistema", de: "System", fr: "Système", tr: "Sistem", tw: "系統", ko: "시스템", uk: "Система", pl: "System"),
            Kind::Music => crate::t!("Музыка", "Music", ar: "الموسيقى", ja: "ミュージック", pt: "Música", zh: "音乐", cs: "Hudba", es: "Música", de: "Musik", fr: "Musique", tr: "Müzik", tw: "音樂", ko: "음악", uk: "Музика", pl: "Muzyka"),
        }
    }
}

/// The heading over the switches.
pub fn title() -> &'static str {
    crate::t!("Виджеты", "Widgets", ar: "الأدوات", ja: "ウィジェット", pt: "Widgets", zh: "小组件", cs: "Widgety", es: "Widgets", de: "Widgets", fr: "Widgets", tr: "Araçlar", tw: "小工具", ko: "위젯", uk: "Віджети", pl: "Widżety")
}

/// A widget's switch and its place on the icon grid, in px like a saved icon; None until it was placed once.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Spot {
    pub on: bool,
    pub at: Option<(i32, i32)>,
}

pub type Spots = [Spot; ALL.len()];

/// Unknown and broken lines are skipped: older and newer files both load.
fn parse(text: &str) -> Spots {
    let mut out = Spots::default();
    for line in text.lines() {
        let f: Vec<&str> = line.trim_end().split('\t').collect();
        let Some(k) = ALL.iter().position(|k| k.key() == f[0]) else { continue };
        let n = |i: usize| f.get(i).and_then(|v| v.parse().ok());
        out[k] = Spot { on: f.get(1) == Some(&"on"), at: n(2).zip(n(3)) };
    }
    out
}

fn text(spots: &Spots) -> String {
    ALL.iter().zip(spots).map(|(k, s)| format!("{}\t{}{}\n", k.key(), if s.on { "on" } else { "off" }, s.at.map_or(String::new(), |(x, y)| format!("\t{x}\t{y}")))).collect()
}

fn file() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("WinRust").join("widgets.txt")
}

pub fn load() -> Spots {
    parse(&fs::read_to_string(file()).unwrap_or_default())
}

fn save(spots: &Spots) {
    if let Some(dir) = file().parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(file(), text(spots));
}

pub fn on(kind: Kind) -> bool {
    load()[kind as usize].on
}

/// Remembers where a widget was dropped.
pub fn place(kind: Kind, at: (i32, i32)) {
    let mut s = load();
    s[kind as usize].at = Some(at);
    save(&s);
}

/// The message that makes the desktop read the file again.
pub fn msg() -> u32 {
    static MSG: OnceLock<u32> = OnceLock::new();
    *MSG.get_or_init(|| unsafe { RegisterWindowMessageW(windows_sys::w!("WinRappleWidgetsChanged")) })
}

/// The message that asks the bar for the date panel, or to close it again; wp: the widget that was clicked.
/// With lp 1: for the player's window instead.
pub fn date_msg() -> u32 {
    static MSG: OnceLock<u32> = OnceLock::new();
    *MSG.get_or_init(|| unsafe { RegisterWindowMessageW(windows_sys::w!("WinRappleDatePanel")) })
}

/// Shows or hides a widget.
pub fn flip(kind: Kind) {
    let mut s = load();
    s[kind as usize].on ^= true;
    save(&s);
    if msg() != 0 {
        unsafe { PostMessageW(HWND_BROADCAST, msg(), 0, 0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_keeps_switches_and_places() {
        let mut s = Spots::default();
        s[0] = Spot { on: true, at: Some((-1200, 40)) };
        s[2] = Spot { on: false, at: Some((7, 9)) };
        s[3].on = true;
        assert_eq!(parse(&text(&s)), s);
        assert_eq!(parse(""), Spots::default()); // nothing on the desktop until it is asked for
        assert_eq!(parse("weather\ton\t1\t2\nclock\ton\tx\t5\n\n")[0], Spot { on: true, at: None });
    }
}
