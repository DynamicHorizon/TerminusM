#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod api;
mod audio;
mod db;
mod models;
mod updater;
mod win_identity;
mod ytmusic;

use api::{
    auto_sync_if_connected, build_router, complete_cookie_auth, save_playback_session_blocking,
    AppState, BrowserOAuthState,
};
use clap::Parser;
use db::Database;
use models::{PlaybackSession, SmtcMetadataPayload, SmtcPlaybackPayload};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use tokio::net::TcpListener;
use tokio::sync::RwLock;
use tower::ServiceExt;
use tracing_subscriber::EnvFilter;
use ytmusic::auth::extract_cookie_header;
use ytmusic::client::YtMusicClient;
use ytmusic::stream::StreamResolver;

#[derive(Parser, Debug)]
#[command(name = "TerminusM", about = "Rust-powered YouTube Music desktop player")]
struct Cli {
    /// Run in headless HTTP server mode instead of launching the native desktop window
    #[arg(long)]
    web: bool,

    /// Port to bind in --web HTTP server mode (defaults to 1420)
    #[arg(long)]
    port: Option<u16>,

    /// Custom directory for SQLite library cache and offline downloads
    #[arg(long)]
    data_dir: Option<PathBuf>,

    /// Internal flag used by the self-updater to wait for the previous instance to exit
    #[arg(long, hide = true)]
    wait_pid: Option<u32>,
}

fn resolve_data_dir(custom_dir: Option<PathBuf>) -> PathBuf {
    custom_dir
        .or_else(|| dirs::data_local_dir().map(|d| d.join("TerminusM")))
        .unwrap_or_else(|| PathBuf::from(".terminusm-data"))
}

fn normalize_custom_protocol_path(uri: &wry::http::Uri) -> String {
    uri.path_and_query()
        .map(|pq| pq.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("/")
        .to_string()
}

fn error_wry_response(status: u16, msg: &str) -> wry::http::Response<Vec<u8>> {
    wry::http::Response::builder()
        .status(status)
        .header(wry::http::header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(msg.as_bytes().to_vec())
        .expect("build static error response")
}

async fn dispatch_in_process(
    router: axum::Router,
    req: wry::http::Request<Vec<u8>>,
) -> wry::http::Response<Vec<u8>> {
    let target_uri = normalize_custom_protocol_path(req.uri());
    let method = req.method().clone();
    let (parts, body_bytes) = req.into_parts();

    let mut axum_builder = axum::http::Request::builder()
        .method(method)
        .uri(&target_uri);
    for (name, value) in &parts.headers {
        axum_builder = axum_builder.header(name, value);
    }

    let axum_req = match axum_builder.body(axum::body::Body::from(body_bytes)) {
        Ok(r) => r,
        Err(e) => return error_wry_response(400, &format!("Invalid internal request: {e}")),
    };

    let resp = match router.oneshot(axum_req).await {
        Ok(r) => r,
        Err(infallible) => match infallible {},
    };

    let (resp_parts, resp_body) = resp.into_parts();
    let collected = match axum::body::to_bytes(resp_body, 64 * 1024 * 1024).await {
        Ok(b) => b.to_vec(),
        Err(e) => return error_wry_response(500, &format!("Response read error: {e}")),
    };

    let mut wry_builder = wry::http::Response::builder().status(resp_parts.status);
    for (name, value) in &resp_parts.headers {
        wry_builder = wry_builder.header(name, value);
    }

    wry_builder
        .body(collected)
        .unwrap_or_else(|e| error_wry_response(500, &format!("Response build error: {e}")))
}

fn spawn_home_warmup(rt: &tokio::runtime::Runtime, state: &AppState) {
    let warm_state = state.clone();
    rt.spawn(async move {
        let cookie = warm_state
            .db
            .load_auth()
            .ok()
            .filter(|a| a.mode == crate::models::AuthMode::Cookie)
            .and_then(|a| a.cookie_header);
        let is_auth = cookie.is_some();
        if let Ok(shelves) = warm_state.ytm.get_home(cookie.as_deref()).await {
            *warm_state.home_cache.write().await = Some((Instant::now(), is_auth, shelves));
        }
    });

    let resume_state = state.clone();
    rt.spawn(async move {
        let vid = {
            let guard = resume_state.playback_session.read().await;
            guard
                .as_ref()
                .and_then(|s| s.queue.get(s.queue_index))
                .map(|t| t.video_id.clone())
        };
        if let Some(video_id) = vid {
            let cookie = resume_state
                .db
                .load_auth()
                .ok()
                .filter(|a| a.mode == crate::models::AuthMode::Cookie)
                .and_then(|a| a.cookie_header);
            resume_state
                .stream_resolver
                .prefetch_audio(&video_id, cookie.as_deref())
                .await;
        }
    });

    let sync_state = state.clone();
    rt.spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(900)).await;
        let _ = auto_sync_if_connected(&sync_state, 120).await;
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(300));
        interval.tick().await;
        loop {
            interval.tick().await;
            let _ = auto_sync_if_connected(&sync_state, 240).await;
        }
    });

    let maint_state = state.clone();
    rt.spawn(async move {
        maint_state.stream_resolver.prune_cache_if_needed().await;
        maint_state.db.maintenance();
    });
}

