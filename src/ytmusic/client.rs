use crate::db::StoredAuth;
use crate::models::{
    Album, AlbumDetail, ArtistDetail, ArtistRef, AuthMode, HomeShelf, LyricsResult, Playlist,
    PlaylistDetail, SearchResults, Track, WatchQueue,
};
use crate::ytmusic::auth::{build_sapisidhash_header, merge_set_cookie_headers};
use crate::ytmusic::parser::{
    parse_account_info, parse_album_detail, parse_artist_detail, parse_home_shelves,
    parse_library_playlists, parse_library_saved_albums, parse_lyrics, parse_playlist_detail,
    parse_search_results, parse_search_suggestions, parse_watch_queue,
};
use reqwest::header::{
    HeaderMap, HeaderValue, AUTHORIZATION, COOKIE, ORIGIN, REFERER, SET_COOKIE, USER_AGENT,
};
use reqwest::Client;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

const YTM_BASE: &str = "https://music.youtube.com/youtubei/v1";
const YT_V3_BASE: &str = "https://www.googleapis.com/youtube/v3";
const WEB_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Debug, Clone)]
pub struct SyncedLibraryData {
    pub liked: Option<Vec<Track>>,
    pub albums: Option<Vec<Album>>,
    pub playlists: Option<Vec<Playlist>>,
    pub history: Option<Vec<Track>>,
    pub refreshed_cookie: Option<String>,
    pub warnings: Vec<String>,
}

const SESSION_EXPIRED_ERR: &str =
    "SESSION_EXPIRED: Your YouTube Music session expired. Please reconnect your Google account.";

pub fn is_response_logged_out(json: &Value) -> bool {
    let mut saw_logged_out = false;
    let mut saw_logged_in = false;
    if let Some(groups) = json
        .pointer("/responseContext/serviceTrackingParams")
        .and_then(|v| v.as_array())
    {
        for group in groups {
            if let Some(params) = group.get("params").and_then(|v| v.as_array()) {
                for p in params {
                    if p.get("key").and_then(|k| k.as_str()) == Some("logged_in") {
                        match p.get("value").and_then(|v| v.as_str()) {
                            Some("1") => saw_logged_in = true,
                            Some("0") => saw_logged_out = true,
                            _ => {}
                        }
                    }
                }
            }
        }
    }
    saw_logged_out && !saw_logged_in
}

fn push_set_cookies(jar: &Arc<Mutex<Vec<String>>>, incoming: Vec<String>) {
    if incoming.is_empty() {
        return;
    }
    if let Ok(mut guard) = jar.lock() {
        guard.extend(incoming);
    }
}

#[derive(Clone)]
pub struct YtMusicClient {
    pub http: Client,
}

impl YtMusicClient {
    pub fn new() -> Self {
        let http = Client::builder()
            .tcp_nodelay(true)
            .pool_max_idle_per_host(6)
            .pool_idle_timeout(std::time::Duration::from_secs(90))
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .expect("reqwest client");
        Self { http }
    }

    fn base_context() -> Value {
        json!({
            "client": {
                "clientName": "WEB_REMIX",
                "clientVersion": "1.20250101.01.00",
                "hl": "en",
                "gl": "US"
            }
        })
    }

