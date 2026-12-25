# TerminusM

**TerminusM** is a standalone pure-Rust desktop YouTube Music player with an adaptive 64-bit DSP engine, WASAPI Shared/Exclusive output, equal-power crossfade & gapless playback, native Windows SMTC, offline caching, and 100% local privacy.

## Key Features
- **Pure-Rust Audio Engine**: Symphonia + `rusty-opus` decoding, Rubato resampling, 10-stage `f64` DSP (`-1.2 dBTP` True-Peak limiter, continuous acoustic-space Auto mastering, ISO 226 dynamic loudness), lock-free ring buffer, WASAPI Shared & Exclusive modes.
- **Equal-Power Crossfade & Gapless Preload**: Background next-track preloading with configurable `0s` (gapless) to `8s` equal-power blend processed before the True-Peak limiter.
- **Native Desktop Integration**: Single in-process WebView2 binary (~11 MB, zero console window), System Tray background playback, native Windows SMTC media controls, single-instance focus, and clean bounded shutdown.
- **YouTube Music Sync & Offline Mode**: Local-only Google/YouTube account sync (Liked Songs, Saved Albums, Playlists, Play History), search, lyrics preview, global play counts, and offline downloads.
- **Custom Themes & Visualizers**: Built-in and custom JSON themes, HD cover art stage with dynamic ambient color extraction, Aurora cover visualizer, and Precision Pulse-Ticks dock strip.
- **Built-in 1-Click Auto-Updater**: Checks GitHub Releases (`Stable` / `Beta` channels with ETag caching), renders structured changelogs, streams downloads with live progress, verifies `SHA256SUMS.txt`, and swaps the binary atomically without touching user data.

## Privacy
TerminusM has no backend relay servers and zero telemetry. All auth tokens, library cache, offline tracks, custom themes, and settings stay locally under `%LOCALAPPDATA%\TerminusM\`.

## Build & Verify
```powershell
cargo build --release
pwsh -File scripts/audit.ps1 -BinaryPath target/release/terminus-m.exe
```

## Updating From a Private Repo (Testing)
When testing against a private GitHub repository, pass a token via environment variable without committing or hardcoding it:
```powershell
$env:TERMINUSM_GH_TOKEN = gh auth token
.\target\release\terminus-m.exe
```
Once the repository is public, no token is needed.

## Publishing a Release
Tag a semver release and push tags; GitHub Actions (`.github/workflows/release.yml`) will lint, test, build `terminus-m-windows-x64.exe`, compute `SHA256SUMS.txt`, and publish the release automatically:
```powershell
git tag v1.0.1
git push --tags
```
Use a prerelease tag (e.g., `v1.1.0-beta.1`) to publish to the **Beta** channel.
