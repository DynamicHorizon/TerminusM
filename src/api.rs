use crate::audio;
use crate::db::{Database, StoredAuth};
use crate::models::{
    ActiveThemePayload, AlbumDetail, AppInfo, ArtistDetail, AuthMode, AutoDspProfile,
    AutoProfileRequest, BrowserOAuthStatus, CheckUpdatePayload, CookieAuthPayload, CustomTheme,
    DownloadRequest, DownloadUpdatePayload, EngineCrossfadeRequest, EngineDspConfig,
    EngineLoudnessRequest, EnginePlayRequest, EngineSeekRequest, EngineStateSnapshot,
    EngineVolumeRequest, EngineWasapiModeRequest, HomeShelf, LikePayload, OAuthConfigPayload,
    OAuthPayload, OutputDeviceInfo, PlaybackReportPayload, PlaybackSession,
    PlaybackSessionEnvelope, PlaylistDetail, SaveAlbumPayload, ScrobbleSettingPayload,
    SearchResults, ShelfItem, SyncReport, ThemesSnapshot, Track, UpdateCheckResult,
    UpdateConfigPayload, UpdateInstallState, WatchQueue, WhatsNewNotice,
};
use crate::ytmusic::auth::extract_cookie_header;
use crate::ytmusic::client::YtMusicClient;
use crate::ytmusic::oauth;
use crate::ytmusic::stream::{AudioSource, CachedAudio, FastStartEntry, StreamResolver};
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use chrono::Utc;
use rust_embed::RustEmbed;
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::sync::RwLock;
use tokio_util::io::ReaderStream;
use tower_http::cors::CorsLayer;
use url::Url;

#[derive(RustEmbed)]
#[folder = "ui/"]
struct UiAssets;

pub type HomeCache = Arc<RwLock<Option<(Instant, bool, Vec<HomeShelf>)>>>;

pub struct BrowserOAuthState {
    pub status: String,
    pub auth_url: Option<String>,
    pub error: Option<String>,
    pub auth_status: Option<crate::models::AuthStatus>,
    pub sync_report: Option<SyncReport>,
    pub cancel_tx: Option<tokio::sync::oneshot::Sender<()>>,
    pub generation: u64,
}

impl Default for BrowserOAuthState {
    fn default() -> Self {
        Self {
            status: "idle".to_string(),
            auth_url: None,
            error: None,
            auth_status: None,
            sync_report: None,
            cancel_tx: None,
            generation: 0,
        }
    }
}

#[derive(Debug)]
pub struct CookieRefreshRequest {
    pub force: bool,
    pub reply: tokio::sync::oneshot::Sender<Result<String, String>>,
}

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Database>,
    pub ytm: YtMusicClient,
    pub stream_resolver: Arc<StreamResolver>,
    pub audio_engine: Arc<audio::NativeAudioEngine>,
    pub updater: Arc<crate::updater::AppUpdater>,
    pub home_cache: HomeCache,
    pub playback_session: Arc<RwLock<Option<PlaybackSession>>>,
    pub browser_oauth: Arc<RwLock<BrowserOAuthState>>,
    pub cookie_refresh_tx: Option<tokio::sync::mpsc::UnboundedSender<CookieRefreshRequest>>,
    pub data_dir: PathBuf,
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/home", get(get_home))
        .route("/api/search", get(search))
        .route("/api/search/suggestions", get(search_suggestions))
        .route("/api/album/{browse_id}", get(get_album))
        .route("/api/artist/{browse_id}", get(get_artist))
        .route("/api/playlist/{browse_id}", get(get_playlist))
        .route("/api/watch/{video_id}", get(get_watch_queue))
        .route("/api/lyrics/{browse_id}", get(get_lyrics))
        .route("/api/stream/{video_id}", get(stream_audio))
        .route("/api/stream/{video_id}/meta", get(get_stream_meta))
        .route("/api/stream/{video_id}/prefetch", post(prefetch_stream))
        .route("/api/audio/output-device", get(get_audio_output_device))
        .route("/api/audio/auto-profile", post(compute_audio_auto_profile))
        .route("/api/engine/state", get(get_engine_state))
        .route("/api/engine/play", post(engine_play))
        .route("/api/engine/pause", post(engine_pause))
        .route("/api/engine/resume", post(engine_resume))
        .route("/api/engine/stop", post(engine_stop))
        .route("/api/engine/seek", post(engine_seek))
        .route("/api/engine/volume", post(engine_volume))
        .route("/api/engine/dsp", post(engine_dsp))
        .route("/api/engine/wasapi-mode", post(engine_wasapi_mode))
        .route("/api/engine/loudness", post(engine_loudness))
        .route("/api/engine/crossfade", post(engine_crossfade))
        .route("/api/engine/preload-next", post(engine_preload_next))
        .route("/api/image", get(proxy_image))
        .route("/api/library", get(get_library))
        .route("/api/library/like", post(toggle_like))
        .route("/api/library/save-album", post(toggle_save_album))
        .route("/api/offline", get(list_offline))
        .route("/api/offline/download", post(download_offline))
        .route("/api/offline/{video_id}", delete(delete_offline))
        .route("/api/history", post(record_history))
        .route("/api/history/report", post(report_history_playback))
        .route(
            "/api/playback/session",
            get(get_playback_session)
                .post(save_playback_session)
                .delete(clear_playback_session),
        )
        .route("/api/settings/scrobble", post(set_scrobble_setting))
        .route("/api/themes", get(list_themes).post(save_theme))
        .route("/api/themes/active", post(set_active_theme))
        .route("/api/themes/{id}", delete(delete_theme))
        .route("/api/app/info", get(get_app_info))
        .route("/api/app/update-config", post(save_update_config))
        .route("/api/app/check-update", post(check_for_updates))
        .route("/api/app/update-status", get(get_update_status))
        .route("/api/app/download-update", post(download_app_update))
        .route("/api/app/apply-update", post(apply_app_update))
        .route("/api/app/dismiss-whats-new", post(dismiss_whats_new))
        .route("/api/data/clear-cache", post(clear_audio_cache_handler))
        .route("/api/data/clear-all", post(clear_all_local_data_handler))
        .route("/api/auth/status", get(auth_status))
        .route("/api/auth/cookie", post(connect_cookie))
        .route("/api/auth/oauth", post(connect_oauth))
        .route("/api/auth/oauth/config", post(save_oauth_config))
        .route("/api/auth/oauth/browser-start", post(start_browser_oauth))
        .route("/api/auth/oauth/browser-status", get(get_browser_oauth_status))
        .route("/api/auth/oauth/browser-cancel", post(cancel_browser_oauth))
        .route("/api/auth/disconnect", post(disconnect_auth))
        .route("/api/sync", post(sync_library))
        .fallback(serve_static)
        .layer(CorsLayer::permissive())
        .with_state(state)
}

type ApiError = (StatusCode, Json<serde_json::Value>);

fn err_resp(status: StatusCode, msg: impl Into<String>) -> ApiError {
    (status, Json(json!({ "error": msg.into() })))
}

async fn health() -> impl IntoResponse {
    Json(json!({ "ok": true, "app": "TerminusM", "version": env!("CARGO_PKG_VERSION") }))
}

fn cookie_from_db(db: &Database) -> Option<String> {
    db.load_auth()
        .ok()
        .filter(|a| a.mode == AuthMode::Cookie)
        .and_then(|a| a.cookie_header)
}

fn annotate_tracks(db: &Database, tracks: &mut [Track]) {
    let liked_ids = db.liked_video_ids().unwrap_or_default();
    let offline_ids = db.offline_video_ids().unwrap_or_default();
    let counts = db.get_play_counts_map().unwrap_or_default();
    for t in tracks {
        t.liked = liked_ids.contains(&t.video_id);
        t.is_offline = offline_ids.contains(&t.video_id);
        t.play_count = counts.get(&t.video_id).copied().unwrap_or(0);
    }
}

fn annotate_shelves(db: &Database, shelves: &mut [HomeShelf]) {
    let liked_ids = db.liked_video_ids().unwrap_or_default();
    let saved_album_ids = db.saved_album_ids().unwrap_or_default();
    let offline_ids = db.offline_video_ids().unwrap_or_default();
    let counts: HashMap<String, u64> = db.get_play_counts_map().unwrap_or_default();
    for shelf in shelves {
        for item in &mut shelf.items {
            match item {
                ShelfItem::Track { track } => {
                    track.liked = liked_ids.contains(&track.video_id);
                    track.is_offline = offline_ids.contains(&track.video_id);
                    track.play_count = counts.get(&track.video_id).copied().unwrap_or(0);
                }
                ShelfItem::Album { album } => {
                    album.saved = saved_album_ids.contains(&album.browse_id);
                }
                _ => {}
            }
        }
    }
}

#[derive(Deserialize)]
struct HomeParams {
    #[serde(default)]
    refresh: Option<String>,
}

