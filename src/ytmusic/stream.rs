use crate::models::AudioMeta;
use crate::ytmusic::auth::to_netscape_cookies_txt;
use reqwest::Client;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::process::Command;
use tokio::sync::{Mutex, Semaphore};

pub(crate) fn ytdlp_timeout_duration(is_offline: bool) -> Duration {
    Duration::from_secs(if is_offline { 180 } else { 45 })
}

const BEST_AUDIO_FORMAT_EXPR: &str =
    "bestaudio[acodec^=opus][abr>=200]/bestaudio[acodec^=mp4a][abr>=200]/bestaudio[acodec^=opus]/bestaudio/best";

pub const FAST_START_BYTES: usize = 524_288; // 512 KiB (~30s of 135k Opus)

#[derive(Clone, Debug)]
pub struct CachedAudio {
    pub path: PathBuf,
    pub mime_type: String,
    pub is_offline: bool,
}

#[derive(Clone, Debug)]
pub struct FastStartEntry {
    pub bytes: Vec<u8>,
    pub total_len: u64,
    pub mime_type: String,
    pub itag: u32,
    pub meta: AudioMeta,
    pub created_at: Instant,
}

pub enum AudioSource {
    LocalFile(CachedAudio),
    FastStart(Arc<FastStartEntry>),
}

pub struct StreamResolver {
    fast_start_cache: std::sync::Mutex<HashMap<String, Arc<FastStartEntry>>>,
    fast_start_locks: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    plays_cache: std::sync::Mutex<HashMap<String, String>>,
    loudness_cache: std::sync::Mutex<HashMap<String, f64>>,
    in_flight: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    prefetch_sem: Arc<Semaphore>,
    cache_dir: PathBuf,
    offline_dir: PathBuf,
    bin_dir: PathBuf,
    http: Client,
}

impl StreamResolver {
    pub fn new(http: Client, data_dir: &Path) -> Self {
        let cache_dir = data_dir.join("audio_cache");
        let offline_dir = data_dir.join("offline");
        let bin_dir = data_dir.join("bin");
        let _ = std::fs::create_dir_all(&cache_dir);
        let _ = std::fs::create_dir_all(&offline_dir);
        Self {
            fast_start_cache: std::sync::Mutex::new(HashMap::new()),
            fast_start_locks: Mutex::new(HashMap::new()),
            plays_cache: std::sync::Mutex::new(HashMap::new()),
            loudness_cache: std::sync::Mutex::new(HashMap::new()),
            in_flight: Mutex::new(HashMap::new()),
            prefetch_sem: Arc::new(Semaphore::new(3)),
            cache_dir,
            offline_dir,
            bin_dir,
            http,
        }
    }

    pub fn get_cached_loudness_db(&self, video_id: &str) -> Option<f64> {
        self.loudness_cache
            .lock()
            .ok()
            .and_then(|g| g.get(video_id).copied())
    }

    fn cache_loudness_db(&self, video_id: &str, loudness_db: f64) {
        if let Ok(mut guard) = self.loudness_cache.lock() {
            if guard.len() >= 512 {
                guard.clear();
            }
            guard.insert(video_id.to_string(), loudness_db);
        }
    }

