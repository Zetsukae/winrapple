#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use winrust_common::style::{TOP,buttons_width,one_bar,paint_round};

pub(crate) unsafe fn text(h: HWND) -> String {
    let mut b = vec![0u16; (GetWindowTextLengthW(h)+1).clamp(1,32768) as usize];
    let n = GetWindowTextW(h, b.as_mut_ptr(), b.len() as i32);
    String::from_utf16_lossy(&b[..n as usize])
}

pub(crate) unsafe extern "system" fn wnd(h: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    let state = GetWindowLongPtrW(h, GWLP_USERDATA) as *const View;
    if state.is_null() { return DefWindowProcW(h,msg,wp,lp); }
    let v = &*state;
    match msg {
        WM_NCDESTROY => { SetWindowLongPtrW(h, GWLP_USERDATA, 0); }
        WM_CLOSE => { PostMessageW(h, ACTION, IDCANCEL as _, 0); return 0; }
        WM_COMMAND => { PostMessageW(h, ACTION, wp, 0); return 0; }
        WM_DPICHANGED if lp != 0 => {
            let (dpi, r) = ((wp & 0xFFFF) as i32, &*(lp as *const RECT));
            v.dpi.set(dpi);
            let old = v.fonts.replace(fonts(dpi));
            SetWindowPos(h,null_mut(),r.left,r.top,r.right-r.left,r.bottom-r.top,SWP_NOZORDER|SWP_NOACTIVATE);
            fit(h,v);
            for f in old { DeleteObject(f); } // after the controls let go of them
            InvalidateRect(h,null(),1);
            return 0;
        }
        WM_SIZE if wp != SIZE_MINIMIZED as usize => { layout(h, v); return 0; }
        WM_ERASEBKGND => {
            let mut r = RECT::default();
            GetClientRect(h,&mut r);
            FillRect(wp as _, &r,v.surface);
            return 1;
        }
        WM_PAINT if one_bar() => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h,&mut ps);
            FillRect(dc,&ps.rcPaint,v.surface);
            for id in FIELDS.into_iter().filter(|&id| !v.folders || id!=NAME) { paint_round(dc,field(h,v,id),pal().hover,1.0,v.px(6)); }
            winrust_common::style::paint_top(h,dc);
            EndPaint(h,&ps);
            return 0;
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            SetTextColor(wp as _, if GetDlgCtrlID(lp as _) == STATUS { pal().dim } else { pal().text });
            let field=one_bar() && FIELDS.contains(&GetDlgCtrlID(lp as _));
            SetBkColor(wp as _, if field { pal().hover } else { pal().bg });
            if field { SetDCBrushColor(wp as _,pal().hover);return GetStockObject(DC_BRUSH) as _; }
            return v.surface as _;
        }
        WM_DRAWITEM if lp != 0 => { paint::draw(v, &*(lp as *const DRAWITEMSTRUCT)); return 1; }
        WM_GETMINMAXINFO if lp != 0 => {
            (* (lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x:v.px(640), y:v.px(420) };
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(h,msg,wp,lp)
}

/// The boxes to type in. In the one-bar look they have no border: the window paints a round field around each.
const FIELDS: [i32; 3] = [LOCATION,QUERY,NAME];

unsafe fn field(h: HWND,v: &View,id: i32) -> RECT {
    let mut r=RECT::default();
    GetWindowRect(GetDlgItem(h,id),&mut r);
    MapWindowPoints(null_mut(),h,&mut r as *mut _ as _,2);
    let (x,y)=(v.px(FIELD_PAD.0),v.px(if id==NAME { FIELD_PAD.1-2 } else { FIELD_PAD.1 }));
    RECT { left:r.left-x,top:r.top-y,right:r.right+x,bottom:r.bottom+y }
}
const FIELD_PAD: (i32,i32) = (4,6);

/// Nothing of the picker stands between its controls in the bar: a control gets the mouse itself.
pub(crate) fn free(_: HWND,_: i32,_: i32) -> bool { true }

pub(crate) unsafe fn layout(h: HWND,v: &View) {
    if !GetDlgItem(h,RENAME).is_null() { SetFocus(GetDlgItem(h,LIST)); } // its row moves away: that name is taken
    let mut r = RECT::default();
    GetClientRect(h,&mut r);
    let (width,height)=(r.right*96/v.dpi.get(),r.bottom*96/v.dpi.get());
    let place = |id,x,y,w,hgt| {
        let c = GetDlgItem(h,id);
        let (x,y,w,hgt)=if one_bar() && FIELDS.contains(&id) {
            let (a,b)=(FIELD_PAD.0,if id==NAME { FIELD_PAD.1-2 } else { FIELD_PAD.1 });
            (x+a,y+b,w-2*a,hgt-2*b)
        } else { (x,y,w,hgt) };
        if !c.is_null() { MoveWindow(c,v.px(x),v.px(y),v.px(w),v.px(hgt),1); }
    };
    // in the one bar the row stands in its middle and leaves the window's button its place
    let (y,end)=if one_bar() { ((TOP-32)/2,width-buttons_width(1)) } else { (12,width) };
    place(BACK,12,y,34,32);
    place(UP,50,y,34,32);
    place(LOCATION,94,y,end-306,32);
    place(QUERY,end-202,y,190,32);
    let low=if v.folders { 34 } else { 0 }; // no line for a name
    place(LIST,198,56,width-210,height-153+low);
    place(STATUS,14,height-91+low,width-28,19);
    let (mut y,mut last)=(56,PLACE);
    for s in &v.side {
        if s.id/10!=last/10 && s.id-last>5 { y+=10; } // another kind
        last=s.id;
        place(s.id,12,y,176,30);
        ShowWindow(GetDlgItem(h,s.id),if y+30<=height-97+low { SW_SHOWNA } else { SW_HIDE }); // the address still leads there
        y+=31;
    }
    place(NAME,14,height-67,width-245,28);
    place(TYPES,width-220,height-67,208,240);
    place(NATIVE,12,height-35,168,29);
    place(FOLDER,188,height-35,150,29);
    place(IDOK,width-220,height-35,98,29);
    place(IDCANCEL,width-114,height-35,102,29);
    if one_bar() { InvalidateRect(h,null(),0); } // the fields moved
}

/// What the controls take from the DPI: when they are made and when the window comes to a monitor of another scale.
unsafe fn fit(h: HWND,v: &View) {
    let mut c=GetWindow(h,GW_CHILD);
    while !c.is_null() {
        SendMessageW(c,WM_SETFONT,v.fonts.get()[0] as _,0);
        c=GetWindow(c,GW_HWNDNEXT);
    }
    SendDlgItemMessageW(h,LIST,LB_SETITEMHEIGHT,0,v.px(30) as _);
    for id in [NAME,QUERY,LOCATION] {
        SendDlgItemMessageW(h,id,EM_SETMARGINS,(EC_LEFTMARGIN|EC_RIGHTMARGIN) as usize,(v.px(7)*0x10001) as _);
    }
    layout(h,v);
}

pub(crate) fn title(mode: Mode) -> &'static str {
    if mode!=Mode::Folder { return ok_label(mode); }
    t!("Выбор папки", "Choose a folder", ar: "اختيار مجلد", ja: "フォルダーを選択", pt: "Escolher uma pasta", zh: "选择文件夹", cs: "Vybrat složku", es: "Elegir una carpeta", de: "Ordner auswählen", fr: "Choisir un dossier", tr: "Klasör seç", tw: "選擇資料夾", ko: "폴더 선택", uk: "Вибір теки", pl: "Wybierz folder")
}