async fn get_home(
    State(state): State<AppState>,
    Query(params): Query<HomeParams>,
) -> Result<Json<Vec<HomeShelf>>, ApiError> {
    let cookie = cookie_from_db(&state.db);
    let is_auth = cookie.is_some();
    let force_refresh = matches!(params.refresh.as_deref(), Some("1") | Some("true"));
    let ttl = Duration::from_secs(if is_auth { 180 } else { 600 });

    let mut shelves = if !force_refresh {
        let cached = {
            let guard = state.home_cache.read().await;
            guard
                .as_ref()
                .filter(|(ts, cached_auth, _)| *cached_auth == is_auth && ts.elapsed() < ttl)
                .map(|(_, _, data)| data.clone())
        };
        if let Some(data) = cached {
            data
        } else {
            let fresh = state
                .ytm
                .get_home(cookie.as_deref())
                .await
                .map_err(|e| err_resp(StatusCode::BAD_GATEWAY, e))?;
            *state.home_cache.write().await = Some((Instant::now(), is_auth, fresh.clone()));
            fresh
        }
    } else {
        let fresh = state
            .ytm
            .get_home(cookie.as_deref())
            .await
            .map_err(|e| err_resp(StatusCode::BAD_GATEWAY, e))?;
        *state.home_cache.write().await = Some((Instant::now(), is_auth, fresh.clone()));
        fresh
    };

    annotate_shelves(&state.db, &mut shelves);
    Ok(Json(shelves))
}

#[derive(Deserialize)]
struct SearchParams {
    q: Option<String>,
    filter: Option<String>,
}

async fn search(
    State(state): State<AppState>,
    Query(params): Query<SearchParams>,
) -> Result<Json<SearchResults>, ApiError> {
    let q = params.q.unwrap_or_default().trim().to_string();
    if q.is_empty() {
        return Err(err_resp(StatusCode::BAD_REQUEST, "Query 'q' is required."));
    }
    let filter = params.filter.unwrap_or_else(|| "all".to_string());
    let cookie = cookie_from_db(&state.db);
    let mut res = state
        .ytm
        .search(&q, &filter, cookie.as_deref())
        .await
        .map_err(|e| err_resp(StatusCode::BAD_GATEWAY, e))?;

    let saved_ids = state.db.saved_album_ids().unwrap_or_default();
    annotate_tracks(&state.db, &mut res.songs);
    annotate_tracks(&state.db, &mut res.videos);
    for a in &mut res.albums {
        a.saved = saved_ids.contains(&a.browse_id);
    }
    if let Some(top) = &mut res.top_result {
        match top {
            ShelfItem::Track { track } => {
                let mut single = [track.clone()];
                annotate_tracks(&state.db, &mut single);
                *track = single[0].clone();
            }
            ShelfItem::Album { album } => album.saved = saved_ids.contains(&album.browse_id),
            _ => {}
        }
    }
    Ok(Json(res))
}

#[derive(Deserialize)]
struct SuggestParams {
    q: Option<String>,
}

async fn search_suggestions(
    State(state): State<AppState>,
    Query(params): Query<SuggestParams>,
) -> Result<Json<Vec<String>>, ApiError> {
    let q = params.q.unwrap_or_default().trim().to_string();
    if q.is_empty() {
        return Ok(Json(Vec::new()));
    }
    let cookie = cookie_from_db(&state.db);
    let list = state
        .ytm
        .search_suggestions(&q, cookie.as_deref())
        .await
        .unwrap_or_default();
    Ok(Json(list))
}

async fn get_album(
    State(state): State<AppState>,
    Path(browse_id): Path<String>,
) -> Result<Json<AlbumDetail>, ApiError> {
    let cookie = cookie_from_db(&state.db);
    let mut detail = state
        .ytm
        .get_album(&browse_id, cookie.as_deref())
        .await
        .map_err(|e| err_resp(StatusCode::BAD_GATEWAY, e))?;
    let saved_ids = state.db.saved_album_ids().unwrap_or_default();
    detail.saved = saved_ids.contains(&detail.browse_id);
    annotate_tracks(&state.db, &mut detail.tracks);
    Ok(Json(detail))
}

async fn get_artist(
    State(state): State<AppState>,
    Path(browse_id): Path<String>,
) -> Result<Json<ArtistDetail>, ApiError> {
    let cookie = cookie_from_db(&state.db);
    let mut detail = state
        .ytm
        .get_artist(&browse_id, cookie.as_deref())
        .await
        .map_err(|e| err_resp(StatusCode::BAD_GATEWAY, e))?;
    let saved_ids = state.db.saved_album_ids().unwrap_or_default();
    annotate_tracks(&state.db, &mut detail.top_songs);
    for a in &mut detail.albums {
        a.saved = saved_ids.contains(&a.browse_id);
    }
    for a in &mut detail.singles {
        a.saved = saved_ids.contains(&a.browse_id);
    }
    Ok(Json(detail))
}

async fn get_playlist(
    State(state): State<AppState>,
    Path(browse_id): Path<String>,
) -> Result<Json<PlaylistDetail>, ApiError> {
    let cookie = cookie_from_db(&state.db);
    let mut detail = state
        .ytm
        .get_playlist(&browse_id, cookie.as_deref())
        .await
        .map_err(|e| err_resp(StatusCode::BAD_GATEWAY, e))?;
    annotate_tracks(&state.db, &mut detail.tracks);
    Ok(Json(detail))
}

#[derive(Deserialize)]
struct WatchParams {
    playlist_id: Option<String>,
}

async fn get_watch_queue(
    State(state): State<AppState>,
    Path(video_id): Path<String>,
    Query(params): Query<WatchParams>,
) -> Result<Json<WatchQueue>, ApiError> {
    let cookie = cookie_from_db(&state.db);
    let mut queue = state
        .ytm
        .get_watch_queue(&video_id, params.playlist_id.as_deref(), cookie.as_deref())
        .await
        .map_err(|e| err_resp(StatusCode::BAD_GATEWAY, e))?;
    annotate_tracks(&state.db, &mut queue.tracks);
    Ok(Json(queue))
}

async fn get_lyrics(
    State(state): State<AppState>,
    Path(browse_id): Path<String>,
) -> Result<Json<crate::models::LyricsResult>, ApiError> {
    let cookie = cookie_from_db(&state.db);
    let res = state
        .ytm
        .get_lyrics(&browse_id, cookie.as_deref())
        .await
        .map_err(|e| err_resp(StatusCode::BAD_GATEWAY, e))?;
    Ok(Json(res))
}

fn parse_byte_range(
    raw: Option<&str>,
    total_len: u64,
    max_open_ended_chunk: Option<u64>,
) -> Option<(u64, u64)> {
    let hdr = raw?.trim();
    let spec = hdr.strip_prefix("bytes=")?;
    let first = spec.split(',').next()?.trim();
    let (start_s, end_s) = first.split_once('-')?;
    if total_bytes_is_zero(total_len) {
        return None;
    }
    if start_s.trim().is_empty() {
        let suffix = end_s.trim().parse::<u64>().ok()?;
        if suffix == 0 {
            return None;
        }
        let start = total_len.saturating_sub(suffix);
        return Some((start, total_len - 1));
    }
    let start = start_s.trim().parse::<u64>().ok()?;
    if start >= total_len {
        return None;
    }
    let mut end = if end_s.trim().is_empty() {
        total_len - 1
    } else {
        end_s.trim().parse::<u64>().ok()?.min(total_len - 1)
    };
    if let Some(max_chunk) =
        max_open_ended_chunk.filter(|c| end_s.trim().is_empty() && *c > 0)
    {
        end = end.min(start.saturating_add(max_chunk - 1));
    }
    if end < start {
        return None;
    }
    Some((start, end))
}

fn total_bytes_is_zero(n: u64) -> bool {
    n == 0
}

async fn serve_cached_audio_range(
    cached: CachedAudio,
    raw_range: Option<&str>,
) -> Result<Response, ApiError> {
    const MAX_LOCAL_RANGE_CHUNK: u64 = 2 * 1024 * 1024;
    let mut file = tokio::fs::File::open(&cached.path)
        .await
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let meta = file
        .metadata()
        .await
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let total_len = meta.len();

    if let Some(range_hdr) = raw_range {
        let Some((start, end)) = parse_byte_range(Some(range_hdr), total_len, Some(MAX_LOCAL_RANGE_CHUNK)) else {
            return Response::builder()
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(header::CONTENT_RANGE, format!("bytes */{total_len}"))
                .body(Body::empty())
                .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()));
        };
        let chunk_len = end - start + 1;
        file.seek(std::io::SeekFrom::Start(start))
            .await
            .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        let limited = file.take(chunk_len);
        let stream = ReaderStream::new(limited);
        return Response::builder()
            .status(StatusCode::PARTIAL_CONTENT)
            .header(header::CONTENT_TYPE, &cached.mime_type)
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
            .header(header::CONTENT_LENGTH, chunk_len.to_string())
            .header(
                header::CONTENT_RANGE,
                format!("bytes {start}-{end}/{total_len}"),
            )
            .body(Body::from_stream(stream))
            .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()));
    }

    let stream = ReaderStream::new(file);
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, &cached.mime_type)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(header::CONTENT_LENGTH, total_len.to_string())
        .body(Body::from_stream(stream))
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
}

fn parse_range_start(raw: Option<&str>) -> u64 {
    let Some(hdr) = raw.map(str::trim) else {
        return 0;
    };
    let Some(spec) = hdr.strip_prefix("bytes=") else {
        return 0;
    };
    let Some((start_s, _)) = spec.split(',').next().unwrap_or("").trim().split_once('-') else {
        return 0;
    };
    if start_s.trim().is_empty() {
        // Suffix range (bytes=-N) requires EOF bytes served from the full local file.
        return u64::MAX;
    }
    start_s.trim().parse::<u64>().unwrap_or(0)
}

