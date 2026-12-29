//! rust-search: NTFS search service + Alt+Space launcher; disables Windows Search (reversibly) unless the user keeps it.
use crate::*;

/// Where launchers before the change journal kept the originals; turned into the journal's first lines, then deleted.
pub(crate) const STATE: &str = r"HKLM\SOFTWARE\plugin-launcher\rust-search";
pub(crate) const SB_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Search";

pub(crate) fn search_host_exe() -> &'static str {
    i18n::shell_block::search_host_exe(i18n::windows_build())
}

pub(crate) fn sh_key() -> String {
    i18n::shell_block::ifeo_key(search_host_exe())
}

pub(crate) fn prog_dir() -> PathBuf {
    program_files().join("rs-search")
}

/// Whether this installer holds the search (payload.txt). One without it never offers the search, leaves an installed one
/// alone on updates, and can still remove it.
pub(crate) fn carried() -> bool {
    PAYLOAD.iter().any(|(name, _)| *name == "rs.exe")
}

/// Without a copy to put back, a search whose exe an antivirus took still counts: its switch is the way to remove it.
pub(crate) fn search_installed() -> bool {
    prog_dir().join("rs.exe").is_file() || (!carried() && leftovers("rust-search"))
}

/// What this plugin changed in the system (journal.rs). An install by an older launcher is read from STATE: the Windows
/// defaults where it saved nothing.
pub(crate) fn journal() -> Result<Journal, String> {
    let j = Journal::open("rust-search", || {
        if !i18n::reg::exists(STATE, None) && !prog_dir().join("rs.exe").is_file() {
            return vec![]; // never installed
        }
        let ws = svc_mode(reg_dword(STATE, "WSearchStart"), reg_dword(STATE, "WSearchDelayed")).unwrap_or("delayed-auto");
        let sb = reg_dword(STATE, "SearchboxMode").unwrap_or(2);
        vec![
            Entry::Svc { name: "WSearch".into(), mode: ws.into() },
            Entry::Reg { key: sh_key(), name: "Debugger".into(), old: None },
            Entry::Reg { key: SB_KEY.into(), name: "SearchboxTaskbarMode".into(), old: Some(("REG_DWORD".into(), sb.to_string())) },
        ]
    })?;
    let _ = reg_del_tree(STATE);
    Ok(j)
}

/// Stripped Windows builds (LTSC ISOs run through a debloater) have no WSearch service: nothing to switch off, not an error.
pub(crate) fn has_wsearch() -> bool {
    i18n::svc::exists("WSearch")
}

/// The switch in the component's settings: Windows' own search stays on next to ours (#1011). No value = off. In HKLM, where only
/// an administrator writes; a preference, so it outlives an uninstall.
const KEEP_KEY: &str = r"HKLM\SOFTWARE\plugin-launcher";
const KEEP: &str = "KeepWindowsSearch";

pub(crate) fn keep_windows_search() -> bool {
    i18n::reg::get_dword(KEEP_KEY, KEEP) == Some(1)
}