    fn ytdlp_executable(&self) -> PathBuf {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let beside = dir.join("yt-dlp.exe");
                if beside.exists() {
                    return beside;
                }
            }
        }
        let local_bin = self.bin_dir.join("yt-dlp.exe");
        if local_bin.exists() {
            return local_bin;
        }
        PathBuf::from("yt-dlp")
    }

    fn find_file_in_dir(dir: &Path, video_id: &str, is_offline: bool) -> Option<CachedAudio> {
        for (ext, mime) in [
            ("flac", "audio/flac"),
            ("wav", "audio/wav"),
            ("webm", "audio/webm"),
            ("opus", "audio/ogg"),
            ("m4a", "audio/mp4"),
            ("mp4", "audio/mp4"),
            ("mp3", "audio/mpeg"),
        ] {
            let p = dir.join(format!("{video_id}.{ext}"));
            if let Ok(meta) = std::fs::metadata(&p) {
                if meta.len() > 1024 {
                    return Some(CachedAudio {
                        path: p,
                        mime_type: mime.to_string(),
                        is_offline,
                    });
                }
            }
        }
        None
    }

    pub fn find_cached_file(&self, video_id: &str) -> Option<CachedAudio> {
        Self::find_file_in_dir(&self.offline_dir, video_id, true)
            .or_else(|| Self::find_file_in_dir(&self.cache_dir, video_id, false))
    }

    pub fn get_audio_meta(&self, video_id: &str) -> Option<AudioMeta> {
        let cached_plays = self
            .plays_cache
            .lock()
            .ok()
            .and_then(|g| g.get(video_id).cloned());
        let cached_loudness = self.get_cached_loudness_db(video_id);

        let (dir, cached) = if let Some(c) = Self::find_file_in_dir(&self.offline_dir, video_id, true) {
            (&self.offline_dir, c)
        } else if let Some(c) = Self::find_file_in_dir(&self.cache_dir, video_id, false) {
            (&self.cache_dir, c)
        } else {
            return self
                .fast_start_cache
                .lock()
                .ok()
                .and_then(|g| g.get(video_id).cloned())
                .map(|entry| {
                    let mut meta = entry.meta.clone();
                    if meta.global_plays.is_none() {
                        meta.global_plays = cached_plays;
                    }
                    if meta.loudness_db.is_none() {
                        meta.loudness_db = cached_loudness;
                    }
                    meta
                });
        };

        let meta_path = dir.join(format!("{video_id}.meta.json"));
        if let Ok(raw) = std::fs::read_to_string(&meta_path) {
            if let Ok(mut meta) = serde_json::from_str::<AudioMeta>(&raw) {
                meta.is_offline = cached.is_offline;
                if meta.global_plays.is_none() {
                    meta.global_plays = cached_plays;
                }
                if meta.loudness_db.is_none() {
                    meta.loudness_db = cached_loudness;
                }
                return Some(meta);
            }
        }

        let file_size = std::fs::metadata(&cached.path).map(|m| m.len()).unwrap_or(0);
        let ext = cached
            .path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("webm")
            .to_string();
        let codec = match ext.as_str() {
            "flac" => "flac",
            "wav" => "pcm",
            "webm" | "opus" => "opus",
            "m4a" | "mp4" => "aac",
            _ => "audio",
        }
        .to_string();

        Some(AudioMeta {
            format_id: "cached".to_string(),
            codec,
            bitrate_kbps: match ext.as_str() {
                "wav" => 1411,
                "flac" => 900,
                _ => 135,
            },
            sample_rate: 48000,
            channels: 2,
            container: ext,
            file_size,
            is_offline: cached.is_offline,
            global_plays: cached_plays,
            loudness_db: cached_loudness,
        })
    }

    pub async fn prefetch_audio(self: &Arc<Self>, video_id: &str, cookie_header: Option<&str>) {
        if self.find_cached_file(video_id).is_some() {
            return;
        }
        let fast_opt = self.fetch_fast_start_ios(video_id).await;
        let preferred_itag = fast_opt.as_ref().map(|f| f.itag);

        let Ok(_permit) = self.prefetch_sem.clone().try_acquire_owned() else {
            return;
        };
        let lock = self.track_lock(video_id).await;
        let _guard = lock.lock().await;
        if self.find_cached_file(video_id).is_some() {
            return;
        }
        if self
            .download_with_cookie_fallback(
                video_id,
                cookie_header,
                &self.cache_dir,
                false,
                "best",
                true,
                preferred_itag,
            )
            .await
            .is_ok()
        {
            self.prune_cache_if_needed().await;
        }
    }

    pub async fn fetch_global_plays(&self, video_id: &str) -> Option<String> {
        if let Ok(guard) = self.plays_cache.lock() {
            if let Some(cached) = guard.get(video_id) {
                return Some(cached.clone());
            }
        }

        let ua = "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)";
        let body = json!({
            "context": {
                "client": {
                    "clientName": "IOS",
                    "clientVersion": "20.10.4",
                    "hl": "en",
                    "gl": "US"
                }
            },
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true
        });

        let resp = self
            .http
            .post("https://music.youtube.com/youtubei/v1/player?prettyPrint=false")
            .header("User-Agent", ua)
            .header("Content-Type", "application/json")
            .json(&body)
            .send()
            .await
            .ok()?;

        if !resp.status().is_success() {
            return None;
        }
        let json: Value = resp.json().await.ok()?;
        if let Some(loudness_db) = extract_loudness_db(&json) {
            self.cache_loudness_db(video_id, loudness_db);
        }
        let raw_views = json
            .pointer("/videoDetails/viewCount")
            .and_then(|x| x.as_str().and_then(|s| s.parse::<u64>().ok()).or_else(|| x.as_u64()))?;
        let formatted = format_global_plays(raw_views);
        if let Ok(mut guard) = self.plays_cache.lock() {
            if guard.len() >= 512 {
                guard.clear();
            }
            guard.insert(video_id.to_string(), formatted.clone());
        }
        Some(formatted)
    }

    async fn keyed_lock(
        map: &Mutex<HashMap<String, Arc<Mutex<()>>>>,
        video_id: &str,
    ) -> Arc<Mutex<()>> {
        let mut guard = map.lock().await;
        if guard.len() >= 64 {
            guard.retain(|_, lock| Arc::strong_count(lock) > 1);
        }
        guard
            .entry(video_id.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    }

    async fn track_lock(&self, video_id: &str) -> Arc<Mutex<()>> {
        Self::keyed_lock(&self.in_flight, video_id).await
    }

    fn get_cached_fast_start(&self, video_id: &str) -> Option<Arc<FastStartEntry>> {
        let ttl = Duration::from_secs(30 * 60);
        let mut guard = self.fast_start_cache.lock().ok()?;
        guard.retain(|_, entry| entry.created_at.elapsed() < ttl);
        guard.get(video_id).cloned()
    }

    async fn fetch_fast_start_ios(&self, video_id: &str) -> Option<Arc<FastStartEntry>> {
        if let Some(cached) = self.get_cached_fast_start(video_id) {
            return Some(cached);
        }

        let lock = Self::keyed_lock(&self.fast_start_locks, video_id).await;
        let _guard = lock.lock().await;
        if let Some(cached) = self.get_cached_fast_start(video_id) {
            return Some(cached);
        }

        let ua = "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)";
        let body = json!({
            "context": {
                "client": {
                    "clientName": "IOS",
                    "clientVersion": "20.10.4",
                    "deviceMake": "Apple",
                    "deviceModel": "iPhone16,2",
                    "osName": "iPhone",
                    "osVersion": "18.3.2.22D82",
                    "hl": "en",
                    "gl": "US"
                }
            },
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true
        });

        let resp = self
            .http
            .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
            .header("User-Agent", ua)
            .header("Content-Type", "application/json")
            .timeout(Duration::from_secs(5))
            .json(&body)
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let json: Value = resp.json().await.ok()?;
        let loudness_db = extract_loudness_db(&json);
        if let Some(l_db) = loudness_db {
            self.cache_loudness_db(video_id, l_db);
        }

        let global_plays = json
            .pointer("/videoDetails/viewCount")
            .and_then(|x| x.as_str().and_then(|s| s.parse::<u64>().ok()).or_else(|| x.as_u64()))
            .map(format_global_plays);
        if let Some(ref gp) = global_plays {
            if let Ok(mut guard) = self.plays_cache.lock() {
                if guard.len() >= 512 {
                    guard.clear();
                }
                guard.insert(video_id.to_string(), gp.clone());
            }
        }

        let formats = json
            .pointer("/streamingData/adaptiveFormats")
            .and_then(|x| x.as_array())?;

        struct SelectedFormat {
            score: u64,
            itag: u32,
            url: String,
            mime_type: String,
            total_len: u64,
            bitrate_kbps: u32,
            sample_rate: u32,
            channels: u8,
            codec: String,
            container: String,
        }

        let mut best: Option<SelectedFormat> = None;
        for fmt in formats {
            let mime = fmt.get("mimeType").and_then(|x| x.as_str()).unwrap_or("");
            if !mime.starts_with("audio/") {
                continue;
            }
            let Some(url) = fmt.get("url").and_then(|x| x.as_str()) else {
                continue;
            };
            let Some(itag) = fmt.get("itag").and_then(|x| x.as_u64()).map(|n| n as u32) else {
                continue;
            };
            let total_len = fmt
                .get("contentLength")
                .and_then(|x| x.as_str().and_then(|s| s.parse::<u64>().ok()).or_else(|| x.as_u64()))
                .unwrap_or(0);
            if total_len <= 1024 {
                continue;
            }

            let bitrate = fmt.get("bitrate").and_then(|x| x.as_u64()).unwrap_or(0);
            let avg_bitrate = fmt.get("averageBitrate").and_then(|x| x.as_u64()).unwrap_or(bitrate);
            let is_opus = mime.contains("opus");
            let is_aac = mime.contains("mp4a");
            let tier: u64 = if is_opus && avg_bitrate >= 200_000 {
                4
            } else if is_aac && avg_bitrate >= 200_000 {
                3
            } else if is_opus {
                2
            } else {
                1
            };
            let score = tier * 10_000_000 + bitrate;
            if best.as_ref().map(|b| score > b.score).unwrap_or(true) {
                let clean_mime = mime.split(';').next().unwrap_or("audio/webm").to_string();
                let (codec, container) = if is_opus {
                    ("opus".to_string(), "webm".to_string())
                } else if is_aac || clean_mime.contains("mp4") {
                    ("aac".to_string(), "m4a".to_string())
                } else {
                    ("audio".to_string(), "webm".to_string())
                };
                let sample_rate = fmt
                    .get("audioSampleRate")
                    .and_then(|x| x.as_str().and_then(|s| s.parse::<u32>().ok()).or_else(|| x.as_u64().map(|n| n as u32)))
                    .unwrap_or(48000);
                let channels = fmt
                    .get("audioChannels")
                    .and_then(|x| x.as_u64())
                    .map(|n| n as u8)
                    .unwrap_or(2);
                best = Some(SelectedFormat {
                    score,
                    itag,
                    url: url.to_string(),
                    mime_type: clean_mime,
                    total_len,
                    bitrate_kbps: ((avg_bitrate as f64) / 1000.0).round().max(1.0) as u32,
                    sample_rate,
                    channels,
                    codec,
                    container,
                });
            }
        }

        let fmt = best?;
        let fetch_end = (FAST_START_BYTES as u64 - 1).min(fmt.total_len - 1);
        let chunk_resp = self
            .http
            .get(&fmt.url)
            .header("User-Agent", ua)
            .header("Range", format!("bytes=0-{fetch_end}"))
            .timeout(Duration::from_secs(6))
            .send()
            .await
            .ok()?;

        let status = chunk_resp.status();
        if status != reqwest::StatusCode::PARTIAL_CONTENT && !status.is_success() {
            return None;
        }
        let chunk_bytes = chunk_resp.bytes().await.ok()?;
        let got_len = chunk_bytes.len();
        if got_len <= 16_384 && (got_len as u64) < fmt.total_len {
            return None;
        }

        let entry = Arc::new(FastStartEntry {
            bytes: chunk_bytes.to_vec(),
            total_len: fmt.total_len,
            mime_type: fmt.mime_type,
            itag: fmt.itag,
            meta: AudioMeta {
                format_id: fmt.itag.to_string(),
                codec: fmt.codec,
                bitrate_kbps: fmt.bitrate_kbps,
                sample_rate: fmt.sample_rate,
                channels: fmt.channels,
                container: fmt.container,
                file_size: fmt.total_len,
                is_offline: false,
                global_plays,
                loudness_db,
            },
            created_at: Instant::now(),
        });

        if let Ok(mut guard) = self.fast_start_cache.lock() {
            if guard.len() >= 16 {
                if let Some(oldest_key) = guard
                    .iter()
                    .min_by_key(|(_, v)| v.created_at)
                    .map(|(k, _)| k.clone())
                {
                    guard.remove(&oldest_key);
                }
            }
            guard.insert(video_id.to_string(), Arc::clone(&entry));
        }

        Some(entry)
    }

    fn spawn_background_cache(
        self: &Arc<Self>,
        video_id: String,
        preferred_itag: Option<u32>,
        cookie_header: Option<String>,
    ) {
        let resolver = Arc::clone(self);
        tokio::spawn(async move {
            let lock = resolver.track_lock(&video_id).await;
            let _guard = lock.lock().await;
            if resolver.find_cached_file(&video_id).is_some() {
                return;
            }
            if resolver
                .download_with_cookie_fallback(
                    &video_id,
                    cookie_header.as_deref(),
                    &resolver.cache_dir,
                    false,
                    "best",
                    false,
                    preferred_itag,
                )
                .await
                .is_ok()
            {
                resolver.prune_cache_if_needed().await;
            }
        });
    }

    pub async fn resolve_audio_for_range(
        self: &Arc<Self>,
        video_id: &str,
        range_start: u64,
        cookie_header: Option<&str>,
    ) -> Result<AudioSource, String> {
        if let Some(cached) = self.find_cached_file(video_id) {
            if !cached.is_offline {
                touch_cache_mtime(&cached.path);
            }
            return Ok(AudioSource::LocalFile(cached));
        }

        if range_start < FAST_START_BYTES as u64 {
            if let Some(fast) = self.fetch_fast_start_ios(video_id).await {
                if (fast.bytes.len() as u64) < fast.total_len {
                    self.spawn_background_cache(
                        video_id.to_string(),
                        Some(fast.itag),
                        cookie_header.map(str::to_string),
                    );
                }
                if range_start < fast.bytes.len() as u64 {
                    return Ok(AudioSource::FastStart(fast));
                }
            }
        }

        let preferred_itag = self
            .get_cached_fast_start(video_id)
            .map(|entry| entry.itag);

        let lock = self.track_lock(video_id).await;
        let _guard = lock.lock().await;
        if let Some(cached) = self.find_cached_file(video_id) {
            if !cached.is_offline {
                touch_cache_mtime(&cached.path);
            }
            return Ok(AudioSource::LocalFile(cached));
        }

        let (cached, _) = self
            .download_with_cookie_fallback(
                video_id,
                cookie_header,
                &self.cache_dir,
                false,
                "best",
                false,
                preferred_itag,
            )
            .await?;
        self.prune_cache_if_needed().await;
        Ok(AudioSource::LocalFile(cached))
    }

    #[allow(clippy::too_many_arguments)]
    async fn download_with_cookie_fallback(
        &self,
        video_id: &str,
        cookie_header: Option<&str>,
        target_dir: &Path,
        is_offline: bool,
        format_mode: &str,
        is_prefetch: bool,
        preferred_itag: Option<u32>,
    ) -> Result<(CachedAudio, AudioMeta), String> {
        if !is_offline {
            match self
                .download_to_dir(
                    video_id,
                    None,
                    target_dir,
                    false,
                    format_mode,
                    is_prefetch,
                    preferred_itag,
                )
                .await
            {
                Ok(ok) => return Ok(ok),
                Err(first_err) => {
                    if let Some(cookie) = cookie_header {
                        return self
                            .download_to_dir(
                                video_id,
                                Some(cookie),
                                target_dir,
                                false,
                                format_mode,
                                is_prefetch,
                                preferred_itag,
                            )
                            .await;
                    }
                    return Err(first_err);
                }
            }
        }

        self.download_to_dir(
            video_id,
            cookie_header,
            target_dir,
            true,
            format_mode,
            is_prefetch,
            preferred_itag,
        )
        .await
    }

    pub async fn download_offline(
        &self,
        video_id: &str,
        cookie_header: Option<&str>,
        format_mode: &str,
    ) -> Result<(CachedAudio, AudioMeta), String> {
        let lock = self.track_lock(video_id).await;
        let _guard = lock.lock().await;

        let wants_flac = format_mode.eq_ignore_ascii_case("flac");
        let wants_wav = format_mode.eq_ignore_ascii_case("wav");
        if let Some(existing) = Self::find_file_in_dir(&self.offline_dir, video_id, true) {
            let ext = existing
                .path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("");
            let matches_requested = (!wants_flac && !wants_wav)
                || (wants_flac && ext == "flac")
                || (wants_wav && ext == "wav");
            if matches_requested {
                if let Some(meta) = self.get_audio_meta(video_id) {
                    return Ok((existing, meta));
                }
            }
            // Remove older copy if user requested FLAC or WAV conversion
            let _ = std::fs::remove_file(&existing.path);
        }

        self.download_to_dir(
            video_id,
            cookie_header,
            &self.offline_dir,
            true,
            format_mode,
            false,
            None,
        )
        .await
    }

    pub fn delete_offline_file(&self, video_id: &str) {
        if let Some(existing) = Self::find_file_in_dir(&self.offline_dir, video_id, true) {
            let _ = std::fs::remove_file(existing.path);
        }
        let meta_path = self.offline_dir.join(format!("{video_id}.meta.json"));
        let _ = std::fs::remove_file(meta_path);
    }

    pub fn clear_audio_cache(&self) -> (usize, u64) {
        if let Ok(mut guard) = self.fast_start_cache.lock() {
            guard.clear();
        }
        let mut files_removed = 0usize;
        let mut bytes_freed = 0u64;
        if let Ok(entries) = std::fs::read_dir(&self.cache_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                    if std::fs::remove_file(&path).is_ok() {
                        files_removed += 1;
                        bytes_freed += size;
                    }
                }
            }
        }
        (files_removed, bytes_freed)
    }

    pub fn clear_offline_files(&self) -> usize {
        let mut files_removed = 0usize;
        if let Ok(entries) = std::fs::read_dir(&self.offline_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() && std::fs::remove_file(&path).is_ok() {
                    files_removed += 1;
                }
            }
        }
        files_removed
    }

    #[allow(clippy::too_many_arguments)]
    async fn download_to_dir(
        &self,
        video_id: &str,
        cookie_header: Option<&str>,
        target_dir: &Path,
        is_offline: bool,
        format_mode: &str,
        is_prefetch: bool,
        preferred_itag: Option<u32>,
    ) -> Result<(CachedAudio, AudioMeta), String> {
        let ytdlp = self.ytdlp_executable();
        let out_template = target_dir.join(format!("{video_id}.%(ext)s"));
        let format_expr = match preferred_itag {
            Some(itag) if !is_offline => format!("{itag}/{BEST_AUDIO_FORMAT_EXPR}"),
            _ => BEST_AUDIO_FORMAT_EXPR.to_string(),
        };

        let mut cmd = Command::new(&ytdlp);
        cmd.arg("-f")
            .arg(&format_expr)
            .arg("--no-playlist")
            .arg("--no-warnings")
            .arg("--no-part")
            .arg("--no-mtime")
            .arg("--no-check-certificates")
            .arg("--socket-timeout")
            .arg("15")
            .arg("--retries")
            .arg("2")
            .arg("--concurrent-fragments")
            .arg("4")
            .arg("--no-simulate")
            .arg("--print")
            .arg("META:%(format_id)s|%(acodec)s|%(abr)s|%(asr)s|%(audio_channels)s|%(ext)s|%(view_count)s");

        if is_prefetch {
            cmd.arg("--max-filesize").arg("25M");
        }

        if is_offline {
            cmd.arg("--add-metadata");
            if format_mode.eq_ignore_ascii_case("flac") || format_mode.eq_ignore_ascii_case("wav") {
                let target_fmt = if format_mode.eq_ignore_ascii_case("wav") {
                    "wav"
                } else {
                    "flac"
                };
                cmd.arg("--extract-audio")
                    .arg("--audio-format")
                    .arg(target_fmt)
                    .arg("--audio-quality")
                    .arg("0");
            }
        }

        cmd.arg("-o").arg(&out_template);

        #[cfg(windows)]
        {
            cmd.creation_flags(0x08000000);
        }

        let mut temp_cookie_path = None;
        if let Some(cookie) = cookie_header {
            let path = std::env::temp_dir().join(format!(
                "terminusm_ck_{}_{}.txt",
                std::process::id(),
                video_id
            ));
            let netscape = to_netscape_cookies_txt(cookie);
            if tokio::fs::write(&path, netscape).await.is_ok() {
                cmd.arg("--cookies").arg(&path);
                temp_cookie_path = Some(path);
            }
        }

        let watch_url = format!("https://music.youtube.com/watch?v={video_id}");
        cmd.arg(watch_url)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true);

        let child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                if let Some(path) = temp_cookie_path {
                    let _ = tokio::fs::remove_file(path).await;
                }
                return Err(format!("Failed to invoke yt-dlp: {e}"));
            }
        };
        let child_pid = child.id();

        let output = match tokio::time::timeout(
            ytdlp_timeout_duration(is_offline),
            child.wait_with_output(),
        )
        .await
        {
            Ok(res) => res,
            Err(_elapsed) => {
                if let Some(pid) = child_pid {
                    crate::win_identity::kill_process_tree(pid);
                }
                if let Some(path) = temp_cookie_path {
                    let _ = tokio::fs::remove_file(path).await;
                }
                return Err(format!("yt-dlp timed out for {video_id}"));
            }
        };
        if let Some(path) = temp_cookie_path {
            let _ = tokio::fs::remove_file(path).await;
        }

        let output = output.map_err(|e| format!("Failed to invoke yt-dlp: {e}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("yt-dlp failed for {video_id}: {}", stderr.trim()));
        }

        let cached = Self::find_file_in_dir(target_dir, video_id, is_offline)
            .ok_or_else(|| format!("Downloaded file not found for {video_id}"))?;
        let file_size = std::fs::metadata(&cached.path).map(|m| m.len()).unwrap_or(0);
        let actual_ext = cached
            .path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("webm")
            .to_string();

        let stdout = String::from_utf8_lossy(&output.stdout);
        let meta_line = stdout.lines().find(|l| l.starts_with("META:"));
        let mut meta = parse_meta_line(meta_line, &actual_ext, file_size, is_offline);
        if meta.loudness_db.is_none() {
            meta.loudness_db = self.get_cached_loudness_db(video_id);
        }

        if is_offline && format_mode.eq_ignore_ascii_case("flac") && actual_ext == "flac" {
            meta.codec = "flac".to_string();
            meta.container = "flac".to_string();
            if meta.bitrate_kbps < 500 {
                // Estimate effective archival bitrate from file size when duration unknown, or keep lossless marker
                meta.bitrate_kbps = 900;
            }
        } else if is_offline && format_mode.eq_ignore_ascii_case("wav") && actual_ext == "wav" {
            meta.codec = "pcm".to_string();
            meta.container = "wav".to_string();
            if meta.bitrate_kbps < 1000 {
                meta.bitrate_kbps = 1411;
            }
        }

        let meta_path = target_dir.join(format!("{video_id}.meta.json"));
        if let Some(ref gp) = meta.global_plays {
            if let Ok(mut guard) = self.plays_cache.lock() {
                if guard.len() >= 512 {
                    guard.clear();
                }
                guard.insert(video_id.to_string(), gp.clone());
            }
        }
        if let Ok(json_str) = serde_json::to_string(&meta) {
            let _ = tokio::fs::write(&meta_path, json_str).await;
        }

        Ok((cached, meta))
    }

    pub async fn prune_cache_if_needed(&self) {
        let dir = self.cache_dir.clone();
        let _ = tokio::task::spawn_blocking(move || {
            const MAX_CACHE_BYTES: u64 = 200 * 1024 * 1024;
            const TARGET_CACHE_BYTES: u64 = 120 * 1024 * 1024;
            const MAX_CACHED_TRACKS: usize = 40;
            prune_cache_dir(&dir, MAX_CACHE_BYTES, TARGET_CACHE_BYTES, MAX_CACHED_TRACKS);
            cleanup_stale_temp_cookies();
        })
        .await;
    }
}

