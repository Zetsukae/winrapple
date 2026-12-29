//! Saving: which file a typed name means, the question before a file is replaced, and the name of a new folder.
use super::*;
use winrust_common::{dialog::{self,BTN_CANCEL,BTN_PRIMARY,ButtonLayout,DialogButton,DialogSpec,Tone}, files::is_device_name, tf};

/// The name without the dots and blanks Windows drops from its end; None if no file can have it.
fn file_name(typed: &str) -> Option<&str> {
    let name=typed.trim_start().trim_end_matches([' ','.']);
    let bad=|c: char| c<' ' || r#"<>:"/\|?*"#.contains(c);
    let device=is_device_name(name.split('.').next().unwrap_or("").trim_end());
    (!name.is_empty() && !name.contains(bad) && !device).then_some(name)
}

/// What a typed name means in `folder`: the place exactly as typed, should it be a folder to go to, and the file to save.
/// The chosen type's extension is added unless the name has it or another one that is `known`; a dot at the end asks for none.
pub(crate) fn target(typed: &str, folder: &Path, mask: &str, known: impl Fn(&str) -> bool) -> Option<(PathBuf,Option<PathBuf>)> {
    let typed=typed.trim().trim_matches('"').trim();
    if typed.is_empty() || (typed.as_bytes().get(1)==Some(&b':') && !Path::new(typed).is_absolute()) { return None; }
    let place=folder.join(typed);
    let last=typed.rsplit(['\\','/']).next().unwrap_or("");
    if matches!(last,""|"."|"..") { return Some((place,None)); }
    let name=file_name(last)?;
    let mut file=name.to_owned();
    let wanted=mask.split(';').next().and_then(|m| m.trim().strip_prefix("*.")).filter(|e| !e.is_empty() && !e.contains(['*','?']));
    let other=name.rsplit_once('.').is_some_and(|(stem,ext)| !stem.is_empty() && known(ext));
    if let Some(ext)=wanted && !last.ends_with('.') && !other && !listing::matches(name,mask) {
        file=format!("{name}.{ext}");
    }
    Some((place,Some(folder.join(&typed[..typed.len()-last.len()]).join(file))))
}

/// Whether files of this extension belong to some program on this PC.
pub(crate) fn known(ext: &str) -> bool {
    !ext.is_empty() && !ext.contains(['\\',' ']) && winrust_common::reg::exists(&format!(r"HKCR\.{ext}"),None)
}

/// A folder's new name beside it, if it can have that name.
pub(crate) fn folder_name(typed: &str) -> Option<String> { file_name(typed.trim()).map(str::to_owned) }

pub(crate) fn new_folder() -> &'static str {
    t!("Новая папка", "New folder", ar: "مجلد جديد", ja: "新しいフォルダー", pt: "Nova pasta", zh: "新建文件夹", cs: "Nová složka", es: "Nueva carpeta", de: "Neuer Ordner", fr: "Nouveau dossier", tr: "Yeni klasör", tw: "新增資料夾", ko: "새 폴더", uk: "Нова тека", pl: "Nowy folder")
}

pub(crate) fn save_label() -> &'static str {
    t!("Сохранить", "Save", ar: "حفظ", ja: "保存", pt: "Salvar", zh: "保存", cs: "Uložit", es: "Guardar", de: "Speichern", fr: "Enregistrer", tr: "Kaydet", tw: "儲存", ko: "저장", uk: "Зберегти", pl: "Zapisz")
}

pub(crate) fn bad_name() -> &'static str {
    t!("Недопустимое имя", "This name cannot be used", ar: "لا يمكن استخدام هذا الاسم", ja: "この名前は使えません", pt: "Este nome não pode ser usado", zh: "无法使用此名称", cs: "Tento název nelze použít", es: "Este nombre no se puede usar", de: "Dieser Name ist nicht möglich", fr: "Ce nom ne peut pas être utilisé", tr: "Bu ad kullanılamaz", tw: "無法使用此名稱", ko: "이 이름은 사용할 수 없습니다", uk: "Цю назву не можна використати", pl: "Nie można użyć tej nazwy")
}