fn ok_label(mode: Mode) -> &'static str {
    match mode {
        Mode::Save(_)=>return save::save_label(),
        Mode::Folder=>return t!("Выбрать", "Choose", ar: "اختيار", ja: "選択", pt: "Escolher", zh: "选择", cs: "Vybrat", es: "Elegir", de: "Auswählen", fr: "Choisir", tr: "Seç", tw: "選擇", ko: "선택", uk: "Вибрати", pl: "Wybierz"),
        Mode::Open=>{}
    }
    t!("Открыть","Open", ar: "فتح",ja:"開く",pt:"Abrir",zh:"打开", es: "Abrir",tw:"開啟", uk: "Відкрити", de: "Öffnen", pl: "Otwórz")
}

pub(crate) fn cancel() -> &'static str {
    t!("Отмена","Cancel", ar: "إلغاء الأمر",ja:"キャンセル",pt:"Cancelar",zh:"取消", es: "Cancelar",tw:"取消", uk: "Скасувати", de: "Abbrechen", pl: "Anuluj", cs: "Zrušit", fr: "Annuler", tr: "İptal", ko: "취소")
}

pub(crate) unsafe fn controls(h: HWND,v:&View, filters:&[(&str,&str)], mode:Mode) -> bool {
    let mut ok = true;
    let mut add = |id,class:&str,label:&str,flags:u32| {
        let c=CreateWindowExW(0,w(class).as_ptr(),w(label).as_ptr(),WS_CHILD|WS_VISIBLE|flags,0,0,1,1,h,id as usize as _,GetModuleHandleW(null()),null());
        if c.is_null() { ok=false; }
        c
    };
    let button = WS_TABSTOP | BS_OWNERDRAW as u32;
    add(BACK,"BUTTON","←",button);
    add(UP,"BUTTON","↑",button);
    let border = if one_bar() { 0 } else { WS_BORDER };
    let edit = WS_TABSTOP|border|ES_AUTOHSCROLL as u32;
    let search=t!("Поиск","Search", ar: "البحث",ja:"検索",pt:"Pesquisar",zh:"搜索", es: "Buscar",tw:"搜尋", uk: "Пошук", de: "Suchen", pl: "Szukaj");
    let filename=t!("Имя файла","File name", ar: "اسم الملف",ja:"ファイル名",pt:"Nome do arquivo",zh:"文件名", es: "Nombre de archivo",tw:"檔案名稱", uk: "Ім'я файлу", de: "Dateiname", pl: "Nazwa pliku");
    add(LOCATION,"EDIT","",edit);
    let query = add(QUERY,"EDIT","",edit);
    SendMessageW(query,EM_SETCUEBANNER,1,w(search).as_ptr() as _);
    for s in &v.side { add(s.id,"BUTTON",&s.label,button); }
    add(LIST,"LISTBOX","",WS_TABSTOP|WS_VSCROLL|WS_CLIPSIBLINGS|border|(LBS_NODATA|LBS_OWNERDRAWFIXED|LBS_NOINTEGRALHEIGHT|LBS_NOTIFY) as u32);
    add(STATUS,"STATIC","",0);
    if !v.folders {
        let name=add(NAME,"EDIT","",edit);
        SendMessageW(name,EM_SETCUEBANNER,1,w(filename).as_ptr() as _);
        let types=add(TYPES,"COMBOBOX","",WS_VSCROLL|WS_TABSTOP|CBS_DROPDOWNLIST as u32);
        for &(label,_) in filters { SendMessageW(types,CB_ADDSTRING,0,w(label).as_ptr() as _); }
        SendMessageW(types,CB_SETCURSEL,0,0);
    }
    add(IDOK,"BUTTON",ok_label(mode),button);
    add(IDCANCEL,"BUTTON",cancel(),button);
    if mode!=Mode::Open { add(FOLDER,"BUTTON",save::new_folder(),button); }
    add(NATIVE,"BUTTON",t!("Диалог Windows","Windows dialog", ar: "مربع حوار Windows",ja:"Windows ダイアログ",pt:"Diálogo do Windows",zh:"Windows 对话框", es: "Diálogo de Windows",tw:"Windows 對話方塊", uk: "Діалог Windows", de: "Windows-Dialog", pl: "Okno systemu Windows"),button);
    if !style().light() {
        SetWindowTheme(GetDlgItem(h,LIST),windows_sys::core::w!("DarkMode_Explorer"),null());
        SetWindowTheme(GetDlgItem(h,TYPES),windows_sys::core::w!("DarkMode_CFD"),null()); // the other one leaves the box white
    }
    fit(h,v);
    ok
}