fn serve_fast_start_range(
    entry: Arc<FastStartEntry>,
    raw_range: Option<&str>,
) -> Result<Response, ApiError> {
    let buf_len = entry.bytes.len() as u64;
    let total_len = entry.total_len.max(buf_len);
    let (start, end) = if let Some(hdr) = raw_range {
        let Some((s, e)) = parse_byte_range(Some(hdr), total_len, Some(buf_len)) else {
            return Response::builder()
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(header::CONTENT_RANGE, format!("bytes */{total_len}"))
                .body(Body::empty())
                .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()));
        };
        if s >= buf_len {
            return Response::builder()
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(header::CONTENT_RANGE, format!("bytes */{total_len}"))
                .body(Body::empty())
                .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()));
        }
        (s, e.min(buf_len - 1))
    } else {
        (0, buf_len.saturating_sub(1))
    };

    let chunk_len = end - start + 1;
    let slice = entry.bytes[start as usize..=end as usize].to_vec();
    Response::builder()
        .status(StatusCode::PARTIAL_CONTENT)
        .header(header::CONTENT_TYPE, &entry.mime_type)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(header::CONTENT_LENGTH, chunk_len.to_string())
        .header(
            header::CONTENT_RANGE,
            format!("bytes {start}-{end}/{total_len}"),
        )
        .body(Body::from(slice))
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
}

async fn stream_audio(
    State(state): State<AppState>,
    Path(video_id): Path<String>,
    req_headers: HeaderMap,
) -> Result<Response, ApiError> {
    let cookie = cookie_from_db(&state.db);
    let raw_range = req_headers.get(header::RANGE).and_then(|v| v.to_str().ok());
    let range_start = parse_range_start(raw_range);

    match state
        .stream_resolver
        .resolve_audio_for_range(&video_id, range_start, cookie.as_deref())
        .await
        .map_err(|e| err_resp(StatusCode::BAD_GATEWAY, e))?
    {
        AudioSource::LocalFile(cached) => serve_cached_audio_range(cached, raw_range).await,
        AudioSource::FastStart(entry) => serve_fast_start_range(entry, raw_range),
    }
}

#[derive(Deserialize)]
struct ImageQuery {
    url: String,
}

fn is_allowed_image_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    h == "lh3.googleusercontent.com"
        || h.ends_with(".googleusercontent.com")
        || h == "i.ytimg.com"
        || h.ends_with(".ytimg.com")
        || h == "yt3.ggpht.com"
        || h.ends_with(".ggpht.com")
        || h == "music.youtube.com"
}

async fn proxy_image(
    State(state): State<AppState>,
    Query(query): Query<ImageQuery>,
) -> Result<Response, ApiError> {
    let parsed = Url::parse(&query.url)
        .map_err(|_| err_resp(StatusCode::BAD_REQUEST, "Invalid image URL"))?;
    if parsed.scheme() != "https" && parsed.scheme() != "http" {
        return Err(err_resp(StatusCode::BAD_REQUEST, "Invalid image scheme"));
    }
    let host = parsed.host_str().unwrap_or("");
    if !is_allowed_image_host(host) {
        return Err(err_resp(
            StatusCode::FORBIDDEN,
            "Image host is not on allowlist",
        ));
    }

    let resp = state
        .ytm
        .http
        .get(parsed.as_str())
        .send()
        .await
        .map_err(|e| err_resp(StatusCode::BAD_GATEWAY, e.to_string()))?;

    if !resp.status().is_success() {
        return Err(err_resp(StatusCode::BAD_GATEWAY, "Image fetch failed"));
    }

    let ct = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("image/jpeg")
        .to_string();
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| err_resp(StatusCode::BAD_GATEWAY, e.to_string()))?;

    Ok((
        [
            (header::CONTENT_TYPE, HeaderValue::from_str(&ct).unwrap_or(HeaderValue::from_static("image/jpeg"))),
            (header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=86400")),
        ],
        bytes,
    )
        .into_response())
}

fn attach_data_dir(
    state: &AppState,
    mut status: crate::models::AuthStatus,
) -> crate::models::AuthStatus {
    status.local_data_dir = Some(state.data_dir.to_string_lossy().to_string());
    status
}

async fn get_library(
    State(state): State<AppState>,
) -> Result<Json<crate::models::LibrarySnapshot>, ApiError> {
    let mut snap = state
        .db
        .get_library_snapshot()
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    snap.auth_status = attach_data_dir(&state, snap.auth_status);
    Ok(Json(snap))
}

async fn toggle_like(
    State(state): State<AppState>,
    Json(payload): Json<LikePayload>,
) -> Result<Json<serde_json::Value>, ApiError> {
    state
        .db
        .set_track_liked(&payload.track, payload.liked)
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;

    // Best-effort remote YouTube sync if connected via Cookie or OAuth
    let mut remote_synced = false;
    if let Ok(mut auth) = state.db.load_auth() {
        match auth.mode {
            AuthMode::Cookie => {
                if let Some(cookie) = auth.cookie_header {
                    if state
                        .ytm
                        .rate_song(&payload.track.video_id, payload.liked, &cookie)
                        .await
                        .is_ok()
                    {
                        remote_synced = true;
                    } else if let Some(fresh_cookie) = try_silent_cookie_refresh(&state, false).await {
                        if state
                            .ytm
                            .rate_song(&payload.track.video_id, payload.liked, &fresh_cookie)
                            .await
                            .is_ok()
                        {
                            remote_synced = true;
                        }
                    }
                }
            }
            AuthMode::OAuth => {
                let _ = ensure_fresh_oauth_token(&state, &mut auth, false).await;
                if let Some(token) = auth.oauth_token.as_deref() {
                    if state
                        .ytm
                        .rate_song_oauth(&payload.track.video_id, payload.liked, token)
                        .await
                        .is_ok()
                    {
                        remote_synced = true;
                    }
                }
            }
            AuthMode::None => {}
        }
    }

    Ok(Json(json!({
        "ok": true,
        "videoId": payload.track.video_id,
        "liked": payload.liked,
        "remoteSynced": remote_synced
    })))
}

async fn toggle_save_album(
    State(state): State<AppState>,
    Json(payload): Json<SaveAlbumPayload>,
) -> Result<Json<serde_json::Value>, ApiError> {
    state
        .db
        .set_album_saved(&payload.album, payload.saved)
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;

    let mut remote_synced = false;
    if let Some(cookie) = cookie_from_db(&state.db) {
        let mut pid = payload.playlist_id.filter(|s| !s.is_empty());
        if pid.is_none() {
            if let Ok(detail) = state
                .ytm
                .get_album(&payload.album.browse_id, Some(&cookie))
                .await
            {
                pid = detail.playlist_id.filter(|s| !s.is_empty());
            }
        }
        if let Some(playlist_id) = pid {
            if state
                .ytm
                .rate_playlist(&playlist_id, payload.saved, &cookie)
                .await
                .is_ok()
            {
                remote_synced = true;
            }
        }
    }

    Ok(Json(json!({
        "ok": true,
        "browseId": payload.album.browse_id,
        "saved": payload.saved,
        "remoteSynced": remote_synced
    })))
}

async fn record_history(
    State(state): State<AppState>,
    Json(track): Json<Track>,
) -> Result<Json<serde_json::Value>, ApiError> {
    state
        .db
        .record_play(&track)
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(json!({ "ok": true })))
}

async fn report_history_playback(
    State(state): State<AppState>,
    Json(payload): Json<PlaybackReportPayload>,
) -> Result<Json<serde_json::Value>, ApiError> {
    state
        .db
        .record_play(&payload.track)
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let play_count = state
        .db
        .increment_play_count(&payload.track)
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;

    let mut youtube_reported = false;
    if state.db.is_scrobble_enabled() {
        if let Some(cookie) = cookie_from_db(&state.db) {
            if state
                .ytm
                .report_playback_to_youtube(
                    &payload.track.video_id,
                    payload.watch_seconds,
                    &cookie,
                )
                .await
                .is_ok()
            {
                youtube_reported = true;
            }
        }
    }

    Ok(Json(json!({
        "ok": true,
        "videoId": payload.track.video_id,
        "playCount": play_count,
        "youtubeReported": youtube_reported
    })))
}

async fn set_scrobble_setting(
    State(state): State<AppState>,
    Json(payload): Json<ScrobbleSettingPayload>,
) -> Result<Json<serde_json::Value>, ApiError> {
    state
        .db
        .set_scrobble_enabled(payload.enabled)
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(json!({ "ok": true, "scrobbleEnabled": payload.enabled })))
}

async fn prefetch_stream(
    State(state): State<AppState>,
    Path(video_id): Path<String>,
) -> impl IntoResponse {
    let cookie = cookie_from_db(&state.db);
    tokio::spawn(async move {
        state
            .stream_resolver
            .prefetch_audio(&video_id, cookie.as_deref())
            .await;
    });
    (StatusCode::ACCEPTED, Json(json!({ "queued": true })))
}

async fn get_audio_output_device() -> Json<OutputDeviceInfo> {
    let info = tokio::task::spawn_blocking(audio::detect_default_output_device)
        .await
        .unwrap_or_else(|_| OutputDeviceInfo {
            form_factor: "unknown".to_string(),
            device_name: "Default Audio Output".to_string(),
            platform: std::env::consts::OS.to_string(),
        });
    Json(info)
}

async fn compute_audio_auto_profile(
    Json(payload): Json<AutoProfileRequest>,
) -> Json<AutoDspProfile> {
    let requested = payload.output_mode.trim().to_ascii_lowercase();
    let detected_ff = if requested.is_empty() || requested == "auto" {
        tokio::task::spawn_blocking(audio::detect_default_output_device_cached)
            .await
            .map(|d| d.form_factor)
            .unwrap_or_else(|_| "unknown".to_string())
    } else {
        requested
    };
    let profile = audio::compute_auto_dsp_profile(&payload, &detected_ff);
    Json(profile)
}

