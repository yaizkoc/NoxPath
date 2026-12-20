# Changelog

Format: [Keep a Changelog](https://keepachangelog.com/). Versioning: [SemVer](https://semver.org/).

## [1.0.0-beta.1] - 2026-12-20

First public pre-release (beta).

### Added
- GPU-accelerated file manager (Rust, egui / glow): tabs, dual pane, Details / List / Icons views, thumbnails, preview and details panel, unified navigation bar, expandable sidebar tree, drive capacity gauges.
- Multi-selection: rubber-band (drag a rectangle on empty space, Ctrl toggles, edge auto-scroll) in Details, List and Icons views.
- Windows clipboard compatibility (copy / cut / paste with Explorer and other apps).
- Verified copy / move engine with progress, ETA, pause, cancel, conflict dialog, free-space pre-check and precise rollback.
- Recycle-Bin-only deletion via `IFileOperation`; deletion is refused when recycling cannot be guaranteed.
- Dark, light and system themes, animations, optional translucent window background (Windows 11).
- Resizable frameless window (all four edges and corners).
- Optional, confirmed and fully reversible default folder manager integration (current user only).
- Application icon (F-monogram folder, 16-256 px) embedded in the executable.
- Per-user Turkish installer with Start menu shortcut and uninstall entry; single-file portable executable. The C runtime is linked statically.

- Drag and drop through Windows OLE (own `IDropTarget` / `IDropSource`): between folders, tabs (hover over a tab to switch) and dual panes, and to and from Windows Explorer, a second NoxPath instance and browsers. Move on the same drive, copy to another drive; Ctrl copies, Shift moves; highlighted targets and copy / move / not-allowed cursors. Dropping a folder onto itself or into its own subtree is refused; conflicts ask, nothing is overwritten silently, a failed move keeps the source. NoxPath never deletes originals after dragging out.
- Right-click on empty space: New > Folder / Text document (never overwrites an existing file).

### Changed
- The project was renamed from FastExplorer to NoxPath before its first public release: executable `noxpath.exe`, `NoxPath-Setup.exe`, `NoxPath-Portable.exe`, settings folder `%APPDATA%\NoxPath`, registry verb `NoxPath`. The application icon now uses an N monogram.
- Migration from FastExplorer: settings and favorites are copied once; an existing old default-folder-manager registration can be moved or rolled back after confirmation.

### Security
- Source-audit tests forbid permanent-delete APIs and test code in release builds; `cargo audit` and `cargo deny` are clean.

### Known issues
- Drag and drop was verified with real input against Windows Explorer, a second NoxPath instance and Edge on one physical disk only; other browsers, a second physical disk and .NET WinForms drag sources are untested.
- Binaries are not digitally signed.
- Windows 10 22H2 compatibility is unverified (tested on Windows 11 x64 only).
- AMD / Intel / NVIDIA behavior is unverified (single test machine).
