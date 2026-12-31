<p align="center">
  <img src="assets/banner.svg" alt="TerminusM — Rust-Powered Desktop Music Player" width="860" />
</p>

<p align="center">
  <a href="https://github.com/DynamicHorizon/TerminusM/releases"><img src="https://img.shields.io/github/v/release/DynamicHorizon/TerminusM?style=flat-square&color=f0a43e" alt="Latest Release" /></a>
  <a href="https://github.com/DynamicHorizon/TerminusM/actions"><img src="https://img.shields.io/github/actions/workflow/status/DynamicHorizon/TerminusM/release.yml?style=flat-square&label=build" alt="Build Status" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=flat-square" alt="Apache 2.0 License" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%20x64-lightgrey?style=flat-square" alt="Windows x64" />
</p>

<p align="center">
  A standalone, Rust-powered desktop player for YouTube Music (Rust backend &amp; audio engine + embedded WebView2 UI) featuring <strong>Smart Studio</strong> 64-bit adaptive audio, WASAPI Shared/Exclusive output, seamless equal-power crossfade, invisible Google session renewal, offline playback, and 100% local privacy.
</p>

---

## Highlights

- **Rust Studio Audio Engine** — Symphonia + `rusty-opus` decoding, Rubato resampling, dynamic `~110 ms` low-latency ring buffer, ITU-R BS.1770-4 pre-scan loudness & SQLite acoustic cache, WASAPI Shared (`Clean-Path RAW`) / Direct Exclusive output, 15 ms de-click ramps (zero Pause/Play pops), and a `-1.0 dBTP` 4× oversampled True-Peak limiter.
- **Clean Mastering DSP 3.0 & Smart Studio (Auto)** — Continuous cut-first Spectral Stabilizer (zero brittle genre lock-in), Audio Enhancements 3.0 (3-band Dynamic EQ + speaker-only Virtual Bass), Spatial Sound 3.0 (dry Studio Nearfield HRTF on headphones + phase-safe speaker stage), Dual-Philosophy mode (`Studio Adaptive` / `Audiophile Reference`), Headphone AutoEQ `.txt` import, and Personal Taste + 30s Blind A/B Ear Calibration.
- **Windows Driver / APO Inspector & Per-Device Profiles** — Automatically detects active DTS, Dolby, Harman Kardon, Nahimic, MaxxAudio, Sonarworks, Equalizer APO, Windows Sonic, and Realtek APOs (including `EFX`), yields duplicate Spatial/EQ processing while preserving clean loudness headroom, recognizes USB DAC / DSP IEM / Bluetooth hardware, and saves separate DSP/AutoEQ profiles per output device.
- **Spotify-Smooth Crossfade & Gapless Playback** — S-curve equal-power crossfade (`2s / 3s / 5s / 8s`) or `0s` gapless transition with leading-silence trimming, outro bridging, and background preload.
- **Seamless Google Sign-In** — One-click **Sign in via Google** syncs Liked Songs, Saved Albums, Playlists, and History locally. An invisible background WebView2 rotator automatically renews short-lived Google session cookies (`__Secure-1PSIDTS`) so you stay signed in without repeated reconnects.
- **Clean HD Studio UI & Visualizers** — High-resolution `600×600` cover art, dynamic cover-tinted **Aurora** wave above the album cover, 96-band **Horizon-EQ** dock spectrum, full-row click-to-play & dock Stage toggle, drag-and-drop queue reordering, custom JSON themes, and fluid Anime.js transitions (respecting `prefers-reduced-motion`).
- **Low-Resource Background Mode & Native Windows Integration** — Single binary (~12 MB, zero console window), System Tray background playback, zero-wakeup idle WASAPI/brander threads with automatic WebView2 & working-set trim when idle, saved desktop window geometry (`1600×960` default), native Windows SMTC media controls, single-instance focus, and clean bounded shutdown.
- **Verified 1-Click Auto-Updater** — Checks GitHub Releases (`Stable` / `Beta` channels with ETag caching), renders structured changelogs, verifies `SHA256SUMS.txt`, and swaps binaries atomically without touching your library, themes, or offline audio.

## Download & Install

Download the latest release from [GitHub Releases](https://github.com/DynamicHorizon/TerminusM/releases):

- **`TerminusM-Setup-x64.exe`** *(recommended)* — Windows setup wizard lets you choose an install folder (defaults to `%LOCALAPPDATA%\Programs\TerminusM`, no admin prompt required), add Desktop / Start Menu shortcuts, and uninstall cleanly via Windows Settings.
- **`terminus-m-windows-x64.exe`** *(portable)* — Run directly without installation. Used automatically by the built-in 1-click Auto-Updater.

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Space` | Play / Pause |
| `Ctrl+K` or `/` | Focus search |
| `Q` | Toggle Now Playing side panel |
| `F` | Toggle Full Stage overlay |
| `S` | Open Sound Settings |
| `L` | Like / Unlike current track |
| `Esc` | Close Full Stage |
| `Ctrl+Alt+0` | Reset to default Obsidian Amber theme |

## Privacy & License

- **Free & open-source** under [Apache-2.0](LICENSE) — no subscriptions, ads, or hidden fees.
- **Zero telemetry / zero relay servers** — all session data, cache, offline tracks, and custom themes stay strictly inside `%LOCALAPPDATA%\TerminusM\`.
- Built-in **Clear Audio Cache** and **Reset All Local Data** controls live inside **Settings → Updates & About**.

## Build from Source

```powershell
cargo build --release
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for the full audit checklist, private-repo testing, and release publishing workflow.

## Documentation & Legal

- [CHANGELOG.md](CHANGELOG.md) — Release history & structured changelog format
- [CONTRIBUTING.md](CONTRIBUTING.md) — Development workflow & audit checklist
- [PRIVACY.md](PRIVACY.md) — Local storage & data deletion
- [TERMS.md](TERMS.md) — Terms of Use & non-affiliation disclaimer
- [SECURITY.md](SECURITY.md) — Security policy & reporting
- [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) — Open-source licenses