async fn get_engine_state(State(state): State<AppState>) -> Json<EngineStateSnapshot> {
    Json(state.audio_engine.snapshot())
}

async fn engine_play(
    State(state): State<AppState>,
    Json(payload): Json<EnginePlayRequest>,
) -> Json<serde_json::Value> {
    state.audio_engine.play(payload);
    Json(json!({ "ok": true }))
}

async fn engine_pause(State(state): State<AppState>) -> Json<serde_json::Value> {
    state.audio_engine.pause();
    Json(json!({ "ok": true }))
}

async fn engine_resume(State(state): State<AppState>) -> Json<serde_json::Value> {
    state.audio_engine.resume();
    Json(json!({ "ok": true }))
}

async fn engine_stop(State(state): State<AppState>) -> Json<serde_json::Value> {
    state.audio_engine.stop();
    Json(json!({ "ok": true }))
}

async fn engine_seek(
    State(state): State<AppState>,
    Json(payload): Json<EngineSeekRequest>,
) -> Json<serde_json::Value> {
    state.audio_engine.seek(payload.position_sec);
    Json(json!({ "ok": true }))
}

async fn engine_volume(
    State(state): State<AppState>,
    Json(payload): Json<EngineVolumeRequest>,
) -> Json<serde_json::Value> {
    state.audio_engine.set_volume(payload.volume, payload.muted);
    Json(json!({ "ok": true }))
}

async fn engine_dsp(
    State(state): State<AppState>,
    Json(payload): Json<EngineDspConfig>,
) -> Json<serde_json::Value> {
    state.audio_engine.set_dsp(payload);
    Json(json!({ "ok": true }))
}

async fn engine_wasapi_mode(
    State(state): State<AppState>,
    Json(payload): Json<EngineWasapiModeRequest>,
) -> Json<serde_json::Value> {
    state.audio_engine.set_wasapi_mode(&payload.mode);
    Json(json!({ "ok": true, "requestedMode": payload.mode }))
}

async fn engine_loudness(
    State(state): State<AppState>,
    Json(payload): Json<EngineLoudnessRequest>,
) -> Json<serde_json::Value> {
    state
        .audio_engine
        .set_loudness(payload.video_id, payload.loudness_db);
    Json(json!({ "ok": true }))
}

async fn engine_crossfade(
    State(state): State<AppState>,
    Json(payload): Json<EngineCrossfadeRequest>,
) -> Json<serde_json::Value> {
    let clamped = if payload.seconds.is_finite() {
        payload.seconds.clamp(0.0, 8.0)
    } else {
        3.0
    };
    state.audio_engine.set_crossfade_sec(clamped);
    Json(json!({ "ok": true, "seconds": clamped }))
}

async fn engine_preload_next(
    State(state): State<AppState>,
    Json(payload): Json<Option<EnginePlayRequest>>,
) -> Json<serde_json::Value> {
    let queued = payload.is_some();
    state.audio_engine.preload_next(payload);
    Json(json!({ "ok": true, "queued": queued }))
}

async fn get_stream_meta(
    State(state): State<AppState>,
    Path(video_id): Path<String>,
) -> Result<Json<crate::models::AudioMeta>, ApiError> {
    if let Some(mut meta) = state.stream_resolver.get_audio_meta(&video_id) {
        if meta.global_plays.is_none() || meta.loudness_db.is_none() {
            let fetched_plays = state.stream_resolver.fetch_global_plays(&video_id).await;
            if meta.global_plays.is_none() {
                meta.global_plays = fetched_plays;
            }
            if meta.loudness_db.is_none() {
                meta.loudness_db = state.stream_resolver.get_cached_loudness_db(&video_id);
            }
        }
        return Ok(Json(meta));
    }

    let global_plays = state.stream_resolver.fetch_global_plays(&video_id).await;
    let loudness_db = state.stream_resolver.get_cached_loudness_db(&video_id);
    Ok(Json(crate::models::AudioMeta {
        format_id: "pending".to_string(),
        codec: "opus".to_string(),
        bitrate_kbps: 135,
        sample_rate: 48000,
        channels: 2,
        container: "webm".to_string(),
        file_size: 0,
        is_offline: false,
        global_plays,
        loudness_db,
    }))
}

async fn list_offline(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let (tracks, total_bytes) = state
        .db
        .list_offline_tracks()
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(json!({
        "tracks": tracks,
        "totalBytes": total_bytes
    })))
}

async fn download_offline(
    State(state): State<AppState>,
    Json(payload): Json<DownloadRequest>,
) -> Result<Json<crate::models::OfflineTrack>, ApiError> {
    let cookie = cookie_from_db(&state.db);
    let (cached, meta) = state
        .stream_resolver
        .download_offline(&payload.track.video_id, cookie.as_deref(), &payload.format)
        .await
        .map_err(|e| err_resp(StatusCode::BAD_GATEWAY, e))?;

    let path_str = cached.path.to_string_lossy().to_string();
    let offline_track = state
        .db
        .upsert_offline_track(&payload.track, &path_str, &meta)
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;

    Ok(Json(offline_track))
}

async fn delete_offline(
    State(state): State<AppState>,
    Path(video_id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    state.stream_resolver.delete_offline_file(&video_id);
    if let Ok(Some(old_path)) = state.db.delete_offline_track(&video_id) {
        let _ = std::fs::remove_file(old_path);
    }
    Ok(Json(json!({ "ok": true, "videoId": video_id })))
}

async fn auth_status(
    State(state): State<AppState>,
) -> Result<Json<crate::models::AuthStatus>, ApiError> {
    let status = state
        .db
        .get_auth_status()
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(attach_data_dir(&state, status)))
}

pub async fn complete_cookie_auth(
    state: &AppState,
    raw_input: &str,
) -> Result<(crate::models::AuthStatus, SyncReport), (StatusCode, String)> {
    let cookie_header =
        extract_cookie_header(raw_input).map_err(|e| (StatusCode::BAD_REQUEST, e))?;

    let (name, handle, avatar) = state
        .ytm
        .verify_cookie_account(&cookie_header)
        .await
        .map_err(|e| (StatusCode::UNAUTHORIZED, e))?;

    let stored = StoredAuth {
        mode: AuthMode::Cookie,
        cookie_header: Some(cookie_header),
        oauth_token: None,
        oauth_refresh_token: None,
        oauth_expires_at: None,
        account_name: Some(name),
        account_handle: handle,
        account_avatar: avatar,
        last_synced_at: None,
    };
    state
        .db
        .save_auth(&stored)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    let report = run_sync_internal(state, &stored, false).await.map_err(|(st, j)| {
        let msg = j
            .0
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Failed to sync library")
            .to_string();
        (st, msg)
    })?;
    *state.home_cache.write().await = None;
    let status = state
        .db
        .get_auth_status()
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    Ok((attach_data_dir(state, status), report))
}

async fn connect_cookie(
    State(state): State<AppState>,
    Json(payload): Json<CookieAuthPayload>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let (status, report) = complete_cookie_auth(&state, &payload.raw_input)
        .await
        .map_err(|(st, msg)| err_resp(st, msg))?;

    Ok(Json(json!({
        "authStatus": status,
        "syncReport": report
    })))
}

async fn connect_oauth(
    State(state): State<AppState>,
    Json(payload): Json<OAuthPayload>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let token = payload.access_token.trim().trim_start_matches("Bearer ").trim();
    if token.is_empty() {
        return Err(err_resp(StatusCode::BAD_REQUEST, "Access token is required."));
    }

    let (name, handle, avatar) = state
        .ytm
        .verify_oauth_account(token)
        .await
        .map_err(|e| err_resp(StatusCode::UNAUTHORIZED, e))?;

    let stored = StoredAuth {
        mode: AuthMode::OAuth,
        cookie_header: None,
        oauth_token: Some(token.to_string()),
        oauth_refresh_token: None,
        oauth_expires_at: None,
        account_name: Some(name),
        account_handle: handle,
        account_avatar: avatar,
        last_synced_at: None,
    };
    state
        .db
        .save_auth(&stored)
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;

    let report = run_sync_internal(&state, &stored, false).await?;
    *state.home_cache.write().await = None;
    let status = state
        .db
        .get_auth_status()
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;

    Ok(Json(json!({
        "authStatus": attach_data_dir(&state, status),
        "syncReport": report
    })))
}

async fn ensure_fresh_oauth_token(
    state: &AppState,
    auth: &mut StoredAuth,
    force: bool,
) -> Result<bool, String> {
    if auth.mode != AuthMode::OAuth {
        return Ok(false);
    }
    let now = Utc::now().timestamp();
    let needs_refresh = force
        || auth.oauth_token.is_none()
        || auth.oauth_expires_at.is_some_and(|exp| now + 120 >= exp);
    if !needs_refresh {
        return Ok(false);
    }
    let Some(refresh_token) = auth.oauth_refresh_token.clone() else {
        return Ok(false);
    };
    let (Some(client_id), client_secret) = state.db.get_oauth_client_config() else {
        return Ok(false);
    };
    let refreshed = oauth::refresh_access_token(
        &state.ytm.http,
        &client_id,
        client_secret.as_deref(),
        &refresh_token,
    )
    .await?;
    let next_exp = refreshed.expires_in.map(|secs| Utc::now().timestamp() + secs);
    let next_rt = refreshed.refresh_token.as_deref().or(Some(refresh_token.as_str()));
    state
        .db
        .update_oauth_tokens(&refreshed.access_token, next_rt, next_exp)?;
    auth.oauth_token = Some(refreshed.access_token);
    if let Some(rt) = refreshed.refresh_token {
        auth.oauth_refresh_token = Some(rt);
    }
    auth.oauth_expires_at = next_exp;
    Ok(true)
}

