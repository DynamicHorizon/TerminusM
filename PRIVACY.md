# Privacy Policy

**Effective date:** December 25, 2026

**TerminusM is designed to be 100% local-first.**

## 1. Data We Collect
- **Zero telemetry, zero analytics, zero tracking, zero developer-operated backend servers.**
- We do not collect, transmit, sell, or share any personal information.

## 2. Data Stored Locally on Your Device
All application data is stored solely inside your OS local application data folder (Windows: `%LOCALAPPDATA%\TerminusM\`, Linux: `~/.local/share/TerminusM/`, macOS: `~/Library/Application Support/TerminusM/`):
- `terminusm.db`: SQLite database containing your synced library metadata (Liked Songs, Saved Albums, Playlists, History, Play Counts), playback session state, settings, and optional Google/YouTube session credentials/tokens.
- `audio_cache/`: Temporary streaming cache (automatically pruned).
- `offline/`: Tracks you explicitly saved for offline playback.
- `themes/`: Custom JSON theme files you created or imported.
- `updates/`: Temporarily staged update files (removed after applying).

Browser `localStorage` also stores non-sensitive UI preferences (active theme, DSP settings, crossfade duration, panel visibility).

## 3. External Network Connections
TerminusM connects directly from your machine only to:
- **YouTube / YouTube Music & Google image/auth hosts** (for search, playback, artwork, lyrics, and optional account sync).
- **GitHub Releases API** (when checking for or downloading app updates; configurable or disableable in Settings → Updates & About).

## 4. Deleting Your Data
You have full deletion control at any time:
- **Disconnect Account**: Settings / Account dialog → **Disconnect** removes stored auth credentials.
- **Clear Audio Cache**: Settings → Updates & About → **Clear Audio Cache** deletes `audio_cache/` and RAM fast-start buffers.
- **Reset All Local Data**: Settings → Updates & About → **Reset All Local Data** wipes `terminusm.db`, `audio_cache/`, `offline/`, and local UI preferences.
- **Manual Uninstall**: Delete the `TerminusM` executable and remove the local data directory listed in Settings → Updates & About.