pub fn extract_loudness_db(json: &Value) -> Option<f64> {
    if let Some(rel) = json
        .pointer("/playerConfig/audioConfig/loudnessDb")
        .and_then(|v| {
            v.as_f64()
                .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
        })
        .filter(|v| v.is_finite() && (-30.0..=20.0).contains(v))
    {
        return Some(rel);
    }

    // YouTube iOS client returns `perceptualLoudnessDb` as absolute integrated LUFS (e.g. -10.31),
    // so convert relative to the -14.0 LUFS target: -10.31 LUFS -> +3.69 dB above target.
    json.pointer("/playerConfig/audioConfig/perceptualLoudnessDb")
        .and_then(|v| {
            v.as_f64()
                .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
        })
        .filter(|v| v.is_finite() && (-60.0..=0.0).contains(v))
        .map(|abs_lufs| abs_lufs + 14.0)
}

pub fn format_global_plays(count: u64) -> String {
    if count >= 1_000_000_000 {
        format!("{:.1}B plays", count as f64 / 1_000_000_000.0)
    } else if count >= 1_000_000 {
        format!("{:.1}M plays", count as f64 / 1_000_000.0)
    } else if count >= 1_000 {
        format!("{:.1}K plays", count as f64 / 1_000.0)
    } else {
        format!("{count} plays")
    }
}

