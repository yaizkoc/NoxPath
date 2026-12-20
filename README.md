# NoxPath

[Türkçe](README.tr.md) · English

A fast, GPU-accelerated, original file manager for Windows, written in Rust. It does not use Electron or a WebView: the UI is drawn with [egui](https://github.com/emilk/egui) on OpenGL (glow), and large folders stay responsive thanks to virtualized lists and background sorting.

> **Status: v1.0.0-beta.1 (pre-release).** The binaries are **not digitally signed** and **Windows 10 compatibility has not been verified** (see [Known limitations](#known-limitations)).

## Features

- Tabs, an optional dual-pane view, and Details / List / Icons views with thumbnails.
- Unified navigation bar: back / forward / up, clickable breadcrumb, address editing and a folder filter.
- Sidebar with quick access folders, favorites, drives (with free space) and an expandable tree.
- Preview and details panel for the selected item.
- Windows clipboard compatibility: copy, cut and paste files to and from Explorer and other applications.
- Drag and drop (Windows OLE) between folders, tabs and panes, and to and from Windows Explorer and other applications such as browsers. Default: move on the same drive, copy to another drive; **Ctrl** copies, **Shift** moves. Drag targets are highlighted and the cursor shows copy / move / not allowed. Name conflicts always ask; nothing is overwritten silently, and a failed move leaves the source untouched. NoxPath never deletes originals after dragging out to another application.
- Right-click on empty space: **New > Folder / Text document** (never overwrites an existing file; a numbered name is chosen instead).
- Verified copy / move engine with progress, speed and ETA, pause and cancel, conflict resolution, free-space pre-checks and precise rollback.
- **Deletion only through the Recycle Bin.** There is no permanent-delete feature; if recycling cannot be guaranteed, the delete is refused.
- Dark, light and system themes; optional translucent window background (Windows 11 only).
- Optional, reversible "default folder manager" integration (see below).

## Install

Download from the release page and verify the SHA-256 values listed in `SHA256SUMS.txt`:

```powershell
Get-FileHash .\NoxPath-Setup.exe -Algorithm SHA256
```

- **NoxPath-Setup.exe**: per-user installer (no administrator rights). Installs to `%LOCALAPPDATA%\Programs\NoxPath`, adds a Start menu shortcut and an entry in *Settings → Apps*. The installer UI is Turkish.
- **NoxPath-Portable.exe**: the same application as a single file; run it from anywhere. Settings are still stored in `%APPDATA%\NoxPath`.

No Visual C++ Redistributable is required (the C runtime is linked statically). An OpenGL-capable graphics driver is required.

## Default folder manager integration (optional)

Off by default. *Settings → WINDOWS → Default folder manager* asks for confirmation and then, for the current user only (`HKEY_CURRENT_USER`), adds a "NoxPath ile aç" verb for folders, drives and *This PC*, and makes it the default verb for `Directory` and `Drive`. File type associations, `explorer.exe`, Windows Defender and `HKLM` are never touched. Turning the switch off (or uninstalling) restores the previous state. `Win+E` and Explorer's own windows stay with Explorer. Details: [docs/WINDOWS_INTEGRATION.md](docs/WINDOWS_INTEGRATION.md).

## Migrating from FastExplorer

NoxPath is the new name of FastExplorer. On first start it copies `settings.txt` and `favorites.txt` from `%APPDATA%\FastExplorer` to `%APPDATA%\NoxPath` (the old folder is left untouched and nothing is overwritten). If the old "default folder manager" integration is found, NoxPath asks whether to **move** it (old registration is rolled back, then NoxPath is enabled), **only roll back** the old registration, or decide **later**. The installer never touches an existing FastExplorer installation; remove it from *Settings → Apps* when you like.

## Build from source

Requirements: Windows x64, Rust (MSVC toolchain), Windows SDK (for `rc.exe`).

```powershell
cargo build --release          # app: target\release\noxpath.exe
powershell -File scripts\build-dist.ps1   # dist\ Setup + Portable + SHA256SUMS.txt
```

## Tests

```powershell
cargo test --release           # unit tests + source-audit (security) tests
cargo build --release --features testkit --target-dir target/testkit
powershell -File tests\ui\run.ps1 -Script tests\ui\buttons.txt   # UI scripts: buttons, ops, misc, integ, select, big
powershell -STA -File tests\e2e\dnd_explorer.ps1                 # real-mouse drag and drop with Windows Explorer (testkit build, temp folders only)
```

The `testkit` feature (UI event injection used by `tests/ui`) exists only in dedicated test builds; the normal release contains no injection code, and a source-audit test enforces it.

## Known limitations

- Binaries are unsigned: Windows SmartScreen may warn about an unknown publisher.
- Drag and drop was tested with real mouse input against Windows Explorer, a second NoxPath instance and Microsoft Edge, on a single physical disk (C:); a drive-letter change was emulated with `subst`. Other browsers, a second physical disk and drag sources written with .NET WinForms were not tested.
- Developed and tested on Windows 11 x64 only. **Windows 10 22H2 is a design target but has not been tested.**
- Requires OpenGL 2.0+ drivers; if the window cannot be created an error box is shown.
- Tested with one GPU vendor only; AMD / Intel / NVIDIA behavior is unverified.

## License

[MIT](LICENSE). Third-party components: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Security policy: [SECURITY.md](SECURITY.md). Changes: [CHANGELOG.md](CHANGELOG.md).
