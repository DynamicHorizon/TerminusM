# TerminusM

[![Release](https://img.shields.io/github/v/release/DynamicHorizon/TerminusM?style=flat-square&color=f0a43e)](https://github.com/DynamicHorizon/TerminusM/releases)
[![Release Workflow](https://img.shields.io/github/actions/workflow/status/DynamicHorizon/TerminusM/release.yml?style=flat-square&label=build)](https://github.com/DynamicHorizon/TerminusM/actions)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%20x64-lightgrey?style=flat-square)](#build--verify)

**TerminusM** is a standalone, pure-Rust desktop music player for YouTube Music featuring an adaptive 64-bit DSP engine, WASAPI Shared/Exclusive output, equal-power crossfade & gapless playback, native Windows SMTC, offline caching, and 100% local privacy.

## Features
- **Pure-Rust Audio Engine**: Symphonia + `rusty-opus` decoding, Rubato resampling, 10-stage `f64` DSP (`-1.2 dBTP` True-Peak limiter, continuous acoustic-space Auto mastering, ISO 226 dynamic loudness), lock-free ring buffer, and WASAPI Shared / Exclusive output.
- **Equal-Power Crossfade & Gapless Preload**: Background next-track preloading with configurable `0s` (gapless) to `8s` equal-power blend applied before the True-Peak limiter.
- **Native Desktop Experience**: Single in-process WebView2 binary (~11 MB, zero console window), System Tray background playback, native Windows SMTC media controls, single-instance focus, and clean bounded shutdown.
- **YouTube Music Sync & Offline Playback**: Local-only Google/YouTube sync (Liked Songs, Saved Albums, Playlists, Play History), search, lyrics preview, global play counts, and offline downloads.
- **HD Studio Panel & Visualizers**: High-resolution cover art upgrading (`=w600-h600-l90-rj`), dynamic cover-tinted **Aurora** overlay visualizer, distinct **Pulse-Ticks** dock strip, drag-and-drop queue reordering, and custom JSON themes.
- **1-Click Verified Auto-Updater**: Checks GitHub Releases (`Stable` / `Beta` channels with ETag caching), renders structured changelogs, streams downloads with live progress, verifies `SHA256SUMS.txt`, and swaps the binary atomically without touching user data.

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

## Privacy & Cost
- **Free & open-source** under [Apache-2.0](LICENSE) — no subscriptions, ads, or hidden fees.
- **Zero telemetry / zero relay servers** — all tokens, cache, offline audio, and themes stay strictly inside `%LOCALAPPDATA%\TerminusM\`.
- Built-in **Clear Audio Cache** and **Reset All Local Data** controls in **Settings → Updates & About**.

## Download & Install
Download from [GitHub Releases](https://github.com/DynamicHorizon/TerminusM/releases):
- **`TerminusM-Setup-x64.exe`** *(recommended)* — Windows setup wizard lets you choose an install folder (defaults to `%LOCALAPPDATA%\Programs\TerminusM`, no admin prompt required), add Desktop / Start Menu shortcuts, and uninstall cleanly via Windows Settings.
- **`terminus-m-windows-x64.exe`** *(portable)* — Run directly without installation. Used automatically by the built-in 1-click Auto-Updater.

## Build & Verify
```powershell
cargo build --release
pwsh -File scripts/audit.ps1 -BinaryPath target/release/terminus-m.exe
```

## Updating From a Private Repo (Dev Testing)
Pass a token via environment variable without hardcoding or committing it:
```powershell
$env:TERMINUSM_GH_TOKEN = gh auth token
.\target\release\terminus-m.exe
```
Once the repository is public, no token is required.

## Publishing a Release
Push a semver tag to trigger [`.github/workflows/release.yml`](.github/workflows/release.yml), which runs Clippy, unit tests, builds `TerminusM-Setup-x64.exe` (Inno Setup installer) and `terminus-m-windows-x64.exe` (portable binary), generates `SHA256SUMS.txt` for both, and extracts release notes from [`CHANGELOG.md`](CHANGELOG.md):
```powershell
git tag -a v1.0.1 -m "TerminusM v1.0.1"
git push origin v1.0.1
```
Prerelease tags containing `-` (e.g., `v1.1.0-beta.1`) publish automatically to the **Beta** channel.

## Documentation & Legal
- [CHANGELOG.md](CHANGELOG.md) — Release history & structured changelog format
- [CONTRIBUTING.md](CONTRIBUTING.md) — Dev workflow & audit checklist
- [PRIVACY.md](PRIVACY.md) — Local storage & data deletion
- [TERMS.md](TERMS.md) — Terms of Use & non-affiliation disclaimer
- [SECURITY.md](SECURITY.md) — Security policy & reporting
- [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) — Open-source licenses