/// Asks before the file is replaced. The safe answer is the one Enter gives.
pub(crate) fn replace(h: HWND, file: &Path) -> bool {
    let name=file.file_name().unwrap_or_default().to_string_lossy();
    let folder=file.parent().and_then(Path::file_name).map_or_else(|| file.parent().unwrap_or(file).to_string_lossy(),|n| n.to_string_lossy());
    let spec=DialogSpec {
        title:save_label().into(),
        brand:"winrapple".into(),
        heading:tf!("«{}» уже существует. Заменить?", "“{}” already exists. Replace it?", ar: "\"{}\" موجود بالفعل. هل تريد استبداله؟", ja: "「{}」は既に存在します。置き換えますか?", pt: "“{}” já existe. Substituir?", zh: "“{}”已存在。要替换吗？", cs: "„{}“ již existuje. Nahradit?", es: "«{}» ya existe. ¿Reemplazarlo?", de: "„{}“ ist bereits vorhanden. Ersetzen?", fr: "« {} » existe déjà. Le remplacer ?", tr: "“{}” zaten var. Değiştirilsin mi?", tw: "「{}」已存在。要取代嗎？", ko: "“{}”이(가) 이미 있습니다. 바꾸시겠습니까?", uk: "«{}» вже існує. Замінити?", pl: "„{}” już istnieje. Zastąpić?", name),
        body:tf!("Содержимое файла в папке «{}» будет потеряно.", "The file in the folder “{}” will lose its present content.", ar: "سيفقد الملف في المجلد \"{}\" محتواه الحالي.", ja: "フォルダー「{}」のファイルの現在の内容は失われます。", pt: "O arquivo na pasta “{}” perderá o conteúdo atual.", zh: "文件夹“{}”中该文件的现有内容将丢失。", cs: "Soubor ve složce „{}“ přijde o současný obsah.", es: "El archivo de la carpeta «{}» perderá su contenido actual.", de: "Die Datei im Ordner „{}“ verliert ihren jetzigen Inhalt.", fr: "Le fichier du dossier « {} » perdra son contenu actuel.", tr: "“{}” klasöründeki dosya şimdiki içeriğini kaybedecek.", tw: "資料夾「{}」中該檔案的現有內容將會遺失。", ko: "“{}” 폴더에 있는 파일의 현재 내용이 사라집니다.", uk: "Вміст файлу в теці «{}» буде втрачено.", pl: "Plik w folderze „{}” straci obecną zawartość.", folder),
        bullets:vec![],
        icon:"\u{e7ba}",
        icon_tone:Tone::Warn,
        layout:ButtonLayout::Row,
        default_id:BTN_CANCEL,
        buttons:vec![
            DialogButton::new(BTN_PRIMARY,t!("Заменить", "Replace", ar: "استبدال", ja: "置き換える", pt: "Substituir", zh: "替换", cs: "Nahradit", es: "Reemplazar", de: "Ersetzen", fr: "Remplacer", tr: "Değiştir", tw: "取代", ko: "바꾸기", uk: "Замінити", pl: "Zastąp"),Some(Tone::Danger)),
            DialogButton::new(BTN_CANCEL,window::cancel(),None),
        ],
    };
    dialog::ask(h,&spec)==BTN_PRIMARY
}

