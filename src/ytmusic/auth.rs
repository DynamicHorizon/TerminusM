use sha1::{Digest, Sha1};
use std::collections::{BTreeMap, HashMap};
use std::time::{SystemTime, UNIX_EPOCH};

const ORIGIN: &str = "https://music.youtube.com";

/// Normalize either raw cookie strings, HTTP header blocks, Chrome/Edge `Copy as cURL`,
/// or PowerShell `Invoke-WebRequest` snippets into a clean `k=v; k2=v2` Cookie header.
pub fn extract_cookie_header(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Paste a YouTube Music Cookie header or Copy-as-cURL command.".into());
    }

    // 1. Check if the user pasted a curl / fetch / raw HTTP header dump containing a cookie header
    let candidate = if trimmed.contains("curl ")
        || trimmed.contains("curl.exe")
        || trimmed.to_ascii_lowercase().contains("-h ")
        || trimmed.to_ascii_lowercase().contains("--header")
        || trimmed.lines().any(|l| {
            let low = l.trim_start().to_ascii_lowercase();
            low.starts_with("cookie:") || low.starts_with("-b ")
        }) {
        extract_cookie_from_curl_or_headers(trimmed)?
    } else if let Some(rest) = trimmed
        .strip_prefix("Cookie:")
        .or_else(|| trimmed.strip_prefix("cookie:"))
    {
        rest.trim().to_string()
    } else {
        trimmed.to_string()
    };

    let parsed = parse_cookie_map(&candidate);
    if parsed.is_empty() {
        return Err(
            "No valid cookie key=value pairs found. Copy the Cookie header or 'Copy as cURL' from music.youtube.com."
                .into(),
        );
    }

    if extract_sapisid(&parsed).is_none() {
        return Err(
            "Missing SAPISID / __Secure-3PAPISID cookie. Make sure you are signed into music.youtube.com and copied cookies from a music.youtube.com request."
                .into(),
        );
    }

    Ok(candidate)
}

fn extract_cookie_from_curl_or_headers(text: &str) -> Result<String, String> {
    // Handle curl `-b '...'` or `-b "..."` or `-H 'cookie: ...'` or `-H "Cookie: ..."`
    // Also handle PowerShell `"cookie"="..."` or raw `cookie: ...` lines.
    let normalized = text.replace("\\\r\n", " ").replace("\\\n", " ").replace("`\r\n", " ").replace("`\n", " ");

    // Try line-by-line raw HTTP header first
    for line in text.lines() {
        let l = line.trim();
        let low = l.to_ascii_lowercase();
        if low.starts_with("cookie:") {
            let val = l[7..].trim();
            if !val.is_empty() {
                return Ok(val.to_string());
            }
        }
        if low.contains("\"cookie\"") && low.contains('=') {
            if let Some(after_eq) = l.split_once('=').map(|(_, v)| v.trim()) {
                let unq = unquote(after_eq);
                if unq.contains('=') {
                    return Ok(unq);
                }
            }
        }
    }

    // Scan curl flags `-H '...'`, `--header "..."`, `-b '...'`, `--cookie "..."`
    let bytes = normalized.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'-' {
            let rest = &normalized[i..];
            if rest.starts_with("-H ")
                || rest.starts_with("-H\"")
                || rest.starts_with("-H'")
                || rest.starts_with("--header ")
                || rest.starts_with("--header=")
            {
                let offset = if rest.starts_with("-H") { 2 } else { 8 };
                let after = rest[offset..].trim_start_matches([' ', '=']);
                if let Some((val, consumed)) = read_shell_token(after) {
                    if let Some((name, header_val)) = val.split_once(':') {
                        if name.trim().eq_ignore_ascii_case("cookie") {
                            return Ok(header_val.trim().to_string());
                        }
                    }
                    i += offset + consumed;
                    continue;
                }
            } else if rest.starts_with("-b ")
                || rest.starts_with("--cookie ")
                || rest.starts_with("--cookie=")
            {
                let offset = if rest.starts_with("-b") { 2 } else { 8 };
                let after = rest[offset..].trim_start_matches([' ', '=']);
                if let Some((val, _)) = read_shell_token(after) {
                    if val.contains('=') {
                        return Ok(val);
                    }
                }
            }
        }
        i += 1;
    }

    Err("Could not locate a Cookie header inside the pasted cURL or header text.".into())
}

