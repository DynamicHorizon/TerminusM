---
version: 1
slug: "ui-index-html"
primary_target: "ui/index.html"
related_targets: []
---

- Scope & Mode: `ui/index.html` — native desktop & responsive pure-Rust music player UI (`Operate` mode, explicit user redesign to Spotify-grade dark audiophile shell).
- Audience & Task: Listeners using TerminusM to search YouTube Music, browse synced Liked Songs / Saved Albums / Playlists / Offline Hi-Res Library, customize 32-bit float Spatial Audio & 10-band EQ, and control uninterrupted playback in a frameless standalone window.
- Constraints: Pure Rust embedded static assets + custom `terminusm://` IPC protocol (zero console, zero local TCP server in desktop mode), vendored Anime.js v5 motion + launch intro, WCAG AA+ contrast, zero fabricated user library claims.

## Direction contract

THESIS: TerminusM pairs the atmospheric intimacy of a dimly lit Obsidian Listening Room (Japanese Jazz Kissa meets precision studio console) with Spotify-desktop polish, replacing generic flat black streams with dynamic cover-art ambient luminescence and tactile acoustic telemetry.

OWN-WORLD: Deep obsidian ground (`#090A0E`), smoked charcoal navigation rail and drawers (`#0F1117`), layered midnight surfaces (`#151821` / `#1C202C`), warm luminous ivory ink (`#F4F2EC`), readable cool slate secondary ink (`#A4ACBC`), studio amber-gold accent (`#F0A43E`) for primary playback actions and acoustic waveforms, emerald verification accent (`#2DD4A0`) for synced/offline status, plus dynamic dominant-cover ambient glow (`--ambient-rgb`) and 1px translucent hairlines (`rgba(255, 255, 255, 0.08)`).

STORY: On open, a silky 1.1s Anime.js launch curtain expands harmonic tuning bars and reveals the dark workspace already hydrated with YouTube Music catalog shelves. An editorial Hero Spotlight crowns Explore with album-art luminescence; clicking any cover expands the Immersive Now Playing Stage with 48-band real-time spectrum telemetry, spatial soundstage pills, and lyrics.

FIRST VIEWPORT: Frameless custom titlebar (`62px`) with Back/Forward history buttons, `Ctrl+K` instant search pill with autocomplete, Account Sync badge, and native-IPC Minimize/Maximize/Close controls (desktop mode); fixed obsidian rail (`242px` desktop, drawer on mobile); ambient-washed Hero Spotlight + Quick Picks + horizontal shelf grid; persistent transport dock (`94px`) with clickable album cover, 24-band acoustic spectrum seam, Hi-Res Spatial DSP badge, and queue toggle.

FORM: Obsidian Listening Room & Frameless Studio Console (`user-pinned redesign`). Keeps strict hairline tabular track alignment, 11.25px+ readable metadata, instant hover/playing artwork indicators, cover-art ambient color extraction, and GPU-composited Anime.js launch & stage transitions.

FINISH: Checked with `impeccable detect --json`, `first-viewport`, `motion-capture`, and live interactive browser verification; documented in `DESIGN.md` and synced to `.impeccable/design.json`.
