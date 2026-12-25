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
#[command(name = "TerminusM", about = "Pure Rust YouTube Music desktop player")]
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

#[derive(Debug)]
enum UserEvent {
    Minimize,
    Maximize,
    DragWindow,
    CloseWindow,
    ResizeMove(i32, i32),
    ResizeDown(i32, i32),
    OpenGoogleLogin,
    CheckGoogleAuthCookies,
    GoogleAuthResult(Result<serde_json::Value, String>),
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

fn launch_desktop_window(
    router: axum::Router,
    state: AppState,
    rt: tokio::runtime::Runtime,
    data_dir: PathBuf,
    icon_path: PathBuf,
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

    let window = WindowBuilder::new()
        .with_title("TerminusM")
        .with_decorations(false)
        .with_inner_size(LogicalSize::new(1380.0, 880.0))
        .with_min_inner_size(LogicalSize::new(900.0, 620.0))
        .with_window_icon(build_app_icon())
        .build(&event_loop)
        .expect("Failed to create TerminusM window");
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
    win_identity::spawn_volume_mixer_brander(icon_path);
    let mut auth_popup: Option<(tao::window::Window, wry::WebView)> = None;
    let mut auth_sync_in_flight = false;
    let proxy_loop = event_loop.create_proxy();

    event_loop.run(move |event, event_loop_target, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                window_id,
                ..
            } => {
                if window_id == main_window_id {
                    let _ = auth_popup.take();
                    if tray_icon.is_some() {
                        window.set_visible(false);
                    } else {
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
                let _ = auth_popup.take();
                if tray_icon.is_some() {
                    window.set_visible(false);
                } else {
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
                UserEvent::Minimize => window.set_minimized(true),
                UserEvent::Maximize => window.set_maximized(!window.is_maximized()),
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

                    let mut pairs: Vec<(String, String)> = Vec::new();
                    for target in ["https://youtube.com", "https://music.youtube.com"] {
                        if let Ok(cookies) = auth_wv.cookies_for_url(target) {
                            for c in cookies {
                                pairs.push((c.name().to_string(), c.value().to_string()));
                            }
                        }
                    }

                    let candidate = build_cookie_header_from_pairs(&pairs);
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
                    let payload = match res {
                        Ok(val) => val,
                        Err(err) => serde_json::json!({ "ok": false, "error": err }),
                    };
                    if let Some(ref mwv) = main_webview {
                        let script = js_dispatch_event("terminusm:auth-complete", &payload);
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
                    } => restore_main_window(&window),
                    _ => {}
                },
                UserEvent::TrayMenu(ev) => {
                    if ev.id == open_id {
                        restore_main_window(&window);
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
                    if let Some(ref mut s) = smtc {
                        s.set_playback(&pb);
                    }
                }
                UserEvent::QuitApp => {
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
    launch_desktop_window(router, state, rt, data_dir, icon_path);
}

#[cfg(test)]
mod tests {
    use super::{
        build_app_icon, build_cookie_header_from_pairs, build_tray_icon, is_youtube_music_url,
        normalize_custom_protocol_path, sanitize_tray_tooltip,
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
}
