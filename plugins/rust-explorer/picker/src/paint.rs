use super::*;

unsafe fn label(dc:HDC,mut r:RECT,font:HFONT,value:&str,color:u32,align:u32) {
    let old=SelectObject(dc,font);
    SetTextColor(dc,color);
    SetBkMode(dc,TRANSPARENT as i32);
    let (mut b,flags)=(w(value),align|DT_SINGLELINE|DT_VCENTER|DT_END_ELLIPSIS|DT_NOPREFIX);
    if !winrust_common::dwrite::draw_semibold(dc,value,r,color,flags) { DrawTextW(dc,b.as_mut_ptr(),-1,&mut r,flags); }
    SelectObject(dc,old);
}

pub(super) unsafe fn draw(v:&View,item:&DRAWITEMSTRUCT) {
    let (dc,mut r,id)=(item.hDC,item.rcItem,item.CtlID as i32);
    let selected=item.itemState & ODS_SELECTED!=0;
    let (p,[font,glyphs])=(pal(),v.fonts.get());
    let bg=if id==IDOK { p.accent } else if selected { p.active } else if id==LIST { p.bg } else { p.hover };
    let round=winrust_common::style::one_bar();
    let side=v.side.iter().find(|s| s.id==id);
    let place=side.is_some();
    let here=place && v.here.get()==id;
    let old=SetDCBrushColor(dc,if round { p.bg } else { bg });
    FillRect(dc,&r,GetStockObject(DC_BRUSH) as _);
    SetDCBrushColor(dc,old);
    // the places and the rows are plain until they are chosen
    if round && (selected || here || !(place || id==LIST)) {
        winrust_common::style::paint_round(dc,r,if id==LIST { p.accent } else { bg },1.0,v.px(6));
    }
    let row_ink=|ink| if round && selected { 0xffffff } else { ink };
    if item.itemState & ODS_FOCUS!=0 { DrawFocusRect(dc,&r); }
    if id==LIST {
        let Some(&i)=v.visible.borrow().get(item.itemID as usize) else { return };
        let rows=v.rows.borrow();
        let row=&rows[i];
        r.left+=v.px(9);
        label(dc,r,glyphs,if row.dir {"\u{e8b7}"} else {"\u{e8a5}"},row_ink(if row.dir {p.accent}else{p.dim}),DT_LEFT);
        r.left+=v.px(28);
        r.right-=v.px(10);
        if !row.dir {
            let size=if row.size>=1048576 {format!("{:.1} MiB",row.size as f64/1048576.0)}
                else if row.size>=1024 {format!("{} KiB",row.size.div_ceil(1024))}else{format!("{} B",row.size)};
            label(dc,r,font,&size,row_ink(p.dim),DT_RIGHT);
            r.right-=v.px(115);
        }
        label(dc,r,font,&row.name,row_ink(if v.folders && !row.dir { p.dim } else { p.text }),DT_LEFT);
    } else {
        let mut align=DT_CENTER;
        if let Some(s)=side {
            r.left+=v.px(10);
            label(dc,r,glyphs,s.icon,p.accent,DT_LEFT);
            r.left+=v.px(27);
            align=DT_LEFT;
        }
        let color=if item.itemState & ODS_DISABLED!=0 { p.dim } else if id==IDOK { 0xffffff } else { p.text };
        label(dc,r,font,&text(item.hwndItem),color,align);
    }
}
