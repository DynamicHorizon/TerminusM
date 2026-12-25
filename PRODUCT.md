# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack

delegated: Pure Rust binary (`terminus-m`) using `tao` + `wry` native WebView2 desktop window, embedded `axum` HTTP API + `rust-embed` static UI assets (`ui/index.html`, `ui/styles.css`, `ui/app.js`, `ui/motion.js`), `rusqlite` local SQLite library cache, `reqwest` YouTube Music InnerTube API client, `yt-dlp` audio stream fallback resolver, and locally vendored Anime.js. (Inferred from user brief requesting pure Rust + Impeccable + Anime.js without a frontend Node build step.)

## Users

Music listeners on Windows desktop (and optional local browser via `--web`) who want a fast, low-overhead, dedicated music player connected to their YouTube / YouTube Music library without running a full web browser tab or Electron wrapper. (Inferred from request for a pure Rust dedicated music app.)

## Product Purpose

TerminusM is a dedicated desktop music player built in pure Rust that lets listeners search the full YouTube Music catalog (songs, albums, artists, playlists, videos), stream audio cleanly, and connect their YouTube account to sync Liked Songs, Saved Albums, and library playlists into a persistent local cache for instant browsing and playback.

## Positioning

Unlike browser tabs or Electron wrappers that consume heavy RAM and lose local library indexing, TerminusM ships as a single native Rust binary with an embedded SQLite cache, direct YouTube Music InnerTube search and account sync, byte-range proxied audio streaming with Web Audio spectrum telemetry, and disciplined Operate-mode UI ergonomics.

## Operating Context

- Desktop listening session while coding, reading, or focusing at a desk, plus active catalog exploration and queue curation.
- Primary inputs: keyboard shortcuts (`Space`, `Ctrl+K`, `/`, arrow keys, `L`, `Q`), mouse/trackpad clicks on tracklists and album grids, and one-time YouTube account authentication via pasted Cookie / DevTools cURL or OAuth2 Bearer token.
- Runs natively via `terminus-m.exe` (WebView2 window) or headless server mode (`--web --port 1420`).

## Capabilities and Constraints

- **Pure Rust Runtime**: All HTTP, YouTube Music InnerTube parsing, authentication signing (`SAPISIDHASH`), SQLite persistence, image proxy allowlisting, and audio range streaming run in Rust.
- **YouTube Music Search & Browse**: Live home/explore shelves, real-time search suggestions, filtered search (`all`, `songs`, `albums`, `artists`, `playlists`, `videos`), album/artist/playlist detail views, Up Next radio queue, and lyrics lookup.
- **YouTube Account Sync**: Connect via YouTube Music `Cookie` / Chrome-Edge DevTools `Copy as cURL` (with `SAPISIDHASH`) or optional OAuth2 Bearer token; sync up to 500+ Liked Songs, Saved Albums, and library playlists into local SQLite (`%LOCALAPPDATA%\TerminusM\terminusm.db`).
- **Audio Playback**: HTML5 `<audio>` backed by `/api/stream/:video_id` byte-range proxy + InnerTube player / `yt-dlp` fallback, paired with Web Audio `AnalyserNode` spectrum telemetry and MediaSession controls.
- **No Fabricated Claims**: Account-only sync features clearly require user credentials; unauthenticated mode provides full public YouTube Music search, browse, playback, and local play history/bookmarks without mocking fake synced user data.

## Brand Commitments

- **Name**: `TerminusM` (binding from user request).
- **UI/UX Craft**: Impeccable Operate-mode design with Anime.js smooth, purposeful motion (binding from user request).

## Evidence on Hand

- Live YouTube Music InnerTube API (`https://music.youtube.com/youtubei/v1/search` and `browse`) verified accessible in this environment.
- `yt-dlp` and `ffmpeg` present on host PATH for reliable audio stream URL resolution fallback.
- WebView2 Runtime (`159.0.4402.55`) and MSVC 2022 + `rustc 1.100.0` verified installed.

## Product Principles

1. **Audio & Catalog First**: Every screen is built for fast scanning, zero-friction track queuing, and uninterrupted playback.
2. **Honest State & Sync**: Show real sync timestamps, clear authentication prompts, skeleton loading states, and actionable retry states instead of silent failures or mock placeholders.
3. **Earn Motion**: Anime.js transitions clarify queue/view changes, cover-art crossfades, and telemetry feedback within 140–360ms while honoring `prefers-reduced-motion`.
4. **Native Restraint**: Single-binary Rust efficiency reflected in crisp typography, tabular timings, and zero decorative clutter.