fn parse_meta_line(
    line: Option<&str>,
    actual_ext: &str,
    file_size: u64,
    is_offline: bool,
) -> AudioMeta {
    if let Some(raw) = line.and_then(|s| s.strip_prefix("META:")) {
        let parts: Vec<&str> = raw.split('|').collect();
        if parts.len() >= 6 {
            let format_id = parts[0].trim().to_string();
            let raw_codec = parts[1].trim();
            let codec = if raw_codec.is_empty() || raw_codec == "NA" || raw_codec == "none" {
                if actual_ext == "webm" {
                    "opus".to_string()
                } else {
                    actual_ext.to_string()
                }
            } else if raw_codec.starts_with("mp4a") {
                "aac".to_string()
            } else {
                raw_codec.to_string()
            };
            let abr = parts[2]
                .trim()
                .parse::<f64>()
                .map(|v| v.round() as u32)
                .unwrap_or(135);
            let asr = parts[3].trim().parse::<u32>().unwrap_or(48000);
            let ch = parts[4].trim().parse::<u8>().unwrap_or(2);
            let global_plays = parts
                .get(6)
                .and_then(|s| s.trim().parse::<u64>().ok())
                .map(format_global_plays);
            return AudioMeta {
                format_id,
                codec,
                bitrate_kbps: abr,
                sample_rate: asr,
                channels: ch,
                container: actual_ext.to_string(),
                file_size,
                is_offline,
                global_plays,
                loudness_db: None,
            };
        }
    }

    AudioMeta {
        format_id: "251".to_string(),
        codec: if actual_ext == "webm" {
            "opus".to_string()
        } else {
            actual_ext.to_string()
        },
        bitrate_kbps: 135,
        sample_rate: 48000,
        channels: 2,
        container: actual_ext.to_string(),
        file_size,
        is_offline,
        global_plays: None,
        loudness_db: None,
    }
}

