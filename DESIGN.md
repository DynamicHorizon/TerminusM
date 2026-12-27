---
name: TerminusM
description: Obsidian Listening Room & Frameless Studio Console design system for a Rust-powered standalone desktop music player.
colors:
  studio-amber: "#f0a43e"
  studio-amber-hover: "#f6b85e"
  studio-amber-ink: "#f7bc68"
  amber-contrast: "#0d0e12"
  obsidian-ground: "#090a0e"
  charcoal-rail: "#0e1016"
  midnight-surface: "#151821"
  midnight-hover: "#1c202c"
  inset-well: "#212634"
  ivory-ink: "#f4f2ec"
  slate-secondary: "#b2bac9"
  slate-muted: "#8e97aa"
  sync-emerald: "#36d399"
  error-coral: "#ff7b72"
typography:
  headline:
    fontFamily: "Schibsted Grotesk, system-ui, -apple-system, sans-serif"
    fontSize: "1.85rem"
    fontWeight: 800
    lineHeight: 1.15
    letterSpacing: "-0.03em"
  hero-title:
    fontFamily: "Schibsted Grotesk, system-ui, -apple-system, sans-serif"
    fontSize: "1.95rem"
    fontWeight: 800
    lineHeight: 1.12
    letterSpacing: "-0.03em"
  title:
    fontFamily: "Schibsted Grotesk, system-ui, -apple-system, sans-serif"
    fontSize: "1.16rem"
    fontWeight: 700
    lineHeight: 1.2
    letterSpacing: "-0.02em"
  body:
    fontFamily: "Schibsted Grotesk, system-ui, -apple-system, sans-serif"
    fontSize: "0.9375rem"
    fontWeight: 400
    lineHeight: 1.45
    letterSpacing: "0em"
  label:
    fontFamily: "Schibsted Grotesk, system-ui, -apple-system, sans-serif"
    fontSize: "0.76rem"
    fontWeight: 600
    lineHeight: 1.2
    letterSpacing: "0.07em"
  mono:
    fontFamily: "Chivo Mono, ui-monospace, monospace"
    fontSize: "0.8rem"
    fontWeight: 400
    lineHeight: 1.3
    fontFeature: "tnum"
rounded:
  xs: "4px"
  sm: "7px"
  btn: "999px"
  control: "9px"
  card-sm: "10px"
  md: "12px"
  lg: "16px"
  pill: "999px"
spacing:
  xs: "6px"
  sm: "10px"
  md: "16px"
  lg: "24px"
  xl: "32px"
components:
  button-primary:
    backgroundColor: "{colors.studio-amber}"
    textColor: "{colors.amber-contrast}"
    rounded: "{rounded.pill}"
    padding: "0 15px"
    height: "36px"
  button-primary-hover:
    backgroundColor: "{colors.studio-amber-hover}"
  button-secondary:
    backgroundColor: "{colors.midnight-hover}"
    textColor: "{colors.ivory-ink}"
    rounded: "{rounded.pill}"
    padding: "0 15px"
    height: "36px"
  card-media:
    backgroundColor: "{colors.midnight-surface}"
    rounded: "{rounded.md}"
    padding: "12px"
  input-search:
    backgroundColor: "{colors.midnight-surface}"
    textColor: "{colors.ivory-ink}"
    rounded: "{rounded.pill}"
    height: "38px"
    padding: "0 70px 0 38px"
  nav-item-active:
    backgroundColor: "{colors.midnight-surface}"
    textColor: "{colors.studio-amber-ink}"
    rounded: "{rounded.control}"
    padding: "9px 11px"
---

# Design System: TerminusM

## Overview

**Creative North Star: "Obsidian Listening Room & Frameless Studio Console"**

TerminusM is a standalone Rust-powered desktop music player combining Spotify-caliber dark audiophile craft with the tactile warmth of an acoustic mastering room. Built atop a frameless desktop shell with an in-process WebView2 custom protocol (`terminusm://`), it greets listeners with a choreographed 1.1s Anime.js v5 launch curtain before revealing an obsidian workspace lit softly by dominant colors extracted dynamically from active album artwork (`--ambient-rgb`).

Rather than decorative neon shadows, hierarchy relies on stepped obsidian-to-midnight layering, warm luminous ivory ink (`#F4F2EC`), studio amber-gold (`#F0A43E`) bound strictly to primary playback controls and live acoustic signal bars, and expandable Now Playing visualization with 48-band real-time FFT telemetry and Spatial DSP controls.