    fn build_headers(&self, cookie_header: Option<&str>) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static(WEB_UA));
        headers.insert(ORIGIN, HeaderValue::from_static("https://music.youtube.com"));
        headers.insert(REFERER, HeaderValue::from_static("https://music.youtube.com/"));
        headers.insert("X-Origin", HeaderValue::from_static("https://music.youtube.com"));
        headers.insert("X-Youtube-Client-Name", HeaderValue::from_static("67"));
        headers.insert(
            "X-Youtube-Client-Version",
            HeaderValue::from_static("1.20250101.01.00"),
        );

        if let Some(cookie) = cookie_header {
            if let Ok(val) = HeaderValue::from_str(cookie) {
                headers.insert(COOKIE, val);
            }
            if let Some(auth_sig) = build_sapisidhash_header(cookie) {
                if let Ok(val) = HeaderValue::from_str(&auth_sig) {
                    headers.insert(AUTHORIZATION, val);
                }
            }
        }
        headers
    }

    async fn post_innertube_detailed(
        &self,
        endpoint: &str,
        body: Value,
        cookie_header: Option<&str>,
    ) -> Result<(Value, Vec<String>), String> {
        let url = format!("{YTM_BASE}/{endpoint}?prettyPrint=false");
        let headers = self.build_headers(cookie_header);
        let resp = self
            .http
            .post(&url)
            .headers(headers)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Network error contacting YouTube Music ({endpoint}): {e}"))?;

        let status = resp.status();
        let set_cookies: Vec<String> = resp
            .headers()
            .get_all(SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok().map(|s| s.to_string()))
            .collect();
        if !status.is_success() {
            let text = resp.text().await.unwrap_or_default();
            return Err(format!(
                "YouTube Music returned HTTP {status} on {endpoint}: {}",
                text.chars().take(240).collect::<String>()
            ));
        }
        let json = resp
            .json::<Value>()
            .await
            .map_err(|e| format!("Failed to parse YouTube Music JSON ({endpoint}): {e}"))?;
        Ok((json, set_cookies))
    }

    async fn post_innertube(
        &self,
        endpoint: &str,
        body: Value,
        cookie_header: Option<&str>,
    ) -> Result<Value, String> {
        self.post_innertube_detailed(endpoint, body, cookie_header)
            .await
            .map(|(json, _)| json)
    }

    pub async fn get_home(&self, cookie_header: Option<&str>) -> Result<Vec<HomeShelf>, String> {
        let body = json!({
            "context": Self::base_context(),
            "browseId": "FEmusic_home"
        });
        let json = self.post_innertube("browse", body, cookie_header).await?;
        let mut shelves = parse_home_shelves(&json);

        // If unauthenticated home has few shelves, append Charts for rich discovery
        if shelves.len() < 3 {
            let charts_body = json!({
                "context": Self::base_context(),
                "browseId": "FEmusic_charts"
            });
            if let Ok(charts_json) = self.post_innertube("browse", charts_body, cookie_header).await {
                let mut chart_shelves = parse_home_shelves(&charts_json);
                shelves.append(&mut chart_shelves);
            }
        }
        Ok(shelves)
    }

    pub async fn search(
        &self,
        query: &str,
        filter: &str,
        cookie_header: Option<&str>,
    ) -> Result<SearchResults, String> {
        let params = match filter {
            "songs" => Some("EgWKAQIIAWoMEAMQBBAJEAoQBRAV"),
            "videos" => Some("EgWKAQIQAWoMEAMQBBAJEAoQBRAV"),
            "albums" => Some("EgWKAQIYAWoMEAMQBBAJEAoQBRAV"),
            "artists" => Some("EgWKAQIgAWoMEAMQBBAJEAoQBRAV"),
            "playlists" => Some("EgWKAQIoAWoMEAMQBBAJEAoQBRAV"),
            _ => None,
        };
        let mut body = json!({
            "context": Self::base_context(),
            "query": query
        });
        if let Some(p) = params {
            body["params"] = json!(p);
        }
        let json = self.post_innertube("search", body, cookie_header).await?;
        Ok(parse_search_results(&json, query, filter))
    }

    pub async fn search_suggestions(
        &self,
        input: &str,
        cookie_header: Option<&str>,
    ) -> Result<Vec<String>, String> {
        let body = json!({
            "context": Self::base_context(),
            "input": input
        });
        let json = self
            .post_innertube("music/get_search_suggestions", body, cookie_header)
            .await?;
        Ok(parse_search_suggestions(&json))
    }

    pub async fn get_album(
        &self,
        browse_id: &str,
        cookie_header: Option<&str>,
    ) -> Result<AlbumDetail, String> {
        let body = json!({
            "context": Self::base_context(),
            "browseId": browse_id
        });
        let json = self.post_innertube("browse", body, cookie_header).await?;
        parse_album_detail(&json, browse_id)
            .ok_or_else(|| format!("Album '{browse_id}' returned an unexpected structure"))
    }

    pub async fn get_artist(
        &self,
        browse_id: &str,
        cookie_header: Option<&str>,
    ) -> Result<ArtistDetail, String> {
        let body = json!({
            "context": Self::base_context(),
            "browseId": browse_id
        });
        let json = self.post_innertube("browse", body, cookie_header).await?;
        parse_artist_detail(&json, browse_id)
            .ok_or_else(|| format!("Artist '{browse_id}' returned an unexpected structure"))
    }

    pub async fn get_playlist(
        &self,
        browse_id: &str,
        cookie_header: Option<&str>,
    ) -> Result<PlaylistDetail, String> {
        let normalized_id = if browse_id.starts_with("VL") || browse_id == "LM" {
            browse_id.to_string()
        } else {
            format!("VL{browse_id}")
        };
        let body = json!({
            "context": Self::base_context(),
            "browseId": normalized_id
        });
        let json = self.post_innertube("browse", body, cookie_header).await?;
        let (detail_opt, mut cont) = parse_playlist_detail(&json, &normalized_id);
        let mut detail = detail_opt.ok_or_else(|| "Playlist could not be parsed".to_string())?;
        let mut seen_ids: HashSet<String> =
            detail.tracks.iter().map(|t| t.video_id.clone()).collect();
        let mut visited_tokens = HashSet::new();

        // Fetch up to 15 continuations for longer playlists
        let mut pages = 0;
        while let Some(token) = cont.take() {
            if pages >= 15 || detail.tracks.len() >= 1500 || !visited_tokens.insert(token.clone()) {
                break;
            }
            pages += 1;
            let cbody = json!({
                "context": Self::base_context(),
                "continuation": token
            });
            match self.post_innertube("browse", cbody, cookie_header).await {
                Ok(cjson) => {
                    let (more_opt, next_c) = parse_playlist_detail(&cjson, &normalized_id);
                    let mut added = 0usize;
                    if let Some(more) = more_opt {
                        for t in more.tracks {
                            if seen_ids.insert(t.video_id.clone()) {
                                detail.tracks.push(t);
                                added += 1;
                                if detail.tracks.len() >= 1500 {
                                    break;
                                }
                            }
                        }
                    }
                    if added == 0 {
                        break;
                    }
                    cont = next_c;
                }
                Err(_) => break,
            }
        }

        Ok(detail)
    }

    pub async fn get_watch_queue(
        &self,
        video_id: &str,
        playlist_id: Option<&str>,
        cookie_header: Option<&str>,
    ) -> Result<WatchQueue, String> {
        let mut body = json!({
            "context": Self::base_context(),
            "videoId": video_id,
            "enablePersistentPlaylistPanel": true,
            "isAudioOnly": true
        });
        if let Some(pid) = playlist_id {
            body["playlistId"] = json!(pid);
        } else {
            body["playlistId"] = json!(format!("RDAMVM{video_id}"));
        }
        let json = self.post_innertube("next", body, cookie_header).await?;
        Ok(parse_watch_queue(&json))
    }

    pub async fn get_lyrics(
        &self,
        browse_id: &str,
        cookie_header: Option<&str>,
    ) -> Result<LyricsResult, String> {
        let body = json!({
            "context": Self::base_context(),
            "browseId": browse_id
        });
        let json = self.post_innertube("browse", body, cookie_header).await?;
        Ok(parse_lyrics(&json))
    }

    pub async fn verify_cookie_account(
        &self,
        cookie_header: &str,
    ) -> Result<(String, Option<String>, Option<String>), String> {
        let body = json!({
            "context": Self::base_context(),
            "deviceTheme": "DEVICE_THEME_SELECTED",
            "userInterfaceTheme": "USER_INTERFACE_THEME_DARK"
        });
        let json = self
            .post_innertube("account/account_menu", body, Some(cookie_header))
            .await?;
        let (name, handle, avatar) = parse_account_info(&json);
        match name {
            Some(n) => Ok((n, handle, avatar)),
            None => Err("Could not verify signed-in YouTube account from these cookies. Please ensure you are logged in to music.youtube.com and copied a fresh Cookie/cURL.".into()),
        }
    }

    pub async fn verify_oauth_account(
        &self,
        access_token: &str,
    ) -> Result<(String, Option<String>, Option<String>), String> {
        let resp = self
            .http
            .get(format!("{YT_V3_BASE}/channels?part=snippet&mine=true"))
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| format!("Network error verifying OAuth token: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!(
                "YouTube OAuth token verification failed (HTTP {}).",
                resp.status()
            ));
        }
        let json: Value = resp.json().await.map_err(|e| e.to_string())?;
        let item = json
            .pointer("/items/0/snippet")
            .ok_or_else(|| "OAuth token is valid, but no YouTube channel was returned.".to_string())?;
        let name = item
            .get("title")
            .and_then(|x| x.as_str())
            .unwrap_or("YouTube Listener")
            .to_string();
        let handle = item
            .get("customUrl")
            .and_then(|x| x.as_str())
            .map(|s| s.to_string());
        let avatar = item
            .pointer("/thumbnails/default/url")
            .and_then(|x| x.as_str())
            .map(|s| s.to_string());
        Ok((name, handle, avatar))
    }

    pub async fn sync_account_library(&self, auth: &StoredAuth) -> Result<SyncedLibraryData, String> {
        match auth.mode {
            AuthMode::Cookie => {
                let cookie = auth
                    .cookie_header
                    .as_deref()
                    .ok_or_else(|| "No stored cookies".to_string())?;
                self.sync_via_innertube(cookie).await
            }
            AuthMode::OAuth => {
                let token = auth
                    .oauth_token
                    .as_deref()
                    .ok_or_else(|| "No stored OAuth token".to_string())?;
                self.sync_via_oauth(token).await
            }
            AuthMode::None => Err("No YouTube account connected.".into()),
        }
    }

    async fn sync_via_innertube(&self, cookie: &str) -> Result<SyncedLibraryData, String> {
        let jar = Arc::new(Mutex::new(Vec::<String>::new()));

        let (liked_res, albums_res, playlists_res, history_res) = tokio::join!(
            self.fetch_liked_songs_innertube(cookie, &jar),
            self.fetch_saved_albums_innertube(cookie, &jar),
            self.fetch_playlists_innertube(cookie, &jar),
            self.fetch_history_innertube(cookie, &jar),
        );

        let is_expired = [&liked_res.as_ref().err(), &albums_res.as_ref().err(), &playlists_res.as_ref().err(), &history_res.as_ref().err()]
            .into_iter()
            .flatten()
            .any(|msg| msg.contains("SESSION_EXPIRED"));
        if is_expired {
            return Err(SESSION_EXPIRED_ERR.to_string());
        }

        let mut warnings = Vec::new();
        let liked = match liked_res {
            Ok(tracks) => Some(tracks),
            Err(e) => {
                warnings.push(format!("Liked songs sync issue: {e}"));
                None
            }
        };
        let albums = match albums_res {
            Ok(a) => Some(a),
            Err(e) => {
                warnings.push(format!("Saved albums sync issue: {e}"));
                None
            }
        };
        let playlists = match playlists_res {
            Ok(p) => Some(p),
            Err(e) => {
                warnings.push(format!("Playlists sync issue: {e}"));
                None
            }
        };
        let history = match history_res {
            Ok(h) => Some(h),
            Err(e) => {
                warnings.push(format!("History sync issue: {e}"));
                None
            }
        };

        let collected_cookies = jar.lock().map(|g| g.clone()).unwrap_or_default();
        let refreshed_cookie = merge_set_cookie_headers(cookie, &collected_cookies);

        Ok(SyncedLibraryData {
            liked,
            albums,
            playlists,
            history,
            refreshed_cookie,
            warnings,
        })
    }

    async fn fetch_liked_playlist_paginated(
        &self,
        browse_id: &str,
        cookie: &str,
        jar: &Arc<Mutex<Vec<String>>>,
        max_pages: usize,
        max_tracks: usize,
    ) -> Result<Vec<Track>, String> {
        let mut tracks = Vec::new();
        let mut seen = HashSet::new();
        let mut visited_tokens = HashSet::new();

        let body = json!({
            "context": Self::base_context(),
            "browseId": browse_id
        });
        let (json, set_cookies) = self
            .post_innertube_detailed("browse", body, Some(cookie))
            .await?;
        push_set_cookies(jar, set_cookies);
        if is_response_logged_out(&json) {
            return Err(SESSION_EXPIRED_ERR.to_string());
        }
        let (detail_opt, mut cont) = parse_playlist_detail(&json, browse_id);
        if let Some(detail) = detail_opt {
            for mut t in detail.tracks {
                if seen.insert(t.video_id.clone()) {
                    t.liked = true;
                    tracks.push(t);
                    if tracks.len() >= max_tracks {
                        return Ok(tracks);
                    }
                }
            }
        }

        let mut pages = 0;
        while let Some(token) = cont.take() {
            if pages >= max_pages
                || tracks.len() >= max_tracks
                || !visited_tokens.insert(token.clone())
            {
                break;
            }
            pages += 1;
            let cbody = json!({
                "context": Self::base_context(),
                "continuation": token
            });
            let (cjson, set_cookies) = self
                .post_innertube_detailed("browse", cbody, Some(cookie))
                .await?;
            push_set_cookies(jar, set_cookies);
            if is_response_logged_out(&cjson) {
                return Err(SESSION_EXPIRED_ERR.to_string());
            }
            let (more_opt, next_c) = parse_playlist_detail(&cjson, browse_id);
            let mut added = 0usize;
            if let Some(more) = more_opt {
                for mut t in more.tracks {
                    if seen.insert(t.video_id.clone()) {
                        t.liked = true;
                        tracks.push(t);
                        added += 1;
                        if tracks.len() >= max_tracks {
                            break;
                        }
                    }
                }
            }
            if added == 0 {
                break;
            }
            cont = next_c;
        }

        Ok(tracks)
    }

    async fn fetch_liked_songs_innertube(
        &self,
        cookie: &str,
        jar: &Arc<Mutex<Vec<String>>>,
    ) -> Result<Vec<Track>, String> {
        match self
            .fetch_liked_playlist_paginated("VLLM", cookie, jar, 25, 2500)
            .await
        {
            Ok(tracks) if !tracks.is_empty() => Ok(tracks),
            Ok(_) => {
                self.fetch_liked_playlist_paginated("FEmusic_liked_videos", cookie, jar, 25, 2500)
                    .await
            }
            Err(vllm_err) if vllm_err.contains("SESSION_EXPIRED") => Err(vllm_err),
            Err(vllm_err) => self
                .fetch_liked_playlist_paginated("FEmusic_liked_videos", cookie, jar, 25, 2500)
                .await
                .map_err(|e| if e.contains("SESSION_EXPIRED") { e } else { vllm_err }),
        }
    }

    async fn fetch_saved_albums_innertube(
        &self,
        cookie: &str,
        jar: &Arc<Mutex<Vec<String>>>,
    ) -> Result<Vec<Album>, String> {
        let mut albums = Vec::new();
        let mut seen = HashSet::new();
        let mut visited_tokens = HashSet::new();

        let body = json!({
            "context": Self::base_context(),
            "browseId": "FEmusic_liked_albums"
        });
        let (json, set_cookies) = self
            .post_innertube_detailed("browse", body, Some(cookie))
            .await?;
        push_set_cookies(jar, set_cookies);
        if is_response_logged_out(&json) {
            return Err(SESSION_EXPIRED_ERR.to_string());
        }
        let (first, mut cont) = parse_library_saved_albums(&json);
        for a in first {
            if seen.insert(a.browse_id.clone()) {
                albums.push(a);
            }
        }

        let mut pages = 0;
        while let Some(token) = cont.take() {
            if pages >= 10 || albums.len() >= 500 || !visited_tokens.insert(token.clone()) {
                break;
            }
            pages += 1;
            let cbody = json!({
                "context": Self::base_context(),
                "continuation": token
            });
            let (cjson, set_cookies) = self
                .post_innertube_detailed("browse", cbody, Some(cookie))
                .await?;
            push_set_cookies(jar, set_cookies);
            if is_response_logged_out(&cjson) {
                return Err(SESSION_EXPIRED_ERR.to_string());
            }
            let (more, next_c) = parse_library_saved_albums(&cjson);
            let mut added = 0usize;
            for a in more {
                if seen.insert(a.browse_id.clone()) {
                    albums.push(a);
                    added += 1;
                    if albums.len() >= 500 {
                        break;
                    }
                }
            }
            if added == 0 {
                break;
            }
            cont = next_c;
        }

        Ok(albums)
    }

    async fn fetch_playlists_innertube(
        &self,
        cookie: &str,
        jar: &Arc<Mutex<Vec<String>>>,
    ) -> Result<Vec<Playlist>, String> {
        let mut playlists = Vec::new();
        let mut seen = HashSet::new();
        let mut visited_tokens = HashSet::new();

        let is_duplicate_auto_playlist = |p: &Playlist| {
            p.browse_id == "VLLM"
                || p.playlist_id == "LM"
                || p.browse_id == "VLSE"
                || p.playlist_id == "SE"
        };

        let body = json!({
            "context": Self::base_context(),
            "browseId": "FEmusic_liked_playlists"
        });
        let (json, set_cookies) = self
            .post_innertube_detailed("browse", body, Some(cookie))
            .await?;
        push_set_cookies(jar, set_cookies);
        if is_response_logged_out(&json) {
            return Err(SESSION_EXPIRED_ERR.to_string());
        }
        let (first, mut cont) = parse_library_playlists(&json);
        for p in first {
            if !is_duplicate_auto_playlist(&p) && seen.insert(p.browse_id.clone()) {
                playlists.push(p);
            }
        }

        let mut pages = 0;
        while let Some(token) = cont.take() {
            if pages >= 10 || playlists.len() >= 300 || !visited_tokens.insert(token.clone()) {
                break;
            }
            pages += 1;
            let cbody = json!({
                "context": Self::base_context(),
                "continuation": token
            });
            let (cjson, set_cookies) = self
                .post_innertube_detailed("browse", cbody, Some(cookie))
                .await?;
            push_set_cookies(jar, set_cookies);
            if is_response_logged_out(&cjson) {
                return Err(SESSION_EXPIRED_ERR.to_string());
            }
            let (more, next_c) = parse_library_playlists(&cjson);
            let mut added = 0usize;
            for p in more {
                if !is_duplicate_auto_playlist(&p) && seen.insert(p.browse_id.clone()) {
                    playlists.push(p);
                    added += 1;
                    if playlists.len() >= 300 {
                        break;
                    }
                }
            }
            if added == 0 {
                break;
            }
            cont = next_c;
        }

        Ok(playlists)
    }

    async fn fetch_history_innertube(
        &self,
        cookie: &str,
        jar: &Arc<Mutex<Vec<String>>>,
    ) -> Result<Vec<Track>, String> {
        let body = json!({
            "context": Self::base_context(),
            "browseId": "FEmusic_history"
        });
        let (json, set_cookies) = self
            .post_innertube_detailed("browse", body, Some(cookie))
            .await?;
        push_set_cookies(jar, set_cookies);
        if is_response_logged_out(&json) {
            return Err(SESSION_EXPIRED_ERR.to_string());
        }
        let (detail_opt, _) = parse_playlist_detail(&json, "FEmusic_history");
        let mut tracks = Vec::new();
        let mut seen = HashSet::new();
        if let Some(detail) = detail_opt {
            for t in detail.tracks {
                if seen.insert(t.video_id.clone()) {
                    tracks.push(t);
                    if tracks.len() >= 100 {
                        break;
                    }
                }
            }
        }
        Ok(tracks)
    }

    async fn sync_via_oauth(&self, token: &str) -> Result<SyncedLibraryData, String> {
        let mut warnings = vec![
            "YouTube Data API v3 OAuth syncs Liked Songs & Playlists; Saved Albums require YouTube Music cookies because Google's public v3 API does not expose YTM saved albums.".to_string(),
        ];

        let mut liked = Vec::new();
        let mut page_token: Option<String> = None;
        for _ in 0..4 {
            let mut url = format!("{YT_V3_BASE}/videos?part=snippet,contentDetails&myRating=like&maxResults=50");
            if let Some(pt) = &page_token {
                url.push_str(&format!("&pageToken={pt}"));
            }
            let resp = self
                .http
                .get(&url)
                .bearer_auth(token)
                .send()
                .await
                .map_err(|e| format!("OAuth liked videos error: {e}"))?;
            if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
                return Err(SESSION_EXPIRED_ERR.to_string());
            }
            if !resp.status().is_success() {
                warnings.push(format!("OAuth liked videos HTTP {}", resp.status()));
                break;
            }
            let json: Value = resp.json().await.map_err(|e| e.to_string())?;
            if let Some(items) = json.get("items").and_then(|x| x.as_array()) {
                for item in items {
                    let vid = item.get("id").and_then(|x| x.as_str()).unwrap_or("");
                    if vid.is_empty() {
                        continue;
                    }
                    let title = item
                        .pointer("/snippet/title")
                        .and_then(|x| x.as_str())
                        .unwrap_or("Untitled")
                        .to_string();
                    let channel = item
                        .pointer("/snippet/channelTitle")
                        .and_then(|x| x.as_str())
                        .unwrap_or("YouTube")
                        .to_string();
                    let thumb = item
                        .pointer("/snippet/thumbnails/high/url")
                        .or_else(|| item.pointer("/snippet/thumbnails/medium/url"))
                        .and_then(|x| x.as_str())
                        .map(|s| s.to_string());
                    liked.push(Track {
                        video_id: vid.to_string(),
                        title,
                        artists: vec![ArtistRef {
                            name: channel,
                            browse_id: None,
                        }],
                        album: None,
                        duration: None,
                        duration_seconds: None,
                        thumbnail: thumb,
                        is_explicit: false,
                        set_video_id: None,
                        feedback_token: None,
                        liked: true,
                        play_count: 0,
                        is_offline: false,
                        global_plays: None,
                    });
                }
            }
            page_token = json
                .get("nextPageToken")
                .and_then(|x| x.as_str())
                .map(|s| s.to_string());
            if page_token.is_none() {
                break;
            }
        }

        let mut playlists = Vec::new();
        if let Ok(resp) = self
            .http
            .get(format!("{YT_V3_BASE}/playlists?part=snippet,contentDetails&mine=true&maxResults=50"))
            .bearer_auth(token)
            .send()
            .await
        {
            if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
                return Err(SESSION_EXPIRED_ERR.to_string());
            }
            if resp.status().is_success() {
                if let Ok(json) = resp.json::<Value>().await {
                    if let Some(items) = json.get("items").and_then(|x| x.as_array()) {
                        for item in items {
                            let pid = item.get("id").and_then(|x| x.as_str()).unwrap_or("");
                            if pid.is_empty() {
                                continue;
                            }
                            let title = item
                                .pointer("/snippet/title")
                                .and_then(|x| x.as_str())
                                .unwrap_or("Playlist")
                                .to_string();
                            let count = item
                                .pointer("/contentDetails/itemCount")
                                .and_then(|x| x.as_u64())
                                .map(|n| format!("{n} tracks"));
                            let thumb = item
                                .pointer("/snippet/thumbnails/high/url")
                                .and_then(|x| x.as_str())
                                .map(|s| s.to_string());
                            playlists.push(Playlist {
                                playlist_id: pid.to_string(),
                                browse_id: format!("VL{pid}"),
                                title,
                                author: None,
                                track_count: count,
                                thumbnail: thumb,
                            });
                        }
                    }
                }
            }
        }

        Ok(SyncedLibraryData {
            liked: Some(liked),
            albums: None,
            playlists: Some(playlists),
            history: None,
            refreshed_cookie: None,
            warnings,
        })
    }

    pub async fn report_playback_to_youtube(
        &self,
        video_id: &str,
        watch_seconds: f64,
        cookie_header: &str,
    ) -> Result<(), String> {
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

        let headers = self.build_headers(Some(cookie_header));
        let resp = self
            .http
            .post("https://music.youtube.com/youtubei/v1/player?prettyPrint=false")
            .headers(headers.clone())
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("player stats lookup failed: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!("player stats HTTP {}", resp.status()));
        }
        let json: Value = resp.json().await.map_err(|e| e.to_string())?;

        let cpn = generate_cpn();
        let pb_url = json
            .pointer("/playbackTracking/videostatsPlaybackUrl/baseUrl")
            .and_then(|x| x.as_str());
        let wt_url = json
            .pointer("/playbackTracking/videostatsWatchtimeUrl/baseUrl")
            .and_then(|x| x.as_str());

        if let Some(raw_pb) = pb_url {
            let url = format!(
                "{}&cpn={cpn}&ver=2",
                raw_pb.replace("s.youtube.com", "music.youtube.com")
            );
            let _ = self.http.get(&url).headers(headers.clone()).send().await;
        }

        if let Some(raw_wt) = wt_url {
            let secs = watch_seconds.max(15.0).round() as u64;
            let url = format!(
                "{}&cpn={cpn}&ver=2&st=0&et={secs}&cmt={secs}&state=playing",
                raw_wt.replace("s.youtube.com", "music.youtube.com")
            );
            let r = self
                .http
                .get(&url)
                .headers(headers)
                .send()
                .await
                .map_err(|e| format!("watchtime ping failed: {e}"))?;
            if !r.status().is_success() {
                return Err(format!("watchtime HTTP {}", r.status()));
            }
        }
        Ok(())
    }

    pub async fn rate_song(
        &self,
        video_id: &str,
        liked: bool,
        cookie_header: &str,
    ) -> Result<(), String> {
        let endpoint = if liked { "like/like" } else { "like/removelike" };
        let body = json!({
            "context": Self::base_context(),
            "target": { "videoId": video_id }
        });
        let json = self
            .post_innertube(endpoint, body, Some(cookie_header))
            .await?;
        if is_response_logged_out(&json) {
            return Err(SESSION_EXPIRED_ERR.to_string());
        }
        Ok(())
    }

    pub async fn rate_playlist(
        &self,
        playlist_id: &str,
        saved: bool,
        cookie_header: &str,
    ) -> Result<(), String> {
        let endpoint = if saved { "like/like" } else { "like/removelike" };
        let body = json!({
            "context": Self::base_context(),
            "target": { "playlistId": playlist_id }
        });
        let json = self
            .post_innertube(endpoint, body, Some(cookie_header))
            .await?;
        if is_response_logged_out(&json) {
            return Err(SESSION_EXPIRED_ERR.to_string());
        }
        Ok(())
    }

    pub async fn rate_song_oauth(
        &self,
        video_id: &str,
        liked: bool,
        access_token: &str,
    ) -> Result<(), String> {
        let rating = if liked { "like" } else { "none" };
        let resp = self
            .http
            .post(format!("{YT_V3_BASE}/videos/rate?id={video_id}&rating={rating}"))
            .bearer_auth(access_token)
            .header(reqwest::header::CONTENT_LENGTH, "0")
            .send()
            .await
            .map_err(|e| format!("OAuth rate_song network error: {e}"))?;
        if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err(SESSION_EXPIRED_ERR.to_string());
        }
        if !resp.status().is_success() {
            return Err(format!("OAuth rate_song HTTP {}", resp.status().as_u16()));
        }
        Ok(())
    }
}

fn generate_cpn() -> String {
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_";
    let mut seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    let mut out = String::with_capacity(16);
    for _ in 0..16 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let idx = ((seed >> 32) as usize) % ALPHABET.len();
        out.push(ALPHABET[idx] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::is_response_logged_out;
    use serde_json::json;

    #[test]
    fn detects_logged_out_innertube_response() {
        let logged_out = json!({
            "responseContext": {
                "serviceTrackingParams": [
                    { "service": "CSI", "params": [{ "key": "logged_in", "value": "0" }] }
                ]
            }
        });
        let logged_in = json!({
            "responseContext": {
                "serviceTrackingParams": [
                    { "service": "CSI", "params": [{ "key": "logged_in", "value": "1" }] }
                ]
            }
        });
        let absent = json!({ "responseContext": {} });

        assert!(is_response_logged_out(&logged_out));
        assert!(!is_response_logged_out(&logged_in));
        assert!(!is_response_logged_out(&absent));
    }
}
