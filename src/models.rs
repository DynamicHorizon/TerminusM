use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ArtistRef {
    pub name: String,
    pub browse_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AlbumRef {
    pub title: String,
    pub browse_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub video_id: String,
    pub title: String,
    pub artists: Vec<ArtistRef>,
    pub album: Option<AlbumRef>,
    pub duration: Option<String>,
    pub duration_seconds: Option<u64>,
    pub thumbnail: Option<String>,
    pub is_explicit: bool,
    pub set_video_id: Option<String>,
    pub feedback_token: Option<String>,
    pub liked: bool,
    #[serde(default)]
    pub play_count: u64,
    #[serde(default)]
    pub is_offline: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub global_plays: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioMeta {
    pub format_id: String,
    pub codec: String,
    pub bitrate_kbps: u32,
    pub sample_rate: u32,
    pub channels: u8,
    pub container: String,
    pub file_size: u64,
    pub is_offline: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub global_plays: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loudness_db: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfflineTrack {
    pub track: Track,
    pub meta: AudioMeta,
    pub downloaded_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Album {
    pub browse_id: String,
    pub title: String,
    pub artists: Vec<ArtistRef>,
    pub year: Option<String>,
    pub album_type: Option<String>,
    pub thumbnail: Option<String>,
    pub saved: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Artist {
    pub browse_id: String,
    pub name: String,
    pub subscribers: Option<String>,
    pub thumbnail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub playlist_id: String,
    pub browse_id: String,
    pub title: String,
    pub author: Option<String>,
    pub track_count: Option<String>,
    pub thumbnail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ShelfItem {
    Track { track: Track },
    Album { album: Album },
    Playlist { playlist: Playlist },
    Artist { artist: Artist },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeShelf {
    pub title: String,
    pub strapline: Option<String>,
    pub items: Vec<ShelfItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResults {
    pub query: String,
    pub filter: String,
    pub top_result: Option<ShelfItem>,
    pub songs: Vec<Track>,
    pub videos: Vec<Track>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
    pub playlists: Vec<Playlist>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumDetail {
    pub browse_id: String,
    pub title: String,
    pub artists: Vec<ArtistRef>,
    pub year: Option<String>,
    pub album_type: Option<String>,
    pub description: Option<String>,
    pub duration: Option<String>,
    pub track_count: Option<String>,
    pub thumbnail: Option<String>,
    pub playlist_id: Option<String>,
    pub saved: bool,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistDetail {
    pub browse_id: String,
    pub name: String,
    pub description: Option<String>,
    pub subscribers: Option<String>,
    pub thumbnail: Option<String>,
    pub top_songs: Vec<Track>,
    pub albums: Vec<Album>,
    pub singles: Vec<Album>,
    pub related: Vec<Artist>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistDetail {
    pub browse_id: String,
    pub playlist_id: String,
    pub title: String,
    pub author: Option<String>,
    pub description: Option<String>,
    pub track_count: Option<String>,
    pub duration: Option<String>,
    pub thumbnail: Option<String>,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchQueue {
    pub playlist_id: Option<String>,
    pub lyrics_browse_id: Option<String>,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsResult {
    pub lyrics: Option<String>,
    pub source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AuthMode {
    None,
    Cookie,
    OAuth,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthStatus {
    pub connected: bool,
    pub mode: AuthMode,
    pub account_name: Option<String>,
    pub account_handle: Option<String>,
    pub account_avatar: Option<String>,
    pub last_synced_at: Option<String>,
    pub liked_count: usize,
    pub albums_count: usize,
    pub playlists_count: usize,
    #[serde(default)]
    pub session_expired: bool,
    #[serde(default)]
    pub oauth_configured: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oauth_client_id_hint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_data_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySnapshot {
    pub liked_songs: Vec<Track>,
    pub saved_albums: Vec<Album>,
    pub playlists: Vec<Playlist>,
    pub recent_history: Vec<Track>,
    pub offline_tracks: Vec<OfflineTrack>,
    pub offline_total_bytes: u64,
    pub scrobble_enabled: bool,
    pub auth_status: AuthStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    pub liked_synced: usize,
    pub albums_synced: usize,
    pub playlists_synced: usize,
    pub history_synced: usize,
    pub synced_at: String,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CookieAuthPayload {
    pub raw_input: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OAuthPayload {
    pub access_token: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OAuthConfigPayload {
    pub client_id: String,
    #[serde(default)]
    pub client_secret: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserOAuthStatus {
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auth_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auth_status: Option<AuthStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sync_report: Option<SyncReport>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LikePayload {
    pub track: Track,
    pub liked: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveAlbumPayload {
    pub album: Album,
    pub saved: bool,
    #[serde(default)]
    pub playlist_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRequest {
    pub track: Track,
    #[serde(default = "default_dl_format")]
    pub format: String, // "best" | "flac"
}

fn default_dl_format() -> String {
    "best".to_string()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackReportPayload {
    pub track: Track,
    #[serde(default)]
    pub watch_seconds: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScrobbleSettingPayload {
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeTokens {
    pub bg_ground: String,
    pub bg_rail: String,
    pub bg_surface: String,
    pub bg_surface_hover: String,
    pub bg_inset: String,
    pub ink_primary: String,
    pub ink_secondary: String,
    pub ink_muted: String,
    pub accent: String,
    pub accent_hover: String,
    pub accent_contrast: String,
    pub ok: String,
    pub err: String,
}

fn default_radius() -> String {
    "balanced".to_string()
}

fn default_density() -> String {
    "comfortable".to_string()
}

fn default_font_sans() -> String {
    "default".to_string()
}

fn default_ambient_strength() -> f32 {
    1.0
}

fn default_schema_version() -> u32 {
    1
}

fn default_theme_mode() -> String {
    "dark".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeStyle {
    #[serde(default = "default_radius")]
    pub radius: String,
    #[serde(default = "default_density")]
    pub density: String,
    #[serde(default = "default_font_sans")]
    pub font_sans: String,
    #[serde(default = "default_ambient_strength")]
    pub ambient_strength: f32,
    #[serde(default)]
    pub backdrop_gradient: String,
}

impl Default for ThemeStyle {
    fn default() -> Self {
        Self {
            radius: default_radius(),
            density: default_density(),
            font_sans: default_font_sans(),
            ambient_strength: default_ambient_strength(),
            backdrop_gradient: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomTheme {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default = "default_theme_mode")]
    pub mode: String,
    pub tokens: ThemeTokens,
    #[serde(default)]
    pub style: ThemeStyle,
    #[serde(default)]
    pub custom_css: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemesSnapshot {
    pub active_theme_id: String,
    pub themes_dir: String,
    pub custom_themes: Vec<CustomTheme>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveThemePayload {
    pub theme_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChangelogSection {
    pub kind: String, // "added" | "improved" | "fixed" | "notes"
    pub title: String,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhatsNewNotice {
    pub version: String,
    pub notes: String,
    #[serde(default)]
    pub sections: Vec<ChangelogSection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub platform: String,
    pub data_dir: String,
    pub themes_dir: String,
    pub update_source: String,
    #[serde(default)]
    pub default_update_source: String,
    pub update_channel: String,
    pub auto_check_updates: bool,
    pub last_checked_at: Option<String>,
    #[serde(default)]
    pub private_auth_active: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whats_new: Option<WhatsNewNotice>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateConfigPayload {
    pub update_source: String,
    pub update_channel: String,
    pub auto_check_updates: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckUpdatePayload {
    #[serde(default)]
    pub source_override: Option<String>,
    #[serde(default)]
    pub channel_override: Option<String>,
    #[serde(default)]
    pub force: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub status: String,
    pub current_version: String,
    pub latest_version: Option<String>,
    pub release_url: Option<String>,
    pub release_notes: Option<String>,
    pub published_at: Option<String>,
    pub message: String,
    pub checked_at: String,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub sections: Vec<ChangelogSection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_api_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_size: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checksum_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checksum_api_url: Option<String>,
    #[serde(default)]
    pub can_self_replace: bool,
    #[serde(default)]
    pub private_auth_active: bool,
    #[serde(default)]
    pub from_cache: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadUpdatePayload {
    pub version: String,
    #[serde(default)]
    pub asset_url: Option<String>,
    #[serde(default)]
    pub asset_api_url: Option<String>,
    #[serde(default)]
    pub asset_name: Option<String>,
    #[serde(default)]
    pub asset_size: Option<u64>,
    #[serde(default)]
    pub checksum_url: Option<String>,
    #[serde(default)]
    pub checksum_api_url: Option<String>,
    #[serde(default)]
    pub release_notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInstallState {
    pub stage: String, // "idle" | "downloading" | "verifying" | "ready" | "applying" | "error"
    pub target_version: Option<String>,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub progress_pct: f32,
    pub speed_bps: u64,
    pub verified: bool,
    pub sha256: Option<String>,
    pub can_self_replace: bool,
    pub message: String,
    pub error: Option<String>,
}

impl Default for UpdateInstallState {
    fn default() -> Self {
        Self {
            stage: "idle".to_string(),
            target_version: None,
            downloaded_bytes: 0,
            total_bytes: 0,
            progress_pct: 0.0,
            speed_bps: 0,
            verified: false,
            sha256: None,
            can_self_replace: false,
            message: String::new(),
            error: None,
        }
    }
}

fn default_repeat_mode() -> String {
    "off".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackSession {
    pub queue: Vec<Track>,
    pub queue_index: usize,
    #[serde(default)]
    pub position_seconds: f64,
    #[serde(default)]
    pub duration_seconds: f64,
    #[serde(default)]
    pub shuffle: bool,
    #[serde(default = "default_repeat_mode")]
    pub repeat: String,
    #[serde(default)]
    pub saved_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackSessionEnvelope {
    pub session: Option<PlaybackSession>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputDeviceInfo {
    pub form_factor: String,
    pub device_name: String,
    pub platform: String,
    #[serde(default)]
    pub endpoint_id: String,
    #[serde(default)]
    pub connection_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hardware_vendor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usb_vid_pid: Option<String>,
    #[serde(default)]
    pub apo_vendors: Vec<String>,
    #[serde(default)]
    pub has_efx_oem_apo: bool,
    #[serde(default)]
    pub sysfx_enabled: bool,
}

impl Default for OutputDeviceInfo {
    fn default() -> Self {
        Self {
            form_factor: "unknown".to_string(),
            device_name: "Default Audio Output".to_string(),
            platform: std::env::consts::OS.to_string(),
            endpoint_id: String::new(),
            connection_type: "unknown".to_string(),
            hardware_vendor: None,
            usb_vid_pid: None,
            apo_vendors: Vec::new(),
            has_efx_oem_apo: false,
            sysfx_enabled: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MirFeatures {
    pub sub: f64,
    pub bass: f64,
    pub low_mid: f64,
    pub vocal: f64,
    pub presence: f64,
    pub brilliance: f64,
    pub air: f64,
    pub spectral_tilt: f64,
    pub crest_factor: f64,
    pub transient_flux: f64,
    pub vocal_mid_ratio: f64,
    #[serde(default)]
    pub vocal_center_contrast: f64,
    #[serde(default)]
    pub vocal_syllabic_mod: f64,
    #[serde(default)]
    pub spectral_flatness: f64,
    #[serde(default)]
    pub harmonic_ratio: f64,
    #[serde(default)]
    pub tempo_pulse: f64,
    pub stereo_width: f64,
    pub sample_confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoEqBand {
    pub freq: f64,
    pub gain_db: f64,
    pub q: f64,
}

fn default_taste_preset() -> String {
    "harman".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonalTasteProfile {
    #[serde(default = "default_taste_preset")]
    pub preset: String,
    #[serde(default)]
    pub bass_bias_db: f64,
    #[serde(default)]
    pub vocal_bias_db: f64,
    #[serde(default)]
    pub treble_tilt_db: f64,
    #[serde(default)]
    pub stage_bias: f64,
    #[serde(default)]
    pub calibrated: bool,
}

impl Default for PersonalTasteProfile {
    fn default() -> Self {
        Self {
            preset: default_taste_preset(),
            bass_bias_db: 0.0,
            vocal_bias_db: 0.0,
            treble_tilt_db: 0.0,
            stage_bias: 0.0,
            calibrated: false,
        }
    }
}

fn default_dsp_engine_style() -> String {
    "studio".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoProfileRequest {
    pub features: MirFeatures,
    #[serde(default)]
    pub loudness_db: Option<f64>,
    #[serde(default)]
    pub output_mode: String,
    #[serde(default)]
    pub intensity: String,
    #[serde(default = "default_dsp_engine_style")]
    pub dsp_engine_style: String,
    #[serde(default)]
    pub taste: PersonalTasteProfile,
    #[serde(default)]
    pub track_title: Option<String>,
    #[serde(default)]
    pub artist_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackSignature {
    pub bass: f64,
    pub vocal: f64,
    pub dynamics: f64,
    pub energy: f64,
    pub width: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoDspProfile {
    pub archetype: String,
    pub label: String,
    pub short_label: String,
    pub output_resolved: String,
    pub eq_gains: [f64; 10],
    pub width: f64,
    pub side_air_db: f64,
    pub sub_punch: f64,
    pub air_silk: f64,
    pub ambience: f64,
    pub pre_delay_ms: f64,
    pub crossfeed: f64,
    pub sub_hpf_hz: f64,
    pub loudness_gain_db: f64,
    pub eq_compensation_db: f64,
    pub headroom_db: f64,
    pub confidence: f64,
    pub signature: TrackSignature,
    pub notes: Vec<String>,
}

fn default_spatial_mode() -> String {
    "auto".to_string()
}

fn default_auto_intensity() -> String {
    "balanced".to_string()
}

fn default_enhancement_mode() -> String {
    "auto".to_string()
}

fn default_enhancement_strength() -> f64 {
    0.65
}

fn default_spatial_engine() -> String {
    "auto".to_string()
}

fn default_spatial_depth() -> f64 {
    0.60
}

fn default_output_mode() -> String {
    "auto".to_string()
}

fn default_true() -> bool {
    true
}

fn default_width() -> f64 {
    1.26
}

fn default_side_air_db() -> f64 {
    1.6
}

fn default_sub_punch() -> f64 {
    0.10
}

fn default_air_silk() -> f64 {
    0.16
}

fn default_ambience() -> f64 {
    0.12
}

fn default_crossfeed() -> f64 {
    0.14
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackAcousticFingerprint {
    pub video_id: String,
    pub version: u32,
    pub features: MirFeatures,
    pub integrated_lufs: f64,
    pub lra_lu: f64,
    pub true_peak_db: f64,
    pub analyzed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineDspConfig {
    #[serde(default = "default_spatial_mode")]
    pub spatial_mode: String,
    #[serde(default)]
    pub bypassed: bool,
    #[serde(default)]
    pub preamp_db: f64,
    #[serde(default = "default_width")]
    pub width: f64,
    #[serde(default = "default_side_air_db")]
    pub side_air_db: f64,
    #[serde(default = "default_sub_punch")]
    pub sub_punch: f64,
    #[serde(default = "default_air_silk")]
    pub air_silk: f64,
    #[serde(default = "default_ambience")]
    pub ambience: f64,
    #[serde(default = "default_crossfeed")]
    pub crossfeed: f64,
    #[serde(default = "default_true")]
    pub normalize_loudness: bool,
    #[serde(default = "default_true")]
    pub dynamic_loudness: bool,
    #[serde(default = "default_true")]
    pub raw_stream: bool,
    #[serde(default = "default_true")]
    pub smart_apo_yield: bool,
    #[serde(default = "default_enhancement_mode")]
    pub enhancement_mode: String,
    #[serde(default = "default_enhancement_strength")]
    pub enhancement_strength: f64,
    #[serde(default = "default_spatial_engine")]
    pub spatial_engine: String,
    #[serde(default = "default_spatial_depth")]
    pub spatial_depth: f64,
    #[serde(default = "default_dsp_engine_style")]
    pub dsp_engine_style: String,
    #[serde(default)]
    pub taste: PersonalTasteProfile,
    #[serde(default)]
    pub autoeq_enabled: bool,
    #[serde(default)]
    pub autoeq_name: Option<String>,
    #[serde(default)]
    pub autoeq_preamp_db: f64,
    #[serde(default)]
    pub autoeq_bands: Vec<AutoEqBand>,
    #[serde(default = "default_auto_intensity")]
    pub auto_intensity: String,
    #[serde(default = "default_output_mode")]
    pub output_mode: String,
    #[serde(default)]
    pub eq_gains: [f64; 10],
}

impl Default for EngineDspConfig {
    fn default() -> Self {
        Self {
            spatial_mode: default_spatial_mode(),
            bypassed: false,
            preamp_db: 0.0,
            width: default_width(),
            side_air_db: default_side_air_db(),
            sub_punch: default_sub_punch(),
            air_silk: default_air_silk(),
            ambience: default_ambience(),
            crossfeed: default_crossfeed(),
            normalize_loudness: true,
            dynamic_loudness: true,
            raw_stream: true,
            smart_apo_yield: true,
            enhancement_mode: default_enhancement_mode(),
            enhancement_strength: default_enhancement_strength(),
            spatial_engine: default_spatial_engine(),
            spatial_depth: default_spatial_depth(),
            dsp_engine_style: default_dsp_engine_style(),
            taste: PersonalTasteProfile::default(),
            autoeq_enabled: false,
            autoeq_name: None,
            autoeq_preamp_db: 0.0,
            autoeq_bands: Vec::new(),
            auto_intensity: default_auto_intensity(),
            output_mode: default_output_mode(),
            eq_gains: [0.0; 10],
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnginePlayRequest {
    pub video_id: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub artist: Option<String>,
    #[serde(default)]
    pub loudness_db: Option<f64>,
    #[serde(default)]
    pub resume_at: f64,
    #[serde(default)]
    pub play_seq: u64,
    #[serde(default)]
    pub duration_hint_sec: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineSeekRequest {
    pub position_sec: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineVolumeRequest {
    pub volume: f64,
    #[serde(default)]
    pub muted: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineWasapiModeRequest {
    pub mode: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineLoudnessRequest {
    pub video_id: String,
    pub loudness_db: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineCrossfadeRequest {
    pub seconds: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmtcMetadataPayload {
    pub title: String,
    #[serde(default)]
    pub artist: Option<String>,
    #[serde(default)]
    pub album: Option<String>,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub duration_sec: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmtcPlaybackPayload {
    pub state: String,
    #[serde(default)]
    pub position_sec: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStateSnapshot {
    pub available: bool,
    pub playing: bool,
    pub buffering: bool,
    pub play_seq: u64,
    pub ended_seq: u64,
    #[serde(default)]
    pub auto_transition_seq: u64,
    #[serde(default = "default_crossfade_sec")]
    pub crossfade_sec: f64,
    pub video_id: Option<String>,
    pub position_sec: f64,
    pub duration_sec: f64,
    pub wasapi_mode_requested: String,
    pub wasapi_mode_active: String,
    pub output_sample_rate: u32,
    pub output_bit_depth: u16,
    pub output_is_float: bool,
    pub device_name: String,
    pub form_factor: String,
    pub status_note: Option<String>,
    #[serde(default)]
    pub raw_stream_active: bool,
    #[serde(default)]
    pub windows_effects_active: usize,
    #[serde(default)]
    pub endpoint_id: String,
    #[serde(default)]
    pub connection_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hardware_vendor: Option<String>,
    #[serde(default)]
    pub apo_vendors: Vec<String>,
    #[serde(default)]
    pub sysfx_enabled: bool,
    #[serde(default)]
    pub windows_effect_types: Vec<String>,
    #[serde(default)]
    pub apo_yield_active: bool,
    #[serde(default)]
    pub apo_yield_spatial: bool,
    #[serde(default)]
    pub apo_yield_eq: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apo_yield_vendor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apo_yield_reason: Option<String>,
    #[serde(default)]
    pub prescan_source: Option<String>,
    #[serde(default)]
    pub measured_lufs: Option<f64>,
    #[serde(default)]
    pub enhancement_active: String,
    #[serde(default)]
    pub spatial_active: String,
    #[serde(default)]
    pub dyn_eq_mud_db: f64,
    #[serde(default)]
    pub dyn_eq_vocal_db: f64,
    #[serde(default)]
    pub dyn_eq_sibilance_db: f64,
    #[serde(default = "default_dsp_engine_style")]
    pub dsp_engine_style: String,
    #[serde(default)]
    pub autoeq_active: bool,
    pub true_peak_db: f64,
    pub reduction_db: f64,
    pub auto_headroom_db: f64,
    pub auto_profile: Option<AutoDspProfile>,
    pub spectrum: Vec<u8>,
    pub error: Option<String>,
}

fn default_crossfade_sec() -> f64 {
    3.0
}

impl Default for EngineStateSnapshot {
    fn default() -> Self {
        Self {
            available: cfg!(windows),
            playing: false,
            buffering: false,
            play_seq: 0,
            ended_seq: 0,
            auto_transition_seq: 0,
            crossfade_sec: default_crossfade_sec(),
            video_id: None,
            position_sec: 0.0,
            duration_sec: 0.0,
            wasapi_mode_requested: "shared".to_string(),
            wasapi_mode_active: "idle".to_string(),
            output_sample_rate: 48000,
            output_bit_depth: 32,
            output_is_float: true,
            device_name: "Default Audio Output".to_string(),
            form_factor: "unknown".to_string(),
            status_note: None,
            raw_stream_active: false,
            windows_effects_active: 0,
            endpoint_id: String::new(),
            connection_type: "unknown".to_string(),
            hardware_vendor: None,
            apo_vendors: Vec::new(),
            sysfx_enabled: false,
            windows_effect_types: Vec::new(),
            apo_yield_active: false,
            apo_yield_spatial: false,
            apo_yield_eq: false,
            apo_yield_vendor: None,
            apo_yield_reason: None,
            prescan_source: None,
            measured_lufs: None,
            enhancement_active: "off".to_string(),
            spatial_active: "off".to_string(),
            dyn_eq_mud_db: 0.0,
            dyn_eq_vocal_db: 0.0,
            dyn_eq_sibilance_db: 0.0,
            dsp_engine_style: default_dsp_engine_style(),
            autoeq_active: false,
            true_peak_db: -60.0,
            reduction_db: 0.0,
            auto_headroom_db: 0.0,
            auto_profile: None,
            spectrum: vec![0u8; 64],
            error: None,
        }
    }
}