**Key Characteristics:**
- Standalone frameless dark desktop window (`#090A0E`) powered in-process via `wry` custom protocol with zero console window or background TCP listener
- Dynamic album-art ambient luminescence (`--ambient-rgb`) washing Explore Hero Spotlight, detail headers, and Immersive Now Playing Stage
- Choreographed Anime.js v5 launch intro (`#launch-splash`) with staggered harmonic tuning bars and immediate hydration behind the curtain
- Self-hosted neo-grotesque typography (`Schibsted Grotesk`) paired with tabular monospaced audio telemetry (`Chivo Mono`)
- Overlay slide-over Queue/Lyrics/Sound DSP drawer (`360px`) and full Immersive Now Playing Stage (`48-band` FFT visualizer + quick Spatial Soundstage pills)

## Colors

### Primary
- **Studio Amber** (`{colors.studio-amber}`): Primary playback CTAs (`Play Now`, floating corner play FABs, `Sync Library`), seek rule progress gradient, and live acoustic spectrum bars.
- **Studio Amber Hover / Ink** (`{colors.studio-amber-hover}` / `{colors.studio-amber-ink}`): Hover brightness lift on amber CTAs and accessible high-contrast amber text highlights on dark `#151821` surfaces.
- **Amber Contrast** (`{colors.amber-contrast}`): Deep obsidian ink (`#0D0E12`) on bright amber buttons (`>= 8.5:1` contrast).

### Neutral
- **Obsidian Ground** (`{colors.obsidian-ground}`): Primary window backdrop and workspace floor (`#090A0E`).
- **Charcoal Rail** (`{colors.charcoal-rail}`): Left `242px` navigation rail and Queue/Lyrics/Sound side drawer (`#0E1016`).
- **Midnight Surface** (`{colors.midnight-surface}`): Elevated media cards, tabular tracklist container, active nav item, hero/search pills, and dialogs (`#151821`).
- **Midnight Hover** (`{colors.midnight-hover}`): Hover tint on track rows, cards, secondary buttons, and search suggestions (`#1C202C`).
- **Inset Well** (`{colors.inset-well}`): Seek progress track, segmented tabs track, and artwork loading well (`#212634`).
- **Ivory Ink** (`{colors.ivory-ink}`): High-contrast headings, titles, and primary copy (`#F4F2EC`).
- **Slate Secondary / Muted** (`{colors.slate-secondary}` / `{colors.slate-muted}`): Artist subtitles, section metadata, and tabular timecodes (`#B2BAC9` / `#8E97AA`, WCAG AA compliant on dark surfaces).

### Semantic
- **Sync Emerald** (`{colors.sync-emerald}`): Connected YouTube account status, offline playback verification badges (`OFFLINE`), and downloaded check states (`#36D399`).
- **Error Coral** (`{colors.error-coral}`): Form validation errors, failure banners, and Disconnect actions (`#FF7B72`).

### Named Rules
**The Cover-Driven Ambience Rule.** Never stamp hard neon glows onto chrome buttons or cards; atmospheric color in dark spaces flows solely from extracted album artwork `--ambient-rgb` gradients and live audio frequency bars.

**The Stepped Obsidian Rule.** Keep dark surface depth crisp through deliberate `#090A0E` -> `#0E1016` -> `#151821` -> `#1C202C` tonal increments and translucent `1px` hairlines (`rgba(255, 255, 255, 0.08)` / `0.16`).

## Typography

**Display & UI Font:** `Schibsted Grotesk` (self-hosted variable WOFF2, fallback `system-ui, -apple-system, sans-serif`)
**Data & Timecode Font:** `Chivo Mono` (self-hosted variable WOFF2, fallback `ui-monospace, monospace`)

- **Hero Title** (`800`, `1.95rem`, `1.12` line-height, `-0.03em` tracking): Featured Hero Spotlight & album/artist/playlist detail headings.
- **Headline** (`800`, `1.85rem`, `1.15` line-height, `-0.03em` tracking): View headings (`Explore`, `Liked Songs`, `Offline Library`).
- **Section Title** (`700`, `1.16rem`, `1.2` line-height, `-0.02em` tracking): Shelf section headers (`Quick Picks`, `Song mixes`, `Top artists`).
- **Body** (`400` / `600`, `0.9375rem`, `1.45` line-height): Track titles, artist links, descriptions.
- **Label & Mono Telemetry** (`600` / `400`, `0.76rem–0.8rem`, `tabular-nums`): Group headers (`CATALOG`, `LIBRARY`), codec/bitrate/sample-rate telemetry, durations, and timecodes (`>= 11.25px` floor everywhere).

