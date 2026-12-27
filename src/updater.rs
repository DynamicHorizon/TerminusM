use crate::db::Database;
use crate::models::{
    ChangelogSection, CheckUpdatePayload, DownloadUpdatePayload, UpdateCheckResult,
    UpdateInstallState,
};
use chrono::Utc;
use reqwest::header;
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;

pub const DEFAULT_UPDATE_SOURCE: &str = "DynamicHorizon/TerminusM";
pub const EXPECTED_WINDOWS_ASSET: &str = "terminus-m-windows-x64.exe";
pub const EXPECTED_CHECKSUM_ASSET: &str = "SHA256SUMS.txt";
const MAX_RELEASE_NOTES_CHARS: usize = 6000;
const MAX_CHANGELOG_ITEMS: usize = 60;

#[derive(Debug, Clone)]
struct StagedUpdate {
    version: String,
    path: PathBuf,
    release_notes: Option<String>,
}

#[derive(Default)]
pub struct AppUpdater {
    state: Arc<RwLock<UpdateInstallState>>,
    staged: Arc<RwLock<Option<StagedUpdate>>>,
}

pub fn resolve_github_token() -> Option<String> {
    std::env::var("TERMINUSM_GH_TOKEN")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn is_github_repo_slug(raw: &str) -> bool {
    let trimmed = raw.trim();
    let Some((owner, repo)) = trimmed.split_once('/') else {
        return false;
    };
    if owner.is_empty() || repo.is_empty() || repo.contains('/') {
        return false;
    }
    let valid_seg = |s: &str| {
        s != "."
            && s != ".."
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
    };
    valid_seg(owner) && valid_seg(repo)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SemverFull {
    major: u64,
    minor: u64,
    patch: u64,
    prerelease: Option<String>,
}

fn parse_semver_full(raw: &str) -> Option<SemverFull> {
    let s = raw.trim();
    let s = s.strip_prefix('v').or_else(|| s.strip_prefix('V')).unwrap_or(s);
    let no_build = s.split('+').next().unwrap_or(s).trim();
    if no_build.is_empty() {
        return None;
    }
    let (core, pre) = match no_build.split_once('-') {
        Some((c, p)) => (c.trim(), Some(p.trim().to_string()).filter(|v| !v.is_empty())),
        None => (no_build, None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(SemverFull {
        major,
        minor,
        patch,
        prerelease: pre,
    })
}

#[cfg(test)]
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    parse_semver_full(raw).map(|v| (v.major, v.minor, v.patch))
}

fn cmp_prerelease(a: &str, b: &str) -> Ordering {
    let a_ids: Vec<&str> = a.split('.').collect();
    let b_ids: Vec<&str> = b.split('.').collect();
    for (ai, bi) in a_ids.iter().zip(b_ids.iter()) {
        let ord = match (ai.parse::<u64>(), bi.parse::<u64>()) {
            (Ok(an), Ok(bn)) => an.cmp(&bn),
            (Ok(_), Err(_)) => Ordering::Less,
            (Err(_), Ok(_)) => Ordering::Greater,
            (Err(_), Err(_)) => ai.to_ascii_lowercase().cmp(&bi.to_ascii_lowercase()),
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    a_ids.len().cmp(&b_ids.len())
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    let (Some(cur), Some(cand)) = (parse_semver_full(current), parse_semver_full(candidate)) else {
        return false;
    };
    match (cand.major, cand.minor, cand.patch).cmp(&(cur.major, cur.minor, cur.patch)) {
        Ordering::Greater => true,
        Ordering::Less => false,
        Ordering::Equal => match (&cur.prerelease, &cand.prerelease) {
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (Some(a), Some(b)) => cmp_prerelease(b, a) == Ordering::Greater,
            (None, None) => false,
        },
    }
}

fn classify_section_heading(raw: &str) -> (&'static str, String) {
    let title = raw.trim().trim_end_matches(':').trim().to_string();
    let lower = title.to_ascii_lowercase();
    if lower.contains("new")
        || lower.contains("feat")
        || lower.contains("add")
        || lower.contains("tính năng")
    {
        ("added", if title.is_empty() { "New Features".into() } else { title })
    } else if lower.contains("improv")
        || lower.contains("upgrade")
        || lower.contains("enhanc")
        || lower.contains("perf")
        || lower.contains("change")
        || lower.contains("polish")
        || lower.contains("cải tiến")
    {
        ("improved", if title.is_empty() { "Improvements".into() } else { title })
    } else if lower.contains("fix")
        || lower.contains("bug")
        || lower.contains("patch")
        || lower.contains("hotfix")
        || lower.contains("sửa lỗi")
    {
        ("fixed", if title.is_empty() { "Bug Fixes".into() } else { title })
    } else {
        ("notes", if title.is_empty() { "Notes".into() } else { title })
    }
}

pub fn parse_changelog_sections(markdown: &str) -> Vec<ChangelogSection> {
    let mut sections: Vec<ChangelogSection> = Vec::new();
    let mut total_items = 0usize;

    for raw_line in markdown.lines() {
        if total_items >= MAX_CHANGELOG_ITEMS {
            break;
        }
        let line = raw_line.trim();
        if line.is_empty() || line == "---" || line.starts_with("<!--") {
            continue;
        }
        if let Some(heading) = line
            .strip_prefix("### ")
            .or_else(|| line.strip_prefix("## "))
            .or_else(|| line.strip_prefix("# "))
        {
            let clean = heading.trim();
            if clean.is_empty() {
                continue;
            }
            let (kind, title) = classify_section_heading(clean);
            sections.push(ChangelogSection {
                kind: kind.to_string(),
                title,
                items: Vec::new(),
            });
            continue;
        }
        let bullet = line
            .strip_prefix("- ")
            .or_else(|| line.strip_prefix("* "))
            .or_else(|| line.strip_prefix("• "));
        if let Some(item_text) = bullet {
            let clean = item_text.trim();
            if clean.is_empty() {
                continue;
            }
            if sections.is_empty() {
                sections.push(ChangelogSection {
                    kind: "notes".to_string(),
                    title: "Release Notes".to_string(),
                    items: Vec::new(),
                });
            }
            if let Some(last) = sections.last_mut() {
                last.items.push(clean.to_string());
                total_items += 1;
            }
            continue;
        }
        if !line.starts_with("```") {
            if sections.is_empty() {
                sections.push(ChangelogSection {
                    kind: "notes".to_string(),
                    title: "Release Notes".to_string(),
                    items: Vec::new(),
                });
            }
            if let Some(last) = sections.last_mut() {
                last.items.push(line.to_string());
                total_items += 1;
            }
        }
    }

    sections.retain(|s| !s.items.is_empty());
    sections
}

pub fn parse_sha256_for_asset(sums_txt: &str, asset_name: &str) -> Option<String> {
    let target = asset_name.trim().to_ascii_lowercase();
    for raw_line in sums_txt.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(raw_file) = parts.next() else {
            continue;
        };
        let file = raw_file
            .trim_start_matches('*')
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(raw_file)
            .to_ascii_lowercase();
        if hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) && file == target {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

pub fn can_self_replace_current_exe() -> bool {
    #[cfg(not(windows))]
    {
        return false;
    }
    #[cfg(windows)]
    {
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let Some(dir) = exe.parent() else {
            return false;
        };
        let probe = dir.join(format!(".terminusm_write_probe_{}", std::process::id()));
        let ok = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&probe)
            .is_ok();
        let _ = std::fs::remove_file(&probe);
        ok
    }
}

pub fn cleanup_old_binary() {
    #[cfg(windows)]
    {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        for ext in ["exe.old", "exe.new"] {
            let p = exe.with_extension(ext);
            if p.exists() {
                let _ = std::fs::remove_file(&p);
            }
        }
    }
}

/// Copies `staged_path` next to `current_exe` (avoiding cross-drive rename errors),
/// renames `current_exe` to `.exe.old`, then atomically swaps `.exe.new` into `current_exe`.
/// Rolls back `.exe.old` -> `current_exe` if the second rename fails.
pub(crate) fn swap_binary_atomically(current_exe: &Path, staged_path: &Path) -> Result<PathBuf, String> {
    let dir = current_exe
        .parent()
        .ok_or_else(|| "Unable to determine executable directory.".to_string())?;
    let stem = current_exe
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("terminus-m.exe");
    let new_path = dir.join(format!("{stem}.new"));
    let backup_path = dir.join(format!("{stem}.old"));

    let _ = std::fs::remove_file(&new_path);
    std::fs::copy(staged_path, &new_path)
        .map_err(|e| format!("Failed to stage binary next to executable: {e}"))?;

    if backup_path.exists() {
        let _ = std::fs::remove_file(&backup_path);
    }

    if let Err(e) = std::fs::rename(current_exe, &backup_path) {
        let _ = std::fs::remove_file(&new_path);
        return Err(format!("Failed to back up current executable: {e}"));
    }

    if let Err(e) = std::fs::rename(&new_path, current_exe) {
        let _ = std::fs::rename(&backup_path, current_exe);
        let _ = std::fs::remove_file(&new_path);
        return Err(format!("Failed to install new executable (rolled back): {e}"));
    }

    Ok(backup_path)
}

fn sanitize_version_for_filename(raw: &str) -> String {
    raw.trim()
        .trim_start_matches(['v', 'V'])
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_')
        .take(32)
        .collect()
}

fn truncate_notes(raw: &str) -> String {
    if raw.chars().count() <= MAX_RELEASE_NOTES_CHARS {
        raw.to_string()
    } else {
        raw.chars().take(MAX_RELEASE_NOTES_CHARS).collect()
    }
}

fn pick_latest_beta_release(list: &[serde_json::Value]) -> Option<serde_json::Value> {
    let mut best: Option<&serde_json::Value> = None;
    let mut best_ver: Option<&str> = None;
    for item in list {
        if item.get("draft").and_then(|v| v.as_bool()).unwrap_or(false) {
            continue;
        }
        let tag = item
            .get("tag_name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim();
        let is_valid = parse_semver_full(tag).is_some();
        match (best, best_ver) {
            (None, _) => {
                best = Some(item);
                best_ver = if is_valid { Some(tag) } else { None };
            }
            (Some(_), None) if is_valid => {
                best = Some(item);
                best_ver = Some(tag);
            }
            (Some(_), Some(prev)) if is_valid && is_newer_version(prev, tag) => {
                best = Some(item);
                best_ver = Some(tag);
            }
            _ => {}
        }
    }
    best.cloned()
}

struct ExtractedReleaseAssets {
    asset_name: Option<String>,
    asset_url: Option<String>,
    asset_api_url: Option<String>,
    asset_size: Option<u64>,
    checksum_url: Option<String>,
    checksum_api_url: Option<String>,
}

fn extract_github_assets(json: &serde_json::Value) -> ExtractedReleaseAssets {
    let mut out = ExtractedReleaseAssets {
        asset_name: None,
        asset_url: None,
        asset_api_url: None,
        asset_size: None,
        checksum_url: None,
        checksum_api_url: None,
    };
    let Some(assets) = json.get("assets").and_then(|v| v.as_array()) else {
        return out;
    };

    let mut fallback_exe: Option<&serde_json::Value> = None;
    for asset in assets {
        let name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let lower = name.to_ascii_lowercase();
        if lower == EXPECTED_WINDOWS_ASSET.to_ascii_lowercase() {
            out.asset_name = Some(name.to_string());
            out.asset_url = asset
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            out.asset_api_url = asset
                .get("url")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            out.asset_size = asset.get("size").and_then(|v| v.as_u64());
        } else if lower == EXPECTED_CHECKSUM_ASSET.to_ascii_lowercase() {
            out.checksum_url = asset
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            out.checksum_api_url = asset
                .get("url")
                .and_then(|v| v.as_str())
                .map(str::to_string);
        } else if lower.ends_with(".exe")
            && !lower.contains("setup")
            && !lower.contains("installer")
            && fallback_exe.is_none()
        {
            fallback_exe = Some(asset);
        }
    }

    if out.asset_url.is_none() && out.asset_api_url.is_none() {
        if let Some(exe) = fallback_exe {
            out.asset_name = exe.get("name").and_then(|v| v.as_str()).map(str::to_string);
            out.asset_url = exe
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            out.asset_api_url = exe
                .get("url")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            out.asset_size = exe.get("size").and_then(|v| v.as_u64());
        }
    }
    out
}

fn build_result_from_json(
    json: &serde_json::Value,
    is_github: bool,
    current: &str,
    checked_at: &str,
    private_auth_active: bool,
    from_cache: bool,
) -> UpdateCheckResult {
    let (latest_opt, release_url, raw_notes, published_at, prerelease, assets) = if is_github {
        (
            json.get("tag_name")
                .and_then(|v| v.as_str())
                .map(str::to_string),
            json.get("html_url")
                .and_then(|v| v.as_str())
                .map(str::to_string),
            json.get("body").and_then(|v| v.as_str()).unwrap_or(""),
            json.get("published_at")
                .and_then(|v| v.as_str())
                .map(str::to_string),
            json.get("prerelease").and_then(|v| v.as_bool()).unwrap_or(false),
            extract_github_assets(json),
        )
    } else {
        (
            json.get("version")
                .and_then(|v| v.as_str())
                .map(str::to_string),
            json.get("url")
                .and_then(|v| v.as_str())
                .map(str::to_string),
            json.get("notes").and_then(|v| v.as_str()).unwrap_or(""),
            json.get("publishedAt")
                .and_then(|v| v.as_str())
                .map(str::to_string),
            json.get("prerelease").and_then(|v| v.as_bool()).unwrap_or(false),
            ExtractedReleaseAssets {
                asset_name: json
                    .get("assetName")
                    .and_then(|v| v.as_str())
                    .map(str::to_string),
                asset_url: json
                    .get("assetUrl")
                    .and_then(|v| v.as_str())
                    .map(str::to_string),
                asset_api_url: None,
                asset_size: json.get("assetSize").and_then(|v| v.as_u64()),
                checksum_url: json
                    .get("checksumUrl")
                    .and_then(|v| v.as_str())
                    .map(str::to_string),
                checksum_api_url: None,
            },
        )
    };

    let release_notes = if raw_notes.trim().is_empty() {
        None
    } else {
        Some(truncate_notes(raw_notes))
    };
    let sections = release_notes
        .as_deref()
        .map(parse_changelog_sections)
        .unwrap_or_default();
    let can_self_replace = can_self_replace_current_exe();

    let Some(latest) = latest_opt.filter(|s| !s.trim().is_empty()) else {
        return UpdateCheckResult {
            status: "error".to_string(),
            current_version: current.to_string(),
            latest_version: None,
            release_url,
            release_notes,
            published_at,
            message: "Update manifest did not include a version field.".to_string(),
            checked_at: checked_at.to_string(),
            prerelease,
            sections,
            asset_name: assets.asset_name,
            asset_url: assets.asset_url,
            asset_api_url: assets.asset_api_url,
            asset_size: assets.asset_size,
            checksum_url: assets.checksum_url,
            checksum_api_url: assets.checksum_api_url,
            can_self_replace,
            private_auth_active,
            from_cache,
        };
    };

    let clean_latest = latest.trim().trim_start_matches(['v', 'V']).to_string();
    let (status, message) = if is_newer_version(current, &latest) {
        (
            "update_available".to_string(),
            format!("TerminusM v{clean_latest} is available (you are on v{current})."),
        )
    } else {
        (
            "up_to_date".to_string(),
            format!("You are running the latest version (v{current})."),
        )
    };

    UpdateCheckResult {
        status,
        current_version: current.to_string(),
        latest_version: Some(clean_latest),
        release_url,
        release_notes,
        published_at,
        message,
        checked_at: checked_at.to_string(),
        prerelease,
        sections,
        asset_name: assets.asset_name,
        asset_url: assets.asset_url,
        asset_api_url: assets.asset_api_url,
        asset_size: assets.asset_size,
        checksum_url: assets.checksum_url,
        checksum_api_url: assets.checksum_api_url,
        can_self_replace,
        private_auth_active,
        from_cache,
    }
}

impl AppUpdater {
    pub fn new() -> Self {
        Self {
            state: Arc::new(RwLock::new(UpdateInstallState {
                can_self_replace: can_self_replace_current_exe(),
                ..Default::default()
            })),
            staged: Arc::new(RwLock::new(None)),
        }
    }

    pub fn install_state(&self) -> UpdateInstallState {
        let mut s = self
            .state
            .read()
            .map(|g| g.clone())
            .unwrap_or_default();
        s.can_self_replace = can_self_replace_current_exe();
        s
    }

    fn set_install_state(&self, next: UpdateInstallState) {
        if let Ok(mut g) = self.state.write() {
            *g = next;
        }
    }

    pub async fn check_for_updates(
        &self,
        db: &Database,
        http: &reqwest::Client,
        payload: Option<CheckUpdatePayload>,
    ) -> Result<UpdateCheckResult, String> {
        let current = env!("CARGO_PKG_VERSION").to_string();
        let checked_at = Utc::now().to_rfc3339();
        let token = resolve_github_token();
        let private_auth_active = token.is_some();

        let (override_src, override_channel, force) = match payload {
            Some(p) => (
                p.source_override
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty()),
                p.channel_override
                    .map(|s| s.trim().to_ascii_lowercase())
                    .filter(|s| s == "stable" || s == "beta"),
                p.force,
            ),
            None => (None, None, false),
        };

        let stored_src = db
            .get_pref("update_source")
            .ok()
            .flatten()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let src = override_src
            .clone()
            .or(stored_src)
            .unwrap_or_else(|| DEFAULT_UPDATE_SOURCE.to_string());

        let channel = override_channel
            .or_else(|| {
                db.get_pref("update_channel")
                    .ok()
                    .flatten()
                    .map(|c| c.to_ascii_lowercase())
                    .filter(|c| c == "stable" || c == "beta")
            })
            .unwrap_or_else(|| "stable".to_string());

        let (fetch_url, is_github) = if is_github_repo_slug(&src) {
            if channel == "beta" {
                (
                    format!("https://api.github.com/repos/{src}/releases?per_page=10"),
                    true,
                )
            } else {
                (
                    format!("https://api.github.com/repos/{src}/releases/latest"),
                    true,
                )
            }
        } else if src.starts_with("https://") {
            (src.clone(), false)
        } else {
            return Err(
                "Update source must be a GitHub repo (owner/repo) or an https:// JSON URL."
                    .to_string(),
            );
        };

        let etag_key = format!("update_etag_{channel}");
        let cache_key = format!("update_cache_{channel}");
        let cached_src_key = format!("update_cache_src_{channel}");
        let same_cached_src = db
            .get_pref(&cached_src_key)
            .ok()
            .flatten()
            .as_deref()
            == Some(src.as_str());
        let prev_etag = if !force && override_src.is_none() && same_cached_src {
            db.get_pref(&etag_key).ok().flatten()
        } else {
            None
        };

        let mut req = http
            .get(&fetch_url)
            .header(header::USER_AGENT, format!("TerminusM/{current}"))
            .timeout(Duration::from_secs(12));
        if is_github {
            req = req.header(header::ACCEPT, "application/vnd.github+json");
            if let Some(ref tk) = token {
                req = req.header(header::AUTHORIZATION, format!("Bearer {tk}"));
            }
        }
        if let Some(ref etag) = prev_etag {
            req = req.header(header::IF_NONE_MATCH, etag);
        }

        let resp = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                return Ok(error_result(
                    current,
                    checked_at,
                    private_auth_active,
                    format!("Could not reach update server: {e}"),
                ));
            }
        };

        if resp.status() == reqwest::StatusCode::NOT_MODIFIED {
            if let Some(raw_cached) = db.get_pref(&cache_key).ok().flatten() {
                if let Ok(cached_json) = serde_json::from_str::<serde_json::Value>(&raw_cached) {
                    let _ = db.set_pref("update_last_checked_at", Some(&checked_at));
                    return Ok(build_result_from_json(
                        &cached_json,
                        is_github,
                        &current,
                        &checked_at,
                        private_auth_active,
                        true,
                    ));
                }
            }
        }

        if !resp.status().is_success() {
            let code = resp.status().as_u16();
            let msg = if is_github && code == 404 && token.is_none() {
                "No public release found (HTTP 404). If the repository is Private during testing, launch with TERMINUSM_GH_TOKEN set in your environment.".to_string()
            } else if is_github && code == 403 {
                "GitHub API rate limit or access denied (HTTP 403). Try again later.".to_string()
            } else {
                format!("Update endpoint returned HTTP {code}.")
            };
            return Ok(error_result(current, checked_at, private_auth_active, msg));
        }

        let new_etag = resp
            .headers()
            .get(header::ETAG)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);

        let raw_json: serde_json::Value = match resp.json().await {
            Ok(v) => v,
            Err(e) => {
                return Ok(error_result(
                    current,
                    checked_at,
                    private_auth_active,
                    format!("Invalid JSON response from update source: {e}"),
                ));
            }
        };

        let chosen_json = if is_github && channel == "beta" {
            let list = raw_json.as_array().cloned().unwrap_or_default();
            match pick_latest_beta_release(&list) {
                Some(rel) => rel,
                None => {
                    return Ok(error_result(
                        current,
                        checked_at,
                        private_auth_active,
                        "No published releases found on the Beta channel yet.".to_string(),
                    ));
                }
            }
        } else {
            raw_json
        };

        let _ = db.set_pref("update_last_checked_at", Some(&checked_at));
        if override_src.is_none() {
            if let Ok(serialized) = serde_json::to_string(&chosen_json) {
                let _ = db.set_pref(&cache_key, Some(&serialized));
                let _ = db.set_pref(&cached_src_key, Some(&src));
                let _ = db.set_pref(&etag_key, new_etag.as_deref());
            }
        }

        Ok(build_result_from_json(
            &chosen_json,
            is_github,
            &current,
            &checked_at,
            private_auth_active,
            false,
        ))
    }

    pub fn start_download(
        &self,
        http: reqwest::Client,
        data_dir: PathBuf,
        payload: DownloadUpdatePayload,
    ) -> Result<UpdateInstallState, String> {
        {
            let cur = self.install_state();
            if matches!(
                cur.stage.as_str(),
                "downloading" | "verifying" | "applying"
            ) {
                return Err("An update is already in progress.".to_string());
            }
        }

        let token = resolve_github_token();
        let (target_url, use_octet_accept, used_auth) = match (
            token.is_some(),
            payload.asset_api_url.as_deref(),
            payload.asset_url.as_deref(),
        ) {
            (true, Some(api), _) if api.starts_with("https://") => (api.to_string(), true, true),
            (_, _, Some(browser)) if browser.starts_with("https://") => {
                (browser.to_string(), false, false)
            }
            (_, Some(api), _) if api.starts_with("https://") => (api.to_string(), true, false),
            _ => {
                return Err("No HTTPS Windows release asset URL available for download.".to_string())
            }
        };

        let clean_ver = sanitize_version_for_filename(&payload.version);
        if clean_ver.is_empty() {
            return Err("Invalid target version string.".to_string());
        }
        let asset_name = payload
            .asset_name
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| EXPECTED_WINDOWS_ASSET.to_string());
        let expected_total = payload.asset_size.unwrap_or(0);

        let initial = UpdateInstallState {
            stage: "downloading".to_string(),
            target_version: Some(clean_ver.clone()),
            downloaded_bytes: 0,
            total_bytes: expected_total,
            progress_pct: 0.0,
            speed_bps: 0,
            verified: false,
            sha256: None,
            can_self_replace: can_self_replace_current_exe(),
            message: format!("Downloading TerminusM v{clean_ver}…"),
            error: None,
        };
        self.set_install_state(initial.clone());

        let state_arc = Arc::clone(&self.state);
        let staged_arc = Arc::clone(&self.staged);
        let checksum_api_url = payload.checksum_api_url.clone();
        let checksum_url = payload.checksum_url.clone();
        let release_notes = payload.release_notes.clone();

        tokio::spawn(async move {
            let updates_dir = data_dir.join("updates");
            if let Err(e) = tokio::fs::create_dir_all(&updates_dir).await {
                set_error(&state_arc, &clean_ver, format!("Cannot create updates folder: {e}"));
                return;
            }
            let part_path = updates_dir.join(format!("terminus-m-v{clean_ver}.exe.part"));
            let final_path = updates_dir.join(format!("terminus-m-v{clean_ver}.exe"));
            let _ = tokio::fs::remove_file(&part_path).await;

            let mut req = http
                .get(&target_url)
                .header(
                    header::USER_AGENT,
                    format!("TerminusM/{}", env!("CARGO_PKG_VERSION")),
                )
                .timeout(Duration::from_secs(300));
            if use_octet_accept {
                req = req.header(header::ACCEPT, "application/octet-stream");
            }
            if used_auth {
                if let Some(ref tk) = token {
                    req = req.header(header::AUTHORIZATION, format!("Bearer {tk}"));
                }
            }

            let mut resp = match req.send().await {
                Ok(r) if r.status().is_success() => r,
                Ok(r) => {
                    set_error(
                        &state_arc,
                        &clean_ver,
                        format!("Download failed with HTTP {}.", r.status().as_u16()),
                    );
                    return;
                }
                Err(e) => {
                    set_error(&state_arc, &clean_ver, format!("Download error: {e}"));
                    return;
                }
            };

            let total_bytes = resp.content_length().unwrap_or(expected_total);
            let mut file = match tokio::fs::File::create(&part_path).await {
                Ok(f) => f,
                Err(e) => {
                    set_error(&state_arc, &clean_ver, format!("Failed to write update file: {e}"));
                    return;
                }
            };

            let mut hasher = Sha256::new();
            let mut downloaded: u64 = 0;
            let started = Instant::now();
            let mut last_ui_tick = Instant::now();

            loop {
                match resp.chunk().await {
                    Ok(Some(chunk)) => {
                        if let Err(e) = file.write_all(&chunk).await {
                            let _ = tokio::fs::remove_file(&part_path).await;
                            set_error(&state_arc, &clean_ver, format!("Disk write failed: {e}"));
                            return;
                        }
                        hasher.update(&chunk);
                        downloaded += chunk.len() as u64;
                        if last_ui_tick.elapsed() >= Duration::from_millis(80) {
                            last_ui_tick = Instant::now();
                            let elapsed_s = started.elapsed().as_secs_f64().max(0.05);
                            let speed_bps = (downloaded as f64 / elapsed_s) as u64;
                            let pct = if total_bytes > 0 {
                                ((downloaded as f64 / total_bytes as f64) * 100.0).clamp(0.0, 99.9)
                                    as f32
                            } else {
                                0.0
                            };
                            if let Ok(mut g) = state_arc.write() {
                                g.downloaded_bytes = downloaded;
                                g.total_bytes = total_bytes;
                                g.progress_pct = pct;
                                g.speed_bps = speed_bps;
                                g.message = format!("Downloading TerminusM v{clean_ver}…");
                            }
                        }
                    }
                    Ok(None) => break,
                    Err(e) => {
                        let _ = tokio::fs::remove_file(&part_path).await;
                        set_error(&state_arc, &clean_ver, format!("Stream interrupted: {e}"));
                        return;
                    }
                }
            }
            if let Err(e) = file.flush().await {
                let _ = tokio::fs::remove_file(&part_path).await;
                set_error(&state_arc, &clean_ver, format!("Failed to flush update file: {e}"));
                return;
            }
            drop(file);

            let computed_sha = hex::encode(hasher.finalize());
            if let Ok(mut g) = state_arc.write() {
                g.stage = "verifying".to_string();
                g.downloaded_bytes = downloaded;
                g.total_bytes = total_bytes.max(downloaded);
                g.progress_pct = 100.0;
                g.sha256 = Some(computed_sha.clone());
                g.message = "Verifying SHA-256 checksum…".to_string();
            }

            let sum_target = match (
                token.is_some(),
                checksum_api_url.as_deref(),
                checksum_url.as_deref(),
            ) {
                (true, Some(api), _) if api.starts_with("https://") => Some((api, true, true)),
                (_, _, Some(browser)) if browser.starts_with("https://") => {
                    Some((browser, false, false))
                }
                (_, Some(api), _) if api.starts_with("https://") => Some((api, true, false)),
                _ => None,
            };

            let mut verified = false;
            if let Some((sum_url, sum_octet, sum_auth)) = sum_target {
                let mut sreq = http
                    .get(sum_url)
                    .header(
                        header::USER_AGENT,
                        format!("TerminusM/{}", env!("CARGO_PKG_VERSION")),
                    )
                    .timeout(Duration::from_secs(20));
                if sum_octet {
                    sreq = sreq.header(header::ACCEPT, "application/octet-stream");
                }
                if sum_auth {
                    if let Some(ref tk) = token {
                        sreq = sreq.header(header::AUTHORIZATION, format!("Bearer {tk}"));
                    }
                }
                match sreq.send().await {
                    Ok(sr) if sr.status().is_success() => {
                        let text = sr.text().await.unwrap_or_default();
                        match parse_sha256_for_asset(&text, &asset_name) {
                            Some(expected_hash) if expected_hash == computed_sha => {
                                verified = true;
                            }
                            Some(_) => {
                                let _ = tokio::fs::remove_file(&part_path).await;
                                set_error(
                                    &state_arc,
                                    &clean_ver,
                                    "SHA-256 checksum mismatch! Download was discarded for safety."
                                        .to_string(),
                                );
                                return;
                            }
                            None => {
                                let _ = tokio::fs::remove_file(&part_path).await;
                                set_error(
                                    &state_arc,
                                    &clean_ver,
                                    format!("SHA256SUMS.txt does not list '{asset_name}'."),
                                );
                                return;
                            }
                        }
                    }
                    _ => {
                        let _ = tokio::fs::remove_file(&part_path).await;
                        set_error(
                            &state_arc,
                            &clean_ver,
                            "Could not download SHA256SUMS.txt to verify the update.".to_string(),
                        );
                        return;
                    }
                }
            }

            let _ = tokio::fs::remove_file(&final_path).await;
            if let Err(e) = tokio::fs::rename(&part_path, &final_path).await {
                let _ = tokio::fs::remove_file(&part_path).await;
                set_error(&state_arc, &clean_ver, format!("Failed to finalize update: {e}"));
                return;
            }

            if let Ok(mut sg) = staged_arc.write() {
                *sg = Some(StagedUpdate {
                    version: clean_ver.clone(),
                    path: final_path,
                    release_notes,
                });
            }
            if let Ok(mut g) = state_arc.write() {
                g.stage = "ready".to_string();
                g.target_version = Some(clean_ver.clone());
                g.downloaded_bytes = downloaded;
                g.total_bytes = total_bytes.max(downloaded);
                g.progress_pct = 100.0;
                g.speed_bps = 0;
                g.verified = verified;
                g.sha256 = Some(computed_sha);
                g.can_self_replace = can_self_replace_current_exe();
                g.error = None;
                g.message = if verified {
                    format!("v{clean_ver} verified (SHA-256). Ready to restart and apply.")
                } else {
                    format!("v{clean_ver} downloaded (no SHA256SUMS.txt attached). Ready to restart.")
                };
            }
        });

        Ok(initial)
    }

    pub fn apply_staged_update(&self, db: &Database) -> Result<String, String> {
        let staged = self
            .staged
            .write()
            .map_err(|_| "Updater lock poisoned.".to_string())?
            .take()
            .ok_or_else(|| "No downloaded update is ready to apply.".to_string())?;

        if !staged.path.exists() {
            return Err("Downloaded update file no longer exists on disk.".to_string());
        }

        let current_exe = std::env::current_exe()
            .map_err(|e| format!("Cannot locate current executable: {e}"))?;

        if let Err(e) = swap_binary_atomically(&current_exe, &staged.path) {
            if let Ok(mut sg) = self.staged.write() {
                *sg = Some(staged);
            }
            return Err(e);
        }

        let _ = db.set_pref("whats_new_version", Some(&staged.version));
        let _ = db.set_pref("whats_new_notes", staged.release_notes.as_deref());
        let _ = std::fs::remove_file(&staged.path);

        spawn_restarted_app(&current_exe)?;

        let version = staged.version.clone();
        if let Ok(mut g) = self.state.write() {
            g.stage = "applying".to_string();
            g.message = format!("Restarting into TerminusM v{version}…");
        }
        Ok(version)
    }
}

fn spawn_restarted_app(current_exe: &Path) -> Result<(), String> {
    let pid = std::process::id().to_string();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

        let mut cmd = std::process::Command::new(current_exe);
        cmd.arg("--wait-pid")
            .arg(&pid)
            .creation_flags(CREATE_BREAKAWAY_FROM_JOB | DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
        if cmd.spawn().is_ok() {
            return Ok(());
        }

        // Fallback if parent host job restricts breakaway
        let mut fallback = std::process::Command::new(current_exe);
        fallback
            .arg("--wait-pid")
            .arg(&pid)
            .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
        fallback
            .spawn()
            .map_err(|e| format!("Update applied, but failed to restart app: {e}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let mut cmd = std::process::Command::new(current_exe);
        cmd.arg("--wait-pid").arg(&pid);
        cmd.spawn()
            .map_err(|e| format!("Update applied, but failed to restart app: {e}"))?;
        Ok(())
    }
}

fn error_result(
    current: String,
    checked_at: String,
    private_auth_active: bool,
    message: String,
) -> UpdateCheckResult {
    UpdateCheckResult {
        status: "error".to_string(),
        current_version: current,
        latest_version: None,
        release_url: None,
        release_notes: None,
        published_at: None,
        message,
        checked_at,
        prerelease: false,
        sections: Vec::new(),
        asset_name: None,
        asset_url: None,
        asset_api_url: None,
        asset_size: None,
        checksum_url: None,
        checksum_api_url: None,
        can_self_replace: can_self_replace_current_exe(),
        private_auth_active,
        from_cache: false,
    }
}

fn set_error(state_arc: &Arc<RwLock<UpdateInstallState>>, version: &str, err: String) {
    if let Ok(mut g) = state_arc.write() {
        g.stage = "error".to_string();
        g.target_version = Some(version.to_string());
        g.speed_bps = 0;
        g.message = err.clone();
        g.error = Some(err);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        is_github_repo_slug, is_newer_version, parse_changelog_sections, parse_semver,
        parse_sha256_for_asset, swap_binary_atomically,
    };

    #[test]
    fn compares_semver_with_prerelease_channels() {
        assert_eq!(parse_semver("v1.0.0"), Some((1, 0, 0)));
        assert_eq!(parse_semver("1.2"), Some((1, 2, 0)));
        assert_eq!(parse_semver("V2.3.4-beta.1"), Some((2, 3, 4)));
        assert_eq!(parse_semver("not-a-version"), None);
        assert!(is_newer_version("1.0.0", "1.0.1"));
        assert!(is_newer_version("1.0.0", "v1.2.0"));
        assert!(is_newer_version("1.0.0", "1.0.1-beta.1"));
        assert!(is_newer_version("1.0.1-beta.1", "1.0.1-beta.2"));
        assert!(is_newer_version("1.0.1-beta.2", "1.0.1"));
        assert!(!is_newer_version("1.0.1", "1.0.1-beta.2"));
        assert!(!is_newer_version("1.0.0", "1.0.0"));
        assert!(!is_newer_version("1.0.0", "0.9.9"));
        assert!(is_github_repo_slug("DynamicHorizon/TerminusM"));
        assert!(!is_github_repo_slug("https://github.com/owner/repo"));
        assert!(!is_github_repo_slug("owner/repo/extra"));
    }

    #[test]
    fn parses_structured_changelog_sections() {
        let md = "\
### New Features
- Pure-Rust equal-power crossfade
- Native Windows SMTC integration

### Improvements
* High-resolution cover art proxy

### Bug Fixes
- Fixed zombie yt-dlp exit hang
";
        let secs = parse_changelog_sections(md);
        assert_eq!(secs.len(), 3);
        assert_eq!(secs[0].kind, "added");
        assert_eq!(secs[0].items.len(), 2);
        assert_eq!(secs[1].kind, "improved");
        assert_eq!(secs[2].kind, "fixed");
        assert_eq!(secs[2].items[0], "Fixed zombie yt-dlp exit hang");
    }

    #[test]
    fn bugfix_only_changelog_emits_only_fixed_section() {
        let only_fixes = "\
### Bug Fixes
- Stopped update download progress from re-animating the view
";
        let secs = parse_changelog_sections(only_fixes);
        assert_eq!(secs.len(), 1);
        assert_eq!(secs[0].kind, "fixed");
        assert_eq!(secs[0].items.len(), 1);

        let with_empty_headers = "\
### New Features

### Improvements

### Bug Fixes
- Fixed progress bar bounce during download
- Compacted Up to Date release notes
";
        let secs2 = parse_changelog_sections(with_empty_headers);
        assert_eq!(secs2.len(), 1);
        assert_eq!(secs2[0].kind, "fixed");
        assert_eq!(secs2[0].items.len(), 2);
    }

    #[test]
    fn parses_sha256sums_manifest() {
        let valid_hash = "a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90";
        let sums = format!(
            "# comment\n{valid_hash}  terminus-m-windows-x64.exe\n0000000000000000000000000000000000000000000000000000000000000000 *other.zip\n"
        );
        assert_eq!(
            parse_sha256_for_asset(&sums, "terminus-m-windows-x64.exe").as_deref(),
            Some(valid_hash)
        );
        assert_eq!(parse_sha256_for_asset(&sums, "missing.exe"), None);
    }

    #[test]
    fn cross_drive_safe_swap_helper_replaces_and_backs_up() {
        let dir = std::env::temp_dir().join(format!("terminusm_swap_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let cur = dir.join("terminus-m.exe");
        let staged = dir.join("staged_update.exe");
        std::fs::write(&cur, b"old-binary").unwrap();
        std::fs::write(&staged, b"new-binary-v1.0.1").unwrap();

        let backup = swap_binary_atomically(&cur, &staged).unwrap();
        assert_eq!(std::fs::read(&cur).unwrap(), b"new-binary-v1.0.1");
        assert_eq!(std::fs::read(&backup).unwrap(), b"old-binary");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extract_github_assets_prefers_portable_binary_over_setup_installer() {
        use super::extract_github_assets;
        let json = serde_json::json!({
            "assets": [
                {
                    "name": "TerminusM-Setup-x64.exe",
                    "browser_download_url": "https://example.com/TerminusM-Setup-x64.exe",
                    "url": "https://api.example.com/assets/1",
                    "size": 9000000
                },
                {
                    "name": "terminus-m-windows-x64.exe",
                    "browser_download_url": "https://example.com/terminus-m-windows-x64.exe",
                    "url": "https://api.example.com/assets/2",
                    "size": 11000000
                },
                {
                    "name": "SHA256SUMS.txt",
                    "browser_download_url": "https://example.com/SHA256SUMS.txt",
                    "url": "https://api.example.com/assets/3",
                    "size": 180
                }
            ]
        });
        let extracted = extract_github_assets(&json);
        assert_eq!(extracted.asset_name.as_deref(), Some("terminus-m-windows-x64.exe"));
        assert_eq!(
            extracted.asset_url.as_deref(),
            Some("https://example.com/terminus-m-windows-x64.exe")
        );
        assert_eq!(
            extracted.checksum_url.as_deref(),
            Some("https://example.com/SHA256SUMS.txt")
        );

        let setup_only = serde_json::json!({
            "assets": [
                {
                    "name": "TerminusM-Setup-x64.exe",
                    "browser_download_url": "https://example.com/TerminusM-Setup-x64.exe",
                    "url": "https://api.example.com/assets/1",
                    "size": 9000000
                }
            ]
        });
        let extracted_setup_only = extract_github_assets(&setup_only);
        assert_eq!(extracted_setup_only.asset_name, None);
    }

    #[test]
    fn beta_channel_picks_highest_semver_non_draft_release() {
        use super::pick_latest_beta_release;
        let list = vec![
            serde_json::json!({ "tag_name": "v1.0.3", "prerelease": false, "draft": false }),
            serde_json::json!({ "tag_name": "v1.1.0-beta.1", "prerelease": true, "draft": false }),
            serde_json::json!({ "tag_name": "v1.2.0", "prerelease": false, "draft": true }),
        ];
        let picked = pick_latest_beta_release(&list).expect("should pick beta");
        assert_eq!(picked["tag_name"].as_str(), Some("v1.1.0-beta.1"));

        let stable_beats_beta = vec![
            serde_json::json!({ "tag_name": "v1.1.0-beta.1", "prerelease": true, "draft": false }),
            serde_json::json!({ "tag_name": "v1.1.0", "prerelease": false, "draft": false }),
        ];
        let picked2 = pick_latest_beta_release(&stable_beats_beta).expect("should pick stable");
        assert_eq!(picked2["tag_name"].as_str(), Some("v1.1.0"));
    }
}