async fn save_oauth_config(
    State(state): State<AppState>,
    Json(payload): Json<OAuthConfigPayload>,
) -> Result<Json<crate::models::AuthStatus>, ApiError> {
    let cid = payload.client_id.trim();
    if cid.is_empty() {
        state
            .db
            .save_oauth_client_config(None, None)
            .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    } else {
        if cid.chars().any(char::is_whitespace) || !cid.contains(".apps.googleusercontent.com") {
            return Err(err_resp(
                StatusCode::BAD_REQUEST,
                "Enter a valid Google Desktop OAuth Client ID ending in .apps.googleusercontent.com.",
            ));
        }
        state
            .db
            .save_oauth_client_config(Some(cid), payload.client_secret.as_deref())
            .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    }
    let status = state
        .db
        .get_auth_status()
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(attach_data_dir(&state, status)))
}

async fn start_browser_oauth(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let (Some(client_id), client_secret) = state.db.get_oauth_client_config() else {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Add your Google Desktop OAuth Client ID once below to enable Default Browser Sign-In.",
        ));
    };

    let (verifier, challenge) =
        oauth::generate_pkce_pair().map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let expected_state =
        oauth::generate_oauth_state().map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let (listener, redirect_uri) = oauth::bind_loopback_callback()
        .await
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let auth_url =
        oauth::build_google_authorize_url(&client_id, &redirect_uri, &challenge, &expected_state);

    let (cancel_tx, cancel_rx) = tokio::sync::oneshot::channel::<()>();
    let my_gen = {
        let mut guard = state.browser_oauth.write().await;
        if let Some(prev_cancel) = guard.cancel_tx.take() {
            let _ = prev_cancel.send(());
        }
        guard.generation = guard.generation.wrapping_add(1);
        guard.status = "waiting".to_string();
        guard.auth_url = Some(auth_url.clone());
        guard.error = None;
        guard.auth_status = None;
        guard.sync_report = None;
        guard.cancel_tx = Some(cancel_tx);
        guard.generation
    };

    if let Err(e) = oauth::open_in_system_browser(&auth_url) {
        let mut guard = state.browser_oauth.write().await;
        if guard.generation == my_gen {
            guard.status = "error".to_string();
            guard.error = Some(e.clone());
            guard.cancel_tx = None;
        }
        return Err(err_resp(StatusCode::INTERNAL_SERVER_ERROR, e));
    }

    let bg_state = state.clone();
    tokio::spawn(async move {
        let code_res = oauth::await_loopback_code(
            listener,
            expected_state,
            cancel_rx,
            Duration::from_secs(180),
        )
        .await;
        let code = match code_res {
            Ok(c) => c,
            Err(err_msg) => {
                let mut guard = bg_state.browser_oauth.write().await;
                if guard.generation == my_gen {
                    guard.status = if err_msg.contains("cancelled") {
                        "idle".to_string()
                    } else {
                        "error".to_string()
                    };
                    guard.error = if err_msg.contains("cancelled") {
                        None
                    } else {
                        Some(err_msg)
                    };
                    guard.cancel_tx = None;
                }
                return;
            }
        };

        {
            let mut guard = bg_state.browser_oauth.write().await;
            if guard.generation != my_gen {
                return;
            }
            guard.status = "syncing".to_string();
            guard.cancel_tx = None;
        }

        let tokens = match oauth::exchange_code_for_tokens(
            &bg_state.ytm.http,
            &client_id,
            client_secret.as_deref(),
            &code,
            &verifier,
            &redirect_uri,
        )
        .await
        {
            Ok(t) => t,
            Err(e) => {
                let mut guard = bg_state.browser_oauth.write().await;
                if guard.generation == my_gen {
                    guard.status = "error".to_string();
                    guard.error = Some(e);
                }
                return;
            }
        };

        let (name, handle, avatar) = match bg_state
            .ytm
            .verify_oauth_account(&tokens.access_token)
            .await
        {
            Ok(info) => info,
            Err(e) => {
                let mut guard = bg_state.browser_oauth.write().await;
                if guard.generation == my_gen {
                    guard.status = "error".to_string();
                    guard.error = Some(e);
                }
                return;
            }
        };

        let expires_at = tokens.expires_in.map(|secs| Utc::now().timestamp() + secs);
        let stored = StoredAuth {
            mode: AuthMode::OAuth,
            cookie_header: None,
            oauth_token: Some(tokens.access_token),
            oauth_refresh_token: tokens.refresh_token,
            oauth_expires_at: expires_at,
            account_name: Some(name),
            account_handle: handle,
            account_avatar: avatar,
            last_synced_at: None,
        };
        if let Err(e) = bg_state.db.save_auth(&stored) {
            let mut guard = bg_state.browser_oauth.write().await;
            if guard.generation == my_gen {
                guard.status = "error".to_string();
                guard.error = Some(e);
            }
            return;
        }

        let report_res = run_sync_internal(&bg_state, &stored, false).await;
        *bg_state.home_cache.write().await = None;
        match report_res {
            Ok(report) => {
                let status_opt = bg_state
                    .db
                    .get_auth_status()
                    .ok()
                    .map(|s| attach_data_dir(&bg_state, s));
                let mut guard = bg_state.browser_oauth.write().await;
                if guard.generation == my_gen {
                    guard.status = "done".to_string();
                    guard.error = None;
                    guard.auth_status = status_opt;
                    guard.sync_report = Some(report);
                }
            }
            Err((_, err_json)) => {
                let msg = err_json
                    .0
                    .get("error")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Failed to sync YouTube library.")
                    .to_string();
                let mut guard = bg_state.browser_oauth.write().await;
                if guard.generation == my_gen {
                    guard.status = "error".to_string();
                    guard.error = Some(msg);
                }
            }
        }
    });

    Ok(Json(json!({
        "ok": true,
        "status": "waiting",
        "authUrl": auth_url
    })))
}

async fn get_browser_oauth_status(
    State(state): State<AppState>,
) -> Json<BrowserOAuthStatus> {
    let guard = state.browser_oauth.read().await;
    Json(BrowserOAuthStatus {
        status: guard.status.clone(),
        auth_url: guard.auth_url.clone(),
        error: guard.error.clone(),
        auth_status: guard.auth_status.clone(),
        sync_report: guard.sync_report.clone(),
    })
}

async fn cancel_browser_oauth(State(state): State<AppState>) -> Json<serde_json::Value> {
    let mut guard = state.browser_oauth.write().await;
    if let Some(cancel) = guard.cancel_tx.take() {
        let _ = cancel.send(());
    }
    guard.generation = guard.generation.wrapping_add(1);
    guard.status = "idle".to_string();
    guard.auth_url = None;
    guard.error = None;
    guard.auth_status = None;
    guard.sync_report = None;
    Json(json!({ "ok": true }))
}

async fn disconnect_auth(
    State(state): State<AppState>,
) -> Result<Json<crate::models::AuthStatus>, ApiError> {
    state
        .db
        .clear_auth()
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    *state.home_cache.write().await = None;
    let status = state
        .db
        .get_auth_status()
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(attach_data_dir(&state, status)))
}

async fn try_silent_cookie_refresh(state: &AppState, force: bool) -> Option<String> {
    let tx = state.cookie_refresh_tx.as_ref()?;
    let (reply_tx, reply_rx) = tokio::sync::oneshot::channel();
    if tx.send(CookieRefreshRequest { force, reply: reply_tx }).is_err() {
        return None;
    }
    match tokio::time::timeout(Duration::from_secs(20), reply_rx).await {
        Ok(Ok(Ok(fresh))) if extract_cookie_header(&fresh).is_ok() => {
            let _ = state.db.update_cookie_header(&fresh);
            let _ = state.db.set_session_expired(false);
            Some(fresh)
        }
        _ => None,
    }
}

async fn sync_library(State(state): State<AppState>) -> Result<Json<SyncReport>, ApiError> {
    let auth = state
        .db
        .load_auth()
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    if auth.mode == AuthMode::None {
        return Err(err_resp(
            StatusCode::UNAUTHORIZED,
            "Connect your YouTube account first before syncing.",
        ));
    }
    let report = run_sync_internal(&state, &auth, true).await?;
    Ok(Json(report))
}

pub async fn auto_sync_if_connected(state: &AppState, min_interval_secs: i64) -> Option<SyncReport> {
    let auth = state.db.load_auth().ok()?;
    if auth.mode == AuthMode::None {
        return None;
    }
    let is_expired = state
        .db
        .get_auth_status()
        .map(|s| s.session_expired)
        .unwrap_or(false);
    let should_heal_expired =
        is_expired && auth.mode == AuthMode::Cookie && state.cookie_refresh_tx.is_some();
    if !should_heal_expired {
        if let Some(ref iso) = auth.last_synced_at {
            if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(iso) {
                let age = Utc::now().signed_duration_since(dt.with_timezone(&Utc)).num_seconds();
                if age < min_interval_secs {
                    return None;
                }
            }
        }
    }
    run_sync_internal(state, &auth, should_heal_expired).await.ok()
}

