# Changelog

All notable changes to **TerminusM** are documented here.
GitHub Releases use the `### New Features`, `### Improvements`, and `### Bug Fixes` headings so the in-app updater renders structured changelogs automatically.

## [1.1.0-beta.4] - 2026-12-27

### New Features
- **Anime.js Animated Studio Dropdowns**: upgraded dropdowns across Settings and Offline (`outExpo` popover reveal, staggered option arrival, rotating chevron, smart viewport flip, full keyboard navigation, and `prefers-reduced-motion` support) while keeping native `<select>` state intact.
- **Smooth Drawer Reveals**: added subtle Anime.js transitions when expanding `<details>` sections in **Settings → Sound**.

### Improvements
- **Distilled Settings → Sound Layout**: reorganized into a calm 3-tier hierarchy — a compact Hero with integrated **Live Signal** (5-bar MIR, character notes, Dynamic EQ readout, and single-row 5-cell telemetry bar), one flat hairline-divided **Listening & Spatial** card, and 2 collapsed drawers (`Hardware, Volume & Protection` and `Custom Equalizer & Soundstage`).
- Shortened dropdown and telemetry labels (`Studio Adaptive`, `Smart Studio (Auto)`, `Harman Balanced`, `Auto Opus`, `48 kHz · 2ch`) and aligned Hero controls cleanly with zero truncation.

### Bug Fixes
- Fixed the **Now Playing** side panel (`#side-drawer`) overlapping main content at `1080px–1279px` / 125% DPI viewports; it now docks cleanly side-by-side down to `1080px` and auto-collapses below `1080px`.

## [1.1.0-beta.3] - 2026-12-27

### New Features
- **16-Character Per-Strategy MIR Solver**: added `spectral_flatness`, `harmonic_ratio`, and `tempo_pulse` acoustic axes (schema `v3`) plus dedicated strategies for **Rock · Guitar Drive**, **Orchestral · Symphonic**, **Ambient · Ethereal**, **Lo-fi · Vintage Tape** (prevents high-shelf tape hiss boost), **Jazz · Live Room**, and **Acoustic · Intimate Solo**.
- **Personal Sound Profile & 30s Blind A/B Ear Calibration**: choose **Harman Balanced**, **Audiophile Reference**, **Warm Analog**, or **Vivid / Bass-Forward**, or run the live 5-round **Calibrate to My Ears (30s)** A/B listening test to save your personal bass/vocal/treble-tilt/stage curve locally.
- **Headphone AutoEQ Parametric EQ Import**: import standard Equalizer APO / `autoeq.app` `.txt` profiles (up to 10 peaking filters + preamp gain) directly into the Rust `f64` engine.
- **Dual-Philosophy DSP Engine (`Studio Adaptive` vs `Audiophile Reference`)**: switch instantaneously between expressive adaptive mastering and minimal-coloration **Audiophile Reference** (zero artificial saturation/reverb, surgical ±1.5 dB auto EQ, full AutoEQ + Personal Taste + BS.1770-4 loudness + 4× True-Peak Limiter).

### Improvements
- Expanded the Smart Studio control grid cleanly to accommodate **DSP Philosophy** and prefixed the transport dock badge with `REF ·` when running in Audiophile Reference mode.

## [1.1.0-beta.2] - 2026-12-27

### Bug Fixes
- Fixed **Restart & Apply** closing without reopening by adding `JOB_OBJECT_LIMIT_BREAKAWAY_OK` and `CREATE_BREAKAWAY_FROM_JOB` on the relaunched process.
- Fixed pure instrumental tracks (acoustic guitar/banjo/piano/OSTs) being misclassified as **Vocal · Crisp Focus** by gating vocal score on centeredness, vocal-vs-fullband center contrast, and syllabic modulation, plus adding an **Acoustic · Organic Stage** character and refreshing cached track signatures (`v2`).
- Fixed archetype hysteresis keeping the previous label while displaying the next character's name in the notes line.

## [1.1.0-beta.1] - 2026-12-27

### New Features
- **Built-in Audio Enhancements 2.0** (no admin/APO driver required): adds **Psychoacoustic Virtual Bass** (2nd/3rd harmonic synthesis, DC-free 75–220 Hz) for ordinary speakers and earbuds, plus a **3-Band Real-Time Mastering Dynamic EQ** (`240 Hz` mud control, `2.6 kHz` vocal clarity lift, `7.4 kHz` sibilance/glare tamer) with live readout.
- **Built-in 3D Spatial Sound Engine**: Woodworth-Schlosberg ITD fractional delay, spherical-head shadow filtering, diffuse-field pinna cues, and 6-tap early reflections (`Studio Nearfield`, `Cinema 3D Wide`, `Concert Hall`) for headphones — automatically switching to a phase-safe stereo stage on speakers.
- **Windows Clean-Path Guard (`AUDCLNT_STREAMOPTIONS_RAW`)**: requests WASAPI RAW stream bypass in Shared mode to prevent double-processing with Realtek/Nahimic/Windows enhancements, with live `BIT-PERFECT` / `CLEAN PATH · RAW` / `WINDOWS FX (N)` status badge.
- **Instant Pre-Scan LUFS & SQLite Acoustic Cache**: multi-slice **ITU-R BS.1770-4** loudness and spectral fingerprinting cached locally in SQLite (`track_acoustic_signatures`) so **Smart Studio (Auto)** locks at `0:00` on repeat plays and pre-scans queued tracks during preload.

### Improvements
- **Slew-Rate Limited Mastering Morphing**: caps Auto EQ/stage slope (`1.8 dB/s`, `2.4 dB/s` on section shifts) for imperceptible transitions, plus dual-stage program-dependent True-Peak Limiter release (`35 ms` transient / `180 ms` sustain).
- **Windows-11-style Studio Systems UI**: clean **Audio enhancements** & **Spatial sound** rows inside **Settings → Sound** with per-system mode pickers and strength/depth sliders; legacy crossfeed/room automatically attenuate when Spatial 3D is active to prevent double-reverb.
- **Instant Auto-Save Updates Channel**: switching **Stable / Beta** or **Auto-check on startup** saves immediately and re-checks updates right away (removed standalone Save button; moved `Save Source` inside Advanced). Beta channel now picks the highest semver non-draft release.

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