## Layout

Desktop (`> 820px`) locks to a `100dvh` frameless shell:
- Left `242px` navigation rail (`Explore`, `Search`, `Liked Songs`, `Saved Albums`, `Playlists`, `Recently Played`, `Offline`, plus account Sync Ledger).
- Top `62px` custom draggable command header with Back/Forward history controls, rounded pill `Ctrl+K` Search box + live suggestions popover, Account Sync badge, and native-IPC Minimize/Maximize/Close controls (`html.is-desktop`).
- Scrollable main workspace (`max-width: 1340px`, `24px 28px` padding) with top `.ambient-backdrop` gradient wash, `.hero-spotlight` banner, Quick Picks table, and media shelf grid.
- Overlay `360px` right drawer (`Up Next` / `Lyrics` / `Sound` 32-bit float Spatial DSP & 10-band Parametric EQ) and full-bleed `Immersive Now Playing Stage` (`#stage-overlay`) with 48-band real-time FFT visualizer.
- Persistent `94px` bottom transport dock topped by the 24-band acoustic spectrum + seek scrub rule.
- Responsive breakpoints at `960px` (1-column Stage, album column hidden), `820px` (slide-out nav drawer, sticky header, `122px` compact dock), and `520px` (2-column media card grid).

## Elevation & Depth

Stepped obsidian tonal planes plus `1px` hairlines (`rgba(255, 255, 255, 0.08)` resting, `0.16` strong) eliminate muddy gray edges; neutral deep shadow (`0 20px 48px rgba(0, 0, 0, 0.58)`) is reserved strictly for popovers, drawers, dialogs, and toast notifications.

## Shapes

Pill capsules (`999px`) for primary action buttons, search bar, filter chips, account badge, and Spatial DSP pills; `16px` rounded containers for Hero Spotlight, Stage art frame, and dialogs; `12px` for shelf media cards and track tables; `7px–9px` for icon controls, track thumbnails, and sidebar items; `50%` circles exclusively for artist portraits, history back/forward buttons, primary Play/Pause button, and floating card play FABs.

## Components

- **Launch Splash Curtain (`#launch-splash`)**: Centered Anime.js v5 startup timeline scaling 5 geometric acoustic bars (`stagger(42, { from: "center" })`), expanding pulse ring, letter-staggered `TerminusM` reveal, and translucent lift into the hydrated workspace (skippable cleanly or bypassed under `prefers-reduced-motion`).
- **Immersive Now Playing Stage (`#stage-overlay`)**: Expandable full-stage listening view triggered by clicking album art or pressing `F`, pairing `320px` artwork, cover-derived ambient color gradient, quick Spatial DSP pills (`DIRECT`, `SPATIAL 3D`, `DTS WIDE`, `HALL`, `STUDIO`), live `48-band` FFT visualizer, and tabbed `Lyrics` / `Up Next`.
- **Signature 24-Band Acoustic Spectrum Seam**: Rides the top seam of the `94px` transport dock above the linear progress bar (`#F0A43E` bars driven smoothly by Web Audio `AnalyserNode`).

## Do's and Don'ts

### Do:
- **Do** keep `Chivo Mono` and `tabular-nums` on every track index, duration, play count, bitrate readout, and transport timecode.
- **Do** keep functional UI text `>= 0.75rem` (`11.25px+`) and maintain `>= 4.5:1` contrast against dark `#151821` / `#090A0E` surfaces.
- **Do** extract dynamic ambient color from proxied album artwork (`/api/image`) with saturation weighting and luminance clamping so dark-mode typography stays crisp.

### Don't:
- **Don't** add zero-offset neon `box-shadow` halos or floating radial clouds behind resting surfaces.
- **Don't** spawn a console terminal window or local TCP server in desktop mode (`terminusm://` runs strictly in-process).
- **Don't** reflow workspace track tables when toggling Queue, Lyrics, or Sound panels (`side-drawer` overlays cleanly).
