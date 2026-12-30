//! Which widgets stand on the desktop and where. The desktop (rust-explorer) shows them; its menu and Settings switch them.
//! `%APPDATA%\WinRust\widgets.txt`: a line per widget, `clock<tab>on<tab>x<tab>y<tab>small`; one that is off keeps its last place
//! and size. A dash: not chosen yet.
use std::{fs, path::PathBuf, sync::OnceLock};
use windows_sys::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, PostMessageW, RegisterWindowMessageW};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Clock,
    Today,
    Month,
    System,
    Music,
    Batteries,
    World,
    Countdown,
    Notes,
    Photos,
}

pub const ALL: [Kind; 10] = [Kind::Clock, Kind::Today, Kind::Month, Kind::System, Kind::Music, Kind::Batteries, Kind::World, Kind::Countdown, Kind::Notes, Kind::Photos];

impl Kind {
    fn key(self) -> &'static str {
        ["clock", "today", "month", "system", "music", "batteries", "world", "countdown", "notes", "photos"][self as usize]
    }
    pub fn name(self) -> &'static str {
        match self {
            Kind::Clock => crate::t!("Часы", "Clock", ar: "الساعة", ja: "時計", pt: "Relógio", zh: "时钟", cs: "Hodiny", es: "Reloj", de: "Uhr", fr: "Horloge", tr: "Saat", tw: "時鐘", ko: "시계", uk: "Годинник", pl: "Zegar"),
            Kind::Today => crate::t!("Сегодня", "Today", ar: "اليوم", ja: "今日", pt: "Hoje", zh: "今天", cs: "Dnes", es: "Hoy", de: "Heute", fr: "Aujourd’hui", tr: "Bugün", tw: "今天", ko: "오늘", uk: "Сьогодні", pl: "Dzisiaj"),
            Kind::Month => crate::t!("Месяц", "Month", ar: "الشهر", ja: "月", pt: "Mês", zh: "月历", cs: "Měsíc", es: "Mes", de: "Monat", fr: "Mois", tr: "Ay", tw: "月曆", ko: "월", uk: "Місяць", pl: "Miesiąc"),
            Kind::System => crate::t!("Система", "System", ar: "النظام", ja: "システム", pt: "Sistema", zh: "系统", cs: "Systém", es: "Sistema", de: "System", fr: "Système", tr: "Sistem", tw: "系統", ko: "시스템", uk: "Система", pl: "System"),
            Kind::Music => crate::t!("Музыка", "Music", ar: "الموسيقى", ja: "ミュージック", pt: "Música", zh: "音乐", cs: "Hudba", es: "Música", de: "Musik", fr: "Musique", tr: "Müzik", tw: "音樂", ko: "음악", uk: "Музика", pl: "Muzyka"),
            Kind::Batteries => crate::t!("Батареи", "Batteries", ar: "البطاريات", ja: "バッテリー", pt: "Baterias", zh: "电池", cs: "Baterie", es: "Baterías", de: "Batterien", fr: "Batteries", tr: "Piller", tw: "電池", ko: "배터리", uk: "Батареї", pl: "Baterie"),
            Kind::World => crate::t!("Мировое время", "World clock", ar: "الساعة العالمية", ja: "世界時計", pt: "Relógio mundial", zh: "世界时钟", cs: "Světový čas", es: "Reloj mundial", de: "Weltuhr", fr: "Horloge mondiale", tr: "Dünya saati", tw: "世界時鐘", ko: "세계 시계", uk: "Світовий час", pl: "Zegar światowy"),
            Kind::Countdown => crate::t!("Обратный отсчёт", "Countdown", ar: "العد التنازلي", ja: "カウントダウン", pt: "Contagem regressiva", zh: "倒数日", cs: "Odpočet", es: "Cuenta atrás", de: "Countdown", fr: "Compte à rebours", tr: "Geri sayım", tw: "倒數日", ko: "디데이", uk: "Зворотний відлік", pl: "Odliczanie"),
            Kind::Notes => crate::t!("Заметка", "Note", ar: "ملاحظة", ja: "メモ", pt: "Nota", zh: "便笺", cs: "Poznámka", es: "Nota", de: "Notiz", fr: "Note", tr: "Not", tw: "便箋", ko: "메모", uk: "Нотатка", pl: "Notatka"),
            Kind::Photos => crate::t!("Фотографии", "Photos", ar: "الصور", ja: "写真", pt: "Fotos", zh: "照片", cs: "Fotky", es: "Fotos", de: "Fotos", fr: "Photos", tr: "Fotoğraflar", tw: "相片", ko: "사진", uk: "Фотографії", pl: "Zdjęcia"),
        }
    }
}