fn sd_rounded_box(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let dx = (px - cx).abs() - hx + r;
    let dy = (py - cy).abs() - hy + r;
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn blend_rgb(base: [u8; 3], fg: [u8; 3], alpha: f32) -> [u8; 3] {
    [
        (base[0] as f32 * (1.0 - alpha) + fg[0] as f32 * alpha).round() as u8,
        (base[1] as f32 * (1.0 - alpha) + fg[1] as f32 * alpha).round() as u8,
        (base[2] as f32 * (1.0 - alpha) + fg[2] as f32 * alpha).round() as u8,
    ]
}

fn render_app_icon_rgba() -> (Vec<u8>, u32, u32) {
    const SIZE: usize = 64;
    let mut rgba = vec![0u8; SIZE * SIZE * 4];
    let aa = 1.1 / SIZE as f32;

    const BG: [u8; 3] = [21, 24, 33];
    const BORDER: [u8; 3] = [52, 59, 77];
    const IVORY: [u8; 3] = [244, 242, 236];
    const AMBER: [u8; 3] = [240, 164, 62];

    for y in 0..SIZE {
        for x in 0..SIZE {
            let nx = (x as f32 + 0.5) / SIZE as f32;
            let ny = (y as f32 + 0.5) / SIZE as f32;

            let d_outer = sd_rounded_box(nx, ny, 0.5, 0.5, 0.4375, 0.4375, 0.21875);
            let outer_cov = 1.0 - smoothstep(-aa, aa, d_outer);
            if outer_cov <= 0.002 {
                continue;
            }

            let border_mix = smoothstep(-0.047 - aa, -0.047 + aa, d_outer);
            let mut rgb = blend_rgb(BG, BORDER, border_mix);

            let left_cov =
                1.0 - smoothstep(-aa, aa, sd_rounded_box(nx, ny, 0.2875, 0.5, 0.053125, 0.171875, 0.053125));
            let center_cov =
                1.0 - smoothstep(-aa, aa, sd_rounded_box(nx, ny, 0.5000, 0.5, 0.053125, 0.281250, 0.053125));
            let right_cov =
                1.0 - smoothstep(-aa, aa, sd_rounded_box(nx, ny, 0.7125, 0.5, 0.053125, 0.125000, 0.053125));

            if left_cov > 0.0 {
                rgb = blend_rgb(rgb, IVORY, left_cov);
            }
            if center_cov > 0.0 {
                rgb = blend_rgb(rgb, AMBER, center_cov);
            }
            if right_cov > 0.0 {
                rgb = blend_rgb(rgb, IVORY, right_cov);
            }

            let idx = (y * SIZE + x) * 4;
            rgba[idx] = rgb[0];
            rgba[idx + 1] = rgb[1];
            rgba[idx + 2] = rgb[2];
            rgba[idx + 3] = (outer_cov * 255.0).round() as u8;
        }
    }

    (rgba, SIZE as u32, SIZE as u32)
}

fn build_app_icon() -> Option<tao::window::Icon> {
    let (rgba, w, h) = render_app_icon_rgba();
    tao::window::Icon::from_rgba(rgba, w, h).ok()
}

fn build_tray_icon() -> Option<tray_icon::Icon> {
    let (rgba, w, h) = render_app_icon_rgba();
    tray_icon::Icon::from_rgba(rgba, w, h).ok()
}

fn sanitize_tray_tooltip(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if cleaned.is_empty() {
        return "TerminusM".to_string();
    }
    const MAX_CHARS: usize = 120;
    if cleaned.chars().count() <= MAX_CHARS {
        cleaned
    } else {
        let mut out: String = cleaned.chars().take(MAX_CHARS - 1).collect();
        out.push('…');
        out
    }
}

#[derive(Debug, Clone, Copy)]
enum ResizeHit {
    Client,
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl ResizeHit {
    fn from_logical(size: tao::dpi::LogicalSize<f64>, x: i32, y: i32) -> Self {
        const EDGE: i32 = 6;
        let w = size.width.round() as i32;
        let h = size.height.round() as i32;
        let left = x <= EDGE;
        let right = x >= w - EDGE;
        let top = y <= EDGE;
        let bottom = y >= h - EDGE;
        match (top, bottom, left, right) {
            (true, _, true, _) => Self::TopLeft,
            (true, _, _, true) => Self::TopRight,
            (_, true, true, _) => Self::BottomLeft,
            (_, true, _, true) => Self::BottomRight,
            (_, _, true, _) => Self::Left,
            (_, _, _, true) => Self::Right,
            (true, _, _, _) => Self::Top,
            (_, true, _, _) => Self::Bottom,
            _ => Self::Client,
        }
    }

    fn cursor(self) -> tao::window::CursorIcon {
        use tao::window::CursorIcon;
        match self {
            Self::Left => CursorIcon::WResize,
            Self::Right => CursorIcon::EResize,
            Self::Top => CursorIcon::NResize,
            Self::Bottom => CursorIcon::SResize,
            Self::TopLeft => CursorIcon::NwResize,
            Self::TopRight => CursorIcon::NeResize,
            Self::BottomLeft => CursorIcon::SwResize,
            Self::BottomRight => CursorIcon::SeResize,
            Self::Client => CursorIcon::Default,
        }
    }

    fn drag_resize(self, window: &tao::window::Window) {
        use tao::window::ResizeDirection;
        let dir = match self {
            Self::Left => Some(ResizeDirection::West),
            Self::Right => Some(ResizeDirection::East),
            Self::Top => Some(ResizeDirection::North),
            Self::Bottom => Some(ResizeDirection::South),
            Self::TopLeft => Some(ResizeDirection::NorthWest),
            Self::TopRight => Some(ResizeDirection::NorthEast),
            Self::BottomLeft => Some(ResizeDirection::SouthWest),
            Self::BottomRight => Some(ResizeDirection::SouthEast),
            Self::Client => None,
        };
        if let Some(d) = dir {
            let _ = window.drag_resize_window(d);
        }
    }
}

#[derive(Debug, Clone)]
struct MonitorRect {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    scale_factor: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct WindowGeometry {
    width: f64,
    height: f64,
    #[serde(default)]
    x: Option<i32>,
    #[serde(default)]
    y: Option<i32>,
    #[serde(default)]
    maximized: bool,
}

const DEFAULT_WINDOW_WIDTH: f64 = 1600.0;
const DEFAULT_WINDOW_HEIGHT: f64 = 960.0;
const MIN_WINDOW_WIDTH: f64 = 900.0;
const MIN_WINDOW_HEIGHT: f64 = 620.0;
const MAX_WINDOW_WIDTH: f64 = 3840.0;
const MAX_WINDOW_HEIGHT: f64 = 2160.0;

fn compute_default_window_geometry(primary: Option<&MonitorRect>) -> WindowGeometry {
    let Some(m) = primary else {
        return WindowGeometry {
            width: DEFAULT_WINDOW_WIDTH,
            height: DEFAULT_WINDOW_HEIGHT,
            x: None,
            y: None,
            maximized: false,
        };
    };
    let scale = if m.scale_factor.is_finite() && m.scale_factor > 0.0 {
        m.scale_factor
    } else {
        1.0
    };
    let mon_w = m.width as f64 / scale;
    let mon_h = m.height as f64 / scale;
    let width = DEFAULT_WINDOW_WIDTH
        .min(mon_w * 0.88)
        .max(MIN_WINDOW_WIDTH);
    let height = DEFAULT_WINDOW_HEIGHT
        .min(mon_h * 0.86)
        .max(MIN_WINDOW_HEIGHT);
    let width_px = (width * scale).round() as i32;
    let height_px = (height * scale).round() as i32;
    let x = m.x + ((m.width as i32 - width_px) / 2).max(0);
    let y = m.y + ((m.height as i32 - height_px) / 2).max(0);
    WindowGeometry {
        width,
        height,
        x: Some(x),
        y: Some(y),
        maximized: false,
    }
}

fn position_intersects_monitors(
    x: i32,
    y: i32,
    width_px: i32,
    height_px: i32,
    monitors: &[MonitorRect],
) -> bool {
    if monitors.is_empty() {
        return x > -10_000 && y > -10_000;
    }
    let right = x.saturating_add(width_px.max(1));
    let bottom = y.saturating_add(height_px.max(1));
    monitors.iter().any(|m| {
        let mr = m.x.saturating_add(m.width as i32);
        let mb = m.y.saturating_add(m.height as i32);
        let overlap_w = right.min(mr) - x.max(m.x);
        let overlap_h = bottom.min(mb) - y.max(m.y);
        overlap_w >= 200 && overlap_h >= 120
    })
}

fn load_window_geometry(data_dir: &Path, monitors: &[MonitorRect]) -> Option<WindowGeometry> {
    let raw = std::fs::read_to_string(data_dir.join("window_state.json")).ok()?;
    let mut geom: WindowGeometry = serde_json::from_str(&raw).ok()?;
    if !geom.width.is_finite() || !geom.height.is_finite() {
        return None;
    }
    geom.width = geom.width.clamp(MIN_WINDOW_WIDTH, MAX_WINDOW_WIDTH);
    geom.height = geom.height.clamp(MIN_WINDOW_HEIGHT, MAX_WINDOW_HEIGHT);
    if let (Some(x), Some(y)) = (geom.x, geom.y) {
        let scale = monitors
            .first()
            .map(|m| m.scale_factor)
            .filter(|s| s.is_finite() && *s > 0.0)
            .unwrap_or(1.0);
        let w_px = (geom.width * scale).round() as i32;
        let h_px = (geom.height * scale).round() as i32;
        if !position_intersects_monitors(x, y, w_px, h_px, monitors) {
            geom.x = None;
            geom.y = None;
        }
    }
    Some(geom)
}

fn save_window_geometry(data_dir: &Path, geom: &WindowGeometry) {
    if let Ok(json) = serde_json::to_string_pretty(geom) {
        let _ = std::fs::write(data_dir.join("window_state.json"), json);
    }
}

fn capture_window_geometry(window: &tao::window::Window, saved: &mut WindowGeometry) {
    saved.maximized = window.is_maximized();
    if window.is_visible() && !window.is_minimized() && !window.is_maximized() {
        let scale = window.scale_factor();
        let logical: tao::dpi::LogicalSize<f64> = window.inner_size().to_logical(scale);
        if logical.width >= MIN_WINDOW_WIDTH && logical.height >= MIN_WINDOW_HEIGHT {
            saved.width = logical.width.clamp(MIN_WINDOW_WIDTH, MAX_WINDOW_WIDTH);
            saved.height = logical.height.clamp(MIN_WINDOW_HEIGHT, MAX_WINDOW_HEIGHT);
        }
        if let Ok(pos) = window.outer_position() {
            if pos.x > -10_000 && pos.y > -10_000 {
                saved.x = Some(pos.x);
                saved.y = Some(pos.y);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct IdlePowerAction {
    webview_visible: bool,
    webview_low_memory: bool,
    allow_idle_trim: bool,
    trim_webview_children: bool,
    delay_secs: u64,
}

fn compute_idle_action(hidden: bool, minimized: bool, playing: bool) -> IdlePowerAction {
    if hidden {
        IdlePowerAction {
            webview_visible: false,
            webview_low_memory: true,
            allow_idle_trim: !playing,
            trim_webview_children: !playing,
            delay_secs: if playing { 0 } else { 20 },
        }
    } else if minimized {
        IdlePowerAction {
            webview_visible: true,
            webview_low_memory: true,
            allow_idle_trim: !playing,
            trim_webview_children: !playing,
            delay_secs: if playing { 0 } else { 25 },
        }
    } else {
        IdlePowerAction {
            webview_visible: true,
            webview_low_memory: false,
            allow_idle_trim: !playing,
            trim_webview_children: false,
            delay_secs: if playing { 0 } else { 45 },
        }
    }
}

fn apply_webview_power_mode(
    mwv: &wry::WebView,
    visible: bool,
    low_memory: bool,
    cur_visible: &mut bool,
    cur_low_memory: &mut bool,
) {
    #[cfg(target_os = "windows")]
    {
        use wry::{MemoryUsageLevel, WebViewExtWindows};
        if visible != *cur_visible {
            let _ = mwv.set_visible(visible);
            *cur_visible = visible;
        }
        if low_memory != *cur_low_memory {
            let level = if low_memory {
                MemoryUsageLevel::Low
            } else {
                MemoryUsageLevel::Normal
            };
            let _ = mwv.set_memory_usage_level(level);
            *cur_low_memory = low_memory;
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (mwv, visible, low_memory, cur_visible, cur_low_memory);
    }
}

fn schedule_idle_check(
    idle_gen: &mut u64,
    delay_secs: u64,
    proxy: &tao::event_loop::EventLoopProxy<UserEvent>,
    rt_handle: &tokio::runtime::Handle,
) {
    *idle_gen = idle_gen.wrapping_add(1);
    if delay_secs == 0 {
        return;
    }
    let cur_gen = *idle_gen;
    let p = proxy.clone();
    rt_handle.spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(delay_secs)).await;
        let _ = p.send_event(UserEvent::IdleCheck(cur_gen));
    });
}

#[derive(Debug)]
enum UserEvent {
    Minimize,
    Maximize,
    DragWindow,
    CloseWindow,
    IdleCheck(u64),
    ResizeMove(i32, i32),
    ResizeDown(i32, i32),
    OpenGoogleLogin,
    CheckGoogleAuthCookies,
    GoogleAuthResult(Result<serde_json::Value, String>),
    RequestSilentCookieRefresh(api::CookieRefreshRequest),
    CheckSilentAuthCookies { gen: u64, attempt: u8 },
    SilentAuthInteractiveDetected(u64),
    SilentAuthTimeout(u64),
    NotifyAuthRefreshed,
    OpenDataDir,
    OpenThemesDir,
    OpenExternalUrl(String),
    TrayIcon(tray_icon::TrayIconEvent),
    TrayMenu(tray_icon::menu::MenuEvent),
    UpdateTrayTooltip(String),
    MediaCommand(&'static str),
    UpdateSmtcMeta(SmtcMetadataPayload),
    UpdateSmtcPlayback(SmtcPlaybackPayload),
    QuitApp,
}

fn parse_coords(raw: &str) -> Option<(i32, i32)> {
    let (xs, ys) = raw.split_once(',')?;
    Some((xs.trim().parse().ok()?, ys.trim().parse().ok()?))
}

fn is_youtube_music_url(raw_url: &str) -> bool {
    url::Url::parse(raw_url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.eq_ignore_ascii_case("music.youtube.com")))
        .unwrap_or(false)
}

fn is_google_interactive_login_url(raw_url: &str) -> bool {
    let Ok(u) = url::Url::parse(raw_url) else {
        return false;
    };
    let Some(host) = u.host_str() else {
        return false;
    };
    if !host.eq_ignore_ascii_case("accounts.google.com") {
        return false;
    }
    let path = u.path().to_ascii_lowercase();
    path.starts_with("/v3/signin")
        || path.starts_with("/servicelogin")
        || path.starts_with("/accountchooser")
        || path.starts_with("/signin")
}

fn collect_ytm_cookie_header(wv: &wry::WebView) -> String {
    let mut pairs: Vec<(String, String)> = Vec::new();
    for target in [
        "https://youtube.com",
        "https://www.youtube.com",
        "https://music.youtube.com",
    ] {
        if let Ok(cookies) = wv.cookies_for_url(target) {
            for c in cookies {
                pairs.push((c.name().to_string(), c.value().to_string()));
            }
        }
    }
    build_cookie_header_from_pairs(&pairs)
}

fn build_cookie_header_from_pairs(pairs: &[(String, String)]) -> String {
    let mut map = BTreeMap::new();
    for (name, value) in pairs {
        let k = name.trim();
        let v = value.trim();
        if !k.is_empty() && !v.is_empty() {
            map.insert(k.to_string(), v.to_string());
        }
    }
    map.into_iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("; ")
}

fn js_dispatch_event(name: &str, detail: &serde_json::Value) -> String {
    let detail_json = serde_json::to_string(detail).unwrap_or_else(|_| "{}".to_string());
    format!("window.dispatchEvent(new CustomEvent({name:?}, {{ detail: {detail_json} }}));")
}

fn open_folder_in_explorer(dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer").arg(dir).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(dir).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
    }
}

fn open_external_https_url(raw: &str) {
    let _ = ytmusic::oauth::open_in_system_browser(raw);
}

fn restore_main_window(window: &tao::window::Window) {
    window.set_visible(true);
    window.set_minimized(false);
    window.set_focus();
}

const GOOGLE_YTM_LOGIN_URL: &str =
    "https://accounts.google.com/ServiceLogin?service=youtube&uilel=3&prompt=select_account&continue=https%3A%2F%2Fmusic.youtube.com%2F&hl=en";
const YOUTUBE_MUSIC_HOME_URL: &str = "https://music.youtube.com/";

fn launch_desktop_window(
    router: axum::Router,
    state: AppState,
    rt: tokio::runtime::Runtime,
    data_dir: PathBuf,
    icon_path: PathBuf,
    mut cookie_refresh_rx: tokio::sync::mpsc::UnboundedReceiver<api::CookieRefreshRequest>,
) {
    use tao::dpi::LogicalSize;
    use tao::event::{Event, WindowEvent};
    use tao::event_loop::{ControlFlow, EventLoopBuilder};
    use tao::window::WindowBuilder;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use wry::{PageLoadEvent, WebContext, WebViewBuilder};

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();

    let proxy_tray = event_loop.create_proxy();
    TrayIconEvent::set_event_handler(Some(move |event| {
        let _ = proxy_tray.send_event(UserEvent::TrayIcon(event));
    }));
    let proxy_menu = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(move |event| {
        let _ = proxy_menu.send_event(UserEvent::TrayMenu(event));
    }));

    let tray_menu = Menu::new();
    let tray_open_item = MenuItem::new("Open TerminusM", true, None);
    let tray_play_pause_item = MenuItem::new("Play / Pause", true, None);
    let tray_next_item = MenuItem::new("Next Track", true, None);
    let tray_prev_item = MenuItem::new("Previous Track", true, None);
    let tray_quit_item = MenuItem::new("Quit TerminusM", true, None);
    let _ = tray_menu.append(&tray_open_item);
    let _ = tray_menu.append(&PredefinedMenuItem::separator());
    let _ = tray_menu.append(&tray_play_pause_item);
    let _ = tray_menu.append(&tray_next_item);
    let _ = tray_menu.append(&tray_prev_item);
    let _ = tray_menu.append(&PredefinedMenuItem::separator());
    let _ = tray_menu.append(&tray_quit_item);

    let open_id = tray_open_item.id().clone();
    let play_pause_id = tray_play_pause_item.id().clone();
    let next_id = tray_next_item.id().clone();
    let prev_id = tray_prev_item.id().clone();
    let quit_id = tray_quit_item.id().clone();

    let mut tray_icon = build_tray_icon().and_then(|icon| {
        TrayIconBuilder::new()
            .with_menu(Box::new(tray_menu))
            .with_menu_on_left_click(false)
            .with_tooltip("TerminusM")
            .with_icon(icon)
            .build()
            .ok()
    });

    let monitors: Vec<MonitorRect> = event_loop
        .available_monitors()
        .map(|m| {
            let pos = m.position();
            let sz = m.size();
            MonitorRect {
                x: pos.x,
                y: pos.y,
                width: sz.width,
                height: sz.height,
                scale_factor: m.scale_factor(),
            }
        })
        .collect();
    let primary_monitor = event_loop.primary_monitor().map(|m| {
        let pos = m.position();
        let sz = m.size();
        MonitorRect {
            x: pos.x,
            y: pos.y,
            width: sz.width,
            height: sz.height,
            scale_factor: m.scale_factor(),
        }
    });
    let initial_geom = load_window_geometry(&data_dir, &monitors)
        .unwrap_or_else(|| compute_default_window_geometry(primary_monitor.as_ref()));

    let mut win_builder = WindowBuilder::new()
        .with_title("TerminusM")
        .with_decorations(false)
        .with_inner_size(LogicalSize::new(initial_geom.width, initial_geom.height))
        .with_min_inner_size(LogicalSize::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT))
        .with_maximized(initial_geom.maximized)
        .with_window_icon(build_app_icon());
    if let (Some(x), Some(y)) = (initial_geom.x, initial_geom.y) {
        win_builder = win_builder.with_position(tao::dpi::PhysicalPosition::new(x, y));
    }
    let window = win_builder
        .build(&event_loop)
        .expect("Failed to create TerminusM window");
    let mut saved_geom = initial_geom;
    let mut last_geom_save = Instant::now();
    win_identity::apply_window_identity(&window, &icon_path);
    let main_window_id = window.id();

    let proxy_smtc = event_loop.create_proxy();
    let mut smtc = Some(audio::smtc::SmtcController::new(&window, move |cmd| {
        let _ = proxy_smtc.send_event(UserEvent::MediaCommand(cmd));
    }));

    let rt_handle = rt.handle().clone();
    let mut rt = Some(rt);

    let proxy = event_loop.create_proxy();
    let rt_for_proto = rt_handle.clone();
    let rt_for_ipc = rt_handle.clone();
    let state_for_ipc = state.clone();
    let mut web_context = WebContext::new(Some(data_dir.join("webview2")));
    let mut auth_web_context = WebContext::new(Some(data_dir.join("webview2-auth")));

    let builder = WebViewBuilder::with_web_context(&mut web_context)
        .with_background_color((9, 10, 14, 255))
        .with_autoplay(true)
        .with_accept_first_mouse(true)
        .with_asynchronous_custom_protocol("terminusm".into(), move |_id, request, responder| {
            let router = router.clone();
            rt_for_proto.spawn(async move {
                let response = dispatch_in_process(router, request).await;
                responder.respond(response);
            });
        })
        .with_ipc_handler(move |req| {
            let msg = req.body();
            match msg.as_str() {
                "window:minimize" => {
                    let _ = proxy.send_event(UserEvent::Minimize);
                }
                "window:maximize" => {
                    let _ = proxy.send_event(UserEvent::Maximize);
                }
                "window:drag" => {
                    let _ = proxy.send_event(UserEvent::DragWindow);
                }
                "window:close" => {
                    let _ = proxy.send_event(UserEvent::CloseWindow);
                }
                "auth:google-login" => {
                    let _ = proxy.send_event(UserEvent::OpenGoogleLogin);
                }
                "system:open-data-dir" => {
                    let _ = proxy.send_event(UserEvent::OpenDataDir);
                }
                "system:open-themes-dir" => {
                    let _ = proxy.send_event(UserEvent::OpenThemesDir);
                }
                "session:clear" => {
                    let _ = state_for_ipc.db.clear_playback_session();
                    let st = state_for_ipc.clone();
                    rt_for_ipc.spawn(async move {
                        *st.playback_session.write().await = None;
                    });
                }
                "app:quit-for-update" => {
                    let _ = proxy.send_event(UserEvent::QuitApp);
                }
                _ => {
                    if let Some(coords) = msg.strip_prefix("resize:move:") {
                        if let Some((x, y)) = parse_coords(coords) {
                            let _ = proxy.send_event(UserEvent::ResizeMove(x, y));
                        }
                    } else if let Some(coords) = msg.strip_prefix("resize:down:") {
                        if let Some((x, y)) = parse_coords(coords) {
                            let _ = proxy.send_event(UserEvent::ResizeDown(x, y));
                        }
                    } else if let Some(tip) = msg.strip_prefix("tray:tooltip:") {
                        let _ = proxy.send_event(UserEvent::UpdateTrayTooltip(tip.to_string()));
                    } else if let Some(raw_meta) = msg.strip_prefix("smtc:meta:") {
                        if let Ok(meta) = serde_json::from_str::<SmtcMetadataPayload>(raw_meta) {
                            let _ = proxy.send_event(UserEvent::UpdateSmtcMeta(meta));
                        }
                    } else if let Some(raw_state) = msg.strip_prefix("smtc:state:") {
                        if let Ok(pb) = serde_json::from_str::<SmtcPlaybackPayload>(raw_state) {
                            let _ = proxy.send_event(UserEvent::UpdateSmtcPlayback(pb));
                        }
                    } else if let Some(ext_url) = msg.strip_prefix("system:open-url:") {
                        let _ = proxy.send_event(UserEvent::OpenExternalUrl(ext_url.to_string()));
                    } else if let Some(raw_session) = msg.strip_prefix("session:save:") {
                        if let Ok(parsed) = serde_json::from_str::<PlaybackSession>(raw_session) {
                            if let Ok(saved_opt) =
                                save_playback_session_blocking(&state_for_ipc.db, parsed)
                            {
                                let st = state_for_ipc.clone();
                                rt_for_ipc.spawn(async move {
                                    *st.playback_session.write().await = saved_opt;
                                });
                            }
                        }
                    }
                }
            }
        })
        .with_url("terminusm://localhost/");

    #[cfg(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "ios",
        target_os = "android"
    ))]
    let webview = builder.build(&window).expect("Failed to initialize WebView2");

    #[cfg(not(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "ios",
        target_os = "android"
    )))]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        let vbox = window.default_vbox().unwrap();
        builder.build_gtk(vbox).expect("Failed to initialize WebKitGTK")
    };

    let mut main_webview = Some(webview);
    let brand_ctrl = win_identity::spawn_volume_mixer_brander(icon_path);
    let mut auth_popup: Option<(tao::window::Window, wry::WebView)> = None;
    let mut auth_sync_in_flight = false;
    let mut silent_auth: Option<(u64, tao::window::Window, wry::WebView, String)> = None;
    let mut silent_gen: u64 = 0;
    let mut silent_waiters: Vec<tokio::sync::oneshot::Sender<Result<String, String>>> = Vec::new();
    let mut last_silent_ok: Option<Instant> = None;
    let mut last_silent_fail: Option<Instant> = None;
    let mut window_hidden_to_tray = false;
    let mut window_minimized = false;
    let mut webview_visible = true;
    let mut webview_low_memory = false;
    let mut ui_playing = false;
    let mut idle_gen: u64 = 0;
    let proxy_loop = event_loop.create_proxy();

    let boot_action = compute_idle_action(false, false, false);
    schedule_idle_check(&mut idle_gen, boot_action.delay_secs, &proxy_loop, &rt_handle);

    let proxy_bridge = event_loop.create_proxy();
    rt_handle.spawn(async move {
        while let Some(req) = cookie_refresh_rx.recv().await {
            if proxy_bridge
                .send_event(UserEvent::RequestSilentCookieRefresh(req))
                .is_err()
            {
                break;
            }
        }
    });

    event_loop.run(move |event, event_loop_target, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::Resized(_) | WindowEvent::Moved(_),
                window_id,
                ..
            } if window_id == main_window_id => {
                let is_min = window.is_minimized();
                if is_min && !window_minimized && !window_hidden_to_tray {
                    window_minimized = true;
                    let playing = ui_playing || state.audio_engine.is_active_playback();
                    let action = compute_idle_action(false, true, playing);
                    if let Some(ref mwv) = main_webview {
                        apply_webview_power_mode(
                            mwv,
                            action.webview_visible,
                            action.webview_low_memory,
                            &mut webview_visible,
                            &mut webview_low_memory,
                        );
                    }
                    if action.allow_idle_trim {
                        schedule_idle_check(&mut idle_gen, action.delay_secs, &proxy_loop, &rt_handle);
                    }
                } else if !is_min && window_minimized && !window_hidden_to_tray {
                    window_minimized = false;
                    let playing = ui_playing || state.audio_engine.is_active_playback();
                    let action = compute_idle_action(false, false, playing);
                    if let Some(ref mwv) = main_webview {
                        apply_webview_power_mode(
                            mwv,
                            action.webview_visible,
                            action.webview_low_memory,
                            &mut webview_visible,
                            &mut webview_low_memory,
                        );
                    }
                    if action.allow_idle_trim {
                        schedule_idle_check(&mut idle_gen, action.delay_secs, &proxy_loop, &rt_handle);
                    }
                }
                if !is_min {
                    capture_window_geometry(&window, &mut saved_geom);
                    if last_geom_save.elapsed() >= std::time::Duration::from_millis(500) {
                        save_window_geometry(&data_dir, &saved_geom);
                        last_geom_save = Instant::now();
                    }
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Focused(true),
                window_id,
                ..
            } if window_id == main_window_id => {
                if window_hidden_to_tray || window_minimized || !webview_visible || webview_low_memory {
                    window_hidden_to_tray = false;
                    window_minimized = false;
                    let playing = ui_playing || state.audio_engine.is_active_playback();
                    let action = compute_idle_action(false, false, playing);
                    if let Some(ref mwv) = main_webview {
                        apply_webview_power_mode(
                            mwv,
                            action.webview_visible,
                            action.webview_low_memory,
                            &mut webview_visible,
                            &mut webview_low_memory,
                        );
                    }
                    if action.allow_idle_trim {
                        schedule_idle_check(&mut idle_gen, action.delay_secs, &proxy_loop, &rt_handle);
                    }
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                window_id,
                ..
            } => {
                if window_id == main_window_id {
                    capture_window_geometry(&window, &mut saved_geom);
                    save_window_geometry(&data_dir, &saved_geom);
                    let _ = auth_popup.take();
                    if tray_icon.is_some() {
                        window_hidden_to_tray = true;
                        let playing = ui_playing || state.audio_engine.is_active_playback();
                        let action = compute_idle_action(true, window_minimized, playing);
                        if let Some(ref mwv) = main_webview {
                            apply_webview_power_mode(
                                mwv,
                                action.webview_visible,
                                action.webview_low_memory,
                                &mut webview_visible,
                                &mut webview_low_memory,
                            );
                        }
                        window.set_visible(false);
                        if action.allow_idle_trim {
                            schedule_idle_check(&mut idle_gen, action.delay_secs, &proxy_loop, &rt_handle);
                        }
                    } else {
                        brand_ctrl.shutdown();
                        let _ = auth_popup.take();
                        let _ = main_webview.take();
                        let _ = tray_icon.take();
                        let _ = smtc.take();
                        state.audio_engine.shutdown();
                        state.db.maintenance();
                        if let Some(runtime) = rt.take() {
                            runtime.shutdown_timeout(std::time::Duration::from_millis(300));
                        }
                        *control_flow = ControlFlow::Exit;
                    }
                } else if auth_popup.as_ref().is_some_and(|(w, _)| w.id() == window_id) {
                    let _ = auth_popup.take();
                    if let Some(ref mwv) = main_webview {
                        let script = js_dispatch_event("terminusm:auth-cancelled", &serde_json::json!({}));
                        let _ = mwv.evaluate_script(&script);
                    }
                }
            }
            Event::UserEvent(UserEvent::CloseWindow) => {
                capture_window_geometry(&window, &mut saved_geom);
                save_window_geometry(&data_dir, &saved_geom);
                let _ = auth_popup.take();
                if tray_icon.is_some() {
                    window_hidden_to_tray = true;
                    let playing = ui_playing || state.audio_engine.is_active_playback();
                    let action = compute_idle_action(true, window_minimized, playing);
                    if let Some(ref mwv) = main_webview {
                        apply_webview_power_mode(
                            mwv,
                            action.webview_visible,
                            action.webview_low_memory,
                            &mut webview_visible,
                            &mut webview_low_memory,
                        );
                    }
                    window.set_visible(false);
                    if action.allow_idle_trim {
                        schedule_idle_check(&mut idle_gen, action.delay_secs, &proxy_loop, &rt_handle);
                    }
                } else {
                    brand_ctrl.shutdown();
                    let _ = main_webview.take();
                    let _ = tray_icon.take();
                    let _ = smtc.take();
                    state.audio_engine.shutdown();
                    state.db.maintenance();
                    if let Some(runtime) = rt.take() {
                        runtime.shutdown_timeout(std::time::Duration::from_millis(300));
                    }
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(user_event) => match user_event {
                UserEvent::Minimize => {
                    window_minimized = true;
                    let playing = ui_playing || state.audio_engine.is_active_playback();
                    let action = compute_idle_action(window_hidden_to_tray, true, playing);
                    if let Some(ref mwv) = main_webview {
                        apply_webview_power_mode(
                            mwv,
                            action.webview_visible,
                            action.webview_low_memory,
                            &mut webview_visible,
                            &mut webview_low_memory,
                        );
                    }
                    window.set_minimized(true);
                    if action.allow_idle_trim {
                        schedule_idle_check(&mut idle_gen, action.delay_secs, &proxy_loop, &rt_handle);
                    }
                }
                UserEvent::IdleCheck(gen) => {
                    if gen != idle_gen {
                        return;
                    }
                    let playing = ui_playing || state.audio_engine.is_active_playback();
                    let action = compute_idle_action(window_hidden_to_tray, window_minimized, playing);
                    if !action.allow_idle_trim {
                        return;
                    }
                    state.audio_engine.enter_idle_trim();
                    let trim_children = action.trim_webview_children;
                    rt_handle.spawn_blocking(move || {
                        win_identity::trim_app_working_sets(trim_children);
                    });
                }
                UserEvent::Maximize => {
                    window.set_maximized(!window.is_maximized());
                    capture_window_geometry(&window, &mut saved_geom);
                    save_window_geometry(&data_dir, &saved_geom);
                }
                UserEvent::DragWindow => {
                    let _ = window.drag_window();
                }
                UserEvent::ResizeMove(x, y) => {
                    let scale = window.scale_factor();
                    let logical: LogicalSize<f64> = window.inner_size().to_logical(scale);
                    let hit = ResizeHit::from_logical(logical, x, y);
                    window.set_cursor_icon(hit.cursor());
                }
                UserEvent::ResizeDown(x, y) => {
                    let scale = window.scale_factor();
                    let logical: LogicalSize<f64> = window.inner_size().to_logical(scale);
                    ResizeHit::from_logical(logical, x, y).drag_resize(&window);
                }
                UserEvent::OpenDataDir => {
                    open_folder_in_explorer(&data_dir);
                }
                UserEvent::OpenThemesDir => {
                    open_folder_in_explorer(&data_dir.join("themes"));
                }
                UserEvent::OpenExternalUrl(target) => {
                    open_external_https_url(&target);
                }
                UserEvent::OpenGoogleLogin => {
                    if let Some((ref w, _)) = auth_popup {
                        w.set_focus();
                        return;
                    }
                    let Ok(auth_win) = WindowBuilder::new()
                        .with_title("Sign in with Google — TerminusM")
                        .with_inner_size(LogicalSize::new(520.0, 700.0))
                        .with_min_inner_size(LogicalSize::new(420.0, 540.0))
                        .with_window_icon(build_app_icon())
                        .build(event_loop_target)
                    else {
                        if let Some(ref mwv) = main_webview {
                            let script = js_dispatch_event(
                                "terminusm:auth-complete",
                                &serde_json::json!({ "ok": false, "error": "Unable to open Google Sign-In window." }),
                            );
                            let _ = mwv.evaluate_script(&script);
                        }
                        return;
                    };

                    let proxy_page = proxy_loop.clone();
                    let rt_page = rt_handle.clone();
                    let auth_builder = WebViewBuilder::with_web_context(&mut auth_web_context)
                        .with_background_color((15, 17, 23, 255))
                        .with_on_page_load_handler(move |load_event, url| {
                            if matches!(load_event, PageLoadEvent::Finished) && is_youtube_music_url(&url) {
                                let _ = proxy_page.send_event(UserEvent::CheckGoogleAuthCookies);
                                let proxy_delay = proxy_page.clone();
                                rt_page.spawn(async move {
                                    tokio::time::sleep(std::time::Duration::from_millis(700)).await;
                                    let _ = proxy_delay.send_event(UserEvent::CheckGoogleAuthCookies);
                                });
                            }
                        })
                        .with_url(GOOGLE_YTM_LOGIN_URL);

                    #[cfg(any(
                        target_os = "windows",
                        target_os = "macos",
                        target_os = "ios",
                        target_os = "android"
                    ))]
                    let auth_wv_res = auth_builder.build(&auth_win);
                    #[cfg(not(any(
                        target_os = "windows",
                        target_os = "macos",
                        target_os = "ios",
                        target_os = "android"
                    )))]
                    let auth_wv_res = {
                        use tao::platform::unix::WindowExtUnix;
                        use wry::WebViewBuilderExtUnix;
                        let vbox = auth_win.default_vbox().unwrap();
                        auth_builder.build_gtk(vbox)
                    };

                    match auth_wv_res {
                        Ok(auth_wv) => {
                            auth_popup = Some((auth_win, auth_wv));
                        }
                        Err(e) => {
                            if let Some(ref mwv) = main_webview {
                                let script = js_dispatch_event(
                                    "terminusm:auth-complete",
                                    &serde_json::json!({ "ok": false, "error": format!("Failed to launch Sign-In WebView: {e}") }),
                                );
                                let _ = mwv.evaluate_script(&script);
                            }
                        }
                    }
                }
                UserEvent::CheckGoogleAuthCookies => {
                    if auth_sync_in_flight {
                        return;
                    }
                    let Some((_, ref auth_wv)) = auth_popup else {
                        return;
                    };

                    let candidate = collect_ytm_cookie_header(auth_wv);
                    if extract_cookie_header(&candidate).is_err() {
                        return;
                    }

                    auth_sync_in_flight = true;
                    let _ = auth_popup.take();

                    if let Some(ref mwv) = main_webview {
                        let script = js_dispatch_event(
                            "terminusm:auth-progress",
                            &serde_json::json!({ "stage": "syncing" }),
                        );
                        let _ = mwv.evaluate_script(&script);
                    }

                    let st = state.clone();
                    let proxy_done = proxy_loop.clone();
                    rt_handle.spawn(async move {
                        let res = match complete_cookie_auth(&st, &candidate).await {
                            Ok((status, report)) => Ok(serde_json::json!({
                                "ok": true,
                                "authStatus": status,
                                "syncReport": report
                            })),
                            Err((_, msg)) => Err(msg),
                        };
                        let _ = proxy_done.send_event(UserEvent::GoogleAuthResult(res));
                    });
                }
                UserEvent::GoogleAuthResult(res) => {
                    auth_sync_in_flight = false;
                    if res.is_ok() {
                        last_silent_fail = None;
                        last_silent_ok = Some(Instant::now());
                    }
                    let payload = match res {
                        Ok(val) => val,
                        Err(err) => serde_json::json!({ "ok": false, "error": err }),
                    };
                    if let Some(ref mwv) = main_webview {
                        let script = js_dispatch_event("terminusm:auth-complete", &payload);
                        let _ = mwv.evaluate_script(&script);
                    }
                }
                UserEvent::RequestSilentCookieRefresh(req) => {
                    if auth_popup.is_some() {
                        let _ = req
                            .reply
                            .send(Err("Interactive sign-in is already open".to_string()));
                        return;
                    }
                    if !req.force {
                        if last_silent_ok
                            .is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(60))
                        {
                            if let Some(cookie) = state
                                .db
                                .load_auth()
                                .ok()
                                .filter(|a| a.mode == crate::models::AuthMode::Cookie)
                                .and_then(|a| a.cookie_header)
                                .filter(|c| extract_cookie_header(c).is_ok())
                            {
                                let _ = req.reply.send(Ok(cookie));
                                return;
                            }
                        }
                        if last_silent_fail
                            .is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(600))
                        {
                            let _ = req
                                .reply
                                .send(Err("Silent refresh cooldown active".to_string()));
                            return;
                        }
                    }

                    silent_waiters.push(req.reply);
                    if silent_auth.is_some() {
                        return;
                    }

                    silent_gen = silent_gen.wrapping_add(1);
                    let cur_gen = silent_gen;
                    let prev_cookie = state
                        .db
                        .load_auth()
                        .ok()
                        .filter(|a| a.mode == crate::models::AuthMode::Cookie)
                        .and_then(|a| a.cookie_header)
                        .unwrap_or_default();

                    let win_builder = WindowBuilder::new()
                        .with_visible(false)
                        .with_inner_size(LogicalSize::new(320.0, 240.0))
                        .with_title("TerminusM Session Refresh");
                    #[cfg(target_os = "windows")]
                    let win_builder = {
                        use tao::platform::windows::WindowBuilderExtWindows;
                        win_builder.with_skip_taskbar(true)
                    };

                    let Ok(swin) = win_builder.build(event_loop_target) else {
                        last_silent_fail = Some(Instant::now());
                        for w in silent_waiters.drain(..) {
                            let _ = w.send(Err("Unable to create background refresh window".to_string()));
                        }
                        return;
                    };

                    let proxy_page = proxy_loop.clone();
                    let rt_page = rt_handle.clone();
                    let sbuilder = WebViewBuilder::with_web_context(&mut auth_web_context)
                        .with_visible(false)
                        .with_on_page_load_handler(move |load_event, url| {
                            if !matches!(load_event, PageLoadEvent::Finished) {
                                return;
                            }
                            if is_youtube_music_url(&url) {
                                for (attempt, delay_ms) in [(1u8, 1200u64), (2u8, 3200u64), (3u8, 6000u64)] {
                                    let p = proxy_page.clone();
                                    rt_page.spawn(async move {
                                        tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
                                        let _ = p.send_event(UserEvent::CheckSilentAuthCookies {
                                            gen: cur_gen,
                                            attempt,
                                        });
                                    });
                                }
                            } else if is_google_interactive_login_url(&url) {
                                let p = proxy_page.clone();
                                rt_page.spawn(async move {
                                    tokio::time::sleep(std::time::Duration::from_millis(2500)).await;
                                    let _ = p.send_event(UserEvent::SilentAuthInteractiveDetected(cur_gen));
                                });
                            }
                        })
                        .with_url(YOUTUBE_MUSIC_HOME_URL);

                    #[cfg(any(
                        target_os = "windows",
                        target_os = "macos",
                        target_os = "ios",
                        target_os = "android"
                    ))]
                    let swv_res = sbuilder.build(&swin);
                    #[cfg(not(any(
                        target_os = "windows",
                        target_os = "macos",
                        target_os = "ios",
                        target_os = "android"
                    )))]
                    let swv_res = {
                        use tao::platform::unix::WindowExtUnix;
                        use wry::WebViewBuilderExtUnix;
                        let vbox = swin.default_vbox().unwrap();
                        sbuilder.build_gtk(vbox)
                    };

                    match swv_res {
                        Ok(swv) => {
                            let proxy_to = proxy_loop.clone();
                            rt_handle.spawn(async move {
                                tokio::time::sleep(std::time::Duration::from_secs(16)).await;
                                let _ = proxy_to.send_event(UserEvent::SilentAuthTimeout(cur_gen));
                            });
                            silent_auth = Some((cur_gen, swin, swv, prev_cookie));
                        }
                        Err(e) => {
                            last_silent_fail = Some(Instant::now());
                            for w in silent_waiters.drain(..) {
                                let _ = w.send(Err(format!("Failed to launch background WebView: {e}")));
                            }
                        }
                    }
                }
                UserEvent::CheckSilentAuthCookies { gen, attempt } => {
                    let Some((active_gen, _, ref swv, ref prev_cookie)) = silent_auth else {
                        return;
                    };
                    if active_gen != gen {
                        return;
                    }
                    let candidate = collect_ytm_cookie_header(swv);
                    if extract_cookie_header(&candidate).is_ok()
                        && (attempt >= 3
                            || ytmusic::auth::has_rotated_auth_cookies(prev_cookie, &candidate))
                    {
                        let _ = silent_auth.take();
                        last_silent_ok = Some(Instant::now());
                        last_silent_fail = None;
                        let _ = state.db.update_cookie_header(&candidate);
                        let _ = state.db.set_session_expired(false);
                        for w in silent_waiters.drain(..) {
                            let _ = w.send(Ok(candidate.clone()));
                        }
                        let proxy_ui = proxy_loop.clone();
                        rt_handle.spawn(async move {
                            tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                            let _ = proxy_ui.send_event(UserEvent::NotifyAuthRefreshed);
                        });
                    }
                }
                UserEvent::SilentAuthInteractiveDetected(gen) => {
                    let still_interactive = match silent_auth {
                        Some((active_gen, _, ref swv, _)) if active_gen == gen => swv
                            .url()
                            .ok()
                            .is_some_and(|u| is_google_interactive_login_url(&u)),
                        _ => false,
                    };
                    if still_interactive {
                        let _ = silent_auth.take();
                        last_silent_fail = Some(Instant::now());
                        for w in silent_waiters.drain(..) {
                            let _ = w.send(Err("Google requires interactive sign-in".to_string()));
                        }
                    }
                }
                UserEvent::SilentAuthTimeout(gen) => {
                    let matches_gen = matches!(silent_auth, Some((active_gen, _, _, _)) if active_gen == gen);
                    if matches_gen {
                        let _ = silent_auth.take();
                        last_silent_fail = Some(Instant::now());
                        for w in silent_waiters.drain(..) {
                            let _ = w.send(Err("Silent session refresh timed out".to_string()));
                        }
                    }
                }
                UserEvent::NotifyAuthRefreshed => {
                    if let Some(ref mwv) = main_webview {
                        let script = js_dispatch_event(
                            "terminusm:auth-refreshed",
                            &serde_json::json!({ "ok": true }),
                        );
                        let _ = mwv.evaluate_script(&script);
                    }
                }
                UserEvent::TrayIcon(ev) => match ev {
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                    | TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    } => {
                        window_hidden_to_tray = false;
                        window_minimized = false;
                        let playing = ui_playing || state.audio_engine.is_active_playback();
                        let action = compute_idle_action(false, false, playing);
                        if let Some(ref mwv) = main_webview {
                            apply_webview_power_mode(
                                mwv,
                                action.webview_visible,
                                action.webview_low_memory,
                                &mut webview_visible,
                                &mut webview_low_memory,
                            );
                        }
                        restore_main_window(&window);
                        if action.allow_idle_trim {
                            schedule_idle_check(&mut idle_gen, action.delay_secs, &proxy_loop, &rt_handle);
                        }
                    }
                    _ => {}
                },
                UserEvent::TrayMenu(ev) => {
                    if ev.id == open_id {
                        window_hidden_to_tray = false;
                        window_minimized = false;
                        let playing = ui_playing || state.audio_engine.is_active_playback();
                        let action = compute_idle_action(false, false, playing);
                        if let Some(ref mwv) = main_webview {
                            apply_webview_power_mode(
                                mwv,
                                action.webview_visible,
                                action.webview_low_memory,
                                &mut webview_visible,
                                &mut webview_low_memory,
                            );
                        }
                        restore_main_window(&window);
                        if action.allow_idle_trim {
                            schedule_idle_check(&mut idle_gen, action.delay_secs, &proxy_loop, &rt_handle);
                        }
                    } else if ev.id == play_pause_id {
                        if let Some(ref mwv) = main_webview {
                            let script =
                                js_dispatch_event("terminusm:tray-cmd", &serde_json::json!("toggle"));
                            let _ = mwv.evaluate_script(&script);
                        }
                    } else if ev.id == next_id {
                        if let Some(ref mwv) = main_webview {
                            let script =
                                js_dispatch_event("terminusm:tray-cmd", &serde_json::json!("next"));
                            let _ = mwv.evaluate_script(&script);
                        }
                    } else if ev.id == prev_id {
                        if let Some(ref mwv) = main_webview {
                            let script =
                                js_dispatch_event("terminusm:tray-cmd", &serde_json::json!("prev"));
                            let _ = mwv.evaluate_script(&script);
                        }
                    } else if ev.id == quit_id {
                        capture_window_geometry(&window, &mut saved_geom);
                        save_window_geometry(&data_dir, &saved_geom);
                        brand_ctrl.shutdown();
                        let _ = silent_auth.take();
                        silent_waiters.clear();
                        let _ = auth_popup.take();
                        let _ = main_webview.take();
                        let _ = tray_icon.take();
                        let _ = smtc.take();
                        state.audio_engine.shutdown();
                        state.db.maintenance();
                        if let Some(runtime) = rt.take() {
                            runtime.shutdown_timeout(std::time::Duration::from_millis(300));
                        }
                        *control_flow = ControlFlow::Exit;
                    }
                }
                UserEvent::UpdateTrayTooltip(raw) => {
                    if let Some(ref tray) = tray_icon {
                        let _ = tray.set_tooltip(Some(sanitize_tray_tooltip(&raw)));
                    }
                }
                UserEvent::MediaCommand(cmd) => {
                    if let Some(ref mwv) = main_webview {
                        let script = js_dispatch_event("terminusm:tray-cmd", &serde_json::json!(cmd));
                        let _ = mwv.evaluate_script(&script);
                    }
                }
                UserEvent::UpdateSmtcMeta(meta) => {
                    if let Some(ref mut s) = smtc {
                        s.set_metadata(&meta);
                    }
                }
                UserEvent::UpdateSmtcPlayback(pb) => {
                    let now_playing = pb.state == "playing" || state.audio_engine.is_active_playback();
                    ui_playing = now_playing;
                    brand_ctrl.notify_playback_active(now_playing);
                    let action = compute_idle_action(window_hidden_to_tray, window_minimized, now_playing);
                    if action.allow_idle_trim {
                        schedule_idle_check(&mut idle_gen, action.delay_secs, &proxy_loop, &rt_handle);
                    } else {
                        idle_gen = idle_gen.wrapping_add(1);
                    }
                    if let Some(ref mut s) = smtc {
                        s.set_playback(&pb);
                    }
                }
                UserEvent::QuitApp => {
                    capture_window_geometry(&window, &mut saved_geom);
                    save_window_geometry(&data_dir, &saved_geom);
                    brand_ctrl.shutdown();
                    let _ = silent_auth.take();
                    silent_waiters.clear();
                    let _ = auth_popup.take();
                    let _ = main_webview.take();
                    let _ = tray_icon.take();
                    let _ = smtc.take();
                    state.audio_engine.shutdown();
                    state.db.maintenance();
                    if let Some(runtime) = rt.take() {
                        runtime.shutdown_timeout(std::time::Duration::from_millis(300));
                    }
                    *control_flow = ControlFlow::Exit;
                }
                UserEvent::CloseWindow => {}
            },
            _ => {}
        }
    });
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();
    if !cli.web {
        if let Some(wait_pid) = cli.wait_pid {
            win_identity::wait_for_process_exit(wait_pid, std::time::Duration::from_secs(10));
        }
        updater::cleanup_old_binary();
    }
    let _single_instance = if !cli.web {
        match win_identity::acquire_single_instance_or_focus() {
            Some(guard) => Some(guard),
            None => return,
        }
    } else {
        None
    };
    let _job_guard = if !cli.web {
        win_identity::attach_kill_on_close_job()
    } else {
        None
    };

    let data_dir = resolve_data_dir(cli.data_dir);
    let db_path = data_dir.join("terminusm.db");
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    let db = Arc::new(Database::open(&db_path).expect("Failed to open TerminusM SQLite database"));
    let ytm = YtMusicClient::new();
    let stream_resolver = Arc::new(StreamResolver::new(ytm.http.clone(), &data_dir));
    let audio_engine = Arc::new(audio::NativeAudioEngine::new(
        stream_resolver.clone(),
        db.clone(),
        rt.handle().clone(),
    ));
    let (cookie_refresh_tx, cookie_refresh_rx) = if cli.web {
        (None, None)
    } else {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        (Some(tx), Some(rx))
    };
    let updater = Arc::new(updater::AppUpdater::new());
    let initial_session = db.load_playback_session();
    let state = AppState {
        db,
        ytm,
        stream_resolver,
        audio_engine,
        updater,
        home_cache: Arc::new(RwLock::new(None)),
        playback_session: Arc::new(RwLock::new(initial_session)),
        browser_oauth: Arc::new(RwLock::new(BrowserOAuthState::default())),
        cookie_refresh_tx,
        data_dir: data_dir.clone(),
    };

    spawn_home_warmup(&rt, &state);
    let router = build_router(state.clone());

    if cli.web {
        let port = cli.port.unwrap_or(1420);
        rt.block_on(async move {
            let addr = SocketAddr::from(([127, 0, 0, 1], port));
            let listener = TcpListener::bind(addr).await.expect("bind HTTP port");
            let local_addr = listener.local_addr().unwrap();
            tracing::info!("TerminusM web server listening on http://{local_addr}");
            println!("TERMINUSM_READY http://{local_addr}");
            axum::serve(listener, router).await.expect("axum serve");
        });
        return;
    }

    // Native desktop mode: zero console window, zero TCP server (pure in-process custom protocol)
    let icon_path = win_identity::init_app_identity(&data_dir);
    launch_desktop_window(
        router,
        state,
        rt,
        data_dir,
        icon_path,
        cookie_refresh_rx.expect("desktop cookie refresh rx"),
    );
}