fn touch_cache_mtime(path: &Path) {
    if let Ok(file) = std::fs::File::options().write(true).open(path) {
        let _ = file.set_modified(std::time::SystemTime::now());
    }
}

fn cleanup_stale_temp_cookies() {
    let cutoff = std::time::SystemTime::now()
        .checked_sub(Duration::from_secs(3600))
        .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
    let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if !name_str.starts_with("terminusm_ck_") || !name_str.ends_with(".txt") {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            let modified = meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            if modified < cutoff {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

/// Evicts oldest cached tracks together with their paired `.meta.json` sidecar files
/// and cleans up any stray `.part`/`.ytdl` temp files or orphaned metadata.
fn prune_cache_dir(dir: &Path, max_bytes: u64, target_bytes: u64, max_tracks: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };

    struct CachedPair {
        audio_path: PathBuf,
        audio_len: u64,
        modified: std::time::SystemTime,
        meta_path: Option<PathBuf>,
        meta_len: u64,
    }

    let mut audio_files: HashMap<String, (PathBuf, u64, std::time::SystemTime)> = HashMap::new();
    let mut meta_files: HashMap<String, (PathBuf, u64)> = HashMap::new();

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let name = entry.file_name();
        let name_str = name.to_string_lossy();

        if name_str.ends_with(".part") || name_str.ends_with(".ytdl") {
            let _ = std::fs::remove_file(&path);
            continue;
        }

        if let Some(stem) = name_str.strip_suffix(".meta.json") {
            meta_files.insert(stem.to_string(), (path, meta.len()));
            continue;
        }

        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if matches!(ext, "flac" | "wav" | "webm" | "opus" | "m4a" | "mp4" | "mp3") {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                let modified = meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                audio_files.insert(stem.to_string(), (path, meta.len(), modified));
            }
        }
    }

    for (stem, (meta_path, _)) in meta_files.iter() {
        if !audio_files.contains_key(stem) {
            let _ = std::fs::remove_file(meta_path);
        }
    }

    let mut pairs: Vec<CachedPair> = Vec::with_capacity(audio_files.len());
    let mut total_bytes: u64 = 0;

    for (stem, (audio_path, audio_len, modified)) in audio_files {
        let meta_entry = meta_files.remove(&stem);
        let (meta_path, meta_len) = match meta_entry {
            Some((p, len)) => (Some(p), len),
            None => (None, 0),
        };
        total_bytes += audio_len + meta_len;
        pairs.push(CachedPair {
            audio_path,
            audio_len,
            modified,
            meta_path,
            meta_len,
        });
    }

    let mut remaining_tracks = pairs.len();
    if total_bytes <= max_bytes && remaining_tracks <= max_tracks {
        return;
    }

    pairs.sort_by_key(|p| p.modified);
    for pair in pairs {
        if total_bytes <= target_bytes && remaining_tracks <= max_tracks {
            break;
        }
        if std::fs::remove_file(&pair.audio_path).is_ok() {
            total_bytes = total_bytes.saturating_sub(pair.audio_len);
        }
        if let Some(meta_path) = pair.meta_path {
            if std::fs::remove_file(&meta_path).is_ok() {
                total_bytes = total_bytes.saturating_sub(pair.meta_len);
            }
        }
        remaining_tracks = remaining_tracks.saturating_sub(1);
    }
}