/// Opens the box for a new folder's name over its row in the list.
pub(crate) unsafe fn rename_box(h: HWND, v: &View, name: &str) {
    let list=GetDlgItem(h,LIST);
    let Some(at)=v.visible.borrow().iter().position(|&i| { let row=&v.rows.borrow()[i];row.dir && row.name==name }) else { return };
    SendMessageW(list,LB_SETCURSEL,at,0);
    let mut r=RECT::default();
    SendMessageW(list,LB_GETITEMRECT,at,&mut r as *mut _ as _);
    MapWindowPoints(list,h,&mut r as *mut _ as _,2);
    let round=winrust_common::style::one_bar();
    let (wide,high)=(v.px(260).min(r.right-r.left-v.px(40)),if round { v.px(22) } else { r.bottom-r.top-v.px(4) });
    let edit=CreateWindowExW(0,w("EDIT").as_ptr(),w(name).as_ptr(),WS_CHILD|WS_VISIBLE|WS_TABSTOP|(if round { 0 } else { WS_BORDER })|ES_AUTOHSCROLL as u32,
        r.left+v.px(32),(r.top+r.bottom-high)/2,wide,high,h,RENAME as usize as _,GetModuleHandleW(null()),null());
    if edit.is_null() { return; }
    v.naming.replace(name.to_owned());
    SendMessageW(edit,WM_SETFONT,v.fonts.get()[0] as _,1);
    if round {
        SetWindowRgn(edit,CreateRoundRectRgn(0,0,wide+1,high+1,v.px(10),v.px(10)),0);
        SendMessageW(edit,EM_SETMARGINS,(EC_LEFTMARGIN|EC_RIGHTMARGIN) as usize,(v.px(5)*0x10001) as _);
    }
    SetWindowPos(edit,HWND_TOP,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE);
    SetFocus(edit);
    SendMessageW(edit,EM_SETSEL,0,-1);
}

/// The folder of that box and the name typed; the box closes. None when it is not open.
pub(crate) unsafe fn close_rename(h: HWND, v: &View) -> Option<(String,String)> {
    let edit=GetDlgItem(h,RENAME);
    if edit.is_null() { return None; }
    let typed=text(edit);
    if GetFocus()==edit { SetFocus(GetDlgItem(h,LIST)); }
    DestroyWindow(edit);
    Some((v.naming.take(),typed)) // not the selected row: a click elsewhere may have moved that
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(typed: &str, mask: &str) -> Option<String> {
        let known=|e: &str| ["txt","md","jpg"].contains(&e.to_ascii_lowercase().as_str());
        target(typed,Path::new(r"D:\Work"),mask,known).map(|(_,f)| f.map_or("folder".into(),|f| f.to_string_lossy().into_owned()))
    }

    #[test]
    fn the_type_is_added_only_where_it_is_missing() {
        for (typed,want) in [("notes","notes.txt"),("notes.TXT","notes.TXT"),("notes.md","notes.md"),("plan 1.2","plan 1.2.txt"),("notes.","notes"),(".profile",".profile.txt"),(" \"a b\" ","a b.txt")] {
            assert_eq!(file(typed,"*.txt").as_deref(),Some(format!(r"D:\Work\{want}").as_str()),"{typed}");
        }
        assert_eq!(file("notes","*.*").as_deref(),Some(r"D:\Work\notes"));
        assert_eq!(file("photo.jpg","*.jpeg;*.jpg").as_deref(),Some(r"D:\Work\photo.jpg"));
    }

    #[test]
    fn a_path_leads_out_of_the_folder() {
        assert_eq!(file(r"E:\Other\a","*.txt").as_deref(),Some(r"E:\Other\a.txt"));
        assert_eq!(file(r"Sub\a","*.txt").as_deref(),Some(r"D:\Work\Sub\a.txt"));
        for typed in ["..",r"Sub\",r"E:\"] { assert_eq!(file(typed,"*.txt").as_deref(),Some("folder"),"{typed}"); }
        // a folder's name goes to the folder: the reader looks at the place as typed first
        assert_eq!(target("Sub",Path::new(r"D:\Work"),"*.txt",|_| false).unwrap().0,Path::new(r"D:\Work\Sub"));
    }

    #[test]
    fn names_windows_cannot_have_are_refused() {
        for typed in [""," ","a?","a:b","E:a","con","NUL.txt","com1 .log","a|b","...","a<b"] { assert_eq!(file(typed,"*.txt"),None,"{typed}"); }
        assert_eq!(folder_name(" Trip. ").as_deref(),Some("Trip"));
        assert_eq!(folder_name(r"a\b"),None);
    }
}
