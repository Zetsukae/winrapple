//! Pictures of the installer's pages, painted into files: no window opens and nothing is installed.
//!   cargo test --bin plugin-launcher --no-run, then the test exe with __COMPAT_LAYER=RunAsInvoker (the embedded manifest
//!   asks for admin, painting needs none), INSTALLER_SHOT=<folder> and `installer_pictures --ignored`
use super::*;

unsafe fn picture(file: std::path::PathBuf) {
    let s = 1.5f32;
    let (w, h) = ((WIN_W * s) as i32, (WIN_H * s) as i32);
    let dc = CreateCompatibleDC(null_mut());
    let mut info: BITMAPINFO = zeroed();
    info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..zeroed() };
    let mut bits = null_mut();
    let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    let old = SelectObject(dc, bmp);
    let br = CreateSolidBrush(BG);
    FillRect(dc, &RECT { left: 0, top: 0, right: w, bottom: h }, br);
    DeleteObject(br);
    let mut g = null_mut::<GpGraphics>();
    GdipCreateFromHDC(dc, &mut g);
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    SetBkMode(dc, TRANSPARENT as i32);
    scene(&Ui { dc, g, s }, WIN_W);
    GdipDeleteGraphics(g);
    GdiFlush();
    let mut out = b"BM".to_vec();
    for v in [54 + w * h * 4, 0, 54, 40, w, -h, 32 << 16 | 1, 0, 0, 0, 0, 0, 0] { out.extend(v.to_le_bytes()); }
    out.extend_from_slice(std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize));
    std::fs::write(file, out).unwrap();
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
}

#[test]
#[ignore = "makes pictures for people, checks nothing"]
fn installer_pictures() {
    let Some(dir) = std::env::var_os("INSTALLER_SHOT").map(std::path::PathBuf::from) else { return };
    unsafe {
        let (mut token, mut input): (usize, GdiplusStartupInput) = (0, zeroed());
        input.GdiplusVersion = 1;
        GdiplusStartup(&mut token, &input, null_mut());
        reset_selection(); // INSTALLED stays all false: a PC without WinRust
        picture(dir.join("first.bmp"));
        toggle_only_taskbar();
        HOVER.set(Some(ID_ONLY));
        picture(dir.join("only.bmp"));
        reset_selection();
        HOVER.set(None);
        let panel = |name: &str| PLUGINS.iter().position(|p| p.name == name);
        SETTINGS.set(panel("wintools"));
        picture(dir.join("apps.bmp"));
        SETTINGS.set(panel("topbar"));
        picture(dir.join("taskbar.bmp"));
    }
}