#[cfg(test)]
mod tests {
    use super::{
        build_app_icon, build_cookie_header_from_pairs, build_tray_icon,
        compute_default_window_geometry, compute_idle_action, is_google_interactive_login_url,
        is_youtube_music_url, load_window_geometry, normalize_custom_protocol_path,
        sanitize_tray_tooltip, save_window_geometry, MonitorRect, WindowGeometry,
    };

    #[test]
    fn normalizes_custom_protocol_uri_to_router_path() {
        let uri: wry::http::Uri = "terminusm://localhost/api/search?q=lofi&filter=songs"
            .parse()
            .unwrap();
        assert_eq!(
            normalize_custom_protocol_path(&uri),
            "/api/search?q=lofi&filter=songs"
        );

        let root_uri: wry::http::Uri = "terminusm://localhost/".parse().unwrap();
        assert_eq!(normalize_custom_protocol_path(&root_uri), "/");
    }

    #[test]
    fn builds_valid_rgba_app_icon() {
        assert!(build_app_icon().is_some());
        assert!(build_tray_icon().is_some());
    }

    #[test]
    fn sanitizes_and_truncates_tray_tooltip() {
        assert_eq!(sanitize_tray_tooltip("   \n\t "), "TerminusM");
        assert_eq!(
            sanitize_tray_tooltip("TerminusM · Playing:\n  Track   Title "),
            "TerminusM · Playing: Track Title"
        );
        let long = "a".repeat(200);
        let clamped = sanitize_tray_tooltip(&long);
        assert_eq!(clamped.chars().count(), 120);
        assert!(clamped.ends_with('…'));
    }