/// Two by two cells of the icon grid, four by two, four by four.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Size {
    #[default]
    Small,
    Medium,
    Large,
}

pub const SIZES: [Size; 3] = [Size::Small, Size::Medium, Size::Large];

impl Size {
    fn key(self) -> &'static str {
        ["small", "medium", "large"][self as usize]
    }
    pub fn name(self) -> &'static str {
        match self {
            Size::Small => crate::t!("Маленький", "Small", ar: "صغير", ja: "小", pt: "Pequeno", zh: "小", cs: "Malý", es: "Pequeño", de: "Klein", fr: "Petit", tr: "Küçük", tw: "小", ko: "작게", uk: "Малий", pl: "Mały"),
            Size::Medium => crate::t!("Средний", "Medium", ar: "متوسط", ja: "中", pt: "Médio", zh: "中", cs: "Střední", es: "Mediano", de: "Mittel", fr: "Moyen", tr: "Orta", tw: "中", ko: "보통", uk: "Середній", pl: "Średni"),
            Size::Large => crate::t!("Большой", "Large", ar: "كبير", ja: "大", pt: "Grande", zh: "大", cs: "Velký", es: "Grande", de: "Groß", fr: "Grand", tr: "Büyük", tw: "大", ko: "크게", uk: "Великий", pl: "Duży"),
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
    /// None: the one the widget comes with.
    pub size: Option<Size>,
}

impl Spot {
    pub fn size(&self, kind: Kind) -> Size {
        self.size.unwrap_or(if matches!(kind, Kind::System | Kind::Music | Kind::World) { Size::Medium } else { Size::Small })
    }
}

pub type Spots = [Spot; ALL.len()];

/// Unknown and broken lines are skipped: older and newer files both load.
fn parse(text: &str) -> Spots {
    let mut out = Spots::default();
    for line in text.lines() {
        let f: Vec<&str> = line.trim_end().split('\t').collect();
        let Some(k) = ALL.iter().position(|k| k.key() == f[0]) else { continue };
        let n = |i: usize| f.get(i).and_then(|v| v.parse().ok());
        out[k] = Spot { on: f.get(1) == Some(&"on"), at: n(2).zip(n(3)), size: f.get(4).and_then(|v| SIZES.into_iter().find(|s| s.key() == *v)) };
    }
    out
}

