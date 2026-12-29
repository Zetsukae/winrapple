# Pictures of the programs' windows, taken on a desktop of their own: nothing shows up on screen, and neither the pointer
# nor the focus moves. The style and light or dark are chosen for these processes only.
#   shot-hidden.ps1 -Out target\shots                      # every window, light and dark
#   shot-hidden.ps1 -Out target\shots -Only settings -Look dark
param([string]$Out = 'target\shots', [string[]]$Only, [ValidateSet('light', 'dark', 'both')][string]$Look = 'both',
    [string]$Style = 'oxid', [string]$Bin = 'target\release', [int]$Wait = 1800)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Collections.Generic; using System.Drawing; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class HiddenShot {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct SI { public int cb; public string r1, desktop, title; public int x, y, w, h, cx, cy, fill, flags; public short show, r2; public IntPtr r3, i, o, e; }
    [StructLayout(LayoutKind.Sequential)] struct PI { public IntPtr process, thread; public int pid, tid; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h, ref POINT p);
    delegate bool Each(IntPtr h, IntPtr l);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateDesktopW(string n, IntPtr d, IntPtr m, int f, uint a, IntPtr s);
    [DllImport("user32.dll")] static extern bool SetThreadDesktop(IntPtr d);
    [DllImport("user32.dll")] static extern bool CloseDesktop(IntPtr d);
    [DllImport("user32.dll")] static extern bool EnumDesktopWindows(IntPtr d, Each f, IntPtr l);
    [DllImport("user32.dll")] static extern int GetWindowThreadProcessId(IntPtr h, out int pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint ms, out IntPtr r);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out RECT r, int n);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CreateProcessW(string a, StringBuilder c, IntPtr p, IntPtr t, bool i, int f, IntPtr e, string d, ref SI s, out PI o);
    [DllImport("kernel32.dll")] static extern bool GetExitCodeProcess(IntPtr p, out int c);
    [DllImport("kernel32.dll")] static extern bool TerminateProcess(IntPtr p, int c);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    // The desktop of the pictures, kept until this script ends.
    static IntPtr shared; static readonly object gate = new object();
    static IntPtr Desk() { lock (gate) { if (shared == IntPtr.Zero) shared = CreateDesktopW("winrapple-shots", IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero); return shared; } }
    // Several windows at the same time, a line of text for each.
    public static string[] TakeAll(string[] exe, string[] args, string[] png, int wait) {
        var said = new string[exe.Length]; var all = new Thread[exe.Length];
        for (int i = 0; i < exe.Length; i++) { int k = i; all[k] = new Thread(() => { said[k] = Take(exe[k], args[k], png[k], wait); }); all[k].Start(); }
        foreach (var t in all) t.Join();
        return said;
    }
    // One picture per call; the text says what happened.
    public static string Take(string exe, string args, string png, int wait) {
        string said = "nothing happened";
        var t = new Thread(() => {
            IntPtr desk = Desk();
            if (desk == IntPtr.Zero || !SetThreadDesktop(desk)) { said = "no desktop"; return; }
            SetThreadDpiAwarenessContext(new IntPtr(-4));
            var si = new SI(); si.cb = Marshal.SizeOf(si); si.desktop = "winrapple-shots"; PI pi;
            if (!CreateProcessW(null, new StringBuilder("\"" + exe + "\" " + args), IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero, null, ref si, out pi)) { said = "did not start: " + Marshal.GetLastWin32Error(); return; }
            try {
                IntPtr best = IntPtr.Zero; long area = 0;
                for (int i = 0; i < 60; i++) {
                    Thread.Sleep(100);
                    EnumDesktopWindows(desk, (h, l) => {
                        int pid; GetWindowThreadProcessId(h, out pid); RECT q;
                        if (pid == pi.pid && IsWindowVisible(h) && GetWindowRect(h, out q)) { long a = (long)(q.R - q.L) * (q.B - q.T); if (a > area) { area = a; best = h; } }
                        return true; }, IntPtr.Zero);
                    if (area > 40000) break;
                }
                if (best == IntPtr.Zero) { int code; GetExitCodeProcess(pi.process, out code); said = code == 259 ? "no window" : "ended with 0x" + code.ToString("x"); return; }
                Thread.Sleep(wait);
                RECT r, f; GetWindowRect(best, out r);
                IntPtr done; SendMessageTimeoutW(best, 0x86, new IntPtr(1), IntPtr.Zero, 2, 1000, out done); Thread.Sleep(150); // as the active window
                if (DwmGetWindowAttribute(best, 9, out f, 16) != 0 || f.R <= f.L) f = r; // without the invisible borders
                if (exe.EndsWith("photoview.exe")) { RECT v; GetClientRect(best, out v); // its buttons only show for a moving mouse: tell this window of one
                    SendMessageTimeoutW(best, 0x200, IntPtr.Zero, new IntPtr((v.B - 40) << 16 | (v.R / 2 - 20)), 2, 1000, out done); }
                using (var b = new Bitmap(r.R - r.L, r.B - r.T)) {
                    using (var g = Graphics.FromImage(b)) { IntPtr dc = g.GetHdc(); PrintWindow(best, dc, 2); g.ReleaseHdc(dc);
                        // Windows lays the caption's colour under a hidden window's inside, which a screen never shows: copy the inside by itself
                        RECT c; var at = new POINT(); GetClientRect(best, out c); ClientToScreen(best, ref at);
                        if (c.R > 0 && c.B > 0) using (var inside = new Bitmap(c.R, c.B, System.Drawing.Imaging.PixelFormat.Format32bppRgb)) {
                            using (var ig = Graphics.FromImage(inside)) { IntPtr idc = ig.GetHdc(); PrintWindow(best, idc, 1); ig.ReleaseHdc(idc); }
                            g.DrawImageUnscaled(inside, at.X - r.L, at.Y - r.T); } }
                    using (var c = b.Clone(new Rectangle(f.L - r.L, f.T - r.T, f.R - f.L, f.B - f.T), b.PixelFormat)) { c.Save(png); said = c.Width + "x" + c.Height; }
                }
            } finally { TerminateProcess(pi.process, 0); CloseHandle(pi.process); CloseHandle(pi.thread); }
        });
        t.SetApartmentState(ApartmentState.MTA); t.Start(); t.Join(); return said;
    }
}
'@
$windows = @(
    @{ Id = 'settings'; Exe = 'rust-settings.exe'; Args = '' },
    @{ Id = 'settings-page'; Exe = 'rust-settings.exe'; Args = 'ms-settings:display' },
    @{ Id = 'explorer'; Exe = 'rust-explorer.exe'; Args = 'C:\Windows' },
    @{ Id = 'taskmgr'; Exe = 'rtaskmgr-win32.exe'; Args = '' },
    @{ Id = 'notepad'; Exe = 'wintools.exe'; Args = 'notepad' },
    @{ Id = 'calc'; Exe = 'wintools.exe'; Args = 'calc' },
    @{ Id = 'photoview'; Exe = 'photoview.exe'; Args = "`"$root\docs\winrapple\explorer-light.png`"" },
    @{ Id = 'shortcuts'; Exe = 'rust-shortcuts.exe'; Args = '' },
    @{ Id = 'dock-settings'; Exe = 'oxid-settings.exe'; Args = '' })
$Only = @($Only -split ',' | Where-Object { $_ }) # powershell -File hands a list over as one text
if ($Only) { $windows = $windows | Where-Object { $Only -contains $_.Id } }
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$looks = if ($Look -eq 'both') { 'light', 'dark' } else { , $Look }
$old = $env:WINRUST_APPEARANCE, $env:WINRUST_STYLE
try {
    foreach ($l in $looks) {
        $env:WINRUST_APPEARANCE = $l; $env:WINRUST_STYLE = $Style
        # a program with one window at a time shows its second page in a round of its own
        foreach ($round in ($windows | Where-Object { $_.Id -ne 'settings-page' }), ($windows | Where-Object { $_.Id -eq 'settings-page' })) {
            $run = @($round | Where-Object { $_ -and (Test-Path (Join-Path $Bin $_.Exe)) })
            foreach ($w in $round) { if ($w -and $run -notcontains $w) { "$($w.Id): not built" } }
            if (-not $run) { continue }
            $exe = [string[]]@($run | ForEach-Object { Join-Path (Resolve-Path $Bin).Path $_.Exe })
            $said = [HiddenShot]::TakeAll($exe, [string[]]@($run | ForEach-Object { $_.Args }), [string[]]@($run | ForEach-Object { "$Out\$($_.Id)-$l.png" }), $Wait)
            for ($i = 0; $i -lt $run.Count; $i++) { "$($run[$i].Id) ($l): $($said[$i])" }
        }
    }
} finally {
    $env:WINRUST_APPEARANCE, $env:WINRUST_STYLE = $old
}