    #[test]
    fn detects_youtube_music_redirect_urls() {
        assert!(is_youtube_music_url("https://music.youtube.com/"));
        assert!(is_youtube_music_url("https://music.youtube.com/library"));
        assert!(!is_youtube_music_url("https://accounts.google.com/ServiceLogin"));
        assert!(!is_youtube_music_url("https://www.youtube.com/"));
    }

    #[test]
    fn distinguishes_interactive_google_login_from_rotate_cookies() {
        assert!(is_google_interactive_login_url(
            "https://accounts.google.com/v3/signin/identifier?continue=https%3A%2F%2Fmusic.youtube.com"
        ));
        assert!(is_google_interactive_login_url(
            "https://accounts.google.com/ServiceLogin?service=youtube"
        ));
        assert!(is_google_interactive_login_url(
            "https://accounts.google.com/AccountChooser/signinchooser"
        ));
        assert!(is_google_interactive_login_url(
            "https://accounts.google.com/signin/v2/challenge/pwd"
        ));
        assert!(!is_google_interactive_login_url(
            "https://accounts.google.com/RotateCookiesPage?og_pid=67"
        ));
        assert!(!is_google_interactive_login_url(
            "https://accounts.google.com/RotateCookies"
        ));
        assert!(!is_google_interactive_login_url(
            "https://accounts.google.com/CheckCookie"
        ));
        assert!(!is_google_interactive_login_url(
            "https://accounts.google.com/PassiveLogin"
        ));
        assert!(!is_google_interactive_login_url("https://music.youtube.com/"));
    }

