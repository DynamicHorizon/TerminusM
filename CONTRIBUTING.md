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

## Testing Updater Against a Private Repo
Pass a GitHub token via environment variable without hardcoding or committing it:
```powershell
$env:TERMINUSM_GH_TOKEN = gh auth token
.\target\release\terminus-m.exe
```
Once the repository is public, no token is required.

## Publishing a Release (Maintainers)
Push a semver tag to trigger [`.github/workflows/release.yml`](.github/workflows/release.yml), which runs Clippy, unit tests, builds both `TerminusM-Setup-x64.exe` (Inno Setup installer) and `terminus-m-windows-x64.exe` (portable binary), generates `SHA256SUMS.txt`, and extracts release notes from [`CHANGELOG.md`](CHANGELOG.md):
```powershell
git tag -a v1.0.1 -m "TerminusM v1.0.1"
git push origin v1.0.1
```
Prerelease tags containing `-` (e.g., `v1.1.0-beta.1`) publish automatically to the **Beta** channel.