pub(crate) fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\"))
}

pub(crate) fn place(index: i32) -> PathBuf {
    use windows_sys::Win32::UI::Shell::*;
    let id = match index { 1=>FOLDERID_Desktop,2=>FOLDERID_Downloads,3=>FOLDERID_Documents,4=>FOLDERID_Pictures,_=>return home() };
    known_folder(&id).unwrap_or_else(home)
}

// The common dialog can display just the profile name or a known folder,
// including when Vivaldi opens its file chooser at the user's home directory.
// Resolve only explicit filesystem locations, never an arbitrary relative path.
pub fn named_folder(label: &str) -> Option<PathBuf> {
    use windows_sys::Win32::UI::Shell::*;
    if label.is_empty() || label.contains(['\\','/',':']) { return None; }
    if let Some(profile)=std::env::var_os("USERPROFILE").map(PathBuf::from)
        && profile.file_name().is_some_and(|name|name.eq_ignore_ascii_case(label)) {
        return Some(profile);
    }
    [("Desktop",FOLDERID_Desktop),("Downloads",FOLDERID_Downloads),("Documents",FOLDERID_Documents),
     ("Pictures",FOLDERID_Pictures),("Music",FOLDERID_Music),("Videos",FOLDERID_Videos)]
        .iter().find(|(name,_)|name.eq_ignore_ascii_case(label)).and_then(|(_,id)|known_folder(id))
}