fn read_shell_token(input: &str) -> Option<(String, usize)> {
    let s = input.trim_start();
    if s.is_empty() {
        return None;
    }
    let first = s.as_bytes()[0];
    if first == b'\'' || first == b'"' {
        let quote = first;
        let mut out = String::new();
        let mut chars = s[1..].char_indices();
        while let Some((idx, ch)) = chars.next() {
            if ch == '\\' {
                if let Some((_, next_ch)) = chars.next() {
                    out.push(next_ch);
                    continue;
                }
            }
            if ch as u8 == quote {
                return Some((out, idx + 2));
            }
            out.push(ch);
        }
        return Some((out, s.len()));
    }
    // `$'...'` bash/zsh ANSI-C quoting from Chrome Copy-as-cURL
    if let Some(stripped) = s.strip_prefix("$'") {
        let mut out = String::new();
        let mut chars = stripped.char_indices();
        while let Some((idx, ch)) = chars.next() {
            if ch == '\\' {
                if let Some((_, next_ch)) = chars.next() {
                    out.push(next_ch);
                    continue;
                }
            }
            if ch == '\'' {
                return Some((out, idx + 3));
            }
            out.push(ch);
        }
    }
    let end = s.find(char::is_whitespace).unwrap_or(s.len());
    Some((s[..end].to_string(), end))
}

fn unquote(s: &str) -> String {
    let t = s.trim();
    if (t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')) {
        t[1..t.len() - 1].to_string()
    } else {
        t.to_string()
    }
}

pub fn parse_cookie_map(cookie_header: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in cookie_header.split(';') {
        let p = pair.trim();
        if let Some((k, v)) = p.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            if !key.is_empty() && !val.is_empty() {
                map.insert(key.to_string(), val.to_string());
            }
        }
    }
    map
}

pub fn extract_sapisid(cookies: &HashMap<String, String>) -> Option<&str> {
    cookies
        .get("SAPISID")
        .or_else(|| cookies.get("__Secure-3PAPISID"))
        .or_else(|| cookies.get("__Secure-1PAPISID"))
        .map(|s| s.as_str())
}

fn format_sapisid_hash(scheme: &str, sapisid: &str, ts: u64) -> String {
    let mut hasher = Sha1::new();
    let payload = format!("{ts} {sapisid} {ORIGIN}");
    hasher.update(payload.as_bytes());
    let digest = hex::encode(hasher.finalize());
    format!("{scheme} {ts}_{digest}")
}

pub fn build_sapisidhash_header(cookie_header: &str) -> Option<String> {
    let cookies = parse_cookie_map(cookie_header);
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    build_sapisidhash_header_with_ts(&cookies, ts)
}

pub fn build_sapisidhash_header_with_ts(cookies: &HashMap<String, String>, ts: u64) -> Option<String> {
    let mut parts = Vec::with_capacity(3);
    if let Some(sapi) = extract_sapisid(cookies) {
        parts.push(format_sapisid_hash("SAPISIDHASH", sapi, ts));
    }
    if let Some(sapi_1p) = cookies.get("__Secure-1PAPISID") {
        parts.push(format_sapisid_hash("SAPISID1PHASH", sapi_1p, ts));
    }
    if let Some(sapi_3p) = cookies.get("__Secure-3PAPISID") {
        parts.push(format_sapisid_hash("SAPISID3PHASH", sapi_3p, ts));
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" "))
    }
}

#[cfg(test)]
pub fn build_sapisidhash_with_ts(sapisid: &str, ts: u64) -> String {
    format_sapisid_hash("SAPISIDHASH", sapisid, ts)
}

/// Merge incoming HTTP `Set-Cookie` headers into an existing `Cookie` header.
/// Returns `Some(merged)` only if at least one cookie value changed or was added.
pub fn merge_set_cookie_headers(existing_cookie: &str, set_cookies: &[String]) -> Option<String> {
    if set_cookies.is_empty() {
        return None;
    }
    let mut map = BTreeMap::new();
    for pair in existing_cookie.split(';') {
        if let Some((k, v)) = pair.trim().split_once('=') {
            let key = k.trim();
            let val = v.trim();
            if !key.is_empty() && !val.is_empty() {
                map.insert(key.to_string(), val.to_string());
            }
        }
    }
    let mut changed = false;
    for raw in set_cookies {
        let first = raw.split(';').next().unwrap_or("").trim();
        let Some((k, v)) = first.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        if key.is_empty() || val.is_empty() || val.eq_ignore_ascii_case("EXPIRED") {
            continue;
        }
        if map.get(key).map(|cur| cur.as_str()) != Some(val) {
            map.insert(key.to_string(), val.to_string());
            changed = true;
        }
    }
    if !changed {
        return None;
    }
    Some(
        map.into_iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("; "),
    )
}

/// Check whether any short-lived or rotating Google auth cookies changed between snapshots.
pub fn has_rotated_auth_cookies(prev_cookie: &str, next_cookie: &str) -> bool {
    const ROTATING_KEYS: &[&str] = &[
        "__Secure-1PSIDTS",
        "__Secure-3PSIDTS",
        "SAPISID",
        "__Secure-1PAPISID",
        "__Secure-3PAPISID",
        "SIDCC",
        "__Secure-1PSIDCC",
        "__Secure-3PSIDCC",
    ];
    let prev = parse_cookie_map(prev_cookie);
    let next = parse_cookie_map(next_cookie);
    ROTATING_KEYS.iter().any(|&key| {
        if let Some(new_val) = next.get(key) {
            prev.get(key) != Some(new_val)
        } else {
            false
        }
    })
}