async fn run_sync_internal(
    state: &AppState,
    auth: &StoredAuth,
    force_refresh: bool,
) -> Result<SyncReport, ApiError> {
    let prev_synced_at = auth.last_synced_at.clone();
    let mut cur_auth = auth.clone();
    if let Err(e) = ensure_fresh_oauth_token(state, &mut cur_auth, false).await {
        tracing::warn!("OAuth pre-sync token refresh failed: {e}");
    }

    let mut did_silent_cookie_refresh = false;
    let is_expired = state
        .db
        .get_auth_status()
        .map(|s| s.session_expired)
        .unwrap_or(false);
    if cur_auth.mode == AuthMode::Cookie
        && is_expired
        && state.cookie_refresh_tx.is_some()
    {
        if let Some(fresh_cookie) = try_silent_cookie_refresh(state, force_refresh).await {
            cur_auth.cookie_header = Some(fresh_cookie);
            did_silent_cookie_refresh = true;
        }
    }

    let first_attempt = state.ytm.sync_account_library(&cur_auth).await;
    let data = match first_attempt {
        Ok(d) => d,
        Err(e)
            if e.contains("SESSION_EXPIRED")
                && cur_auth.mode == AuthMode::OAuth
                && cur_auth.oauth_refresh_token.is_some() =>
        {
            if ensure_fresh_oauth_token(state, &mut cur_auth, true)
                .await
                .unwrap_or(false)
            {
                match state.ytm.sync_account_library(&cur_auth).await {
                    Ok(d) => d,
                    Err(e2) if e2.contains("SESSION_EXPIRED") => {
                        let _ = state.db.set_session_expired(true);
                        let clean_msg = e2
                            .strip_prefix("SESSION_EXPIRED:")
                            .unwrap_or(&e2)
                            .trim()
                            .to_string();
                        return Err((
                            StatusCode::UNAUTHORIZED,
                            Json(json!({ "error": clean_msg, "code": "SESSION_EXPIRED" })),
                        ));
                    }
                    Err(e2) => return Err(err_resp(StatusCode::BAD_GATEWAY, e2)),
                }
            } else {
                let _ = state.db.set_session_expired(true);
                let clean_msg = e
                    .strip_prefix("SESSION_EXPIRED:")
                    .unwrap_or(&e)
                    .trim()
                    .to_string();
                return Err((
                    StatusCode::UNAUTHORIZED,
                    Json(json!({ "error": clean_msg, "code": "SESSION_EXPIRED" })),
                ));
            }
        }
        Err(e)
            if e.contains("SESSION_EXPIRED")
                && cur_auth.mode == AuthMode::Cookie
                && !did_silent_cookie_refresh
                && state.cookie_refresh_tx.is_some() =>
        {
            if let Some(fresh_cookie) = try_silent_cookie_refresh(state, force_refresh).await {
                cur_auth.cookie_header = Some(fresh_cookie);
                match state.ytm.sync_account_library(&cur_auth).await {
                    Ok(d) => d,
                    Err(e2) if e2.contains("SESSION_EXPIRED") => {
                        let _ = state.db.set_session_expired(true);
                        let clean_msg = e2
                            .strip_prefix("SESSION_EXPIRED:")
                            .unwrap_or(&e2)
                            .trim()
                            .to_string();
                        return Err((
                            StatusCode::UNAUTHORIZED,
                            Json(json!({ "error": clean_msg, "code": "SESSION_EXPIRED" })),
                        ));
                    }
                    Err(e2) => return Err(err_resp(StatusCode::BAD_GATEWAY, e2)),
                }
            } else {
                let _ = state.db.set_session_expired(true);
                let clean_msg = e
                    .strip_prefix("SESSION_EXPIRED:")
                    .unwrap_or(&e)
                    .trim()
                    .to_string();
                return Err((
                    StatusCode::UNAUTHORIZED,
                    Json(json!({ "error": clean_msg, "code": "SESSION_EXPIRED" })),
                ));
            }
        }
        Err(e) if e.contains("SESSION_EXPIRED") => {
            let _ = state.db.set_session_expired(true);
            let clean_msg = e
                .strip_prefix("SESSION_EXPIRED:")
                .unwrap_or(&e)
                .trim()
                .to_string();
            return Err((
                StatusCode::UNAUTHORIZED,
                Json(json!({ "error": clean_msg, "code": "SESSION_EXPIRED" })),
            ));
        }
        Err(e) => return Err(err_resp(StatusCode::BAD_GATEWAY, e)),
    };

    let _ = state.db.set_session_expired(false);
    if let Some(ref updated_cookie) = data.refreshed_cookie {
        let _ = state.db.update_cookie_header(updated_cookie);
    }

    let synced_at = Utc::now().to_rfc3339();
    state
        .db
        .replace_synced_library(
            data.liked.as_deref(),
            data.albums.as_deref(),
            data.playlists.as_deref(),
            &synced_at,
        )
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let history_synced = match data.history.as_deref() {
        Some(hist) => state
            .db
            .merge_synced_history(hist, prev_synced_at.as_deref())
            .unwrap_or(0),
        None => 0,
    };
    state
        .db
        .set_last_synced(&synced_at)
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;

    Ok(SyncReport {
        liked_synced: data.liked.as_ref().map(|v| v.len()).unwrap_or(0),
        albums_synced: data.albums.as_ref().map(|v| v.len()).unwrap_or(0),
        playlists_synced: data.playlists.as_ref().map(|v| v.len()).unwrap_or(0),
        history_synced,
        synced_at,
        warnings: data.warnings,
    })
}

const MAX_SAVED_QUEUE_LEN: usize = 100;

fn trim_playback_session(mut session: PlaybackSession) -> Option<PlaybackSession> {
    if session.queue.is_empty() {
        return None;
    }
    let idx = session.queue_index.min(session.queue.len() - 1);
    if session.queue.len() > MAX_SAVED_QUEUE_LEN {
        let half = MAX_SAVED_QUEUE_LEN / 2;
        let start = idx.saturating_sub(half).min(session.queue.len() - MAX_SAVED_QUEUE_LEN);
        let end = (start + MAX_SAVED_QUEUE_LEN).min(session.queue.len());
        session.queue = session.queue[start..end].to_vec();
        session.queue_index = idx - start;
    } else {
        session.queue_index = idx;
    }
    let dur = if session.duration_seconds.is_finite() && session.duration_seconds > 0.0 {
        session.duration_seconds
    } else {
        0.0
    };
    session.duration_seconds = dur;
    session.position_seconds = if session.position_seconds.is_finite() && session.position_seconds >= 0.0 {
        if dur > 0.0 {
            session.position_seconds.min(dur)
        } else {
            session.position_seconds
        }
    } else {
        0.0
    };
    if session.repeat != "all" && session.repeat != "one" {
        session.repeat = "off".to_string();
    }
    session.saved_at = Utc::now().to_rfc3339();
    Some(session)
}

pub fn save_playback_session_blocking(
    db: &Database,
    payload: PlaybackSession,
) -> Result<Option<PlaybackSession>, String> {
    let Some(trimmed) = trim_playback_session(payload) else {
        db.clear_playback_session()?;
        return Ok(None);
    };
    db.save_playback_session(&trimmed)?;
    Ok(Some(trimmed))
}

async fn get_playback_session(
    State(state): State<AppState>,
) -> Json<PlaybackSessionEnvelope> {
    let session = state.playback_session.read().await.clone();
    Json(PlaybackSessionEnvelope { session })
}

async fn save_playback_session(
    State(state): State<AppState>,
    Json(payload): Json<PlaybackSession>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let Some(trimmed) = trim_playback_session(payload) else {
        *state.playback_session.write().await = None;
        let _ = state.db.clear_playback_session();
        return Ok(Json(json!({ "ok": true, "saved": false })));
    };

    let should_write = {
        let cur = state.playback_session.read().await;
        match cur.as_ref() {
            Some(prev) => {
                let same_track = prev.queue.get(prev.queue_index).map(|t| &t.video_id)
                    == trimmed.queue.get(trimmed.queue_index).map(|t| &t.video_id);
                let same_meta = prev.queue.len() == trimmed.queue.len()
                    && prev.queue_index == trimmed.queue_index
                    && prev.shuffle == trimmed.shuffle
                    && prev.repeat == trimmed.repeat;
                let small_delta = (prev.position_seconds - trimmed.position_seconds).abs() < 0.5;
                !(same_track && same_meta && small_delta)
            }
            None => true,
        }
    };

    if should_write {
        state
            .db
            .save_playback_session(&trimmed)
            .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
        *state.playback_session.write().await = Some(trimmed);
    }

    Ok(Json(json!({ "ok": true, "saved": should_write })))
}

async fn clear_playback_session(State(state): State<AppState>) -> Json<serde_json::Value> {
    *state.playback_session.write().await = None;
    let _ = state.db.clear_playback_session();
    Json(json!({ "ok": true }))
}

const DEFAULT_THEME_ID: &str = "obsidian-amber";
const RESERVED_THEME_IDS: &[&str] = &[
    "obsidian-amber",
    "emerald-night",
    "spotify-emerald",
    "midnight-cobalt",
    "sakura-velvet",
    "crimson-vinyl",
    "alabaster-studio",
];
const MAX_CUSTOM_CSS_BYTES: usize = 32_768;

fn themes_dir_path(state: &AppState) -> PathBuf {
    state.data_dir.join("themes")
}

fn sanitize_theme_id(raw: &str) -> Result<String, String> {
    let id = raw.trim().to_ascii_lowercase();
    if id.is_empty() || id.len() > 48 {
        return Err("Theme ID must be 1–48 characters long.".to_string());
    }
    if id.contains("..") || id.contains('/') || id.contains('\\') {
        return Err("Theme ID contains invalid path characters.".to_string());
    }
    if !id
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        return Err(
            "Theme ID may only contain lowercase letters, digits, hyphens, and underscores."
                .to_string(),
        );
    }
    if RESERVED_THEME_IDS.contains(&id.as_str()) {
        return Err(format!("Theme ID '{id}' is reserved for a built-in theme."));
    }
    Ok(id)
}

