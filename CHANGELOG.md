# Changelog

Format: [Keep a Changelog](https://keepachangelog.com/). Versioning: [SemVer](https://semver.org/).

## [1.0.0] - 2026-12-20

First public release.

### Added
- GPU-accelerated file manager (Rust, egui / glow): tabs, dual pane, Details / List / Icons views, thumbnails, preview and details panel, unified navigation bar, expandable sidebar tree, drive capacity gauges.
- Windows clipboard compatibility (copy / cut / paste with Explorer and other apps).
- Verified copy / move engine with progress, ETA, pause, cancel, conflict dialog, free-space pre-check and precise rollback.
- Recycle-Bin-only deletion via `IFileOperation`; deletion is refused when recycling cannot be guaranteed.
- Dark, light and system themes, animations, optional translucent window background (Windows 11).
- Resizable frameless window (all four edges and corners).
- Optional, confirmed and fully reversible default folder manager integration (current user only).
- Application icon (F-monogram folder, 16-256 px) embedded in the executable.
- Per-user Turkish installer with Start menu shortcut and uninstall entry; single-file portable executable. The C runtime is linked statically.

### Security
- Source-audit tests forbid permanent-delete APIs and test code in release builds; `cargo audit` and `cargo deny` are clean.

### Known issues
- Binaries are not digitally signed.
- Windows 10 22H2 compatibility is unverified (tested on Windows 11 x64 only).
- AMD / Intel / NVIDIA behavior is unverified (single test machine).