pub(crate) fn known_folder(id: &windows_sys::core::GUID) -> Option<PathBuf> {
    use windows_sys::Win32::{System::Com::CoTaskMemFree,UI::Shell::*};
    unsafe {
        let mut ptr=null_mut();
        if SHGetKnownFolderPath(id,KF_FLAG_DONT_VERIFY as u32,null_mut(),&mut ptr)<0 || ptr.is_null() { return None; }
        let mut len=0;
        while *ptr.add(len)!=0 { len+=1; }
        let path=PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(ptr,len)));
        CoTaskMemFree(ptr as _);
        Some(path)
    }
}

pub(crate) unsafe fn refresh(h: HWND,v:&View,filters:&[(&str,&str)]) {
    let query=text(GetDlgItem(h,QUERY)).to_lowercase();
    let index=SendDlgItemMessageW(h,TYPES,CB_GETCURSEL,0,0) as usize;
    let mask=filters.get(index).map_or("*.*",|pair|pair.1);
    let mut visible=v.visible.borrow_mut();
    visible.clear();
    for (i,row) in v.rows.borrow().iter().enumerate() {
        if (row.dir || listing::matches(&row.name,mask)) && (query.is_empty() || row.name.to_lowercase().contains(&query)) { visible.push(i); }
    }
    let count=visible.len();
    drop(visible);
    let list=GetDlgItem(h,LIST);
    SendMessageW(list,LB_SETCURSEL,usize::MAX,0);
    SendMessageW(list,LB_SETCOUNT,count,0);
    InvalidateRect(list,null(),1);
    SetDlgItemTextW(h,STATUS,w(&format!("{}  ·  {count}",t!("Элементы","Items", ar: "العناصر",ja:"項目",pt:"Itens",zh:"项目", es: "Elementos",tw:"項目", uk: "Елементи", de: "Elemente", pl: "Elementy"))).as_ptr());
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PickerKey { Up, Refresh, Address, Search }

pub(crate) fn picker_shortcut(table: &winrust_common::shortcuts::Table, vk: u32, mods: u32, on_list: bool) -> Option<PickerKey> {
    use winrust_common::shortcuts::{Action, MOD_ALT, MOD_CONTROL, MOD_WIN};
    let allow_in_edit = mods & (MOD_CONTROL | MOD_ALT | MOD_WIN) != 0 || matches!(vk, 0x70..=0x87);
    if on_list && table[Action::ExplorerParent as usize].matches(mods, vk) {
        return Some(PickerKey::Up);
    }
    if (on_list || allow_in_edit) && table[Action::ExplorerRefresh as usize].matches(mods, vk) {
        return Some(PickerKey::Refresh);
    }
    if (on_list || allow_in_edit) && table[Action::ExplorerAddress as usize].matches(mods, vk) {
        return Some(PickerKey::Address);
    }
    if (on_list || allow_in_edit) && table[Action::ExplorerSearch as usize].matches(mods, vk) {
        return Some(PickerKey::Search);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_scale_reaches_the_controls_their_fonts_and_the_rows() {
        unsafe {
            let (instance,class)=(GetModuleHandleW(null()),w("PickerScaleTest"));
            RegisterClassW(&WNDCLASSW { lpfnWndProc:Some(wnd),hInstance:instance,lpszClassName:class.as_ptr(),..Default::default() });
            let h=CreateWindowExW(0,class.as_ptr(),null(),WS_POPUP,0,0,860,570,null_mut(),null_mut(),instance,null());
            let view=View { folders:false,dpi:Cell::new(96),fonts:Cell::new(fonts(96)),surface:CreateSolidBrush(0),rows:RefCell::default(),visible:RefCell::default(),naming:RefCell::default(),side:side::all(),here:Cell::new(0) };
            SetWindowLongPtrW(h,GWLP_USERDATA,&view as *const _ as _);
            assert!(controls(h,&view,&[("All","*.*")],Mode::Open));
            // the list's left edge in the window, the height of its rows, and whether every control has the font in use
            let state=|| {
                let (mut own,mut list)=(RECT::default(),RECT::default());
                GetWindowRect(h,&mut own);
                GetWindowRect(GetDlgItem(h,LIST),&mut list);
                let font=[BACK,LOCATION,QUERY,LIST,NAME,TYPES,IDOK].iter().all(|&id| SendDlgItemMessageW(h,id,WM_GETFONT,0,0)==view.fonts.get()[0] as isize);
                (list.left-own.left,SendDlgItemMessageW(h,LIST,LB_GETITEMHEIGHT,0,0),font)
            };
            assert_eq!(state(),(198,30,true));
            let to=RECT { left:5,top:6,right:5+1290,bottom:6+855 };
            SendMessageW(h,WM_DPICHANGED,144|144<<16,&to as *const _ as _);
            assert_eq!(state(),(297,45,true));
            SetWindowLongPtrW(h,GWLP_USERDATA,0);
            DestroyWindow(h);
        }
    }
}
