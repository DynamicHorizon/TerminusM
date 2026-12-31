# Changelog

All notable changes to **TerminusM** are documented here.
GitHub Releases use the `### New Features`, `### Improvements`, and `### Bug Fixes` headings so the in-app updater renders structured changelogs automatically.

## [1.1.0] - 2026-12-31

### New Features
- **Windows Driver & APO Inspector + Smart Auto-Yield**: automatically inspects endpoint `FxProperties` (`SFX`/`MFX`/`EFX`), `Disable_SysFx`, and `IAudioEffectsManager` effect GUIDs to detect active **DTS**, **Dolby**, **Harman Kardon**, **Nahimic**, **MaxxAudio**, **Sonarworks**, **Equalizer APO**, **Windows Sonic**, and **Realtek** APOs; when active (including `EFX` APOs that still run in WASAPI RAW mode), TerminusM automatically yields overlapping Spatial and/or EQ stages while keeping BS.1770-4 loudness normalization and the `-1.0 dBTP` True-Peak Limiter active for clean, clipping-free headroom, with live `AUTO-YIELD` / `YIELDED TO …` indicators and an **Auto-Coexist** toggle in **Settings → Sound**.
- **Digital Hardware Recognition & Per-Device Audio Profiles**: extracts endpoint IDs, transport type (`USB` / `Bluetooth` / `HDMI` / `Analog`), hardware vendor, and USB `VID/PID` (classifying USB-C DAC dongles & DSP IEMs such as Moondrop Dawn Pro, FiiO KA/BTR, and Apple USB-C as headphones), automatically saves and restores DSP/AutoEQ settings per output device, and reopens WASAPI live on device hot-plug or Windows Audio Enhancements toggles.
- **Clean Mastering DSP 3.0 & Built-in Audio Systems**: introduces **Audio Enhancements 3.0** (3-band real-time Dynamic EQ + speaker-only Virtual Bass), **Spatial Sound 3.0** (dry Studio Nearfield HRTF on headphones + phase-safe speaker stage), **Continuous Spectral Stabilizer** (genre-free cut-first tonal balancing with **Desk Acoustic Clarity**), **Dual-Philosophy** mode (`Studio Adaptive` vs `Audiophile Reference`), **Headphone AutoEQ `.txt`** parametric EQ import, **Personal Taste** presets with live **Calibrate to My Ears (30s)** A/B test, **WASAPI RAW Clean-Path**, and **Pre-Scan ITU-R BS.1770-4 + SQLite Acoustic Cache**.
- **Persistent Desktop Window Geometry**: saves and restores desktop window size, position, and maximized state locally (`1600×960` default, safely clamped for smaller/ultrawide monitors).
- **Anime.js Studio Controls**: animated dropdown popovers with keyboard navigation, smooth `<details>` reveals, full-row click-to-play with tactile press rebound, and click-anywhere dock toggle for **Stage**.

### Improvements
- **Low-Latency DSP & Low-Resource Idle Mode**: `~110 ms` dynamic ringbuffer target, step-free crossfaders for Spatial / Audio Enhancements / AutoEQ toggles, slew-rate limited mastering transitions, zero-wakeup event-driven WASAPI & Volume Mixer brander threads, and automatic WebView2 / working-set memory trim when idle in tray.
- **Distilled Settings → Sound UI & Honest Telemetry**: cleaner 3-tier hierarchy, `ISO 226` transparent at `60%–100%` volume, instant auto-save for **Stable / Beta** update channels, margin-scored tonal descriptors (no order bias), accurate `CACHED` / `PRE-SCANNED` / `LIVE` analysis-source pill, and honest `AUTO-YIELD` notes.
- Updated `README.md`, splash screen, and sidebar badges to `v1.1`.

### Bug Fixes
- Fixed clicking the artist name in the bottom dock not opening the Artist Detail page (missing `bindDynamicLinks` binding).
- Fixed `Back` buttons on Album, Artist, and Playlist detail views always jumping to Explore/Playlists instead of respecting navigation history.
- Fixed the **Stage vs Side Panel / Up Next** overlap and duplicate active-dot indicator when switching between overlays.
- Fixed **track-list scroll/DOM jump** when clicking a song by updating play-count badges in-place (`refreshLibrary({ preserveView: true })`).
- Fixed **backward seeking snapping back** on WebM/Opus streams and added drag preview + stale-poll guard on the seek bar.
- Fixed **Restart & Apply** closing without reopening on updates (`CREATE_BREAKAWAY_FROM_JOB`) and pure instrumental tracks being misclassified as vocal.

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
