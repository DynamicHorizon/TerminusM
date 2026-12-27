# Changelog

All notable changes to **TerminusM** are documented here.
GitHub Releases use the `### New Features`, `### Improvements`, and `### Bug Fixes` headings so the in-app updater renders structured changelogs automatically.

## [1.0.2] - 2026-12-27

### Bug Fixes
- Fixed the **Updates** page bouncing and re-animating every 350 ms during download by updating the progress bar, percentage, bytes, and speed in place without rebuilding the DOM.
- Compacted the **Up to Date** card by hiding the download-size pill when already on the latest version and folding installed release notes into a collapsed `View release notes` toggle.
- Rendered inline Markdown (`**bold**` and `` `code` ``) safely inside changelog items instead of showing literal symbols, and filtered out empty changelog sections so patch releases display only **Bug Fixes**.

## [1.0.1] - 2026-12-27

### New Features
- **Windows Setup Wizard Installer** (`TerminusM-Setup-x64.exe`) built via Inno Setup in GitHub Actions alongside the portable binary, with custom install path, Desktop/Start Menu shortcuts, and clean uninstallation (zero UAC prompt, fully compatible with 1-click auto-update).
- **Silent Google Session Renewal**: invisible background WebView2 rotator refreshes short-lived `__Secure-1PSIDTS` / `SIDCC` cookies automatically using the persistent local `webview2-auth` profile — eliminating frequent `Reconnect` prompts.
- **96-Band `Horizon-EQ` Dock Spectrum** replacing the old tick bar, with ambient horizon glow, 3-stop gradient capsules, and floating peak glints.
- **Smart Studio (Auto) 10-Character Acoustic Recognition**: adds `Deep Sub · Smooth Groove` and `Bright · Crisp Air`, live `% LOCK` confidence badge, complex Mid/Side vocal analysis, pink-compensated RMS band weighting, 24-band onset flux, and dual-speed section-change tracking.
- **Local Data Deletion Controls**: added **Clear Audio Cache** and 2-click **Reset All Local Data** in **Settings → Updates & About**.

### Improvements
- Simplified Google Sign-In modal to a single **Sign in via Google** button, tucked Browser OAuth and manual import inside a 3-tab **Advanced** section.
- Renamed technical Sound/DSP controls to clear, user-friendly labels (**Sound**, **Studio Engine**, **Smart Studio (Auto)**, **Effect Strength**, **Listening Device**, **Track Transitions**, **Custom Equalizer & Soundstage**).
- Moved the **System / Settings** group below **Quick Library**, pinned cleanly to the bottom of the left navigation rail.
- Restored the dynamic cover-tinted **Aurora** wave above clean `600×600` HD album artwork.
- Polished animations & rendering performance: animated dialogs/popovers, steady Settings sub-tab transitions, drawer tab transitions, list row stagger in Liked Songs/History/Offline, tactile button presses, `content-visibility: auto` on track rows, and cached canvas gradients.
- Updated repository branding (`assets/logo.svg`, `assets/banner.svg`), Apache-2.0 legal docs (`LICENSE`, `PRIVACY.md`, `TERMS.md`, `SECURITY.md`, `CONTRIBUTING.md`, `THIRD_PARTY_NOTICES.md`), and removed unlicensed trademark names.

### Bug Fixes
- Eliminated speaker pops on rapid Pause/Play and track transitions via 15 ms WASAPI de-click ramps, 64-frame underrun tail decay, and mid-fade resume.
- Upgraded crossfade to S-curve equal-power blending with decoder-timed scheduling, leading-silence trimming, outro bridging, and seamless DSP handoff.
- Fixed FFT boundary bin double-counting between `sub` and `bass` bands in the MIR analyzer.
- Fixed long folder paths clipping in the **About TerminusM** card using clean backslash `<wbr>` wrapping.
- Guarded the auto-updater asset selector against ever picking `*setup*` / `*installer*` binaries.

## [1.0.0] - 2026-12-25

### New Features
- Rust-powered desktop YouTube Music player with embedded WebView2 UI (`terminus-m.exe`, single binary).
- Rust audio playback engine (`Symphonia`, `rusty-opus`, `Rubato`, `WASAPI Shared / Exclusive`) with 10-stage `f64` DSP and `-1.2 dBTP` True-Peak limiter.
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