/// What the component says instead of its usual text (which promises to switch Windows' search off) while that one is kept.
pub(crate) fn kept_text(plugin: &str) -> Option<&'static str> {
    (plugin == "rust-search" && keep_windows_search()).then(|| t!("Быстрый поиск файлов по NTFS (Alt+Space). Поиск Windows остаётся включённым рядом с ним: так выбрано в настройках компонента.", "Fast NTFS file search (Alt+Space). Windows' own search stays on next to it, as chosen in this component's settings.", ar: "بحث سريع عن ملفات NTFS (Alt+Space). يبقى بحث Windows نفسه يعمل بجانبه، كما اخترت في إعدادات هذا المكوّن.", ja: "NTFS の高速ファイル検索 (Alt+Space)。このコンポーネントの設定により、Windows 検索も有効のままになります。", pt: "Pesquisa rápida de arquivos em NTFS (Alt+Space). A pesquisa do Windows continua ativa ao lado dela, como escolhido nas configurações deste componente.", zh: "基于 NTFS 的快速文件搜索（Alt+Space）。按照此组件的设置，Windows 自带的搜索同时保持启用。", es: "Búsqueda rápida de archivos en NTFS (Alt+Espacio). La búsqueda de Windows sigue activa junto a ella, según la configuración de este componente.", de: "Schnelle NTFS-Dateisuche (Alt+Space). Die Windows-Suche bleibt daneben eingeschaltet, wie in den Einstellungen dieser Komponente gewählt.", fr: "Recherche rapide de fichiers NTFS (Alt+Espace). La recherche Windows reste active à côté, comme choisi dans les paramètres de ce composant.", tr: "Hızlı NTFS dosya araması (Alt+Space). Bu bileşenin ayarlarında seçildiği gibi Windows araması da açık kalır.", tw: "基於 NTFS 的快速檔案搜尋（Alt+Space）。依照此元件的設定，Windows 內建的搜尋會同時保持啟用。", ko: "빠른 NTFS 파일 검색(Alt+Space). 이 구성 요소의 설정에 따라 Windows 검색도 계속 켜져 있습니다.", uk: "Швидкий пошук файлів по NTFS (Alt+Space). Пошук Windows лишається ввімкненим поруч із ним: так вибрано в налаштуваннях компонента.", pl: "Szybkie wyszukiwanie plików NTFS (Alt+Spacja). Wyszukiwanie Windows pozostaje obok niego włączone, zgodnie z ustawieniami tego składnika."))
}

/// Turns the switch. With the search installed Windows changes at once; else the next install reads it. The choice is stored
/// last: after an error the switch stands where it was and the same click tries again.
pub(crate) fn set_keep_windows_search(keep: bool) -> Result<(), String> {
    WARN.lock().unwrap().clear();
    if search_installed() {
        init()?; // whose taskbar setting it is
        let j = journal()?;
        // the launcher looks for the SearchHost block only when it starts, and from then on ends SearchHost
        let running = run("taskkill", &["/f", "/im", "rs-launcher.exe"]).is_ok();
        let r = if keep { give_back_windows_search(&j) } else { block_windows_search(&j) };
        if running {
            let _ = winrust_common::launch::program(&prog_dir().join("rs-launcher.exe").to_string_lossy());
        }
        r?;
    }
    reg_add_dword(KEEP_KEY, KEEP, u32::from(keep))?;
    log(&format!("rust-search: {KEEP}={} {}", keep as u8, WARN.lock().unwrap().join(" | ")));
    Ok(())
}

/// Windows Search off, every old value in the journal first.
fn block_windows_search(j: &Journal) -> Result<(), String> {
    if has_wsearch() {
        j.set_svc("WSearch", "disabled")?;
        let _ = i18n::svc::stop("WSearch");
    } else {
        WARN.lock().unwrap().push(t!("службы Windows Search (WSearch) нет в этой системе: шаг пропущен", "the Windows Search service (WSearch) does not exist on this system: step skipped", ar: "خدمة Windows Search (WSearch) غير موجودة في هذا النظام: تم تخطي الخطوة", ja: "Windows Search サービス (WSearch) がこのシステムに存在しません: 手順をスキップしました", pt: "o serviço Pesquisa do Windows (WSearch) não existe neste sistema: etapa ignorada", zh: "此系统上不存在 Windows Search 服务（WSearch）：已跳过该步骤", es: "el servicio Búsqueda de Windows (WSearch) no existe en este sistema: paso omitido", de: "Der Windows-Suchdienst (WSearch) existiert auf diesem System nicht: Schritt übersprungen", fr: "le service Windows Search (WSearch) n’existe pas sur ce système : étape ignorée", tr: "Bu sistemde Windows Arama hizmeti (WSearch) mevcut değil: adım atlandı", tw: "此系統上不存在 Windows Search 服務（WSearch）：已略過此步驟", uk: "служби Windows Search (WSearch) немає в цій системі: крок пропущено", pl: "usługa Windows Search (WSearch) nie istnieje w tym systemie: pominięto krok").into());
    }
    // The Start/Win+S search UI host (SearchUI.exe / SearchApp.exe / SearchHost.exe depending on Windows build) is not a service,
    // so it gets the same IFEO trick as taskmgr: Windows runs `cmd /c exit` instead.
    let exe = search_host_exe();
    j.set_reg(&i18n::shell_block::ifeo_key(exe), "Debugger", "REG_SZ", "cmd.exe /c exit")?;
    let _ = run("taskkill", &["/f", "/im", exe]);
    // cosmetic, and UCPD may deny it (#299)
    soft("SearchboxTaskbarMode", j.set_reg(SB_KEY, "SearchboxTaskbarMode", "REG_DWORD", "0"));
    Ok(())
}