    #[test]
    fn builds_deduplicated_cookie_header_from_pairs() {
        let pairs = vec![
            ("SAPISID".to_string(), "old".to_string()),
            ("__Secure-3PAPISID".to_string(), "abc123".to_string()),
            ("SAPISID".to_string(), "fresh_sapisid".to_string()),
            ("EMPTY".to_string(), "   ".to_string()),
        ];
        let header = build_cookie_header_from_pairs(&pairs);
        assert!(header.contains("SAPISID=fresh_sapisid"));
        assert!(!header.contains("SAPISID=old"));
        assert!(header.contains("__Secure-3PAPISID=abc123"));
        assert!(!header.contains("EMPTY="));
    }

    #[test]
    fn runtime_shutdown_timeout_never_hangs_on_blocking_task() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.spawn_blocking(|| {
            std::thread::sleep(std::time::Duration::from_secs(10));
        });
        let started = std::time::Instant::now();
        rt.shutdown_timeout(std::time::Duration::from_millis(120));
        assert!(started.elapsed() < std::time::Duration::from_millis(800));
    }

    #[test]
    fn window_geometry_clamps_to_small_and_ultrawide_monitors() {
        let fallback = compute_default_window_geometry(None);
        assert_eq!(fallback.width, 1600.0);
        assert_eq!(fallback.height, 960.0);
        assert_eq!(fallback.x, None);
        assert_eq!(fallback.y, None);

        let laptop = MonitorRect {
            x: 0,
            y: 0,
            width: 1366,
            height: 768,
            scale_factor: 1.0,
        };
        let g_laptop = compute_default_window_geometry(Some(&laptop));
        assert!(g_laptop.width <= 1366.0 * 0.88 + 0.1 && g_laptop.width >= 900.0);
        assert!(g_laptop.height <= 768.0 * 0.86 + 0.1 && g_laptop.height >= 620.0);
        assert!(g_laptop.x.unwrap() >= 0 && g_laptop.y.unwrap() >= 0);

        let ultrawide = MonitorRect {
            x: 0,
            y: 0,
            width: 3440,
            height: 1440,
            scale_factor: 1.0,
        };
        let g_wide = compute_default_window_geometry(Some(&ultrawide));
        assert_eq!(g_wide.width, 1600.0);
        assert_eq!(g_wide.height, 960.0);
        assert_eq!(g_wide.x, Some((3440 - 1600) / 2));
        assert_eq!(g_wide.y, Some((1440 - 960) / 2));
    }

    #[test]
    fn window_geometry_roundtrip_and_offscreen_position_guard() {
        let tmp = std::env::temp_dir().join(format!(
            "terminusm_wingeom_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&tmp).unwrap();
        let monitors = vec![MonitorRect {
            x: 0,
            y: 0,
            width: 2560,
            height: 1440,
            scale_factor: 1.0,
        }];

        let valid = WindowGeometry {
            width: 1720.0,
            height: 980.0,
            x: Some(420),
            y: Some(180),
            maximized: false,
        };
        save_window_geometry(&tmp, &valid);
        assert_eq!(load_window_geometry(&tmp, &monitors), Some(valid));

        let offscreen = WindowGeometry {
            width: 1600.0,
            height: 960.0,
            x: Some(-32000),
            y: Some(-32000),
            maximized: false,
        };
        save_window_geometry(&tmp, &offscreen);
        let loaded = load_window_geometry(&tmp, &monitors).unwrap();
        assert_eq!(loaded.width, 1600.0);
        assert_eq!(loaded.height, 960.0);
        assert_eq!(loaded.x, None);
        assert_eq!(loaded.y, None);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn idle_power_action_never_trims_while_playing() {
        let tray_playing = compute_idle_action(true, false, true);
        assert!(!tray_playing.webview_visible);
        assert!(tray_playing.webview_low_memory);
        assert!(!tray_playing.allow_idle_trim);
        assert!(!tray_playing.trim_webview_children);

        let tray_paused = compute_idle_action(true, false, false);
        assert!(!tray_paused.webview_visible);
        assert!(tray_paused.webview_low_memory);
        assert!(tray_paused.allow_idle_trim);
        assert!(tray_paused.trim_webview_children);
        assert_eq!(tray_paused.delay_secs, 20);

        let min_paused = compute_idle_action(false, true, false);
        assert!(min_paused.webview_visible);
        assert!(min_paused.webview_low_memory);
        assert!(min_paused.allow_idle_trim);
        assert!(min_paused.trim_webview_children);
        assert_eq!(min_paused.delay_secs, 25);

        let vis_paused = compute_idle_action(false, false, false);
        assert!(vis_paused.webview_visible);
        assert!(!vis_paused.webview_low_memory);
        assert!(vis_paused.allow_idle_trim);
        assert!(!vis_paused.trim_webview_children);
        assert_eq!(vis_paused.delay_secs, 45);

        let vis_playing = compute_idle_action(false, false, true);
        assert!(vis_playing.webview_visible);
        assert!(!vis_playing.webview_low_memory);
        assert!(!vis_playing.allow_idle_trim);
    }
}