#[cfg(test)]
mod tests {
    use super::{extract_loudness_db, format_global_plays, prune_cache_dir};
    use serde_json::json;
    use std::fs::File;
    use std::io::Write;
    use std::time::{Duration, SystemTime};

    #[test]
    fn extracts_relative_and_perceptual_loudness_db() {
        let rel = json!({ "playerConfig": { "audioConfig": { "loudnessDb": 3.5 } } });
        assert!((extract_loudness_db(&rel).unwrap() - 3.5).abs() < 0.01);

        let loud_ios = json!({ "playerConfig": { "audioConfig": { "perceptualLoudnessDb": -10.31 } } });
        assert!((extract_loudness_db(&loud_ios).unwrap() - 3.69).abs() < 0.01);

        let quiet_ios = json!({ "playerConfig": { "audioConfig": { "perceptualLoudnessDb": -17.5 } } });
        assert!((extract_loudness_db(&quiet_ios).unwrap() - (-3.5)).abs() < 0.01);
    }

    #[test]
    fn formats_global_play_counts() {
        assert_eq!(format_global_plays(1_260_000_000), "1.3B plays");
        assert_eq!(format_global_plays(335_708_465), "335.7M plays");
        assert_eq!(format_global_plays(85_400), "85.4K plays");
        assert_eq!(format_global_plays(950), "950 plays");
    }