/// Windows Search as it was before the install (one that was off stays off).
fn give_back_windows_search(j: &Journal) -> Result<(), String> {
    j.give_back()?;
    start_wsearch();
    Ok(())
}

fn start_wsearch() {
    let k = svc_key("WSearch");
    if svc_mode(reg_dword(&k, "Start"), reg_dword(&k, "DelayedAutostart")).is_some_and(|m| m.ends_with("auto")) {
        let _ = i18n::svc::start("WSearch");
    }
}

pub(crate) fn install() -> Result<(), String> {
    let j = journal()?; // before anything changes: a failed install is rolled back from it
    let keep = keep_windows_search();
    if keep {
        give_back_windows_search(&j)?; // an update; before the launcher starts, which ends SearchHost while the block is there
    }
    with_payload(&["rs.exe", "rs-launcher.exe"], |src| {
        run(src.join("rs.exe").to_str().unwrap(), &["--install"])?; // copies itself to Program Files, registers boot tasks
        let dst = prog_dir().join("rs-launcher.exe"); // must live somewhere stable: --autostart registers its own path
        let _ = run("taskkill", &["/f", "/im", "rs-launcher.exe"]);
        put(&src.join("rs-launcher.exe"), &dst)?;
        if logon_task("rs-launcher", &dst) {
            let _ = reg_del_val(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "rs-launcher");
        } else {
            run(dst.to_str().unwrap(), &["--autostart"])?; // fallback: Run key
        }
        // Before the launcher starts: it looks for the SearchHost block only then. Started first, a first install left it
        // without its guard, and Windows' search ran on until the next sign-in.
        let blocked = if keep { Ok(()) } else { block_windows_search(&j) };
        // with the desktop user's normal token (launch::program): started from here it would inherit admin rights, and
        // every file opened from search would run elevated too. Also after a failed block: an update keeps its launcher.
        let _ = winrust_common::launch::program(&dst.to_string_lossy());
        blocked
    })
}

/// The drives' indexes: index-C.bin, and index-C.bin.tmp while one is written.
fn index_files(dir: &Path) -> Vec<PathBuf> {
    let ours = |name: &str| {
        let name = name.to_ascii_lowercase();
        name.strip_suffix(".tmp").unwrap_or(&name).strip_prefix("index-").and_then(|s| s.strip_suffix(".bin"))
            .is_some_and(|drive| drive.len() == 1 && drive.as_bytes()[0].is_ascii_lowercase())
    };
    fs::read_dir(dir).into_iter().flatten().flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()) && e.file_name().to_str().is_some_and(ours))
        .map(|e| e.path())
        .collect()
}