fn is_valid_theme_id_ref(raw: &str) -> bool {
    let id = raw.trim().to_ascii_lowercase();
    if RESERVED_THEME_IDS.contains(&id.as_str()) {
        return true;
    }
    sanitize_theme_id(&id).is_ok()
}

fn sanitize_theme_css(raw: &str) -> String {
    let mut out = String::new();
    for line in raw.lines() {
        let lower = line.to_ascii_lowercase();
        if lower.contains("@import")
            || lower.contains("javascript:")
            || lower.contains("expression(")
            || lower.contains("behavior:")
        {
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(line);
        if out.len() >= MAX_CUSTOM_CSS_BYTES {
            out.truncate(MAX_CUSTOM_CSS_BYTES);
            while !out.is_char_boundary(out.len()) {
                out.pop();
            }
            break;
        }
    }
    out
}

async fn list_themes(State(state): State<AppState>) -> Result<Json<ThemesSnapshot>, ApiError> {
    let dir = themes_dir_path(&state);
    let _ = tokio::fs::create_dir_all(&dir).await;

    let mut custom_themes: Vec<CustomTheme> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();

    if let Ok(mut entries) = tokio::fs::read_dir(&dir).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown.json")
                .to_string();
            match tokio::fs::read_to_string(&path).await {
                Ok(text) => match serde_json::from_str::<CustomTheme>(&text) {
                    Ok(mut theme) => match sanitize_theme_id(&theme.id) {
                        Ok(clean_id) => {
                            theme.id = clean_id;
                            theme.custom_css = sanitize_theme_css(&theme.custom_css);
                            custom_themes.push(theme);
                        }
                        Err(e) => warnings.push(format!("Skipped {file_name}: {e}")),
                    },
                    Err(e) => warnings.push(format!("Skipped invalid theme {file_name}: {e}")),
                },
                Err(e) => warnings.push(format!("Failed to read {file_name}: {e}")),
            }
        }
    }

    custom_themes.sort_by_key(|a| a.name.to_lowercase());
    let active_theme_id = state
        .db
        .get_pref("active_theme_id")
        .ok()
        .flatten()
        .filter(|id| {
            RESERVED_THEME_IDS.contains(&id.as_str())
                || custom_themes.iter().any(|t| &t.id == id)
        })
        .unwrap_or_else(|| DEFAULT_THEME_ID.to_string());

    Ok(Json(ThemesSnapshot {
        active_theme_id,
        themes_dir: dir.to_string_lossy().to_string(),
        custom_themes,
        warnings,
    }))
}

async fn save_theme(
    State(state): State<AppState>,
    Json(mut theme): Json<CustomTheme>,
) -> Result<Json<CustomTheme>, ApiError> {
    let clean_id = sanitize_theme_id(&theme.id).map_err(|e| err_resp(StatusCode::BAD_REQUEST, e))?;
    let trimmed_name = theme.name.trim().to_string();
    if trimmed_name.is_empty() {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Theme name cannot be empty.",
        ));
    }
    if theme.custom_css.len() > MAX_CUSTOM_CSS_BYTES {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Custom CSS exceeds the 32 KB limit.",
        ));
    }

    theme.id = clean_id.clone();
    theme.name = trimmed_name;
    theme.mode = if theme.mode.eq_ignore_ascii_case("light") {
        "light".to_string()
    } else {
        "dark".to_string()
    };
    theme.custom_css = sanitize_theme_css(&theme.custom_css);
    theme.schema_version = 1;
    theme.style.ambient_strength = theme.style.ambient_strength.clamp(0.0, 2.0);

    let dir = themes_dir_path(&state);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, format!("Failed to create themes folder: {e}")))?;

    let target = dir.join(format!("{clean_id}.json"));
    let tmp = dir.join(format!("{clean_id}.json.tmp"));
    let payload = serde_json::to_string_pretty(&theme)
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    tokio::fs::write(&tmp, payload.as_bytes())
        .await
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, format!("Failed to write theme: {e}")))?;
    tokio::fs::rename(&tmp, &target)
        .await
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, format!("Failed to finalize theme file: {e}")))?;

    Ok(Json(theme))
}

async fn delete_theme(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let clean_id = sanitize_theme_id(&raw_id).map_err(|e| err_resp(StatusCode::BAD_REQUEST, e))?;
    let target = themes_dir_path(&state).join(format!("{clean_id}.json"));
    if tokio::fs::try_exists(&target).await.unwrap_or(false) {
        tokio::fs::remove_file(&target)
            .await
            .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, format!("Failed to remove theme: {e}")))?;
    }

    let current = state
        .db
        .get_pref("active_theme_id")
        .ok()
        .flatten()
        .unwrap_or_else(|| DEFAULT_THEME_ID.to_string());
    let next_active = if current == clean_id {
        let _ = state.db.set_pref("active_theme_id", Some(DEFAULT_THEME_ID));
        DEFAULT_THEME_ID.to_string()
    } else {
        current
    };

    Ok(Json(json!({ "ok": true, "deletedId": clean_id, "activeThemeId": next_active })))
}

async fn set_active_theme(
    State(state): State<AppState>,
    Json(payload): Json<ActiveThemePayload>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let id = payload.theme_id.trim().to_ascii_lowercase();
    if !is_valid_theme_id_ref(&id) {
        return Err(err_resp(StatusCode::BAD_REQUEST, "Invalid theme ID."));
    }
    state
        .db
        .set_pref("active_theme_id", Some(&id))
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(json!({ "ok": true, "activeThemeId": id })))
}

async fn get_app_info(State(state): State<AppState>) -> Result<Json<AppInfo>, ApiError> {
    let themes_dir = themes_dir_path(&state);
    let _ = tokio::fs::create_dir_all(&themes_dir).await;
    let current = env!("CARGO_PKG_VERSION").to_string();
    let update_source = state
        .db
        .get_pref("update_source")
        .ok()
        .flatten()
        .unwrap_or_default();
    let update_channel = state
        .db
        .get_pref("update_channel")
        .ok()
        .flatten()
        .filter(|c| c == "stable" || c == "beta")
        .unwrap_or_else(|| "stable".to_string());
    let auto_check_updates = state
        .db
        .get_pref("update_auto_check")
        .ok()
        .flatten()
        .map(|v| v == "true" || v == "1")
        .unwrap_or(true);
    let last_checked_at = state.db.get_pref("update_last_checked_at").ok().flatten();
    let private_auth_active = crate::updater::resolve_github_token().is_some();

    let whats_new = state
        .db
        .get_pref("whats_new_version")
        .ok()
        .flatten()
        .filter(|v| v.trim().trim_start_matches(['v', 'V']) == current)
        .map(|ver| {
            let notes = state
                .db
                .get_pref("whats_new_notes")
                .ok()
                .flatten()
                .unwrap_or_default();
            let sections = crate::updater::parse_changelog_sections(&notes);
            WhatsNewNotice {
                version: ver,
                notes,
                sections,
            }
        });

    Ok(Json(AppInfo {
        name: "TerminusM".to_string(),
        version: current,
        platform: format!("{} ({})", std::env::consts::OS, std::env::consts::ARCH),
        data_dir: state.data_dir.to_string_lossy().to_string(),
        themes_dir: themes_dir.to_string_lossy().to_string(),
        update_source,
        default_update_source: crate::updater::DEFAULT_UPDATE_SOURCE.to_string(),
        update_channel,
        auto_check_updates,
        last_checked_at,
        private_auth_active,
        whats_new,
    }))
}

async fn save_update_config(
    State(state): State<AppState>,
    Json(payload): Json<UpdateConfigPayload>,
) -> Result<Json<AppInfo>, ApiError> {
    let source = payload.update_source.trim().to_string();
    if !source.is_empty()
        && !crate::updater::is_github_repo_slug(&source)
        && !source.starts_with("https://")
    {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Update source must be a GitHub repo (owner/repo) or an https:// JSON URL.",
        ));
    }
    let channel = if payload.update_channel.eq_ignore_ascii_case("beta") {
        "beta"
    } else {
        "stable"
    };
    state
        .db
        .set_pref("update_source", if source.is_empty() { None } else { Some(&source) })
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    state
        .db
        .set_pref("update_channel", Some(channel))
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    state
        .db
        .set_pref(
            "update_auto_check",
            Some(if payload.auto_check_updates { "true" } else { "false" }),
        )
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    get_app_info(State(state)).await
}

async fn check_for_updates(
    State(state): State<AppState>,
    payload: Option<Json<CheckUpdatePayload>>,
) -> Result<Json<UpdateCheckResult>, ApiError> {
    let req = payload.map(|Json(p)| p);
    let res = state
        .updater
        .check_for_updates(&state.db, &state.ytm.http, req)
        .await
        .map_err(|e| err_resp(StatusCode::BAD_REQUEST, e))?;
    Ok(Json(res))
}

async fn get_update_status(State(state): State<AppState>) -> Json<UpdateInstallState> {
    Json(state.updater.install_state())
}

async fn download_app_update(
    State(state): State<AppState>,
    Json(payload): Json<DownloadUpdatePayload>,
) -> Result<Json<UpdateInstallState>, ApiError> {
    let started = state
        .updater
        .start_download(state.ytm.http.clone(), state.data_dir.clone(), payload)
        .map_err(|e| err_resp(StatusCode::BAD_REQUEST, e))?;
    Ok(Json(started))
}

