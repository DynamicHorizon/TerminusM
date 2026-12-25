# Third-Party Notices

TerminusM (`Apache-2.0`) builds on open-source software and fonts. All 496 resolved Rust crates were audited via `cargo metadata`: **0 GPL/AGPL/LGPL crates**.

## Rust Dependencies (Key Direct Crates)
- **Axum, Tokio, Tower, Reqwest, Serde, Clap, Tracing, Rustls, SHA-1/SHA-2, Hex, Base64, Chrono, Dirs, Rusqlite, Rust-Embed, Rubato, RustFFT, RingBuf, Rusty-Opus, Tao, Wry, Tray-Icon, Souvlaki, Wasapi, Windows**: `MIT` and/or `Apache-2.0` (some utility crates also permit `Zlib`, `ISC`, or `Unlicense`).
- **Symphonia (`0.5.x`) & related `symphonia-*` crates**: `MPL-2.0` (file-level weak copyleft; compatible with Apache-2.0 applications). Source: https://github.com/pdeljanov/Symphonia
- **`cssparser`, `selectors`, `dtoa-short`, `option-ext`, `thin-slice`** (transitive): `MPL-2.0`.

For the full list of resolved packages and versions, refer to `Cargo.lock` or run `cargo metadata --format-version 1`.

## Bundled Frontend Assets
- **Anime.js (`ui/vendor/anime.esm.min.js`)**: `MIT License` — https://github.com/juliangarnier/anime
- **Schibsted Grotesk (`ui/fonts/schibsted-grotesk-*.woff2`)**: `SIL Open Font License 1.1`
- **Chivo Mono (`ui/fonts/chivo-mono-*.woff2`)**: `SIL Open Font License 1.1`

## External Optional Tool
- **yt-dlp (`yt-dlp.exe`)**: NOT bundled inside the repository or release binary; located locally if installed by the user. `Unlicense` — https://github.com/yt-dlp/yt-dlp

## Artwork & Icons
- App logo (`assets/icon.ico`, `ui/favicon.svg`) and UI icons are original inline vector assets created for TerminusM.
- Album artwork, thumbnails, and metadata are loaded on demand from YouTube Music services and remain the property of their respective copyright holders.
