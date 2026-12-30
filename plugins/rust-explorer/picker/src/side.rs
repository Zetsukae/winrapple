//! The left side: the usual places, the drives, and the folders pinned in winrapple Explorer.
use super::*;
use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW,GetLogicalDrives,GetVolumeInformationW};

pub(crate) struct Side { pub(crate) id: i32, pub(crate) path: PathBuf, pub(crate) icon: &'static str, pub(crate) label: String }

pub(crate) fn all() -> Vec<Side> {
    let icons=["\u{e80f}","\u{e7f4}","\u{e896}","\u{e8a5}","\u{eb9f}"];
    let mut all: Vec<Side>=[
        t!("Главная","Home", ar: "الرئيسية",ja:"ホーム",pt:"Início",zh:"主页", es: "Inicio",tw:"首頁", uk: "Головна", de: "Start", pl: "Strona główna"),
        t!("Рабочий стол","Desktop", ar: "سطح المكتب",ja:"デスクトップ",pt:"Área de trabalho",zh:"桌面", es: "Escritorio",tw:"桌面", uk: "Робочий стіл", de: "Desktop", pl: "Pulpit"),
        t!("Загрузки","Downloads", ar: "التنزيلات",ja:"ダウンロード",pt:"Downloads",zh:"下载", es: "Descargas",tw:"下載", uk: "Завантаження", de: "Downloads", pl: "Pobrane"),
        t!("Документы","Documents", ar: "المستندات",ja:"ドキュメント",pt:"Documentos",zh:"文档", es: "Documentos",tw:"文件", uk: "Документи", de: "Dokumente", pl: "Dokumenty"),
        t!("Изображения","Pictures", ar: "الصور",ja:"画像",pt:"Imagens",zh:"图片", es: "Imágenes",tw:"圖片", uk: "Зображення", de: "Bilder", pl: "Obrazy"),
    ].into_iter().enumerate().map(|(i,label)| Side { id:PLACE+i as i32,path:place(i as i32),icon:icons[i],label:label.into() }).collect();
    all.extend(drives());
    let text=std::env::var_os("APPDATA").and_then(|a| std::fs::read_to_string(Path::new(&a).join(r"WinRust\rust-explorer-pins.txt")).ok()).unwrap_or_default();
    let pins=pins(&text,|p| all.iter().any(|s| same(&s.path,p)));
    all.extend(pins.into_iter().enumerate().map(|(i,path)| {
        let label=path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
        Side { id:PIN+i as i32,path,icon:"\u{e8b7}",label }
    }));
    all
}

pub(crate) fn same(a: &Path, b: &Path) -> bool {
    let text=|p: &Path| p.to_string_lossy().trim_end_matches('\\').to_lowercase();
    text(a)==text(b)
}

/// The folders of Explorer's own list (`pins.rs` there) that are not `known`. They are not looked at: a share may be away.
fn pins(text: &str, known: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    text.trim_start_matches('\u{feff}').lines().map(|l| PathBuf::from(l.trim())).filter(|p| p.is_absolute() && !known(p)).take(20).collect()
}

/// Only a built-in drive is asked for its name: an empty or a network one could take long to answer.
fn drives() -> Vec<Side> {
    let all=unsafe { GetLogicalDrives() };
    (0..26).filter(|i| all>>i & 1!=0).map(|i| {
        let letter=(b'A'+i as u8) as char;
        let (path,mut name)=(format!(r"{letter}:\"),[0u16;64]);
        let root=w(&path);
        let mut name=unsafe {
            if GetDriveTypeW(root.as_ptr())!=3 { String::new() }
            else if GetVolumeInformationW(root.as_ptr(),name.as_mut_ptr(),64,null_mut(),null_mut(),null_mut(),null_mut(),0)!=0 && name[0]!=0 {
                String::from_utf16_lossy(&name[..name.iter().position(|&c| c==0).unwrap_or(64)])
            } else { t!("Локальный диск", "Local disk", ar: "قرص محلي", ja: "ローカル ディスク", pt: "Disco local", zh: "本地磁盘", es: "Disco local", de: "Lokaler Datenträger", fr: "Disque local", tr: "Yerel disk", tw: "本機磁碟", uk: "Локальний диск", pl: "Dysk lokalny").into() }
        };
        if !name.is_empty() { name.insert_str(0,"  "); }
        // the letter first: a long name loses its end
        Side { id:DRIVE+i,path:path.into(),icon:"\u{eda2}",label:format!("{letter}:{name}") }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_folders_come_once_and_without_the_usual_places() {
        let text="\u{feff}# WinRust Quick access v1\r\nC:\\Users\\Me\\Desktop\r\nD:\\Roms\r\n\r\nnot a path\r\n\\\\nas\\films\r\n";
        assert_eq!(pins(text,|p| same(p,Path::new(r"c:\users\me\desktop\"))),[PathBuf::from(r"D:\Roms"),PathBuf::from(r"\\nas\films")]);
        assert!(same(Path::new(r"D:\"),Path::new("d:")) && !same(Path::new(r"D:\"),Path::new(r"D:\a")));
    }
}