    #[test]
    fn clear_audio_cache_removes_files_and_reports_bytes() {
        let dir = std::env::temp_dir().join(format!("terminusm_clear_cache_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let resolver = super::StreamResolver::new(reqwest::Client::new(), &dir);
        std::fs::write(resolver.cache_dir.join("a.webm"), vec![1u8; 2048]).unwrap();
        std::fs::write(resolver.cache_dir.join("a.meta.json"), b"{}").unwrap();
        let (removed, bytes) = resolver.clear_audio_cache();
        assert_eq!(removed, 2);
        assert!(bytes >= 2050);
        assert!(!resolver.cache_dir.join("a.webm").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ytdlp_timeout_is_bounded_for_streaming_and_offline() {
        assert_eq!(super::ytdlp_timeout_duration(false), Duration::from_secs(45));
        assert_eq!(super::ytdlp_timeout_duration(true), Duration::from_secs(180));
    }

    #[test]
    fn prunes_oldest_tracks_with_paired_meta_and_orphans() {
        let dir = std::env::temp_dir().join(format!("terminusm_prune_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let base_time = SystemTime::now() - Duration::from_secs(600);
        for (idx, id) in ["old1", "old2", "new1"].iter().enumerate() {
            let audio_path = dir.join(format!("{id}.webm"));
            let meta_path = dir.join(format!("{id}.meta.json"));
            let mut f = File::create(&audio_path).unwrap();
            f.write_all(&[0u8; 2048]).unwrap();
            f.set_modified(base_time + Duration::from_secs((idx as u64) * 60))
                .unwrap();
            std::fs::write(&meta_path, b"{}").unwrap();
        }
        std::fs::write(dir.join("orphan.meta.json"), b"{}").unwrap();
        std::fs::write(dir.join("stale.webm.part"), b"partial").unwrap();

        prune_cache_dir(&dir, 4500, 2500, 2);

        assert!(!dir.join("old1.webm").exists());
        assert!(!dir.join("old1.meta.json").exists());
        assert!(!dir.join("old2.webm").exists());
        assert!(!dir.join("old2.meta.json").exists());
        assert!(dir.join("new1.webm").exists());
        assert!(dir.join("new1.meta.json").exists());
        assert!(!dir.join("orphan.meta.json").exists());
        assert!(!dir.join("stale.webm.part").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
