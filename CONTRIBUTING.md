# Contributing to TerminusM

Thank you for your interest in improving TerminusM!

## Prerequisites
- Rust stable toolchain (with `clippy`)
- Node.js (for JS syntax validation in `scripts/audit.ps1`)
- Windows 10/11 (for native WASAPI & SMTC integration)

## Development Workflow
1. Check syntax, lint, unit tests, and the live 60s WAV engine smoke test before opening a PR:
   ```powershell
   cargo build --release
   pwsh -File scripts/audit.ps1 -BinaryPath target/release/terminus-m.exe
   ```
2. Keep `src/audio/` **pure Rust** (no C/FFI DLLs).
3. Never commit personal paths, local databases (`*.db`), build artifacts (`target/`), cookies, or tokens.
4. Keep changes minimal, scoped, and accompanied by unit tests when modifying playback, DSP, updater, or persistence logic.
5. By submitting a contribution, you agree that it is licensed under the **Apache License 2.0** (`LICENSE`).