pub(crate) fn uninstall() -> Result<(), String> {
    // Restore Windows Search before removing the launcher, keeping an empty journal until rs.exe is gone so a
    // retry never mistakes the already-restored install for a pre-journal one and replays legacy defaults (#3315).
    let j = journal()?;
    j.give_back()?;
    let _ = run("taskkill", &["/f", "/im", "rs-launcher.exe"]);
    let _ = reg_del_val(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "rs-launcher");
    let _ = crate::task::delete("rs-launcher");
    start_wsearch();
    let files = if carried() {
        // run the unpacked copy: an exe cannot delete itself, so the installed one would leave its folder behind
        with_payload(&["rs.exe"], |src| run(src.join("rs.exe").to_str().unwrap(), &["--uninstall"]))
    } else {
        crate::task::delete_prefix("rs-search").and_then(|()| {
            let cache = PathBuf::from(winrust_common::launch::windows_dir()).join(r"System32\config\systemprofile\AppData\Local\rs-search");
            super::owned::remove(&cache, &index_files(&cache))
        })
    };
    // Also reached on first-install rollback, even if no executable was ever copied.
    let cleanup = tool_files("rust-search").and_then(|paths| super::owned::remove(&prog_dir(), &paths));
    let files = files.and(cleanup);
    // what the text search remembered about the user's files (the registry backups next to it stay)
    if let Some(local) = user_local_appdata() {
        winrust_common::launch::as_user(|| fs::remove_file(local.join(r"rs-search\content.bin")));
    }
    j.finish_if(files.is_ok() && !prog_dir().join("rs.exe").is_file());
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_index_files_go_with_the_search() {
        let dir = env::temp_dir().join(format!("winrapple-index-{}", std::process::id()));
        fs::create_dir_all(dir.join("index-D.bin")).unwrap(); // a folder is not ours
        let ours = ["index-C.bin", "index-E.bin.tmp"];
        for name in ours.iter().chain(&["index-AB.bin", "index-1.bin", "index-C.bin.bak", "content.bin", "rs.exe"]) {
            fs::write(dir.join(name), b"x").unwrap();
        }
        let mut found: Vec<_> = index_files(&dir).iter().map(|p| p.file_name().unwrap().to_str().unwrap().to_string()).collect();
        found.sort();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(found, ours);
        assert!(index_files(&dir).is_empty()); // no folder: nothing to remove
    }

    #[test]
    fn a_search_that_is_not_carried_is_not_offered() {
        let names = || PLUGINS.iter().filter(|p| offered(p.name)).map(|p| p.name);
        assert_eq!(names().any(|n| n == "rust-search"), carried());
        assert_eq!(names().count(), PLUGINS.len() - usize::from(!carried()));
        // both programs or neither: an install unpacks the two
        assert_eq!(carried(), PAYLOAD.iter().any(|(n, _)| *n == "rs-launcher.exe"));
    }
    /// 1.0.0 installed the search. The update must renew the rest and touch neither a working search nor what is left of one.
    #[test]
    fn an_update_without_the_search_leaves_it_as_it_is() {
        if carried() {
            return;
        }
        let payload: Vec<(&str, &[u8])> = PAYLOAD.iter().map(|(name, _)| (*name, b"new".as_slice())).collect();
        for before in [&["rs.exe", "rs-launcher.exe"][..], &["rs-launcher.exe"], &[]] {
            let dir = env::temp_dir().join(format!("winrapple-update-{}-{}", std::process::id(), before.len()));
            let (work, pf) = (dir.join("work"), dir.join("pf"));
            fs::create_dir_all(&work).unwrap();
            fs::create_dir_all(&pf).unwrap();
            for name in before.iter().chain(&["topbar.exe"]) {
                fs::write(pf.join(name), b"old").unwrap();
            }
            let done = crate::update::engine::apply_embedded(
                &work, "v1.0.1", &payload, |name| vec![pf.join(name)].into_iter().filter(|p| p.is_file()).collect(),
                &|from, to| fs::copy(from, to).map(|_| ()).map_err(|e| e.to_string()), || Some(Ok(false)), || Ok(()),
            );
            let kept = before.iter().all(|n| fs::read(pf.join(n)).is_ok_and(|b| b == b"old"));
            let read = |name: &str| fs::read(pf.join(name)).ok();
            let (bar, search) = (read("topbar.exe"), ["rs.exe", "rs-launcher.exe"].map(read));
            fs::remove_dir_all(&dir).unwrap();
            assert!(done.is_ok_and(|m| m.contains("topbar.exe") && !m.contains("rs.exe")));
            assert_eq!(bar.as_deref(), Some(&b"new"[..]));
            assert_eq!(search.map(|f| f.is_some()), ["rs.exe", "rs-launcher.exe"].map(|n| before.contains(&n)));
            assert!(kept, "the search was changed");
        }
    }
}