async fn apply_app_update(State(state): State<AppState>) -> Result<Json<serde_json::Value>, ApiError> {
    let version = state
        .updater
        .apply_staged_update(&state.db)
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(json!({ "ok": true, "version": version })))
}

async fn dismiss_whats_new(State(state): State<AppState>) -> Json<serde_json::Value> {
    let _ = state.db.set_pref("whats_new_version", None);
    let _ = state.db.set_pref("whats_new_notes", None);
    Json(json!({ "ok": true }))
}

async fn clear_audio_cache_handler(State(state): State<AppState>) -> Json<serde_json::Value> {
    let (files_removed, bytes_freed) = tokio::task::spawn_blocking(move || {
        state.stream_resolver.clear_audio_cache()
    })
    .await
    .unwrap_or((0, 0));
    Json(json!({
        "ok": true,
        "filesRemoved": files_removed,
        "bytesFreed": bytes_freed
    }))
}

async fn clear_all_local_data_handler(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    state.audio_engine.stop();
    *state.home_cache.write().await = None;
    *state.playback_session.write().await = None;
    let resolver = state.stream_resolver.clone();
    let _ = tokio::task::spawn_blocking(move || {
        let _ = resolver.clear_audio_cache();
        let _ = resolver.clear_offline_files();
    })
    .await;
    state
        .db
        .clear_all_local_data()
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(json!({ "ok": true })))
}

async fn serve_static(uri: axum::http::Uri) -> impl IntoResponse {
    let path = uri.path().trim_start_matches('/');
    let target = if path.is_empty() { "index.html" } else { path };

    let asset = UiAssets::get(target).or_else(|| UiAssets::get("index.html"));
    let resolved_path = if UiAssets::get(target).is_some() {
        target
    } else {
        "index.html"
    };

    match asset {
        Some(content) => {
            let mime = mime_guess::from_path(resolved_path).first_or_octet_stream();
            (
                [(
                    header::CONTENT_TYPE,
                    HeaderValue::from_str(mime.as_ref())
                        .unwrap_or(HeaderValue::from_static("application/octet-stream")),
                )],
                content.data,
            )
                .into_response()
        }
        None => (StatusCode::NOT_FOUND, "Not found").into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        parse_byte_range, parse_range_start, sanitize_theme_id, trim_playback_session,
    };
    use crate::models::{PlaybackSession, Track};

    #[test]
    fn parses_range_start_offsets() {
        assert_eq!(parse_range_start(None), 0);
        assert_eq!(parse_range_start(Some("bytes=0-")), 0);
        assert_eq!(parse_range_start(Some("bytes=524288-1048575")), 524_288);
        assert_eq!(parse_range_start(Some("bytes=-65536")), u64::MAX);
    }

    #[test]
    fn clamps_open_ended_local_ranges() {
        let chunk = 2 * 1024 * 1024;
        assert_eq!(
            parse_byte_range(Some("bytes=0-"), 12_000_000, Some(chunk)),
            Some((0, chunk - 1))
        );
        assert_eq!(
            parse_byte_range(Some("bytes=2097152-"), 12_000_000, Some(chunk)),
            Some((2_097_152, 2_097_152 + chunk - 1))
        );
        assert_eq!(
            parse_byte_range(Some("bytes=100-500"), 12_000_000, Some(chunk)),
            Some((100, 500))
        );
    }

    #[test]
    fn sanitizes_theme_ids_and_blocks_reserved_or_traversal() {
        assert_eq!(sanitize_theme_id("My_Night-01").unwrap(), "my_night-01");
        assert!(sanitize_theme_id("../escape").is_err());
        assert!(sanitize_theme_id("bad/id").is_err());
        assert!(sanitize_theme_id("").is_err());
        assert!(sanitize_theme_id("obsidian-amber").is_err());
        assert!(sanitize_theme_id("alabaster-studio").is_err());
    }

    #[test]
    fn trims_large_playback_session_around_active_index() {
        let queue: Vec<Track> = (0..150)
            .map(|i| Track {
                video_id: format!("vid_{i}"),
                title: format!("Track {i}"),
                artists: vec![],
                album: None,
                duration: None,
                duration_seconds: None,
                thumbnail: None,
                is_explicit: false,
                set_video_id: None,
                feedback_token: None,
                liked: false,
                play_count: 0,
                is_offline: false,
                global_plays: None,
            })
            .collect();
        let trimmed = trim_playback_session(PlaybackSession {
            queue,
            queue_index: 110,
            position_seconds: 999.0,
            duration_seconds: 210.0,
            shuffle: true,
            repeat: "invalid".to_string(),
            saved_at: String::new(),
        })
        .unwrap();
        assert_eq!(trimmed.queue.len(), 100);
        assert_eq!(trimmed.queue[trimmed.queue_index].video_id, "vid_110");
        assert!((trimmed.position_seconds - 210.0).abs() < 0.01);
        assert_eq!(trimmed.repeat, "off");
    }

    #[tokio::test]
    async fn saves_oauth_config_and_masks_client_id_without_leaking_secret() {
        use super::{save_oauth_config, AppState, BrowserOAuthState};
        use crate::db::Database;
        use crate::models::OAuthConfigPayload;
        use crate::ytmusic::client::YtMusicClient;
        use crate::ytmusic::stream::StreamResolver;
        use axum::extract::State;
        use axum::Json;
        use std::sync::Arc;
        use tokio::sync::RwLock;

        let db = Arc::new(Database::open_in_memory().unwrap());
        let ytm = YtMusicClient::new();
        let data_dir = std::env::temp_dir().join("terminusm_api_oauth_test");
        let stream_resolver = Arc::new(StreamResolver::new(ytm.http.clone(), &data_dir));
        let audio_engine = Arc::new(crate::audio::NativeAudioEngine::new(
            stream_resolver.clone(),
            db.clone(),
            tokio::runtime::Handle::current(),
        ));
        let updater = Arc::new(crate::updater::AppUpdater::new());
        let state = AppState {
            db,
            ytm,
            stream_resolver,
            audio_engine,
            updater,
            home_cache: Arc::new(RwLock::new(None)),
            playback_session: Arc::new(RwLock::new(None)),
            browser_oauth: Arc::new(RwLock::new(BrowserOAuthState::default())),
            cookie_refresh_tx: None,
            data_dir,
        };

        let secret = "GOCSPX-super-secret-value";
        let resp = save_oauth_config(
            State(state),
            Json(OAuthConfigPayload {
                client_id: "9876543210-myproject1234.apps.googleusercontent.com".to_string(),
                client_secret: Some(secret.to_string()),
            }),
        )
        .await
        .unwrap()
        .0;

        assert!(resp.oauth_configured);
        let serialized = serde_json::to_string(&resp).unwrap();
        assert!(!serialized.contains(secret));
        let hint = resp.oauth_client_id_hint.unwrap();
        assert!(hint.contains('…'));
        assert!(!hint.contains("myproject1234"));
    }

    #[tokio::test]
    async fn silent_cookie_refresh_recovers_and_persists_fresh_cookie() {
        use super::{
            try_silent_cookie_refresh, AppState, AuthMode, BrowserOAuthState,
            CookieRefreshRequest, Database, StoredAuth, StreamResolver, YtMusicClient,
        };
        use std::sync::Arc;
        use tokio::sync::RwLock;
        let db = Arc::new(Database::open_in_memory().unwrap());
        db.save_auth(&StoredAuth {
            mode: AuthMode::Cookie,
            cookie_header: Some("SAPISID=old_sapi; __Secure-1PSIDTS=old_ts".to_string()),
            oauth_token: None,
            oauth_refresh_token: None,
            oauth_expires_at: None,
            account_name: Some("Test User".to_string()),
            account_handle: Some("@test".to_string()),
            account_avatar: None,
            last_synced_at: None,
        })
        .unwrap();
        db.set_session_expired(true).unwrap();

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<CookieRefreshRequest>();
        tokio::spawn(async move {
            if let Some(req) = rx.recv().await {
                assert!(req.force);
                let _ = req.reply.send(Ok(
                    "SAPISID=fresh_sapi; __Secure-1PSIDTS=fresh_ts".to_string()
                ));
            }
        });

        let ytm = YtMusicClient::new();
        let data_dir = std::env::temp_dir().join("terminusm_api_cookie_refresh_test");
        let stream_resolver = Arc::new(StreamResolver::new(ytm.http.clone(), &data_dir));
        let audio_engine = Arc::new(crate::audio::NativeAudioEngine::new(
            stream_resolver.clone(),
            db.clone(),
            tokio::runtime::Handle::current(),
        ));
        let state = AppState {
            db: db.clone(),
            ytm,
            stream_resolver,
            audio_engine,
            updater: Arc::new(crate::updater::AppUpdater::new()),
            home_cache: Arc::new(RwLock::new(None)),
            playback_session: Arc::new(RwLock::new(None)),
            browser_oauth: Arc::new(RwLock::new(BrowserOAuthState::default())),
            cookie_refresh_tx: Some(tx),
            data_dir,
        };

        let refreshed = try_silent_cookie_refresh(&state, true).await;
        assert_eq!(
            refreshed.as_deref(),
            Some("SAPISID=fresh_sapi; __Secure-1PSIDTS=fresh_ts")
        );
        let auth = db.load_auth().unwrap();
        assert!(!db.get_auth_status().unwrap().session_expired);
        assert_eq!(
            auth.cookie_header.as_deref(),
            Some("SAPISID=fresh_sapi; __Secure-1PSIDTS=fresh_ts")
        );
    }
}
