# Changelog

All notable changes to **TerminusM** are documented here.
GitHub Releases use the `### New Features`, `### Improvements`, and `### Bug Fixes` headings so the in-app updater renders structured changelogs automatically.

## [1.1.0-beta.7] - 2026-12-31

### New Features
- **Windows Driver & APO Inspector + Smart Auto-Yield**: automatically reads endpoint `FxProperties` (`SFX`/`MFX`/`EFX`), `Disable_SysFx`, and `IAudioEffectsManager` effect GUIDs to detect active **DTS**, **Dolby**, **Harman Kardon**, **Nahimic**, **MaxxAudio**, **Sonarworks**, **Equalizer APO**, **Windows Sonic**, and **Realtek** APOs; when active (including `EFX` APOs that still run in WASAPI RAW mode), TerminusM automatically yields overlapping Spatial and/or EQ stages while keeping BS.1770-4 loudness normalization and the `-1.0 dBTP` True-Peak Limiter active for clean, clipping-free headroom, with live `DTS · AUTO-YIELD` / `YIELDED TO …` indicators and an **Auto-Coexist** toggle in **Settings → Sound**.
- **Digital Hardware Recognition & Per-Device Audio Profiles**: extracts endpoint IDs, transport type (`USB` / `Bluetooth` / `HDMI` / `Analog`), hardware vendor, and USB `VID/PID` (correctly classifying USB-C DAC dongles & DSP IEMs such as Moondrop Dawn Pro, FiiO KA/BTR, and Apple USB-C as headphones), automatically saves and restores DSP/AutoEQ settings per output device, and reopens WASAPI live when hot-plugging devices or toggling Windows Audio Enhancements.

### Improvements
- **Full-Row Track Click & Dock Stage Toggle with Tactile Motion**: clicking anywhere on a track row or quick-pick item starts playback with a crisp Anime.js press-rebound animation (`animateTrackRowPress`), and clicking any blank area of the bottom Now Playing dock toggles the full-screen **Stage** view without having to aim at the thumbnail.

### Bug Fixes
- Fixed the **Stage vs Side Panel / Up Next** overlap and double active-dot indicator when switching between the Stage overlay and the right-hand drawer; closing Stage now restores the previously open drawer cleanly.

## [1.1.0-beta.6] - 2026-12-30

### Improvements
- **Clean Mastering Rework (DSP 3.0)**: streamlined the `f64` signal path to a transparent 6-stage chain inspired by Roon/Audirvāna/Sonarworks (`Upstream Loudness → Sub-HPF/AutoEQ → Continuous Spectral Stabilizer → Cut-First Dynamic EQ → Clean Stage → Low-Volume ISO 226 & -1.0 dBTP Limiter`), eliminating stacked treble shelves, duplicate bass exciters, and fake comb-filter/reverb coloration on desktop speakers.
- **Continuous Spectral Stabilizer (Zero Genre Lock-In)**: replaced the 16-bucket `if/else` genre classifier (`Funk · Phonk Bounce`, `Acoustic`, etc.) with smooth, cut-first tonal balancing and **Desk Acoustic Clarity** (`125–250 Hz` boundary trim for desktop speakers) so hybrid orchestral/electronic tracks never get mislocked to a wrong preset.
- **Audio Enhancements 3.0 & Spatial Sound 3.0**: removed the redundant Dynamic EQ `10.5 kHz` air shelf, disabled synthetic Virtual Bass harmonics on headphones in `Auto` mode, eliminated the `8.5 ms / 13.7 ms` comb-filter decorrelator on speakers for razor-sharp phase-coherent imaging, and tuned headphone **Studio Nearfield** HRTF to a dry, monitor-like crossfeed.
- **Low-Volume ISO 226**: equal-loudness compensation now stays completely transparent (`0.0 dB`) from `60%–100%` volume and engages gently only below `60%`.

### Bug Fixes
- Fixed the **track-list scroll/DOM jump** when clicking a song in **Liked Songs** / **Offline** / **Playlists** by updating local play-count badges in-place (`refreshLibrary({ preserveView: true })`) instead of re-rendering the entire view and replaying entrance animations.

## [1.1.0-beta.5] - 2026-12-28

### New Features
- **Funk · Phonk Bounce Character (`FUNK BOUNCE`)**: added a dedicated MIR archetype and DSP strategy for compressed Brazilian Funk / Phonk / Montagem / Electro-Funk tracks (tightened 32–64 Hz sub kick punch, cleaner 250 Hz low-mids, tamed 4–8 kHz cowbell/distortion bite, drier punchy drums, and gentle stereo opening from narrow mono mixes).
- **Persistent Desktop Window Geometry**: saves and restores your window size, position, and maximized state locally in `window_state.json`, with off-screen monitor protection.

### Improvements
- Increased the default desktop launch window size to `1600×960` logical pixels (clamped safely to `88% × 86%` of the primary monitor and centered on first launch).
- **Audio Enhancements 2.1**: smoother polynomial 2f/3f Virtual Bass (`82–210 Hz`), centered mid-vs-side gating on Dynamic EQ `2.6 kHz` vocal lift (eliminates phantom `+1.0 dB` vocal boosts on wide/non-vocal sections), tighter `235 Hz` mud & `7.2 kHz` sibilance control, and subtle `10.5 kHz` air sheen.
- **Spatial Sound 2.1**: added complementary mono-safe upper-mid decorrelation (`260 Hz–6.5 kHz`) to **Speaker Stage** for natural width even on narrow/mono mixes while keeping `< 150 Hz` bass locked mono, plus refined `3.4 kHz` / `7.8 kHz` headphone HRTF cues with loudness-matched wet/dry gain.
- **Lower DSP Latency & Silky Transitions**: dynamic `~110 ms` low-latency ringbuffer target (inside a `16,384`-frame buffer), step-free crossfaders (`spatial_blend`, `enh_blend`, `autoeq_wet`) for Spatial / Audio Enhancements / AutoEQ toggles, slewed Auto lock-in blending (`primary` & `refine`) with 2× finer biquad interpolation (`16`-frame stride), synced `measured_lufs` loudness match telemetry, and widened `Funk · Phonk Bounce` stereo gate (`Width < 36%` when `Dynamics < 44%`).
- **Background & Idle Low-Resource Mode**: event-driven WASAPI output & Windows Volume Mixer brander (zero idle wakeups), automatic engine deep-idle park & scratch buffer trim after inactivity, WebView2 `SetIsVisible(false)` + `MemoryUsageLevel::Low` + working-set trim when idle in tray/minimized, and automatic frontend poller/meter/RAF suspension when paused or hidden (with instant wake and uninterrupted background playback).

### Bug Fixes
- Fixed **backward seeking snapping back** on WebM/Opus streams by rewinding and re-probing the demuxer when `symphonia-format-mkv` fails to seek backward cleanly, and updated the UI seek bar to preview smoothly during drag, commit once on release, and guard against stale position polls (`500 ms`).
- Fixed compressed, high-energy electronic/pop tracks (e.g. narrow mono Funk/Phonk and loud modern pop) being misclassified as **Acoustic · Intimate Solo** / **Acoustic · Organic Stage** by adding realistic `dynamics`, `energy`, and `sub_bass` acoustic guards.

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
