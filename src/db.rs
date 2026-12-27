use crate::models::{
    Album, AudioMeta, AuthMode, AuthStatus, LibrarySnapshot, OfflineTrack, PlaybackSession,
    Playlist, Track, TrackAcousticFingerprint,
};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;

#[derive(Debug, Clone)]
pub struct StoredAuth {
    pub mode: AuthMode,
    pub cookie_header: Option<String>,
    pub oauth_token: Option<String>,
    pub oauth_refresh_token: Option<String>,
    pub oauth_expires_at: Option<i64>,
    pub account_name: Option<String>,
    pub account_handle: Option<String>,
    pub account_avatar: Option<String>,
    pub last_synced_at: Option<String>,
}

impl Default for StoredAuth {
    fn default() -> Self {
        Self {
            mode: AuthMode::None,
            cookie_header: None,
            oauth_token: None,
            oauth_refresh_token: None,
            oauth_expires_at: None,
            account_name: None,
            account_handle: None,
            account_avatar: None,
            last_synced_at: None,
        }
    }
}

fn mask_client_id_hint(id: &str) -> String {
    let chars: Vec<char> = id.chars().collect();
    if chars.len() <= 32 {
        let prefix: String = chars.iter().take(6).collect();
        return format!("{prefix}…");
    }
    let prefix: String = chars.iter().take(10).collect();
    let suffix: String = chars.iter().skip(chars.len() - 18).collect();
    format!("{prefix}…{suffix}")
}

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create DB directory: {e}"))?;
        }
        let conn =
            Connection::open(path).map_err(|e| format!("Failed to open SQLite DB: {e}"))?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory()
            .map_err(|e| format!("Failed to open in-memory SQLite DB: {e}"))?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA temp_store = MEMORY;
            PRAGMA cache_size = -4000;
            PRAGMA journal_size_limit = 4194304;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS liked_songs (
                video_id TEXT PRIMARY KEY,
                position INTEGER NOT NULL DEFAULT 0,
                data_json TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS saved_albums (
                browse_id TEXT PRIMARY KEY,
                position INTEGER NOT NULL DEFAULT 0,
                data_json TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS playlists (
                browse_id TEXT PRIMARY KEY,
                position INTEGER NOT NULL DEFAULT 0,
                data_json TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS play_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                video_id TEXT NOT NULL,
                data_json TEXT NOT NULL,
                played_at TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_play_history_played_at
                ON play_history(played_at DESC);

            CREATE INDEX IF NOT EXISTS idx_play_history_video_id
                ON play_history(video_id);

            CREATE TABLE IF NOT EXISTS offline_tracks (
                video_id TEXT PRIMARY KEY,
                file_path TEXT NOT NULL,
                meta_json TEXT NOT NULL,
                track_json TEXT NOT NULL,
                downloaded_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS play_counts (
                video_id TEXT PRIMARY KEY,
                count INTEGER NOT NULL DEFAULT 0,
                last_played_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS track_acoustic_signatures (
                video_id TEXT PRIMARY KEY,
                version INTEGER NOT NULL DEFAULT 1,
                data_json TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            ",
        )
        .map_err(|e| format!("Failed to initialize DB schema: {e}"))?;
        Ok(())
    }

    /// Runs periodic SQLite WAL checkpoint and query planner optimization.
    pub fn maintenance(&self) {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); PRAGMA optimize;");
        }
    }

    pub fn clear_all_local_data(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute_batch(
            "BEGIN;
             DELETE FROM liked_songs;
             DELETE FROM saved_albums;
             DELETE FROM playlists;
             DELETE FROM play_history;
             DELETE FROM offline_tracks;
             DELETE FROM play_counts;
             DELETE FROM track_acoustic_signatures;
             DELETE FROM settings;
             COMMIT;
             VACUUM;
             PRAGMA wal_checkpoint(TRUNCATE);",
        )
        .map_err(|e| {
            let _ = conn.execute_batch("ROLLBACK;");
            format!("Failed to clear local database: {e}")
        })
    }

    pub fn load_track_signature(
        &self,
        video_id: &str,
        expected_version: u32,
    ) -> Result<Option<TrackAcousticFingerprint>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let raw: Option<(u32, String)> = conn
            .query_row(
                "SELECT version, data_json FROM track_acoustic_signatures WHERE video_id = ?1",
                params![video_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|e| format!("Failed to load track signature: {e}"))?;
        let Some((ver, json)) = raw else {
            return Ok(None);
        };
        if ver != expected_version {
            return Ok(None);
        }
        let parsed = match serde_json::from_str::<TrackAcousticFingerprint>(&json) {
            Ok(v) if v.version == expected_version => v,
            _ => return Ok(None),
        };
        Ok(Some(parsed))
    }

    pub fn save_track_signature(&self, sig: &TrackAcousticFingerprint) -> Result<(), String> {
        let json = serde_json::to_string(sig)
            .map_err(|e| format!("Failed to serialize track signature: {e}"))?;
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO track_acoustic_signatures (video_id, version, data_json, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(video_id) DO UPDATE SET
                 version = excluded.version,
                 data_json = excluded.data_json,
                 updated_at = excluded.updated_at",
            params![sig.video_id, sig.version, json, now],
        )
        .map_err(|e| format!("Failed to save track signature: {e}"))?;
        let _ = conn.execute(
            "DELETE FROM track_acoustic_signatures
             WHERE video_id NOT IN (
                 SELECT video_id FROM track_acoustic_signatures
                 ORDER BY updated_at DESC
                 LIMIT 2000
             )",
            [],
        );
        Ok(())
    }

    fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>, String> {
        conn.query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())
    }

    fn set_setting(conn: &Connection, key: &str, value: Option<&str>) -> Result<(), String> {
        match value {
            Some(v) => {
                conn.execute(
                    "INSERT INTO settings (key, value) VALUES (?1, ?2)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![key, v],
                )
                .map_err(|e| e.to_string())?;
            }
            None => {
                conn.execute("DELETE FROM settings WHERE key = ?1", params![key])
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    pub fn is_scrobble_enabled(&self) -> bool {
        let Ok(conn) = self.conn.lock() else {
            return true;
        };
        match Self::get_setting(&conn, "scrobble_enabled") {
            Ok(Some(v)) => v != "false" && v != "0",
            _ => true,
        }
    }

    pub fn set_scrobble_enabled(&self, enabled: bool) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        Self::set_setting(
            &conn,
            "scrobble_enabled",
            Some(if enabled { "true" } else { "false" }),
        )
    }

    pub fn get_pref(&self, key: &str) -> Result<Option<String>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        Self::get_setting(&conn, key)
    }

    pub fn set_pref(&self, key: &str, value: Option<&str>) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        Self::set_setting(&conn, key, value)
    }

    pub fn load_auth(&self) -> Result<StoredAuth, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mode_str = Self::get_setting(&conn, "auth_mode")?.unwrap_or_default();
        let mode = match mode_str.as_str() {
            "cookie" => AuthMode::Cookie,
            "oauth" => AuthMode::OAuth,
            _ => AuthMode::None,
        };
        Ok(StoredAuth {
            mode,
            cookie_header: Self::get_setting(&conn, "auth_cookie")?,
            oauth_token: Self::get_setting(&conn, "auth_oauth")?,
            oauth_refresh_token: Self::get_setting(&conn, "auth_oauth_refresh")?,
            oauth_expires_at: Self::get_setting(&conn, "auth_oauth_expires_at")?
                .and_then(|v| v.parse::<i64>().ok()),
            account_name: Self::get_setting(&conn, "account_name")?,
            account_handle: Self::get_setting(&conn, "account_handle")?,
            account_avatar: Self::get_setting(&conn, "account_avatar")?,
            last_synced_at: Self::get_setting(&conn, "last_synced_at")?,
        })
    }

    pub fn save_auth(&self, auth: &StoredAuth) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mode_str = match auth.mode {
            AuthMode::None => "none",
            AuthMode::Cookie => "cookie",
            AuthMode::OAuth => "oauth",
        };
        let expires_str = auth.oauth_expires_at.map(|v| v.to_string());
        Self::set_setting(&conn, "auth_mode", Some(mode_str))?;
        Self::set_setting(&conn, "auth_cookie", auth.cookie_header.as_deref())?;
        Self::set_setting(&conn, "auth_oauth", auth.oauth_token.as_deref())?;
        Self::set_setting(
            &conn,
            "auth_oauth_refresh",
            auth.oauth_refresh_token.as_deref(),
        )?;
        Self::set_setting(&conn, "auth_oauth_expires_at", expires_str.as_deref())?;
        Self::set_setting(&conn, "account_name", auth.account_name.as_deref())?;
        Self::set_setting(&conn, "account_handle", auth.account_handle.as_deref())?;
        Self::set_setting(&conn, "account_avatar", auth.account_avatar.as_deref())?;
        Self::set_setting(&conn, "last_synced_at", auth.last_synced_at.as_deref())?;
        Self::set_setting(&conn, "auth_session_expired", None)?;
        Ok(())
    }

    pub fn clear_auth(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        for key in [
            "auth_mode",
            "auth_cookie",
            "auth_oauth",
            "auth_oauth_refresh",
            "auth_oauth_expires_at",
            "account_name",
            "account_handle",
            "account_avatar",
            "last_synced_at",
            "auth_session_expired",
        ] {
            Self::set_setting(&conn, key, None)?;
        }
        Ok(())
    }

    pub fn update_oauth_tokens(
        &self,
        access_token: &str,
        refresh_token: Option<&str>,
        expires_at: Option<i64>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        Self::set_setting(&conn, "auth_oauth", Some(access_token))?;
        if let Some(rt) = refresh_token.map(str::trim).filter(|s| !s.is_empty()) {
            Self::set_setting(&conn, "auth_oauth_refresh", Some(rt))?;
        }
        let exp_str = expires_at.map(|v| v.to_string());
        Self::set_setting(&conn, "auth_oauth_expires_at", exp_str.as_deref())?;
        Ok(())
    }

    pub fn get_oauth_client_config(&self) -> (Option<String>, Option<String>) {
        let (db_id, db_secret) = self
            .conn
            .lock()
            .ok()
            .map(|conn| {
                let cid = Self::get_setting(&conn, "oauth_client_id")
                    .ok()
                    .flatten()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
                let sec = Self::get_setting(&conn, "oauth_client_secret")
                    .ok()
                    .flatten()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
                (cid, sec)
            })
            .unwrap_or((None, None));
        let client_id = db_id.or_else(|| {
            std::env::var("TERMINUSM_GOOGLE_CLIENT_ID")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        });
        let client_secret = db_secret.or_else(|| {
            std::env::var("TERMINUSM_GOOGLE_CLIENT_SECRET")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        });
        (client_id, client_secret)
    }

    pub fn save_oauth_client_config(
        &self,
        client_id: Option<&str>,
        client_secret: Option<&str>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let cid = client_id.map(str::trim).filter(|s| !s.is_empty());
        let sec = client_secret.map(str::trim).filter(|s| !s.is_empty());
        Self::set_setting(&conn, "oauth_client_id", cid)?;
        Self::set_setting(&conn, "oauth_client_secret", sec)?;
        Ok(())
    }

    pub fn set_session_expired(&self, expired: bool) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        Self::set_setting(
            &conn,
            "auth_session_expired",
            Some(if expired { "true" } else { "false" }),
        )
    }

    pub fn update_cookie_header(&self, cookie: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        Self::set_setting(&conn, "auth_cookie", Some(cookie))
    }

    pub fn load_playback_session(&self) -> Option<PlaybackSession> {
        let conn = self.conn.lock().ok()?;
        let raw = Self::get_setting(&conn, "playback_session").ok()??;
        let session: PlaybackSession = serde_json::from_str(&raw).ok()?;
        if session.queue.is_empty() {
            return None;
        }
        Some(session)
    }

    pub fn save_playback_session(&self, session: &PlaybackSession) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let json = serde_json::to_string(session).map_err(|e| e.to_string())?;
        Self::set_setting(&conn, "playback_session", Some(&json))
    }

    pub fn clear_playback_session(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        Self::set_setting(&conn, "playback_session", None)
    }

    pub fn set_last_synced(&self, ts: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        Self::set_setting(&conn, "last_synced_at", Some(ts))
    }

    pub fn replace_synced_library(
        &self,
        liked_songs: Option<&[Track]>,
        saved_albums: Option<&[Album]>,
        playlists: Option<&[Playlist]>,
        synced_at: &str,
    ) -> Result<(), String> {
        let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;

        if let Some(liked) = liked_songs {
            tx.execute("DELETE FROM liked_songs", [])
                .map_err(|e| e.to_string())?;
            let mut stmt = tx
                .prepare_cached(
                    "INSERT INTO liked_songs (video_id, position, data_json, updated_at)
                     VALUES (?1, ?2, ?3, ?4)",
                )
                .map_err(|e| e.to_string())?;
            for (idx, track) in liked.iter().enumerate() {
                let mut normalized = track.clone();
                normalized.liked = true;
                let json = serde_json::to_string(&normalized).map_err(|e| e.to_string())?;
                stmt.execute(params![normalized.video_id, idx as i64, json, synced_at])
                    .map_err(|e| e.to_string())?;
            }
        }

        if let Some(albums) = saved_albums {
            tx.execute("DELETE FROM saved_albums", [])
                .map_err(|e| e.to_string())?;
            let mut stmt = tx
                .prepare_cached(
                    "INSERT INTO saved_albums (browse_id, position, data_json, updated_at)
                     VALUES (?1, ?2, ?3, ?4)",
                )
                .map_err(|e| e.to_string())?;
            for (idx, album) in albums.iter().enumerate() {
                let mut normalized = album.clone();
                normalized.saved = true;
                let json = serde_json::to_string(&normalized).map_err(|e| e.to_string())?;
                stmt.execute(params![normalized.browse_id, idx as i64, json, synced_at])
                    .map_err(|e| e.to_string())?;
            }
        }

        if let Some(pls) = playlists {
            tx.execute("DELETE FROM playlists", [])
                .map_err(|e| e.to_string())?;
            let mut stmt = tx
                .prepare_cached(
                    "INSERT INTO playlists (browse_id, position, data_json, updated_at)
                     VALUES (?1, ?2, ?3, ?4)",
                )
                .map_err(|e| e.to_string())?;
            for (idx, playlist) in pls.iter().enumerate() {
                let json = serde_json::to_string(playlist).map_err(|e| e.to_string())?;
                stmt.execute(params![playlist.browse_id, idx as i64, json, synced_at])
                    .map_err(|e| e.to_string())?;
            }
        }

        Self::set_setting(&tx, "last_synced_at", Some(synced_at))?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn merge_synced_history(
        &self,
        remote_history: &[Track],
        prev_synced_at: Option<&str>,
    ) -> Result<usize, String> {
        if remote_history.is_empty() {
            return Ok(0);
        }
        let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        let now = Utc::now().to_rfc3339();
        let prev_dt = prev_synced_at
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.with_timezone(&chrono::Utc));

        let local_rows: Vec<(String, String, String)> = {
            let mut stmt = tx
                .prepare("SELECT video_id, data_json, played_at FROM play_history ORDER BY id DESC")
                .map_err(|e| e.to_string())?;
            let mapped = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .map_err(|e| e.to_string())?;
            mapped.filter_map(|r| r.ok()).collect()
        };

        let existing_ids: HashSet<String> = local_rows.iter().map(|r| r.0.clone()).collect();
        let mut newer_local: Vec<(String, String, String)> = Vec::new();
        let mut older_local: Vec<(String, String, String)> = Vec::new();
        for row in local_rows {
            let is_newer = prev_dt
                .and_then(|cutoff| {
                    chrono::DateTime::parse_from_rfc3339(&row.2)
                        .ok()
                        .map(|d| d.with_timezone(&chrono::Utc) > cutoff)
                })
                .unwrap_or(false);
            if is_newer {
                newer_local.push(row);
            } else {
                older_local.push(row);
            }
        }

        let mut merged_rows: Vec<(String, String, String)> = Vec::with_capacity(120);
        let mut seen: HashSet<String> = HashSet::new();
        let mut newly_added = 0usize;

        for row in newer_local {
            if seen.insert(row.0.clone()) {
                merged_rows.push(row);
            }
        }

        for track in remote_history {
            let json = serde_json::to_string(track).map_err(|e| e.to_string())?;
            tx.execute(
                "INSERT OR IGNORE INTO play_counts (video_id, count, last_played_at) VALUES (?1, 1, ?2)",
                params![track.video_id, now],
            )
            .map_err(|e| e.to_string())?;
            if seen.insert(track.video_id.clone()) {
                if !existing_ids.contains(&track.video_id) {
                    newly_added += 1;
                }
                merged_rows.push((track.video_id.clone(), json, now.clone()));
            }
        }

        for row in older_local {
            if seen.insert(row.0.clone()) {
                merged_rows.push(row);
            }
        }

        merged_rows.truncate(120);
        tx.execute("DELETE FROM play_history", [])
            .map_err(|e| e.to_string())?;
        // Insert oldest-first so most recent item gets highest id
        for (vid, json, played_at) in merged_rows.into_iter().rev() {
            tx.execute(
                "INSERT INTO play_history (video_id, data_json, played_at) VALUES (?1, ?2, ?3)",
                params![vid, json, played_at],
            )
            .map_err(|e| e.to_string())?;
        }

        tx.commit().map_err(|e| e.to_string())?;
        Ok(newly_added)
    }

    pub fn set_track_liked(&self, track: &Track, liked: bool) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        if liked {
            let mut t = track.clone();
            t.liked = true;
            let json = serde_json::to_string(&t).map_err(|e| e.to_string())?;
            let now = Utc::now().to_rfc3339();
            let min_pos: i64 = conn
                .query_row(
                    "SELECT COALESCE(MIN(position), 0) FROM liked_songs",
                    [],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            conn.execute(
                "INSERT INTO liked_songs (video_id, position, data_json, updated_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(video_id) DO UPDATE SET data_json = excluded.data_json, updated_at = excluded.updated_at",
                params![t.video_id, min_pos - 1, json, now],
            )
            .map_err(|e| e.to_string())?;
        } else {
            conn.execute(
                "DELETE FROM liked_songs WHERE video_id = ?1",
                params![track.video_id],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn set_album_saved(&self, album: &Album, saved: bool) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        if saved {
            let mut a = album.clone();
            a.saved = true;
            let json = serde_json::to_string(&a).map_err(|e| e.to_string())?;
            let now = Utc::now().to_rfc3339();
            let min_pos: i64 = conn
                .query_row(
                    "SELECT COALESCE(MIN(position), 0) FROM saved_albums",
                    [],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            conn.execute(
                "INSERT INTO saved_albums (browse_id, position, data_json, updated_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(browse_id) DO UPDATE SET data_json = excluded.data_json, updated_at = excluded.updated_at",
                params![a.browse_id, min_pos - 1, json, now],
            )
            .map_err(|e| e.to_string())?;
        } else {
            conn.execute(
                "DELETE FROM saved_albums WHERE browse_id = ?1",
                params![album.browse_id],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn record_play(&self, track: &Track) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let now = Utc::now().to_rfc3339();
        let json = serde_json::to_string(track).map_err(|e| e.to_string())?;
        conn.execute(
            "DELETE FROM play_history WHERE video_id = ?1",
            params![track.video_id],
        )
        .map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO play_history (video_id, data_json, played_at) VALUES (?1, ?2, ?3)",
            params![track.video_id, json, now],
        )
        .map_err(|e| e.to_string())?;
        conn.execute(
            "DELETE FROM play_history WHERE id NOT IN (
                SELECT id FROM play_history ORDER BY id DESC LIMIT 120
             )",
            [],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn increment_play_count(&self, track: &Track) -> Result<u64, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO play_counts (video_id, count, last_played_at) VALUES (?1, 1, ?2)
             ON CONFLICT(video_id) DO UPDATE SET count = count + 1, last_played_at = excluded.last_played_at",
            params![track.video_id, now],
        )
        .map_err(|e| e.to_string())?;
        let count: u64 = conn
            .query_row(
                "SELECT count FROM play_counts WHERE video_id = ?1",
                params![track.video_id],
                |r| r.get(0),
            )
            .unwrap_or(1);
        Ok(count)
    }

    pub fn get_play_counts_map(&self) -> Result<HashMap<String, u64>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT video_id, count FROM play_counts")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u64>(1)?)))
            .map_err(|e| e.to_string())?;
        let mut map = HashMap::new();
        for item in rows.flatten() {
            map.insert(item.0, item.1);
        }
        Ok(map)
    }

    pub fn upsert_offline_track(
        &self,
        track: &Track,
        file_path: &str,
        meta: &AudioMeta,
    ) -> Result<OfflineTrack, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let now = Utc::now().to_rfc3339();
        let mut norm_track = track.clone();
        norm_track.is_offline = true;
        let track_json = serde_json::to_string(&norm_track).map_err(|e| e.to_string())?;
        let meta_json = serde_json::to_string(meta).map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO offline_tracks (video_id, file_path, meta_json, track_json, downloaded_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(video_id) DO UPDATE SET
               file_path = excluded.file_path,
               meta_json = excluded.meta_json,
               track_json = excluded.track_json,
               downloaded_at = excluded.downloaded_at",
            params![norm_track.video_id, file_path, meta_json, track_json, now],
        )
        .map_err(|e| e.to_string())?;

        Ok(OfflineTrack {
            track: norm_track,
            meta: meta.clone(),
            downloaded_at: now,
        })
    }

    pub fn delete_offline_track(&self, video_id: &str) -> Result<Option<String>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let path: Option<String> = conn
            .query_row(
                "SELECT file_path FROM offline_tracks WHERE video_id = ?1",
                params![video_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        conn.execute(
            "DELETE FROM offline_tracks WHERE video_id = ?1",
            params![video_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(path)
    }

    pub fn offline_video_ids(&self) -> Result<HashSet<String>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT video_id FROM offline_tracks")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        let mut set = HashSet::new();
        for id in rows.flatten() {
            set.insert(id);
        }
        Ok(set)
    }

    pub fn list_offline_tracks(&self) -> Result<(Vec<OfflineTrack>, u64), String> {
        let liked_ids = self.liked_video_ids()?;
        let counts = self.get_play_counts_map().unwrap_or_default();
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT track_json, meta_json, downloaded_at FROM offline_tracks ORDER BY downloaded_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(|e| e.to_string())?;

        let mut list = Vec::new();
        let mut total_bytes = 0u64;
        for (t_json, m_json, dl_at) in rows.flatten() {
            if let (Ok(mut track), Ok(mut meta)) = (
                serde_json::from_str::<Track>(&t_json),
                serde_json::from_str::<AudioMeta>(&m_json),
            ) {
                track.liked = liked_ids.contains(&track.video_id);
                track.is_offline = true;
                track.play_count = counts.get(&track.video_id).copied().unwrap_or(0);
                meta.is_offline = true;
                total_bytes += meta.file_size;
                list.push(OfflineTrack {
                    track,
                    meta,
                    downloaded_at: dl_at,
                });
            }
        }
        Ok((list, total_bytes))
    }

    pub fn liked_video_ids(&self) -> Result<HashSet<String>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT video_id FROM liked_songs")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        let mut set = HashSet::new();
        for id in rows.flatten() {
            set.insert(id);
        }
        Ok(set)
    }

    pub fn saved_album_ids(&self) -> Result<HashSet<String>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT browse_id FROM saved_albums")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        let mut set = HashSet::new();
        for id in rows.flatten() {
            set.insert(id);
        }
        Ok(set)
    }

    pub fn get_auth_status(&self) -> Result<AuthStatus, String> {
        let auth = self.load_auth()?;
        let (oauth_client_id, _) = self.get_oauth_client_config();
        let oauth_configured = oauth_client_id.is_some();
        let oauth_client_id_hint = oauth_client_id.as_deref().map(mask_client_id_hint);
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let liked_count: usize = conn
            .query_row("SELECT COUNT(*) FROM liked_songs", [], |r| r.get(0))
            .unwrap_or(0);
        let albums_count: usize = conn
            .query_row("SELECT COUNT(*) FROM saved_albums", [], |r| r.get(0))
            .unwrap_or(0);
        let playlists_count: usize = conn
            .query_row("SELECT COUNT(*) FROM playlists", [], |r| r.get(0))
            .unwrap_or(0);
        let session_expired = Self::get_setting(&conn, "auth_session_expired")
            .ok()
            .flatten()
            .map(|v| v == "true" || v == "1")
            .unwrap_or(false);
        let connected = auth.mode != AuthMode::None;
        Ok(AuthStatus {
            connected,
            mode: auth.mode,
            account_name: auth.account_name,
            account_handle: auth.account_handle,
            account_avatar: auth.account_avatar,
            last_synced_at: auth.last_synced_at,
            liked_count,
            albums_count,
            playlists_count,
            session_expired: connected && session_expired,
            oauth_configured,
            oauth_client_id_hint,
            local_data_dir: None,
        })
    }

    pub fn get_library_snapshot(&self) -> Result<LibrarySnapshot, String> {
        let liked_ids = self.liked_video_ids()?;
        let offline_ids = self.offline_video_ids().unwrap_or_default();
        let play_counts = self.get_play_counts_map().unwrap_or_default();
        let (offline_tracks, offline_total_bytes) = self.list_offline_tracks()?;
        let scrobble_enabled = self.is_scrobble_enabled();
        let auth_status = self.get_auth_status()?;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;

        let liked_songs = {
            let mut stmt = conn
                .prepare("SELECT data_json FROM liked_songs ORDER BY position ASC")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            let mut list = Vec::new();
            for json in rows.flatten() {
                if let Ok(mut track) = serde_json::from_str::<Track>(&json) {
                    track.liked = true;
                    track.is_offline = offline_ids.contains(&track.video_id);
                    track.play_count = play_counts.get(&track.video_id).copied().unwrap_or(0);
                    list.push(track);
                }
            }
            list
        };

        let saved_albums = {
            let mut stmt = conn
                .prepare("SELECT data_json FROM saved_albums ORDER BY position ASC")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            let mut list = Vec::new();
            for json in rows.flatten() {
                if let Ok(mut album) = serde_json::from_str::<Album>(&json) {
                    album.saved = true;
                    list.push(album);
                }
            }
            list
        };

        let playlists = {
            let mut stmt = conn
                .prepare("SELECT data_json FROM playlists ORDER BY position ASC")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            let mut list = Vec::new();
            for json in rows.flatten() {
                if let Ok(pl) = serde_json::from_str::<Playlist>(&json) {
                    list.push(pl);
                }
            }
            list
        };

        let recent_history = {
            let mut stmt = conn
                .prepare("SELECT data_json FROM play_history ORDER BY id DESC LIMIT 100")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            let mut list = Vec::new();
            for json in rows.flatten() {
                if let Ok(mut track) = serde_json::from_str::<Track>(&json) {
                    track.liked = liked_ids.contains(&track.video_id);
                    track.is_offline = offline_ids.contains(&track.video_id);
                    track.play_count = play_counts.get(&track.video_id).copied().unwrap_or(0);
                    list.push(track);
                }
            }
            list
        };

        Ok(LibrarySnapshot {
            liked_songs,
            saved_albums,
            playlists,
            recent_history,
            offline_tracks,
            offline_total_bytes,
            scrobble_enabled,
            auth_status,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ArtistRef;

    fn sample_track(id: &str, title: &str) -> Track {
        Track {
            video_id: id.to_string(),
            title: title.to_string(),
            artists: vec![ArtistRef {
                name: "Nils Frahm".to_string(),
                browse_id: Some("UC123".to_string()),
            }],
            album: None,
            duration: Some("4:12".to_string()),
            duration_seconds: Some(252),
            thumbnail: None,
            is_explicit: false,
            set_video_id: None,
            feedback_token: None,
            liked: false,
            play_count: 0,
            is_offline: false,
            global_plays: None,
        }
    }

    #[test]
    fn clear_all_local_data_wipes_tables_cleanly() {
        let db = Database::open_in_memory().unwrap();
        db.set_track_liked(&sample_track("v1", "Track 1"), true).unwrap();
        db.set_pref("update_channel", Some("beta")).unwrap();
        assert_eq!(db.liked_video_ids().unwrap().len(), 1);
        db.clear_all_local_data().unwrap();
        assert!(db.liked_video_ids().unwrap().is_empty());
        assert!(db.get_pref("update_channel").unwrap().is_none());
    }

    #[test]
    fn library_sync_and_history_roundtrip() {
        let db = Database::open_in_memory().expect("in-memory db");
        let tracks = vec![
            sample_track("vid1", "Says"),
            sample_track("vid2", "Hammers"),
        ];
        let albums = vec![Album {
            browse_id: "MPREb_1".to_string(),
            title: "Spaces".to_string(),
            artists: vec![ArtistRef {
                name: "Nils Frahm".to_string(),
                browse_id: None,
            }],
            year: Some("2013".to_string()),
            album_type: Some("Album".to_string()),
            thumbnail: None,
            saved: false,
        }];
        let playlists = vec![Playlist {
            playlist_id: "PL1".to_string(),
            browse_id: "VLPL1".to_string(),
            title: "Late Night Piano".to_string(),
            author: Some("User".to_string()),
            track_count: Some("24 songs".to_string()),
            thumbnail: None,
        }];

        db.replace_synced_library(
            Some(&tracks),
            Some(&albums),
            Some(&playlists),
            "2026-12-17T12:00:00Z",
        )
        .unwrap();
        db.record_play(&tracks[0]).unwrap();
        db.record_play(&tracks[1]).unwrap();
        db.record_play(&tracks[0]).unwrap();

        let snap = db.get_library_snapshot().unwrap();
        assert_eq!(snap.liked_songs.len(), 2);
        assert!(snap.liked_songs[0].liked);
        assert_eq!(snap.saved_albums.len(), 1);
        assert!(snap.saved_albums[0].saved);
        assert_eq!(snap.playlists.len(), 1);
        assert_eq!(snap.recent_history.len(), 2);
        assert_eq!(snap.recent_history[0].video_id, "vid1");

        db.set_track_liked(&tracks[0], false).unwrap();
        let ids = db.liked_video_ids().unwrap();
        assert!(!ids.contains("vid1"));
        assert!(ids.contains("vid2"));
    }

    #[test]
    fn offline_tracks_play_counts_and_remote_history_merge() {
        let db = Database::open_in_memory().expect("in-memory db");
        let t1 = sample_track("vidA", "Track A");
        let t2 = sample_track("vidB", "Track B");
        let meta = AudioMeta {
            format_id: "251".to_string(),
            codec: "opus".to_string(),
            bitrate_kbps: 135,
            sample_rate: 48000,
            channels: 2,
            container: "webm".to_string(),
            file_size: 4_500_000,
            is_offline: true,
            global_plays: None,
            loudness_db: None,
        };

        db.upsert_offline_track(&t1, "/tmp/vidA.webm", &meta).unwrap();
        assert_eq!(db.increment_play_count(&t1).unwrap(), 1);
        assert_eq!(db.increment_play_count(&t1).unwrap(), 2);
        let merged = db.merge_synced_history(&[t1.clone(), t2.clone()], None).unwrap();
        assert_eq!(merged, 2);

        let snap = db.get_library_snapshot().unwrap();
        assert_eq!(snap.offline_tracks.len(), 1);
        assert_eq!(snap.offline_total_bytes, 4_500_000);
        assert_eq!(snap.offline_tracks[0].track.play_count, 2);
        assert!(snap.recent_history.iter().any(|t| t.video_id == "vidA" && t.is_offline));

        db.delete_offline_track("vidA").unwrap();
        assert!(db.offline_video_ids().unwrap().is_empty());
    }

    #[test]
    fn partial_sync_preserves_existing_sections() {
        let db = Database::open_in_memory().expect("in-memory db");
        let tracks = vec![sample_track("vid1", "Says")];
        let albums = vec![Album {
            browse_id: "MPREb_1".to_string(),
            title: "Spaces".to_string(),
            artists: vec![ArtistRef {
                name: "Nils Frahm".to_string(),
                browse_id: None,
            }],
            year: Some("2013".to_string()),
            album_type: Some("Album".to_string()),
            thumbnail: None,
            saved: false,
        }];
        let playlists = vec![Playlist {
            playlist_id: "PL1".to_string(),
            browse_id: "VLPL1".to_string(),
            title: "Late Night".to_string(),
            author: Some("User".to_string()),
            track_count: Some("10 tracks".to_string()),
            thumbnail: None,
        }];

        db.replace_synced_library(
            Some(&tracks),
            Some(&albums),
            Some(&playlists),
            "2026-12-18T10:00:00Z",
        )
        .unwrap();

        // Simulate failed liked/playlists fetch (None) and refreshed albums (empty)
        db.replace_synced_library(None, Some(&[]), None, "2026-12-18T10:05:00Z")
            .unwrap();
        let snap = db.get_library_snapshot().unwrap();
        assert_eq!(snap.liked_songs.len(), 1);
        assert_eq!(snap.playlists.len(), 1);
        assert!(snap.saved_albums.is_empty());
    }

    #[test]
    fn merge_history_promotes_relistened_remote_and_keeps_newer_local() {
        let db = Database::open_in_memory().expect("in-memory db");
        let old_a = sample_track("vidA", "Old A");
        let old_b = sample_track("vidB", "Old B");
        let new_local = sample_track("vidNewLocal", "New Local");
        let new_remote = sample_track("vidNewRemote", "New Remote");

        db.record_play(&old_a).unwrap();
        db.record_play(&old_b).unwrap();
        let prev_sync = (Utc::now() + chrono::Duration::milliseconds(1)).to_rfc3339();
        std::thread::sleep(std::time::Duration::from_millis(10));
        db.record_play(&new_local).unwrap();

        // Remote has vidNewRemote newest, then re-listened vidA
        let added = db
            .merge_synced_history(&[new_remote.clone(), old_a.clone()], Some(&prev_sync))
            .unwrap();
        assert_eq!(added, 1);

        let snap = db.get_library_snapshot().unwrap();
        let ids: Vec<&str> = snap
            .recent_history
            .iter()
            .map(|t| t.video_id.as_str())
            .collect();
        assert_eq!(ids, vec!["vidNewLocal", "vidNewRemote", "vidA", "vidB"]);
    }

    #[test]
    fn persists_playback_session_and_session_expired_flag() {
        let db = Database::open_in_memory().expect("in-memory db");
        assert!(db.load_playback_session().is_none());

        let session = PlaybackSession {
            queue: vec![sample_track("vid1", "Intro"), sample_track("vid2", "Outro")],
            queue_index: 1,
            position_seconds: 42.5,
            duration_seconds: 185.0,
            shuffle: true,
            repeat: "all".to_string(),
            saved_at: "2026-12-22T10:00:00Z".to_string(),
        };
        db.save_playback_session(&session).unwrap();
        let loaded = db.load_playback_session().expect("session should exist");
        assert_eq!(loaded.queue.len(), 2);
        assert_eq!(loaded.queue_index, 1);
        assert!((loaded.position_seconds - 42.5).abs() < 0.01);
        assert!(loaded.shuffle);
        assert_eq!(loaded.repeat, "all");

        db.clear_playback_session().unwrap();
        assert!(db.load_playback_session().is_none());

        let auth = StoredAuth {
            mode: AuthMode::Cookie,
            cookie_header: Some("SAPISID=abc".into()),
            ..Default::default()
        };
        db.save_auth(&auth).unwrap();
        assert!(!db.get_auth_status().unwrap().session_expired);
        db.set_session_expired(true).unwrap();
        assert!(db.get_auth_status().unwrap().session_expired);
        db.update_cookie_header("SAPISID=xyz").unwrap();
        assert_eq!(
            db.load_auth().unwrap().cookie_header.as_deref(),
            Some("SAPISID=xyz")
        );
        db.save_auth(&auth).unwrap();
        assert!(!db.get_auth_status().unwrap().session_expired);
    }

    #[test]
    fn persists_oauth_client_config_and_tokens_across_clear_auth() {
        let db = Database::open_in_memory().expect("in-memory db");
        let client_id = "1234567890-abcdef123456.apps.googleusercontent.com";
        db.save_oauth_client_config(Some(client_id), Some("GOCSPX-secret-val"))
            .unwrap();
        let (cid, sec) = db.get_oauth_client_config();
        assert_eq!(cid.as_deref(), Some(client_id));
        assert_eq!(sec.as_deref(), Some("GOCSPX-secret-val"));

        let status = db.get_auth_status().unwrap();
        assert!(status.oauth_configured);
        let hint = status.oauth_client_id_hint.unwrap();
        assert!(hint.contains('…'));
        assert!(!hint.contains("abcdef123456"));

        let auth = StoredAuth {
            mode: AuthMode::OAuth,
            oauth_token: Some("ya29.initial".into()),
            oauth_refresh_token: Some("1//refresh-token".into()),
            oauth_expires_at: Some(1_900_000_000),
            account_name: Some("Listener".into()),
            ..Default::default()
        };
        db.save_auth(&auth).unwrap();
        db.update_oauth_tokens("ya29.refreshed", None, Some(1_900_003_600))
            .unwrap();
        let loaded = db.load_auth().unwrap();
        assert_eq!(loaded.oauth_token.as_deref(), Some("ya29.refreshed"));
        assert_eq!(loaded.oauth_refresh_token.as_deref(), Some("1//refresh-token"));
        assert_eq!(loaded.oauth_expires_at, Some(1_900_003_600));

        db.clear_auth().unwrap();
        let cleared = db.load_auth().unwrap();
        assert_eq!(cleared.mode, AuthMode::None);
        assert!(cleared.oauth_token.is_none());
        assert!(cleared.oauth_refresh_token.is_none());
        assert!(cleared.oauth_expires_at.is_none());

        // Client configuration must remain intact after disconnecting the user account
        let (cid_after, sec_after) = db.get_oauth_client_config();
        assert_eq!(cid_after.as_deref(), Some(client_id));
        assert_eq!(sec_after.as_deref(), Some("GOCSPX-secret-val"));
    }

    #[test]
    fn persists_and_clears_track_acoustic_signatures() {
        use crate::models::{MirFeatures, TrackAcousticFingerprint};
        let db = Database::open_in_memory().expect("in-memory db");
        let sig = TrackAcousticFingerprint {
            video_id: "sig_vid_1".to_string(),
            version: 1,
            features: MirFeatures {
                sub: 0.22,
                bass: 0.26,
                low_mid: 0.14,
                vocal: 0.18,
                presence: 0.10,
                brilliance: 0.06,
                air: 0.04,
                spectral_tilt: -5.0,
                crest_factor: 8.5,
                transient_flux: 0.45,
                vocal_mid_ratio: 0.55,
                vocal_center_contrast: 0.08,
                vocal_syllabic_mod: 0.30,
                spectral_flatness: 0.18,
                harmonic_ratio: 0.62,
                tempo_pulse: 0.44,
                stereo_width: 0.42,
                sample_confidence: 0.92,
            },
            integrated_lufs: -11.4,
            lra_lu: 5.8,
            true_peak_db: -0.6,
            analyzed_at: "2026-12-27T10:00:00Z".to_string(),
        };

        db.save_track_signature(&sig).unwrap();
        let hit = db
            .load_track_signature("sig_vid_1", 1)
            .unwrap()
            .expect("matching version should hit");
        assert!((hit.integrated_lufs - (-11.4)).abs() < 1e-4);
        assert!(db.load_track_signature("sig_vid_1", 2).unwrap().is_none());

        db.clear_all_local_data().unwrap();
        assert!(db.load_track_signature("sig_vid_1", 1).unwrap().is_none());
    }
}
