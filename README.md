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

- **Rust Studio Audio Engine** — Symphonia + `rusty-opus` decoding, Rubato resampling, lock-free ring buffer, WASAPI Shared / Direct Exclusive output, 15 ms de-click ramps (zero Pause/Play pops), and a `-1.2 dBTP` 4× oversampled True-Peak limiter.
- **Smart Studio (Auto)** — Continuous 10-character acoustic recognition powered by true complex Mid/Side vocal detection, pink-compensated RMS band weighting, 24-band onset flux, and dual-speed section-change tracking (quiet intro → heavy drop) with smooth morphing.
- **Spotify-Smooth Crossfade & Gapless Playback** — S-curve equal-power crossfade (`2s / 3s / 5s / 8s`) or `0s` gapless transition with leading-silence trimming, outro bridging, and background preload.
- **Seamless Google Sign-In** — One-click **Sign in via Google** syncs Liked Songs, Saved Albums, Playlists, and History locally. An invisible background WebView2 rotator automatically renews short-lived Google session cookies (`__Secure-1PSIDTS`) so you stay signed in without repeated reconnects.
- **Clean HD Studio UI & Visualizers** — High-resolution `600×600` cover art, dynamic cover-tinted **Aurora** wave above the album cover, 96-band **Horizon-EQ** dock spectrum, drag-and-drop queue reordering, custom JSON themes, and fluid Anime.js transitions (respecting `prefers-reduced-motion`).
- **Native Windows Integration** — Single binary (~11 MB, zero console window), System Tray background playback, native Windows SMTC media controls, single-instance focus, and clean bounded shutdown.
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

## Build & Verify

```powershell
cargo build --release
pwsh -File scripts/audit.ps1 -BinaryPath target/release/terminus-m.exe
```

## Updating From a Private Repo (Dev Testing)

Pass a GitHub token via environment variable without hardcoding or committing it:

```powershell
$env:TERMINUSM_GH_TOKEN = gh auth token
.\target\release\terminus-m.exe
```

Once the repository is public, no token is required.

## Publishing a Release

Push a semver tag to trigger [`.github/workflows/release.yml`](.github/workflows/release.yml), which runs Clippy, unit tests, builds both `TerminusM-Setup-x64.exe` (Inno Setup installer) and `terminus-m-windows-x64.exe` (portable binary), generates `SHA256SUMS.txt`, and extracts release notes from [`CHANGELOG.md`](CHANGELOG.md):

```powershell
git tag -a v1.0.1 -m "TerminusM v1.0.1"
git push origin v1.0.1
```

Prerelease tags containing `-` (e.g., `v1.1.0-beta.1`) publish automatically to the **Beta** channel.

## Documentation & Legal

- [CHANGELOG.md](CHANGELOG.md) — Release history & structured changelog format
- [CONTRIBUTING.md](CONTRIBUTING.md) — Development workflow & audit checklist
- [PRIVACY.md](PRIVACY.md) — Local storage & data deletion
- [TERMS.md](TERMS.md) — Terms of Use & non-affiliation disclaimer
- [SECURITY.md](SECURITY.md) — Security policy & reporting
- [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) — Open-source licenses