/// Write a transient Netscape cookies.txt file for yt-dlp when authenticated.
pub fn to_netscape_cookies_txt(cookie_header: &str) -> String {
    let mut lines = vec!["# Netscape HTTP Cookie File".to_string()];
    let map = parse_cookie_map(cookie_header);
    for (k, v) in map {
        let secure = if k.starts_with("__Secure-") || k.starts_with("__Host-") {
            "TRUE"
        } else {
            "FALSE"
        };
        lines.push(format!(".youtube.com\tTRUE\t/\t{secure}\t2147483647\t{k}\t{v}"));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_raw_cookie_and_sapisidhash() {
        let raw = "VISITOR_INFO1_LIVE=abc; SAPISID=test_sapi_123; SID=xyz";
        let extracted = extract_cookie_header(raw).unwrap();
        assert!(extracted.contains("SAPISID=test_sapi_123"));
        let auth = build_sapisidhash_with_ts("test_sapi_123", 1700000000);
        assert!(auth.starts_with("SAPISIDHASH 1700000000_"));
        assert_eq!(auth.len(), "SAPISIDHASH 1700000000_".len() + 40);
    }

    #[test]
    fn parses_chrome_copy_as_curl() {
        let curl = r#"curl 'https://music.youtube.com/youtubei/v1/browse' \
  -H 'accept: */*' \
  -H 'cookie: HSID=111; __Secure-3PAPISID=secure_sapi_999; SID=222' \
  --compressed"#;
        let extracted = extract_cookie_header(curl).unwrap();
        assert_eq!(
            extracted,
            "HSID=111; __Secure-3PAPISID=secure_sapi_999; SID=222"
        );
    }

    #[test]
    fn parses_curl_dash_b_syntax() {
        let curl = r#"curl "https://music.youtube.com/" -b "SAPISID=abc123; PREF=f6=8""#;
        let extracted = extract_cookie_header(curl).unwrap();
        assert_eq!(extracted, "SAPISID=abc123; PREF=f6=8");
    }

    #[test]
    fn rejects_missing_sapisid() {
        let err = extract_cookie_header("PREF=f6=8; YSC=123").unwrap_err();
        assert!(err.contains("SAPISID"));
    }

    #[test]
    fn builds_multi_sapisid_authorization_header() {
        let cookies = parse_cookie_map(
            "SAPISID=base; __Secure-1PAPISID=onep; __Secure-3PAPISID=threep",
        );
        let auth = build_sapisidhash_header_with_ts(&cookies, 1700000000).unwrap();
        let parts: Vec<&str> = auth.split(' ').collect();
        assert_eq!(parts.len(), 6);
        assert_eq!(parts[0], "SAPISIDHASH");
        assert_eq!(parts[2], "SAPISID1PHASH");
        assert_eq!(parts[4], "SAPISID3PHASH");
        assert!(parts[1].starts_with("1700000000_"));
        assert!(parts[3].starts_with("1700000000_"));
        assert!(parts[5].starts_with("1700000000_"));
    }

    #[test]
    fn merges_changed_set_cookies_and_ignores_unchanged_or_expired() {
        let base = "SAPISID=abc; __Secure-1PSIDTS=oldts";
        assert_eq!(
            merge_set_cookie_headers(base, &["__Secure-1PSIDTS=oldts; Path=/; Secure".into()]),
            None
        );
        assert_eq!(
            merge_set_cookie_headers(
                base,
                &[
                    "__Secure-1PSIDTS=EXPIRED; Path=/".into(),
                    "SIDCC=; Path=/".into()
                ]
            ),
            None
        );
        let updated = merge_set_cookie_headers(
            base,
            &[
                "__Secure-1PSIDTS=newts; Path=/; Secure; HttpOnly".into(),
                "SIDCC=freshcc; Path=/".into(),
            ],
        )
        .unwrap();
        assert!(updated.contains("__Secure-1PSIDTS=newts"));
        assert!(updated.contains("SIDCC=freshcc"));
        assert!(updated.contains("SAPISID=abc"));
    }

    #[test]
    fn detects_rotated_google_psidts_and_sapisid_cookies() {
        let base = "SAPISID=s1; __Secure-1PSIDTS=ts_old; SIDCC=cc1";
        assert!(!has_rotated_auth_cookies(base, base));
        assert!(!has_rotated_auth_cookies(base, "SAPISID=s1; __Secure-1PSIDTS=ts_old; PREF=f6=4000"));
        assert!(has_rotated_auth_cookies(base, "SAPISID=s1; __Secure-1PSIDTS=ts_new; SIDCC=cc1"));
        assert!(has_rotated_auth_cookies(base, "SAPISID=s2; __Secure-1PSIDTS=ts_old; SIDCC=cc1"));
        assert!(has_rotated_auth_cookies(
            "SAPISID=s1",
            "SAPISID=s1; __Secure-3PSIDTS=added_ts"
        ));
    }
}
