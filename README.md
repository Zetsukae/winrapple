<h1 align="center">winrapple</h1>

<p align="center"><b>WinRust, redrawn to feel more like Apple.</b></p>

<p align="center"><a href="https://ko-fi.com/G3G527AKUH"><img src="https://storage.ko-fi.com/cdn/kofi6.png?v=6" alt="Buy Me a Coffee at ko-fi.com" height="36"></a></p>

<p align="center"><img src="docs/winrapple/dock-light.png" alt="The dock, light, with sample apps: the icon under the pointer grows" width="90%"><br><img src="docs/winrapple/dock-dark.png" alt="The dock, dark" width="90%"></p>
<p align="center"><img src="docs/winrapple/settings-light.png" alt="Settings: a plain sidebar with coloured icon squares, and cards, light" width="49%"> <img src="docs/winrapple/settings-dark.png" alt="Settings: a plain sidebar with coloured icon squares, and cards, dark" width="49%"></p>
<p align="center"><img src="docs/winrapple/explorer-light.png" alt="The file manager: one bar with the path and the window buttons, blue folders, striped rows, light" width="49%"> <img src="docs/winrapple/explorer-dark.png" alt="The file manager: one bar with the path and the window buttons, blue folders, striped rows, dark" width="49%"></p>

winrapple is a fork of [WinRust](https://github.com/HuhDept/WinRust) by HuhDept and its contributors: a taskbar, a file manager, file search, a task manager and small tools for Windows, written in Rust. All the hard work underneath is theirs. I change how it looks and add a few things around it. The full guide to the programs is in [their README](docs/WINRUST-README.md).

> [!WARNING]
> winrapple is new, and so far I have only used it on my own PC. Installed in full, it does what WinRust does: it hides the Windows taskbar, turns off Windows Search and can replace Explorer as the shell. It uses the same folders and names as WinRust, so do not install both. Read [what gets installed](docs/WINRUST-README.md#what-gets-installed) and [how to remove it](docs/WINRUST-README.md#remove) first.

If you like winrapple, a tip on [Ko-fi](https://ko-fi.com/zetsukae) goes into my future projects. To support WinRust itself, sponsor [one of its maintainers](https://github.com/sponsors/Gh0st2222).

## New compared to WinRust

### Desktops, snapping and layouts

- **Desktops in Win+Tab**: your desktops stand in a row above the open windows. Click one to go there, drag a window onto one to move it, + makes a new one and × closes one; its windows move next door. Win + the mouse wheel goes through them; Ctrl+Win+Left, Right, D and F4 work too. The screen slides sideways to the next one, unless animations are off in Settings. winrapple has desktops of its own for this. While Windows' own taskbar runs, the row shows Windows' desktops instead, and windows are moved in its Task View.
- **Moving a window**: hold Win and drag it from anywhere inside, not only by its top. At a screen edge or corner a pane of glass shows the half, the quarter or the whole screen it will fill; pulled away again, the window gets its old size back. A window dragged by its top does the same; while winrapple runs, the preview of Windows is off, and your Windows setting comes back when it closes.
- **Window layouts**: Win+Z shows six ways to share the screen. Click a part and the window goes there; a glass pane shows the place first. On an upright screen the layouts turn with it.

<p align="center"><img src="docs/winrapple/desks-light.png" alt="Win+Tab with three desktops in a row and four sample windows. In use, the cards show the windows themselves, light" width="49%"> <img src="docs/winrapple/desks-dark.png" alt="Win+Tab with three desktops in a row and four sample windows. In use, the cards show the windows themselves, dark" width="49%"></p>

<p align="center"><img src="docs/winrapple/layouts-light.png" alt="Win+Z: six ways to share the screen, light" width="36%"> <img src="docs/winrapple/layouts-dark.png" alt="Win+Z: six ways to share the screen, dark" width="36%"></p>

### Dock, music and notifications

The dock is WinRust's glass dock in two pieces: Start and the apps in one, background apps, network, sound and the clock in the other. Every app icon has the same rounded tile, with small round dots under the running ones and a plain grid for Start. If you prefer a single dock, switch off "Two docks" in Settings, Taskbar, "Position & size".

- **Magnification**: the app icons grow out of the dock under the pointer and their neighbours move aside. The dock keeps its size. Settings, Taskbar, "Position & size" sets how much they grow, or turns it off.
- **Music**: while something plays, a music icon stands on the dock. Hover or click it for the cover, the title and the controls. Settings, Taskbar, "Buttons & widgets" has a switch for it.
- **Notifications**: frosted cards that slide in at the top right, with the buttons and the reply field of the app that sent them. Windows does not hand those buttons out, so the dock looks up the one message it is about to show in the list Windows keeps on your PC. It only reads, saves nothing, and sends nothing except your click or reply to that app. Apps that accept clicks from Windows alone show no buttons.

<p align="center"><img src="docs/winrapple/cards-light.png" alt="Sample notifications with buttons and a reply field, light" width="40%"> <img src="docs/winrapple/cards-dark.png" alt="Sample notifications with buttons and a reply field, dark" width="40%"></p>

<p align="center"><img src="docs/winrapple/music-light.png" alt="The music panel of the dock, with a sample song, light" width="30%"> <img src="docs/winrapple/music-dark.png" alt="The music panel of the dock, with a sample song, dark" width="30%"></p>

### Redesigned apps

- **Calculator**: round keys, orange operators, a large number without a box and the sum above it. The two round buttons open the history and the other modes. The scientific mode has its functions beside the plain keys.
- **Player**: the controls stand on one rounded card, the menus in the title bar, the playlist beside the picture.
- **Settings**: plain cards instead of the gradient, coloured squares behind the icons, a solid blue selection, thin sliders with a white knob.
- **File manager**: one calm toolbar with the path in it, blue folders, striped rows, a solid blue selection. New, cut, copy and the other file commands are under the three dots and in the right-click menu.
- **Task manager**: plain striped rows, blue only behind what really works.
- **Registry Editor, Event Viewer, Device Manager, Disk Management, Notifications, the photo viewer and Disk**: no hard borders or grid lines, more room between the rows, a solid blue selection.

<p align="center"><img src="docs/winrapple/calc-light.png" alt="The calculator, light" width="21%"> <img src="docs/winrapple/calc-long-light.png" alt="The scientific calculator, light, with its functions beside the plain keys" width="48%"><br><img src="docs/winrapple/calc-dark.png" alt="The calculator, dark" width="21%"> <img src="docs/winrapple/calc-long-dark.png" alt="The scientific calculator, dark" width="48%"></p>

<p align="center"><img src="docs/winrapple/player-light.png" alt="The player with a playlist of sample songs, light" width="49%"> <img src="docs/winrapple/player-dark.png" alt="The player with a playlist of sample songs, dark" width="49%"></p>

### Desktop widgets

- **Clock, today, month, system, music, batteries, notes, photos, world clock and countdown**: cards on the wallpaper, behind every window, light or dark as Windows is. The system card shows the CPU, the memory and the disk as three rings. None is there at first: right-click the desktop, "Widgets", or Settings, Personalization. Drag them where you like: they stand on the same grid as the icons, and an icon and a widget never cover each other.
- **Three sizes**: right-click a widget for small, medium or large. Each size has a layout of its own.
- **Notes, photos, world clock and countdown**: write on the note card itself, show the pictures of a folder you choose, pick your cities, count the days to a date. None of them needs the internet.
- **Batteries**: rings for the battery of the PC and for the connected devices that tell their level.
- **Click them**: the clock and the calendars open the date panel, the system card opens the task manager, the batteries the Bluetooth panel.
- **Music**: the cover, the song, a line you can click to jump, and back, play and next. The card is hidden while nothing plays and leaves 30 seconds after a pause; its place stays free. A click on the cover opens the player. The time and the line are there only if the player tells Windows where the song is.
- **Win+W** moves the windows aside so you see your widgets, and brings them back, like Win+D. The widgets board of Windows no longer opens with it.

<p align="center"><img src="docs/winrapple/widgets.png" alt="Five of the widgets on a sample wallpaper, light above and dark below: clock, today, month, system and music with a sample song" width="100%"></p>

<p align="center"><img src="docs/winrapple/widgets-more.png" alt="World clock, countdown, note and photo widgets in the large size, with sample content, light above and dark below" width="100%"></p>

### Desktop icons

- **One shape for every app**: square icons lose their corners, others stand on a light or dark tile. Folders and files keep their own shape. The small shortcut arrows are gone too. Settings, Personalization, "Desktop icons" has a switch for each.
- **Dragging**: under the pointer is the icon itself, a little see-through, with a number when you take several. A fainter one shows where it will land. Files dragged out of a folder window look the same.

<p align="center"><img src="docs/winrapple/icons.png" alt="Six Windows programs on the desktop, with rounded app icons off and on" width="70%"></p>

<p align="center"><img src="docs/winrapple/dragging.png" alt="A dragged icon under the pointer, and three dragged at once with a red number" width="50%"></p>

### Files

- **Coloured tags**: a file or folder can have several. They show as dots in lists, on icons and on the desktop, and the sidebar lists everything of one colour. A tag stays with the file when you rename or move it in winrapple, not when another program does.
- **Columns**: View, "Columns" (Ctrl+Shift+7) shows the folders on the way side by side.
- **Choosing a folder** opens a window of winrapple instead of the old "Select Folder" one, in the programs of winrapple. The Windows one is still a button away.

<p align="center"><img src="docs/winrapple/tags.png" alt="A folder of sample files with coloured tags" width="49%"> <img src="docs/winrapple/columns.png" alt="Column view: sample folders side by side" width="49%"></p>

### Colour picker

- **Win+Shift+C**: the screen stands still under a round loupe. A click or Enter copies the colour under it, the arrow keys move by one pixel, Esc leaves. Settings, Taskbar, "Screenshots" has the shortcut and the format, HEX or RGB.

<p align="center"><img src="docs/winrapple/picker.png" alt="The loupe of the colour picker with the code of the colour below, light and dark" width="45%"></p>

### Quick Look

- **Press Space on a file** and it opens on a card over its folder, or over the desktop: a picture, the text of a text file, or the icon with kind, size and date. The arrow keys go on to the next file, Space or Esc closes the card. Space on a video plays it, with a line to move in it. PDFs show a still picture when Windows has one.

<p align="center"><img src="docs/winrapple/quicklook-photo-light.png" alt="Quick Look with a sample picture, light" width="45%"> <img src="docs/winrapple/quicklook-photo-dark.png" alt="Quick Look with a sample picture, dark" width="45%"><br><img src="docs/winrapple/quicklook-note-light.png" alt="Quick Look with a sample text file, light" width="45%"> <img src="docs/winrapple/quicklook-note-dark.png" alt="Quick Look with a sample text file, dark" width="45%"></p>

### Everywhere

- **Apple is the default style**, light or dark as Windows is. The other styles of WinRust are still there.
- **Windows**: corners of 18 pixels where Windows 11 has 8, with a title bar, rim and shadow of their own. Maximized and snapped windows stay square.
- **Selecting with the mouse**: a frosted grey box with a thin edge instead of the blue one, on the desktop and in folders.
- **Animations**: a minimized window flows into its dock icon and comes back out of it, the windows of winrapple grow and shrink smoothly. Settings, Personalization has a switch that turns all animations of winrapple off.
- **Font**: [Inter](https://rsms.me/inter/) (SIL Open Font License), for a text that reads calmly on both light and dark.
- **Icons**: one family for all programs, a rounded tile with a colour and a plain white symbol. They are drawn by code in [scripts/icons/tiles.js](scripts/icons/tiles.js).
- Refresh rate and Night light have their names back on the overview of Settings.
- Updates and problem reports point to this fork.
- The installer is dark, in the same blue.

## Download

[WinRust.exe](https://github.com/Zetsukae/winrapple/releases/latest) from the latest release is the winrapple installer, for 64-bit Windows 10 and 11, the round corners only on 11 (the file keeps WinRust's name because its updater looks for it). It is not signed with a paid certificate, so Windows may warn you. You choose which programs to install. If you only want the taskbar, switch on **Only replace the taskbar**: nothing else is installed, and it updates by itself like the rest.

### If you use Windhawk

The mod **Translucent Windows** makes winrapple's windows see-through as well, which leaves grey text hard to read and can put a black strip behind scroll bars. In Windhawk, open the mod, go to **Advanced**, paste these names into **Custom process exclusion list**, save, and open the windows again:

```text
rust-explorer.exe
rust-settings.exe
rust-shortcuts.exe
rtaskmgr-win32.exe
wintools.exe
photoview.exe
oxid-settings.exe
WinRust.exe
```

### File search

The file search is back since 1.2, and with it the mod store and the mods, which are part of it. Versions 1.0.1 to 1.1.0 came without them, because Windows Defender removed its program, `rs.exe`, as `Trojan:Win32/Bearfoos.A!ml`: a machine-learning guess, which I think was a false alarm. I sent it to Microsoft, and with the Defender updates of 30 December 2026 it finds nothing in it on my PC.

If Defender still warns you, update it first and please do not turn it off: open an issue, and leave the search out until it is sorted. Installing the search turns Windows Search off. To remove it and turn Windows Search back on, open `WinRust.exe` and switch "File search" off.

## Build it

You need Rust and the Visual Studio C++ build tools.

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1
```

To look at one program without installing anything, build and start only that one:

```powershell
cargo run --release --locked -p rust-settings
```

`scripts\shot-hidden.ps1` takes pictures of the windows on a desktop of their own, without touching your mouse or your screen.

## Made with AI

The redesign was written with Claude Code, at my request and with my choices. WinRust's authors do not allow Anthropic to train on their work: their [statement](ANTHROPIC-AI-TRAINING-REFUSAL.md) stays in this repository and applies to their code here too.

## License

The same as WinRust: [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), whichever you prefer.

winrapple is not made, approved or supported by Apple or by HuhDept. Apple and macOS are trademarks of Apple Inc. No Apple font, icon or picture is included.
