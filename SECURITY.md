# Security Policy

## Reporting a Vulnerability
If you discover a security issue in TerminusM (such as credential handling, update verification, custom CSS sanitization, or image proxy allowlist bypass), please **do not** open a public issue with exploit details.

Instead, report it privately via GitHub Security Advisories on this repository once public, or contact the maintainer directly through the repository profile.

## Security Design Highlights
- **Local-only credentials**: OAuth tokens and session cookies are stored only inside the local SQLite database and never logged or sent to any third-party relay.
- **No hardcoded secrets**: Private-repository update testing uses the optional runtime environment variable `TERMINUSM_GH_TOKEN`, never baked into source or binaries.
- **Verified self-updates**: Downloaded updates must match the published `SHA256SUMS.txt` digest before atomic replacement (with `.exe.old` rollback).
- **Image proxy allowlist**: `/api/image` restricts requests strictly to trusted YouTube/Google artwork hosts.
- **Theme CSS sanitization**: Custom themes strip `@import`, `javascript:`, `expression(`, and `behavior:` rules and enforce a 32 KB limit.
