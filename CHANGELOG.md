# Changelog

All notable changes to **TerminusM** are documented here.
GitHub Releases use the `### New Features`, `### Improvements`, and `### Bug Fixes` headings so the in-app updater renders structured changelogs automatically.

## [1.0.0] - 2026-12-25

### New Features
- Pure-Rust desktop YouTube Music player with in-process WebView2 (`terminus-m.exe`, single binary).
- Pure-Rust audio playback engine (`Symphonia`, `rusty-opus`, `Rubato`, `WASAPI Shared / Exclusive`) with 10-stage `f64` DSP and `-1.2 dBTP` True-Peak limiter.
- Continuous acoustic-space **Auto Adaptive Studio** mastering and ISO 226 dynamic loudness compensation.
- Equal-power crossfade (`2s / 3s / 5s / 8s`) and `0s` gapless background preload.
- Native Windows SMTC media controls (`souvlaki`) and System Tray background playback.
- Built-in 1-click auto-updater with `Stable`/`Beta` channels, ETag caching, structured changelog cards, `SHA-256` verification, atomic cross-drive binary swap, and "What's New" banner.
- Account sync (Default Browser OAuth 2.0 PKCE + built-in sign-in window), Liked Songs, Saved Albums, Playlists, History, Offline downloads, and Custom JSON themes.

### Improvements
- Redesigned right-hand Studio Panel with HD artwork upgrading (`=w600-h600-l90-rj`), dynamic ambient color **Aurora** cover visualizer, clickable **Next Up** card, and compact single-row action bar.
- Distinct **Pulse-Ticks** micro-pulse visualizer on the bottom transport dock.
- Queue thumbnail click-to-play and HTML5 drag-and-drop reordering.
- Permanent 6-gate regression audit (`scripts/audit.ps1`).

### Bug Fixes
- Fixed `yt-dlp.exe` prefetch hang on System Tray quit by adding bounded timeouts, `kill_on_drop`, timestamp-safe `kill_process_tree`, bounded audio engine join, and `Runtime::shutdown_timeout`.
- Fixed WebM/MKV `0:04 / 0:04` duration parsing by prioritizing `time_base` over `sample_rate`.
- Fixed Pause → Resume backward position jump and Repeat-One EOF replay.
- Guarded UI state against stale playback snapshots via `playSeq`.