fn text(spots: &Spots) -> String {
    ALL.iter().zip(spots).map(|(k, s)| format!("{}\t{}\t{}\t{}\n", k.key(), if s.on { "on" } else { "off" }, s.at.map_or("-\t-".into(), |(x, y)| format!("{x}\t{y}")), s.size.map_or("-", Size::key))).collect()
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

/// What the user gave a widget: the note, the folder of the photos, the cities, the date. A file of its own each, plain text.
pub fn kept(kind: Kind) -> String {
    fs::read_to_string(kept_file(kind)).unwrap_or_default()
}

/// Written beside it first: when the disk is full the old text is still there.
pub fn keep(kind: Kind, text: &str) {
    let (to, new) = (kept_file(kind), kept_file(kind).with_extension("new"));
    if let Some(dir) = to.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if fs::write(&new, text).is_ok() {
        let _ = fs::rename(new, to);
    }
}

fn kept_file(kind: Kind) -> PathBuf {
    file().with_file_name(format!("widget-{}.txt", kind.key()))
}

/// Remembers where a widget was dropped.
pub fn place(kind: Kind, at: (i32, i32)) {
    let mut s = load();
    s[kind as usize].at = Some(at);
    save(&s);
}

/// Remembers the size of a widget.
pub fn resize(kind: Kind, size: Size) {
    let mut s = load();
    s[kind as usize].size = Some(size);
    save(&s);
}

/// The message that makes the desktop read the file again.
pub fn msg() -> u32 {
    static MSG: OnceLock<u32> = OnceLock::new();
    *MSG.get_or_init(|| unsafe { RegisterWindowMessageW(windows_sys::w!("WinRappleWidgetsChanged")) })
}

/// The message that asks the bar for the date panel, or to close it again; wp: the widget that was clicked.
/// With lp 1: for the player's window instead; `ASK_BATTERIES`: for the levels of the devices; `SHOW_DEVICES`: for the Bluetooth panel.
pub fn date_msg() -> u32 {
    static MSG: OnceLock<u32> = OnceLock::new();
    *MSG.get_or_init(|| unsafe { RegisterWindowMessageW(windows_sys::w!("WinRappleDatePanel")) })
}

pub const ASK_BATTERIES: isize = 3;
pub const SHOW_DEVICES: isize = 4;
/// The window class of the cards. The bar sends any of them the levels with WM_COPYDATA, `BATTERIES` as its dwData.
pub const CLASS: &str = "WinRappleWidget";
pub const BATTERIES: usize = 0x5752_4241;

/// The battery of a mouse, a headset, ...; `glyph`: its sign in Windows' icon font.
#[derive(Clone, PartialEq, Debug)]
pub struct Battery {
    pub name: String,
    pub percent: u8,
    pub glyph: char,
}

pub fn batteries_text(all: impl Iterator<Item = Battery>) -> String {
    all.map(|b| format!("{}\t{}\t{}\n", b.percent, b.glyph, b.name.replace(char::is_control, " "))).collect()
}

/// Another program may have sent it: broken lines are skipped, and there are never more than 16.
pub fn batteries_from(text: &str) -> Vec<Battery> {
    text.lines().filter_map(|line| {
        let mut f = line.splitn(3, '\t');
        let (percent, glyph, name) = (f.next()?.parse().ok().filter(|p| *p <= 100)?, f.next()?.chars().next()?, f.next()?.trim());
        (!name.is_empty()).then(|| Battery { name: name.chars().take(80).collect(), percent, glyph })
    }).take(16).collect()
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
    fn batteries_arrive_as_they_were_sent() {
        let one = |name: &str, percent| Battery { name: name.into(), percent, glyph: '\u{E962}' };
        let all = vec![one("MX Master 3S", 80), one("Наушники", 0)];
        assert_eq!(batteries_from(&batteries_text(all.iter().cloned())), all);
        assert_eq!(batteries_from(&batteries_text([one("a\tb\nc", 5)].into_iter())), [one("a b c", 5)]);
        assert!(batteries_from("101\tx\tname\n5\t\tname\n5\tx\nx\tx\tname\n5\tx\t \n").is_empty());
        assert_eq!(batteries_from(&"5\tx\tname\n".repeat(99)).len(), 16);
    }

    #[test]
    fn the_file_keeps_switches_and_places() {
        let mut s = Spots::default();
        s[0] = Spot { on: true, at: Some((-1200, 40)), size: Some(Size::Large) };
        s[2] = Spot { on: false, at: Some((7, 9)), size: None };
        s[4].size = Some(Size::Small);
        s[3].on = true;
        assert_eq!(parse(&text(&s)), s);
        assert_eq!(parse(""), Spots::default()); // nothing on the desktop until it is asked for
        assert_eq!(parse("weather\ton\t1\t2\nclock\ton\tx\t5\n\n")[0], Spot { on: true, at: None, size: None });
        // a file from before there were sizes
        let old = parse("clock\ton\t3\t4\nsystem\toff\nmusic\ton\t5\t6\thuge\n");
        assert_eq!(old[0], Spot { on: true, at: Some((3, 4)), size: None });
        assert_eq!([old[0].size(Kind::Clock), old[3].size(Kind::System), old[4].size(Kind::Music)], [Size::Small, Size::Medium, Size::Medium]);
    }
}
