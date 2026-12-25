use crate::models::{
    Album, AlbumDetail, AlbumRef, Artist, ArtistDetail, ArtistRef, HomeShelf, LyricsResult,
    Playlist, PlaylistDetail, SearchResults, ShelfItem, Track, WatchQueue,
};
use serde_json::Value;
use std::collections::HashSet;

pub fn collect_text(val: Option<&Value>) -> Option<String> {
    let v = val?;
    if let Some(s) = v.get("simpleText").and_then(|x| x.as_str()) {
        let t = s.trim();
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    if let Some(runs) = v.get("runs").and_then(|x| x.as_array()) {
        let mut out = String::new();
        for run in runs {
            if let Some(text) = run.get("text").and_then(|x| x.as_str()) {
                out.push_str(text);
            }
        }
        let t = out.trim();
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    None
}

pub fn pick_thumbnail(val: Option<&Value>) -> Option<String> {
    let v = val?;
    let thumbs = v
        .get("musicThumbnailRenderer")
        .and_then(|m| m.get("thumbnail"))
        .and_then(|t| t.get("thumbnails"))
        .or_else(|| v.get("thumbnail").and_then(|t| t.get("thumbnails")))
        .or_else(|| v.get("thumbnails"))
        .and_then(|t| t.as_array())?;

    let best = thumbs.last()?.get("url")?.as_str()?;
    Some(upgrade_thumbnail_url(best))
}

pub fn upgrade_thumbnail_url(url: &str) -> String {
    if url.contains("lh3.googleusercontent.com") || url.contains("yt3.ggpht.com") {
        if let Some(eq_idx) = url.rfind('=') {
            let suffix = &url[eq_idx + 1..];
            if suffix.starts_with('w') || suffix.starts_with('s') {
                return format!("{}=w544-h544-l90-rj", &url[..eq_idx]);
            }
        }
    }
    url.to_string()
}

pub fn parse_duration_seconds(text: &str) -> Option<u64> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    match parts.len() {
        2 => {
            let m = parts[0].parse::<u64>().ok()?;
            let s = parts[1].parse::<u64>().ok()?;
            Some(m * 60 + s)
        }
        3 => {
            let h = parts[0].parse::<u64>().ok()?;
            let m = parts[1].parse::<u64>().ok()?;
            let s = parts[2].parse::<u64>().ok()?;
            Some(h * 3600 + m * 60 + s)
        }
        _ => None,
    }
}

fn is_duration_like(s: &str) -> bool {
    let t = s.trim();
    if !t.contains(':') || t.len() > 9 {
        return false;
    }
    parse_duration_seconds(t).is_some()
}

fn is_explicit_item(item: &Value) -> bool {
    if let Some(badges) = item.get("badges").and_then(|b| b.as_array()) {
        for badge in badges {
            let icon_type = badge
                .pointer("/musicInlineBadgeRenderer/icon/iconType")
                .and_then(|x| x.as_str())
                .unwrap_or("");
            if icon_type == "MUSIC_EXPLICIT_BADGE" {
                return true;
            }
        }
    }
    false
}

fn extract_nav_endpoint(val: &Value) -> (Option<String>, Option<String>, Option<String>) {
    let browse_id = val
        .pointer("/browseEndpoint/browseId")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string());
    let page_type = val
        .pointer("/browseEndpoint/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string());
    let video_id = val
        .pointer("/watchEndpoint/videoId")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string());
    (browse_id, page_type, video_id)
}

fn is_global_plays_text(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let has_digit = lower.chars().any(|c| c.is_ascii_digit());
    has_digit
        && (lower.contains("play")
            || lower.contains("view")
            || lower.contains("lượt phát")
            || lower.contains("lượt xem"))
}

type RunsMetadata = (
    Vec<ArtistRef>,
    Option<AlbumRef>,
    Option<String>,
    Option<String>,
    Option<String>,
);

fn is_playlist_count_text(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.chars().any(|c| c.is_ascii_digit())
        && (lower.contains("track")
            || lower.contains("song")
            || lower.contains("video")
            || lower.contains("bài hát"))
}

fn split_playlist_subtitle(subtitle: Option<&str>) -> (Option<String>, Option<String>) {
    let Some(raw) = subtitle else {
        return (None, None);
    };
    let parts: Vec<&str> = raw
        .split(['•', '·'])
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() {
        return (None, None);
    }

    let mut track_count: Option<String> = None;
    let mut author_parts: Vec<&str> = Vec::new();
    for p in parts {
        if track_count.is_none() && is_playlist_count_text(p) {
            track_count = Some(p.to_string());
        } else {
            author_parts.push(p);
        }
    }

    let non_boilerplate: Vec<&str> = author_parts
        .iter()
        .copied()
        .filter(|p| !p.eq_ignore_ascii_case("Playlist"))
        .collect();
    let final_author_parts = if !non_boilerplate.is_empty() {
        non_boilerplate
    } else {
        author_parts
    };
    let author = if final_author_parts.is_empty() {
        None
    } else {
        Some(final_author_parts.join(" • "))
    };
    (author, track_count)
}

fn is_noise_metadata_text(text: &str) -> bool {
    text.eq_ignore_ascii_case("Song")
        || text.eq_ignore_ascii_case("Video")
        || text.eq_ignore_ascii_case("Album")
        || text.eq_ignore_ascii_case("Single")
        || text.eq_ignore_ascii_case("EP")
        || text.eq_ignore_ascii_case("Playlist")
        || text.eq_ignore_ascii_case("Artist")
        || text.contains("monthly")
        || text.contains("listeners")
        || text.contains("subscribers")
}

fn parse_runs_metadata(runs: &[Value]) -> RunsMetadata {
    parse_runs_metadata_inner(runs, false, false)
}

fn parse_runs_metadata_inner(
    runs: &[Value],
    is_album_col: bool,
    allow_multi_plain_artists: bool,
) -> RunsMetadata {
    let mut artists = Vec::new();
    let mut album: Option<AlbumRef> = None;
    let mut duration: Option<String> = None;
    let mut year_or_extra: Option<String> = None;
    let mut global_plays: Option<String> = None;

    for run in runs {
        let text = match run.get("text").and_then(|x| x.as_str()) {
            Some(t) => t.trim(),
            None => continue,
        };
        if text.is_empty() || text == "•" || text == "·" || text == "," || text == "&" {
            continue;
        }
        if is_duration_like(text) {
            duration = Some(text.to_string());
            continue;
        }
        if is_global_plays_text(text) {
            if global_plays.is_none() {
                global_plays = Some(text.to_string());
            }
            continue;
        }
        if let Some(nav) = run.get("navigationEndpoint") {
            let (browse_id, page_type, _) = extract_nav_endpoint(nav);
            let pt = page_type.as_deref().unwrap_or("");
            let bid = browse_id.as_deref().unwrap_or("");
            if pt == "MUSIC_PAGE_TYPE_ALBUM" || bid.starts_with("MPREb_") {
                album = Some(AlbumRef {
                    title: text.to_string(),
                    browse_id,
                });
                continue;
            }
            if pt == "MUSIC_PAGE_TYPE_ARTIST" || bid.starts_with("UC") {
                artists.push(ArtistRef {
                    name: text.to_string(),
                    browse_id,
                });
                continue;
            }
        }
        // Heuristic fallback for plain runs without navigationEndpoint
        if text.len() == 4 && text.chars().all(|c| c.is_ascii_digit()) {
            year_or_extra = Some(text.to_string());
        } else if !is_noise_metadata_text(text) {
            if is_album_col {
                if album.is_none() {
                    album = Some(AlbumRef {
                        title: text.to_string(),
                        browse_id: None,
                    });
                }
            } else if allow_multi_plain_artists || artists.is_empty() {
                artists.push(ArtistRef {
                    name: text.to_string(),
                    browse_id: None,
                });
            }
        }
    }

    (artists, album, duration, year_or_extra, global_plays)
}

fn find_all_objects_by_key<'a>(val: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    match val {
        Value::Object(map) => {
            if let Some(target) = map.get(key) {
                out.push(target);
            }
            for (k, v) in map {
                if k != key {
                    find_all_objects_by_key(v, key, out);
                }
            }
        }
        Value::Array(arr) => {
            for item in arr {
                find_all_objects_by_key(item, key, out);
            }
        }
        _ => {}
    }
}

pub fn parse_responsive_item(
    item: &Value,
    fallback_thumb: Option<&str>,
    fallback_artists: &[ArtistRef],
    fallback_album: Option<&AlbumRef>,
) -> Option<ShelfItem> {
    let flex_cols = item.get("flexColumns").and_then(|x| x.as_array())?;
    let col0_runs = flex_cols
        .first()
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs"))
        .and_then(|r| r.as_array());
    let title = flex_cols
        .first()
        .and_then(|c| collect_text(c.pointer("/musicResponsiveListItemFlexColumnRenderer/text")))?;

    let mut video_id = item
        .pointer("/playlistItemData/videoId")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string());

    if video_id.is_none() {
        video_id = item
            .pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId")
            .and_then(|x| x.as_str())
            .map(|s| s.to_string());
    }
    if video_id.is_none() {
        if let Some(runs) = col0_runs {
            for r in runs {
                if let Some(vid) = r
                    .pointer("/navigationEndpoint/watchEndpoint/videoId")
                    .and_then(|x| x.as_str())
                {
                    video_id = Some(vid.to_string());
                    break;
                }
            }
        }
    }

    let (nav_browse_id, nav_page_type, nav_video_id) = item
        .get("navigationEndpoint")
        .map(extract_nav_endpoint)
        .unwrap_or((None, None, None));
    if video_id.is_none() {
        video_id = nav_video_id;
    }

    let thumb = pick_thumbnail(item.get("thumbnail"))
        .or_else(|| fallback_thumb.map(|s| s.to_string()));

    let mut all_secondary_runs = Vec::new();
    let mut artists = Vec::new();
    let mut album: Option<AlbumRef> = None;
    let mut parsed_duration: Option<String> = None;
    let mut year_or_extra: Option<String> = None;
    let mut global_plays: Option<String> = None;

    for (offset, col) in flex_cols.iter().skip(1).enumerate() {
        let col_idx = offset + 1;
        if let Some(runs) = col
            .pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs")
            .and_then(|r| r.as_array())
        {
            all_secondary_runs.extend(runs.iter().cloned());
            let (col_artists, col_album, col_dur, col_year, col_plays) =
                parse_runs_metadata_inner(runs, col_idx >= 2, col_idx == 1);
            if !col_artists.is_empty() {
                artists.extend(col_artists);
            }
            if album.is_none() && col_album.is_some() {
                album = col_album;
            }
            if parsed_duration.is_none() && col_dur.is_some() {
                parsed_duration = col_dur;
            }
            if year_or_extra.is_none() && col_year.is_some() {
                year_or_extra = col_year;
            }
            if global_plays.is_none() && col_plays.is_some() {
                global_plays = col_plays;
            }
        }
    }

    let fixed_duration = item
        .get("fixedColumns")
        .and_then(|fc| fc.as_array())
        .and_then(|arr| arr.first())
        .and_then(|c| collect_text(c.pointer("/musicResponsiveListItemFixedColumnRenderer/text")))
        .filter(|s| is_duration_like(s));

    if artists.is_empty() && !fallback_artists.is_empty() {
        artists = fallback_artists.to_vec();
    }
    if album.is_none() {
        album = fallback_album.cloned();
    }
    let duration = fixed_duration.or(parsed_duration);
    let duration_seconds = duration.as_deref().and_then(parse_duration_seconds);

    // Check if this is a Track (has video_id and is not purely an Album/Artist/Playlist item)
    let page_type = nav_page_type.as_deref().unwrap_or("");
    let bid = nav_browse_id.as_deref().unwrap_or("");

    if let Some(vid) = video_id {
        let set_video_id = item
            .pointer("/playlistItemData/playlistSetVideoId")
            .and_then(|x| x.as_str())
            .map(|s| s.to_string());
        return Some(ShelfItem::Track {
            track: Track {
                video_id: vid,
                title,
                artists,
                album,
                duration,
                duration_seconds,
                thumbnail: thumb,
                is_explicit: is_explicit_item(item),
                set_video_id,
                feedback_token: None,
                liked: false,
                play_count: 0,
                is_offline: false,
                global_plays,
            },
        });
    }

    if page_type == "MUSIC_PAGE_TYPE_ALBUM" || bid.starts_with("MPREb_") {
        let album_type = all_secondary_runs
            .first()
            .and_then(|r| r.get("text"))
            .and_then(|x| x.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| matches!(s.as_str(), "Album" | "Single" | "EP"));
        return Some(ShelfItem::Album {
            album: Album {
                browse_id: nav_browse_id?,
                title,
                artists,
                year: year_or_extra,
                album_type,
                thumbnail: thumb,
                saved: false,
            },
        });
    }

    if page_type == "MUSIC_PAGE_TYPE_ARTIST"
        || page_type == "MUSIC_PAGE_TYPE_USER_CHANNEL"
        || bid.starts_with("UC")
    {
        let subscribers = all_secondary_runs
            .iter()
            .filter_map(|r| r.get("text").and_then(|x| x.as_str()))
            .find(|s| s.contains("subscriber") || s.contains("listener"))
            .map(|s| s.trim().to_string());
        return Some(ShelfItem::Artist {
            artist: Artist {
                browse_id: nav_browse_id?,
                name: title,
                subscribers,
                thumbnail: thumb,
            },
        });
    }

    if page_type == "MUSIC_PAGE_TYPE_PLAYLIST" || bid.starts_with("VL") || bid.starts_with("RDCLAK") {
        let browse_id = nav_browse_id?;
        let playlist_id = browse_id.strip_prefix("VL").unwrap_or(&browse_id).to_string();
        let author = artists.first().map(|a| a.name.clone());
        return Some(ShelfItem::Playlist {
            playlist: Playlist {
                playlist_id,
                browse_id,
                title,
                author,
                track_count: None,
                thumbnail: thumb,
            },
        });
    }

    None
}

pub fn parse_two_row_item(item: &Value) -> Option<ShelfItem> {
    let title = collect_text(item.get("title"))?;
    let thumb = pick_thumbnail(item.get("thumbnailRenderer"));
    let (nav_browse_id, nav_page_type, nav_video_id) = item
        .get("navigationEndpoint")
        .map(extract_nav_endpoint)
        .unwrap_or((None, None, None));

    let subtitle_runs = item
        .pointer("/subtitle/runs")
        .and_then(|r| r.as_array())
        .cloned()
        .unwrap_or_default();
    let (artists, album, duration, year_or_extra, global_plays) = parse_runs_metadata(&subtitle_runs);

    let play_vid = item
        .pointer("/thumbnailOverlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
        .or(nav_video_id);

    let page_type = nav_page_type.as_deref().unwrap_or("");
    let bid = nav_browse_id.as_deref().unwrap_or("");

    if page_type == "MUSIC_PAGE_TYPE_ALBUM" || bid.starts_with("MPREb_") {
        let album_type = subtitle_runs
            .first()
            .and_then(|r| r.get("text"))
            .and_then(|x| x.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| matches!(s.as_str(), "Album" | "Single" | "EP"));
        return Some(ShelfItem::Album {
            album: Album {
                browse_id: nav_browse_id?,
                title,
                artists,
                year: year_or_extra,
                album_type,
                thumbnail: thumb,
                saved: false,
            },
        });
    }

    if page_type == "MUSIC_PAGE_TYPE_ARTIST"
        || page_type == "MUSIC_PAGE_TYPE_USER_CHANNEL"
        || bid.starts_with("UC")
    {
        let subscribers = collect_text(item.get("subtitle"));
        return Some(ShelfItem::Artist {
            artist: Artist {
                browse_id: nav_browse_id?,
                name: title,
                subscribers,
                thumbnail: thumb,
            },
        });
    }

    if page_type == "MUSIC_PAGE_TYPE_PLAYLIST" || bid.starts_with("VL") || bid.starts_with("RDCLAK") {
        let browse_id = nav_browse_id?;
        let playlist_id = browse_id.strip_prefix("VL").unwrap_or(&browse_id).to_string();
        let subtitle = collect_text(item.get("subtitle"));
        let (author, track_count) = split_playlist_subtitle(subtitle.as_deref());
        return Some(ShelfItem::Playlist {
            playlist: Playlist {
                playlist_id,
                browse_id,
                title,
                author,
                track_count,
                thumbnail: thumb,
            },
        });
    }

    if let Some(vid) = play_vid {
        let duration_seconds = duration.as_deref().and_then(parse_duration_seconds);
        return Some(ShelfItem::Track {
            track: Track {
                video_id: vid,
                title,
                artists,
                album,
                duration,
                duration_seconds,
                thumbnail: thumb,
                is_explicit: false,
                set_video_id: None,
                feedback_token: None,
                liked: false,
                play_count: 0,
                is_offline: false,
                global_plays,
            },
        });
    }

    None
}

pub fn parse_home_shelves(json: &Value) -> Vec<HomeShelf> {
    let mut shelves = Vec::new();
    let mut carousel_nodes = Vec::new();
    find_all_objects_by_key(json, "musicCarouselShelfRenderer", &mut carousel_nodes);

    for shelf in carousel_nodes {
        let header = shelf
            .pointer("/header/musicCarouselShelfBasicHeaderRenderer")
            .unwrap_or(shelf);
        let title = collect_text(header.get("title")).unwrap_or_else(|| "Featured".to_string());
        let strapline = collect_text(header.get("strapline"));
        let mut items = Vec::new();
        if let Some(contents) = shelf.get("contents").and_then(|c| c.as_array()) {
            for entry in contents {
                if let Some(two_row) = entry.get("musicTwoRowItemRenderer") {
                    if let Some(item) = parse_two_row_item(two_row) {
                        items.push(item);
                    }
                } else if let Some(resp) = entry.get("musicResponsiveListItemRenderer") {
                    if let Some(item) = parse_responsive_item(resp, None, &[], None) {
                        items.push(item);
                    }
                }
            }
        }
        if !items.is_empty() {
            shelves.push(HomeShelf {
                title,
                strapline,
                items,
            });
        }
    }

    shelves
}

pub fn parse_search_results(json: &Value, query: &str, filter: &str) -> SearchResults {
    let mut out = SearchResults {
        query: query.to_string(),
        filter: filter.to_string(),
        top_result: None,
        songs: Vec::new(),
        videos: Vec::new(),
        albums: Vec::new(),
        artists: Vec::new(),
        playlists: Vec::new(),
    };

    let mut seen_songs = HashSet::new();
    let mut seen_videos = HashSet::new();
    let mut seen_albums = HashSet::new();
    let mut seen_artists = HashSet::new();
    let mut seen_playlists = HashSet::new();

    let mut push_item = |item: ShelfItem, force_video: bool| match item {
        ShelfItem::Track { track } => {
            if force_video {
                if seen_videos.insert(track.video_id.clone()) {
                    out.videos.push(track);
                }
            } else if seen_songs.insert(track.video_id.clone()) {
                out.songs.push(track);
            }
        }
        ShelfItem::Album { album } => {
            if seen_albums.insert(album.browse_id.clone()) {
                out.albums.push(album);
            }
        }
        ShelfItem::Artist { artist } => {
            if seen_artists.insert(artist.browse_id.clone()) {
                out.artists.push(artist);
            }
        }
        ShelfItem::Playlist { playlist } => {
            if seen_playlists.insert(playlist.browse_id.clone()) {
                out.playlists.push(playlist);
            }
        }
    };

    // Parse Top Result card if present
    let mut card_shelves = Vec::new();
    find_all_objects_by_key(json, "musicCardShelfRenderer", &mut card_shelves);
    if let Some(card) = card_shelves.first() {
        let title = collect_text(card.get("title"));
        let thumb = pick_thumbnail(card.get("thumbnail"));
        let (browse_id, page_type, watch_vid) = card
            .pointer("/title/runs/0/navigationEndpoint")
            .or_else(|| card.get("onTap"))
            .map(extract_nav_endpoint)
            .unwrap_or((None, None, None));
        let subtitle_runs = card
            .pointer("/subtitle/runs")
            .and_then(|r| r.as_array())
            .cloned()
            .unwrap_or_default();
        let (artists, album, duration, year, global_plays) = parse_runs_metadata(&subtitle_runs);

        if let Some(t) = title {
            let pt = page_type.as_deref().unwrap_or("");
            let bid = browse_id.as_deref().unwrap_or("");
            if let Some(vid) = watch_vid {
                let duration_seconds = duration.as_deref().and_then(parse_duration_seconds);
                out.top_result = Some(ShelfItem::Track {
                    track: Track {
                        video_id: vid,
                        title: t,
                        artists,
                        album,
                        duration,
                        duration_seconds,
                        thumbnail: thumb,
                        is_explicit: false,
                        set_video_id: None,
                        feedback_token: None,
                        liked: false,
                        play_count: 0,
                        is_offline: false,
                        global_plays,
                    },
                });
            } else if pt == "MUSIC_PAGE_TYPE_ARTIST" || bid.starts_with("UC") {
                if let Some(bid_str) = browse_id {
                    out.top_result = Some(ShelfItem::Artist {
                        artist: Artist {
                            browse_id: bid_str,
                            name: t,
                            subscribers: collect_text(card.get("subtitle")),
                            thumbnail: thumb,
                        },
                    });
                }
            } else if pt == "MUSIC_PAGE_TYPE_ALBUM" || bid.starts_with("MPREb_") {
                if let Some(bid_str) = browse_id {
                    out.top_result = Some(ShelfItem::Album {
                        album: Album {
                            browse_id: bid_str,
                            title: t,
                            artists,
                            year,
                            album_type: Some("Album".to_string()),
                            thumbnail: thumb,
                            saved: false,
                        },
                    });
                }
            }
        }
        // Also parse items nested inside the top result card's contents
        let card_fallback_artists: Vec<ArtistRef> = match &out.top_result {
            Some(ShelfItem::Artist { artist }) => vec![ArtistRef {
                name: artist.name.clone(),
                browse_id: Some(artist.browse_id.clone()),
            }],
            Some(ShelfItem::Album { album }) => album.artists.clone(),
            _ => Vec::new(),
        };
        if let Some(contents) = card.get("contents").and_then(|c| c.as_array()) {
            for entry in contents {
                if let Some(resp) = entry.get("musicResponsiveListItemRenderer") {
                    if let Some(item) = parse_responsive_item(resp, None, &card_fallback_artists, None) {
                        let is_vid = filter == "videos" || has_video_label(resp);
                        push_item(item, is_vid);
                    }
                }
            }
        }
    }

    let mut shelves = Vec::new();
    find_all_objects_by_key(json, "musicShelfRenderer", &mut shelves);

    for shelf in shelves {
        let shelf_title = collect_text(shelf.get("title"))
            .unwrap_or_default()
            .to_ascii_lowercase();
        let is_video_shelf = shelf_title.contains("video") || filter == "videos";

        if let Some(contents) = shelf.get("contents").and_then(|c| c.as_array()) {
            for entry in contents {
                if let Some(resp) = entry.get("musicResponsiveListItemRenderer") {
                    if let Some(item) = parse_responsive_item(resp, None, &[], None) {
                        let is_vid = is_video_shelf || has_video_label(resp);
                        push_item(item, is_vid);
                    }
                }
            }
        }
    }

    // Newer WEB_REMIX `filter=all` search places ungrouped results in `itemSectionRenderer`
    let mut item_sections = Vec::new();
    find_all_objects_by_key(json, "itemSectionRenderer", &mut item_sections);
    for sec in item_sections {
        if let Some(contents) = sec.get("contents").and_then(|c| c.as_array()) {
            for entry in contents {
                if let Some(resp) = entry.get("musicResponsiveListItemRenderer") {
                    if let Some(item) = parse_responsive_item(resp, None, &[], None) {
                        let is_vid = filter == "videos" || has_video_label(resp);
                        push_item(item, is_vid);
                    }
                }
            }
        }
    }

    out
}

fn has_video_label(item: &Value) -> bool {
    if let Some(cols) = item.get("flexColumns").and_then(|x| x.as_array()) {
        for col in cols.iter().skip(1) {
            if let Some(runs) = col
                .pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs")
                .and_then(|r| r.as_array())
            {
                if runs.iter().any(|r| {
                    r.get("text")
                        .and_then(|x| x.as_str())
                        .map(|s| s.trim().eq_ignore_ascii_case("Video"))
                        .unwrap_or(false)
                }) {
                    return true;
                }
            }
        }
    }
    false
}

pub fn parse_search_suggestions(json: &Value) -> Vec<String> {
    let mut suggestions = Vec::new();
    let mut nodes = Vec::new();
    find_all_objects_by_key(json, "searchSuggestionRenderer", &mut nodes);
    for node in nodes {
        if let Some(text) = collect_text(node.get("suggestion")) {
            if !suggestions.contains(&text) {
                suggestions.push(text);
            }
        }
    }
    suggestions
}

pub fn parse_album_detail(json: &Value, browse_id: &str) -> Option<AlbumDetail> {
    let mut headers = Vec::new();
    find_all_objects_by_key(json, "musicResponsiveHeaderRenderer", &mut headers);
    let mut detail_headers = Vec::new();
    find_all_objects_by_key(json, "musicDetailHeaderRenderer", &mut detail_headers);

    let (title, thumbnail, artists, year, album_type, description, duration, track_count, playlist_id) =
        if let Some(h) = headers.first() {
            let title = collect_text(h.get("title")).unwrap_or_else(|| "Album".to_string());
            let thumb = pick_thumbnail(h.get("thumbnail"));
            let strap_runs = h
                .pointer("/straplineTextOne/runs")
                .and_then(|r| r.as_array())
                .cloned()
                .unwrap_or_default();
            let (artists, _, _, _, _) = parse_runs_metadata(&strap_runs);
            let sub_runs = h
                .pointer("/subtitle/runs")
                .and_then(|r| r.as_array())
                .cloned()
                .unwrap_or_default();
            let mut album_type = None;
            let mut year = None;
            for r in &sub_runs {
                if let Some(t) = r.get("text").and_then(|x| x.as_str()) {
                    let s = t.trim();
                    if matches!(s, "Album" | "Single" | "EP") {
                        album_type = Some(s.to_string());
                    } else if s.len() == 4 && s.chars().all(|c| c.is_ascii_digit()) {
                        year = Some(s.to_string());
                    }
                }
            }
            let second_sub = collect_text(h.get("secondSubtitle"));
            let (track_count, duration) = split_count_duration(second_sub.as_deref());
            let description = collect_text(
                h.pointer("/description/musicDescriptionShelfRenderer/description"),
            );
            let pid = h
                .pointer("/buttons/1/musicPlayButtonRenderer/playNavigationEndpoint/watchPlaylistEndpoint/playlistId")
                .or_else(|| h.pointer("/buttons/0/musicPlayButtonRenderer/playNavigationEndpoint/watchPlaylistEndpoint/playlistId"))
                .and_then(|x| x.as_str())
                .map(|s| s.to_string());
            (
                title,
                thumb,
                artists,
                year,
                album_type,
                description,
                duration,
                track_count,
                pid,
            )
        } else {
            let h = detail_headers.first()?;
            let title = collect_text(h.get("title")).unwrap_or_else(|| "Album".to_string());
            let thumb = pick_thumbnail(h.get("thumbnail"));
            let sub_runs = h
                .pointer("/subtitle/runs")
                .and_then(|r| r.as_array())
                .cloned()
                .unwrap_or_default();
            let (artists, _, _, year, _) = parse_runs_metadata(&sub_runs);
            let second_sub = collect_text(h.get("secondSubtitle"));
            let (track_count, duration) = split_count_duration(second_sub.as_deref());
            let description = collect_text(h.get("description"));
            (
                title,
                thumb,
                artists,
                year,
                Some("Album".to_string()),
                description,
                duration,
                track_count,
                None,
            )
        };

    let album_ref = AlbumRef {
        title: title.clone(),
        browse_id: Some(browse_id.to_string()),
    };

    let mut tracks = Vec::new();
    let mut shelves = Vec::new();
    find_all_objects_by_key(json, "musicShelfRenderer", &mut shelves);
    for shelf in shelves {
        if let Some(contents) = shelf.get("contents").and_then(|c| c.as_array()) {
            for entry in contents {
                if let Some(resp) = entry.get("musicResponsiveListItemRenderer") {
                    if let Some(ShelfItem::Track { track }) = parse_responsive_item(
                        resp,
                        thumbnail.as_deref(),
                        &artists,
                        Some(&album_ref),
                    ) {
                        tracks.push(track);
                    }
                }
            }
        }
    }

    Some(AlbumDetail {
        browse_id: browse_id.to_string(),
        title,
        artists,
        year,
        album_type,
        description,
        duration,
        track_count,
        thumbnail,
        playlist_id,
        saved: false,
        tracks,
    })
}

pub fn parse_artist_detail(json: &Value, browse_id: &str) -> Option<ArtistDetail> {
    let mut headers = Vec::new();
    find_all_objects_by_key(json, "musicImmersiveHeaderRenderer", &mut headers);
    let mut visual_headers = Vec::new();
    find_all_objects_by_key(json, "musicVisualHeaderRenderer", &mut visual_headers);

    let header = headers.first().or_else(|| visual_headers.first())?;
    let name = collect_text(header.get("title"))?;
    let description = collect_text(header.get("description"));
    let thumbnail = pick_thumbnail(header.get("thumbnail"))
        .or_else(|| pick_thumbnail(header.get("foregroundThumbnail")));
    let subscribers = collect_text(header.pointer("/subscriptionButton/subscribeButtonRenderer/subscriberCountText"))
        .or_else(|| collect_text(header.pointer("/subscriptionButton/subscribeButtonRenderer/longSubscriberCountText")));

    let mut top_songs = Vec::new();
    let mut shelves = Vec::new();
    find_all_objects_by_key(json, "musicShelfRenderer", &mut shelves);
    for shelf in shelves {
        if let Some(contents) = shelf.get("contents").and_then(|c| c.as_array()) {
            for entry in contents {
                if let Some(resp) = entry.get("musicResponsiveListItemRenderer") {
                    if let Some(ShelfItem::Track { track }) = parse_responsive_item(
                        resp,
                        None,
                        &[ArtistRef {
                            name: name.clone(),
                            browse_id: Some(browse_id.to_string()),
                        }],
                        None,
                    ) {
                        top_songs.push(track);
                    }
                }
            }
        }
    }

    let mut albums = Vec::new();
    let mut singles = Vec::new();
    let mut related = Vec::new();
    let mut carousels = Vec::new();
    find_all_objects_by_key(json, "musicCarouselShelfRenderer", &mut carousels);
    for c in carousels {
        let shelf_title = collect_text(
            c.pointer("/header/musicCarouselShelfBasicHeaderRenderer/title"),
        )
        .unwrap_or_default()
        .to_ascii_lowercase();
        if let Some(contents) = c.get("contents").and_then(|x| x.as_array()) {
            for entry in contents {
                if let Some(two) = entry.get("musicTwoRowItemRenderer") {
                    if let Some(item) = parse_two_row_item(two) {
                        match item {
                            ShelfItem::Album { album } => {
                                if shelf_title.contains("single") {
                                    singles.push(album);
                                } else {
                                    albums.push(album);
                                }
                            }
                            ShelfItem::Artist { artist } => related.push(artist),
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    Some(ArtistDetail {
        browse_id: browse_id.to_string(),
        name,
        description,
        subscribers,
        thumbnail,
        top_songs,
        albums,
        singles,
        related,
    })
}

pub fn parse_playlist_detail(json: &Value, browse_id: &str) -> (Option<PlaylistDetail>, Option<String>) {
    let mut headers = Vec::new();
    find_all_objects_by_key(json, "musicResponsiveHeaderRenderer", &mut headers);
    let mut detail_headers = Vec::new();
    find_all_objects_by_key(json, "musicDetailHeaderRenderer", &mut detail_headers);
    let mut editable_headers = Vec::new();
    find_all_objects_by_key(json, "musicEditablePlaylistDetailHeaderRenderer", &mut editable_headers);

    let header_val = headers
        .first()
        .copied()
        .or_else(|| detail_headers.first().copied())
        .or_else(|| {
            editable_headers
                .first()
                .and_then(|e| e.pointer("/header/musicResponsiveHeaderRenderer"))
        });

    let title = header_val
        .and_then(|h| collect_text(h.get("title")))
        .unwrap_or_else(|| "Playlist".to_string());
    let thumbnail = header_val.and_then(|h| pick_thumbnail(h.get("thumbnail")));
    let author = header_val.and_then(|h| {
        collect_text(h.get("straplineTextOne")).or_else(|| collect_text(h.get("subtitle")))
    });
    let description = header_val.and_then(|h| {
        collect_text(h.pointer("/description/musicDescriptionShelfRenderer/description"))
            .or_else(|| collect_text(h.get("description")))
    });
    let second_sub = header_val.and_then(|h| collect_text(h.get("secondSubtitle")));
    let (track_count, duration) = split_count_duration(second_sub.as_deref());

    let mut tracks = Vec::new();
    let mut playlist_shelves = Vec::new();
    let mut playlist_conts = Vec::new();
    let mut shelf_conts = Vec::new();
    let mut append_actions = Vec::new();

    find_all_objects_by_key(json, "musicPlaylistShelfRenderer", &mut playlist_shelves);
    find_all_objects_by_key(json, "musicPlaylistShelfContinuation", &mut playlist_conts);
    find_all_objects_by_key(json, "musicShelfContinuation", &mut shelf_conts);
    find_all_objects_by_key(json, "appendContinuationItemsAction", &mut append_actions);

    let push_entries = |entries: &[Value], out: &mut Vec<Track>| {
        for entry in entries {
            if let Some(resp) = entry.get("musicResponsiveListItemRenderer") {
                if resp
                    .get("musicItemRendererDisplayPolicy")
                    .and_then(|x| x.as_str())
                    == Some("MUSIC_ITEM_RENDERER_DISPLAY_POLICY_GREY_OUT")
                {
                    continue;
                }
                if let Some(ShelfItem::Track { track }) =
                    parse_responsive_item(resp, None, &[], None)
                {
                    out.push(track);
                }
            }
        }
    };

    let mut continuation = None;
    let has_specific_containers = !playlist_shelves.is_empty()
        || !playlist_conts.is_empty()
        || !shelf_conts.is_empty()
        || !append_actions.is_empty();

    if has_specific_containers {
        for shelf in playlist_shelves
            .into_iter()
            .chain(playlist_conts)
            .chain(shelf_conts)
        {
            if let Some(contents) = shelf.get("contents").and_then(|c| c.as_array()) {
                push_entries(contents, &mut tracks);
            }
            if continuation.is_none() {
                continuation = extract_continuation(shelf);
            }
        }
        for action in append_actions {
            if let Some(items) = action.get("continuationItems").and_then(|c| c.as_array()) {
                push_entries(items, &mut tracks);
            }
            if continuation.is_none() {
                continuation = extract_continuation(action);
            }
        }
    } else {
        let mut fallback_shelves = Vec::new();
        find_all_objects_by_key(json, "musicShelfRenderer", &mut fallback_shelves);
        for shelf in fallback_shelves {
            let title = collect_text(shelf.get("title"))
                .unwrap_or_default()
                .to_ascii_lowercase();
            if title == "suggestions" {
                continue;
            }
            if let Some(contents) = shelf.get("contents").and_then(|c| c.as_array()) {
                push_entries(contents, &mut tracks);
            }
            if continuation.is_none() {
                continuation = extract_continuation(shelf);
            }
        }
        if continuation.is_none() {
            continuation = extract_continuation(json);
        }
    }

    let playlist_id = browse_id.strip_prefix("VL").unwrap_or(browse_id).to_string();
    (
        Some(PlaylistDetail {
            browse_id: browse_id.to_string(),
            playlist_id,
            title,
            author,
            description,
            track_count,
            duration,
            thumbnail,
            tracks,
        }),
        continuation,
    )
}

pub fn parse_watch_queue(json: &Value) -> WatchQueue {
    let mut tracks = Vec::new();
    let mut seen = HashSet::new();
    let mut nodes = Vec::new();
    find_all_objects_by_key(json, "playlistPanelVideoRenderer", &mut nodes);

    for node in nodes {
        let vid = match node.get("videoId").and_then(|x| x.as_str()) {
            Some(v) if !v.is_empty() => v.to_string(),
            _ => continue,
        };
        if !seen.insert(vid.clone()) {
            continue;
        }
        let title = collect_text(node.get("title")).unwrap_or_else(|| "Unknown Track".to_string());
        let long_runs = node
            .pointer("/longBylineText/runs")
            .and_then(|r| r.as_array())
            .cloned()
            .unwrap_or_default();
        let (artists, album, _, _, global_plays) = parse_runs_metadata(&long_runs);
        let duration = collect_text(node.get("lengthText"));
        let duration_seconds = duration.as_deref().and_then(parse_duration_seconds);
        let thumbnail = pick_thumbnail(node.get("thumbnail"));
        tracks.push(Track {
            video_id: vid,
            title,
            artists,
            album,
            duration,
            duration_seconds,
            thumbnail,
            is_explicit: is_explicit_item(node),
            set_video_id: None,
            feedback_token: None,
            liked: false,
            play_count: 0,
            is_offline: false,
            global_plays,
        });
    }

    let playlist_id = json
        .pointer("/contents/singleColumnMusicWatchNextResultsRenderer/tabbedRenderer/watchNextTabbedResultsRenderer/tabs/0/tabRenderer/content/musicQueueRenderer/content/playlistPanelRenderer/playlistId")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string());

    let mut lyrics_browse_id = None;
    let mut tabs = Vec::new();
    find_all_objects_by_key(json, "tabRenderer", &mut tabs);
    for tab in tabs {
        let title = tab.get("title").and_then(|x| x.as_str()).unwrap_or("");
        if title.eq_ignore_ascii_case("Lyrics") {
            if let Some(bid) = tab
                .pointer("/endpoint/browseEndpoint/browseId")
                .and_then(|x| x.as_str())
            {
                lyrics_browse_id = Some(bid.to_string());
                break;
            }
        }
    }

    WatchQueue {
        playlist_id,
        lyrics_browse_id,
        tracks,
    }
}

pub fn parse_lyrics(json: &Value) -> LyricsResult {
    let mut shelves = Vec::new();
    find_all_objects_by_key(json, "musicDescriptionShelfRenderer", &mut shelves);
    for shelf in shelves {
        let lyrics = collect_text(shelf.get("description"));
        let source = collect_text(shelf.get("footer"));
        if lyrics.is_some() {
            return LyricsResult { lyrics, source };
        }
    }
    LyricsResult {
        lyrics: None,
        source: None,
    }
}

pub fn parse_account_info(json: &Value) -> (Option<String>, Option<String>, Option<String>) {
    let mut headers = Vec::new();
    find_all_objects_by_key(json, "activeAccountHeaderRenderer", &mut headers);
    if let Some(h) = headers.first() {
        let name = collect_text(h.get("accountName"));
        let handle = collect_text(h.get("channelHandle")).or_else(|| collect_text(h.get("email")));
        let avatar = pick_thumbnail(h.get("accountPhoto"));
        return (name, handle, avatar);
    }
    (None, None, None)
}

pub fn parse_library_saved_albums(json: &Value) -> (Vec<Album>, Option<String>) {
    let mut albums = Vec::new();
    let mut seen = HashSet::new();

    let mut two_rows = Vec::new();
    find_all_objects_by_key(json, "musicTwoRowItemRenderer", &mut two_rows);
    for node in two_rows {
        if let Some(ShelfItem::Album { mut album }) = parse_two_row_item(node) {
            if seen.insert(album.browse_id.clone()) {
                album.saved = true;
                albums.push(album);
            }
        }
    }

    let mut resp_rows = Vec::new();
    find_all_objects_by_key(json, "musicResponsiveListItemRenderer", &mut resp_rows);
    for node in resp_rows {
        if let Some(ShelfItem::Album { mut album }) = parse_responsive_item(node, None, &[], None) {
            if seen.insert(album.browse_id.clone()) {
                album.saved = true;
                albums.push(album);
            }
        }
    }

    let continuation = extract_continuation(json);
    (albums, continuation)
}

pub fn parse_library_playlists(json: &Value) -> (Vec<Playlist>, Option<String>) {
    let mut playlists = Vec::new();
    let mut seen = HashSet::new();

    let mut two_rows = Vec::new();
    find_all_objects_by_key(json, "musicTwoRowItemRenderer", &mut two_rows);
    for node in two_rows {
        if let Some(ShelfItem::Playlist { playlist }) = parse_two_row_item(node) {
            if seen.insert(playlist.browse_id.clone()) {
                playlists.push(playlist);
            }
        }
    }

    let mut resp_rows = Vec::new();
    find_all_objects_by_key(json, "musicResponsiveListItemRenderer", &mut resp_rows);
    for node in resp_rows {
        if let Some(ShelfItem::Playlist { playlist }) =
            parse_responsive_item(node, None, &[], None)
        {
            if seen.insert(playlist.browse_id.clone()) {
                playlists.push(playlist);
            }
        }
    }

    let continuation = extract_continuation(json);
    (playlists, continuation)
}

pub fn extract_continuation(val: &Value) -> Option<String> {
    let mut conts = Vec::new();
    find_all_objects_by_key(val, "nextContinuationData", &mut conts);
    for c in conts {
        if let Some(tok) = c.get("continuation").and_then(|x| x.as_str()) {
            return Some(tok.to_string());
        }
    }
    let mut items = Vec::new();
    find_all_objects_by_key(val, "continuationEndpoint", &mut items);
    for c in items {
        if let Some(tok) = c
            .pointer("/continuationCommand/token")
            .and_then(|x| x.as_str())
        {
            return Some(tok.to_string());
        }
    }
    None
}

fn split_count_duration(text: Option<&str>) -> (Option<String>, Option<String>) {
    let Some(t) = text else {
        return (None, None);
    };
    let parts: Vec<&str> = t.split('•').map(|p| p.trim()).filter(|p| !p.is_empty()).collect();
    match parts.as_slice() {
        [a, b] => (Some(a.to_string()), Some(b.to_string())),
        [a] => (Some(a.to_string()), None),
        _ => (None, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_responsive_song_and_search_results() {
        let fixture = json!({
            "contents": {
                "tabbedSearchResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [{
                                        "musicShelfRenderer": {
                                            "title": { "runs": [{ "text": "Songs" }] },
                                            "contents": [{
                                                "musicResponsiveListItemRenderer": {
                                                    "playlistItemData": { "videoId": "5NV6Rdv1a3I" },
                                                    "thumbnail": {
                                                        "musicThumbnailRenderer": {
                                                            "thumbnail": {
                                                                "thumbnails": [{ "url": "https://lh3.googleusercontent.com/abc=w120-h120-l90-rj" }]
                                                            }
                                                        }
                                                    },
                                                    "flexColumns": [
                                                        {
                                                            "musicResponsiveListItemFlexColumnRenderer": {
                                                                "text": { "runs": [{ "text": "Get Lucky" }] }
                                                            }
                                                        },
                                                        {
                                                            "musicResponsiveListItemFlexColumnRenderer": {
                                                                "text": {
                                                                    "runs": [
                                                                        {
                                                                            "text": "Daft Punk",
                                                                            "navigationEndpoint": {
                                                                                "browseEndpoint": {
                                                                                    "browseId": "UC_daft",
                                                                                    "browseEndpointContextSupportedConfigs": {
                                                                                        "browseEndpointContextMusicConfig": { "pageType": "MUSIC_PAGE_TYPE_ARTIST" }
                                                                                    }
                                                                                }
                                                                            }
                                                                        },
                                                                        { "text": " • " },
                                                                        {
                                                                            "text": "Random Access Memories",
                                                                            "navigationEndpoint": {
                                                                                "browseEndpoint": {
                                                                                    "browseId": "MPREb_ram",
                                                                                    "browseEndpointContextSupportedConfigs": {
                                                                                        "browseEndpointContextMusicConfig": { "pageType": "MUSIC_PAGE_TYPE_ALBUM" }
                                                                                    }
                                                                                }
                                                                            }
                                                                        },
                                                                        { "text": " • " },
                                                                        { "text": "6:09" }
                                                                    ]
                                                                }
                                                            }
                                                        }
                                                    ]
                                                }
                                            }]
                                        }
                                    }]
                                }
                            }
                        }
                    }]
                }
            }
        });

        let res = parse_search_results(&fixture, "Daft Punk", "all");
        assert_eq!(res.songs.len(), 1);
        let song = &res.songs[0];
        assert_eq!(song.video_id, "5NV6Rdv1a3I");
        assert_eq!(song.title, "Get Lucky");
        assert_eq!(song.artists[0].name, "Daft Punk");
        assert_eq!(song.album.as_ref().unwrap().title, "Random Access Memories");
        assert_eq!(song.duration_seconds, Some(369));
        assert!(song.thumbnail.as_deref().unwrap().contains("w544-h544"));
    }

    #[test]
    fn parses_two_row_saved_album() {
        let fixture = json!({
            "items": [{
                "musicTwoRowItemRenderer": {
                    "title": { "runs": [{ "text": "Discovery" }] },
                    "subtitle": {
                        "runs": [
                            { "text": "Album" },
                            { "text": " • " },
                            { "text": "Daft Punk", "navigationEndpoint": { "browseEndpoint": { "browseId": "UC_daft" } } },
                            { "text": " • " },
                            { "text": "2001" }
                        ]
                    },
                    "navigationEndpoint": {
                        "browseEndpoint": {
                            "browseId": "MPREb_disc",
                            "browseEndpointContextSupportedConfigs": {
                                "browseEndpointContextMusicConfig": { "pageType": "MUSIC_PAGE_TYPE_ALBUM" }
                            }
                        }
                    }
                }
            }]
        });

        let (albums, _) = parse_library_saved_albums(&fixture);
        assert_eq!(albums.len(), 1);
        assert_eq!(albums[0].browse_id, "MPREb_disc");
        assert_eq!(albums[0].year.as_deref(), Some("2001"));
        assert!(albums[0].saved);
    }

    #[test]
    fn parses_item_section_search_results() {
        let fixture = json!({
            "contents": {
                "tabbedSearchResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [
                                        {
                                            "itemSectionRenderer": {
                                                "contents": [{
                                                    "musicResponsiveListItemRenderer": {
                                                        "navigationEndpoint": {
                                                            "browseEndpoint": {
                                                                "browseId": "MPREb_K8qWMWVqXGi",
                                                                "browseEndpointContextSupportedConfigs": {
                                                                    "browseEndpointContextMusicConfig": { "pageType": "MUSIC_PAGE_TYPE_ALBUM" }
                                                                }
                                                            }
                                                        },
                                                        "flexColumns": [
                                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Random Access Memories" }] } } },
                                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Album" }, { "text": " • " }, { "text": "Daft Punk" }, { "text": " • " }, { "text": "2013" }] } } }
                                                        ]
                                                    }
                                                }]
                                            }
                                        },
                                        {
                                            "itemSectionRenderer": {
                                                "contents": [{
                                                    "musicResponsiveListItemRenderer": {
                                                        "playlistItemData": { "videoId": "FGBhQbmPwH8" },
                                                        "flexColumns": [
                                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "One More Time" }] } } },
                                                            { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Video" }, { "text": " • " }, { "text": "Daft Punk" }, { "text": " • " }, { "text": "5:20" }] } } }
                                                        ]
                                                    }
                                                }]
                                            }
                                        }
                                    ]
                                }
                            }
                        }
                    }]
                }
            }
        });

        let res = parse_search_results(&fixture, "Daft Punk", "all");
        assert_eq!(res.albums.len(), 1);
        assert_eq!(res.albums[0].title, "Random Access Memories");
        assert_eq!(res.videos.len(), 1);
        assert_eq!(res.videos[0].video_id, "FGBhQbmPwH8");
    }

    #[test]
    fn parses_global_plays_on_responsive_song() {
        let fixture = json!({
            "playlistItemData": { "videoId": "fRyhqobl0sk" },
            "flexColumns": [
                {
                    "musicResponsiveListItemFlexColumnRenderer": {
                        "text": { "runs": [{ "text": "Thức Giấc" }] }
                    }
                },
                {
                    "musicResponsiveListItemFlexColumnRenderer": {
                        "text": {
                            "runs": [
                                { "text": "Da LAB" },
                                { "text": " • " },
                                { "text": "142M plays" },
                                { "text": " • " },
                                { "text": "4:29" }
                            ]
                        }
                    }
                }
            ]
        });

        let Some(ShelfItem::Track { track }) = parse_responsive_item(&fixture, None, &[], None) else {
            panic!("expected Track");
        };
        assert_eq!(track.global_plays.as_deref(), Some("142M plays"));
        assert_eq!(track.duration.as_deref(), Some("4:29"));
        assert_eq!(track.artists[0].name, "Da LAB");
    }

    #[test]
    fn parses_vllm_append_continuation_items_and_token() {
        let fixture = json!({
            "onResponseReceivedActions": [{
                "appendContinuationItemsAction": {
                    "continuationItems": [
                        {
                            "musicResponsiveListItemRenderer": {
                                "playlistItemData": { "videoId": "vid_page2_1" },
                                "flexColumns": [
                                    { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Song Two" }] } } },
                                    { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Artist A" }, { "text": ", " }, { "text": "Artist B" }] } } },
                                    { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Plain Album" }] } } }
                                ]
                            }
                        },
                        {
                            "musicResponsiveListItemRenderer": {
                                "playlistItemData": { "videoId": "vid_grey" },
                                "musicItemRendererDisplayPolicy": "MUSIC_ITEM_RENDERER_DISPLAY_POLICY_GREY_OUT",
                                "flexColumns": [
                                    { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Unavailable" }] } } }
                                ]
                            }
                        },
                        {
                            "continuationItemRenderer": {
                                "continuationEndpoint": {
                                    "continuationCommand": { "token": "NEXT_PAGE_TOK" }
                                }
                            }
                        }
                    ]
                }
            }]
        });

        let (detail_opt, cont) = parse_playlist_detail(&fixture, "VLLM");
        let detail = detail_opt.expect("detail");
        assert_eq!(detail.tracks.len(), 1);
        assert_eq!(detail.tracks[0].video_id, "vid_page2_1");
        assert_eq!(detail.tracks[0].artists.len(), 2);
        assert_eq!(detail.tracks[0].album.as_ref().unwrap().title, "Plain Album");
        assert_eq!(cont.as_deref(), Some("NEXT_PAGE_TOK"));
    }

    #[test]
    fn parses_music_shelf_continuation() {
        let fixture = json!({
            "continuationContents": {
                "musicShelfContinuation": {
                    "contents": [{
                        "musicResponsiveListItemRenderer": {
                            "playlistItemData": { "videoId": "vid_cont_1" },
                            "flexColumns": [
                                { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Cont Song" }] } } },
                                { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Singer" }] } } }
                            ]
                        }
                    }]
                }
            }
        });

        let (detail_opt, cont) = parse_playlist_detail(&fixture, "FEmusic_liked_videos");
        let detail = detail_opt.expect("detail");
        assert_eq!(detail.tracks.len(), 1);
        assert_eq!(detail.tracks[0].video_id, "vid_cont_1");
        assert!(cont.is_none());
    }

    #[test]
    fn ignores_suggestions_shelf_and_grey_out_tracks_in_playlist() {
        let fixture = json!({
            "contents": {
                "twoColumnBrowseResultsRenderer": {
                    "secondaryContents": {
                        "sectionListRenderer": {
                            "contents": [
                                {
                                    "musicPlaylistShelfRenderer": {
                                        "contents": [
                                            {
                                                "musicResponsiveListItemRenderer": {
                                                    "playlistItemData": { "videoId": "real_1" },
                                                    "flexColumns": [
                                                        { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Real Track" }] } } }
                                                    ]
                                                }
                                            },
                                            {
                                                "musicResponsiveListItemRenderer": {
                                                    "playlistItemData": { "videoId": "grey_1" },
                                                    "musicItemRendererDisplayPolicy": "MUSIC_ITEM_RENDERER_DISPLAY_POLICY_GREY_OUT",
                                                    "flexColumns": [
                                                        { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Deleted" }] } } }
                                                    ]
                                                }
                                            }
                                        ]
                                    }
                                },
                                {
                                    "musicShelfRenderer": {
                                        "title": { "runs": [{ "text": "Suggestions" }] },
                                        "contents": [{
                                            "musicResponsiveListItemRenderer": {
                                                "playlistItemData": { "videoId": "suggested_1" },
                                                "flexColumns": [
                                                    { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Not In Playlist" }] } } }
                                                ]
                                            }
                                        }]
                                    }
                                }
                            ]
                        }
                    }
                }
            }
        });

        let (detail_opt, _) = parse_playlist_detail(&fixture, "VLPL123");
        let detail = detail_opt.expect("detail");
        assert_eq!(detail.tracks.len(), 1);
        assert_eq!(detail.tracks[0].video_id, "real_1");
    }

    #[test]
    fn ignores_outer_section_list_suggestions_continuation() {
        let fixture = json!({
            "contents": {
                "twoColumnBrowseResultsRenderer": {
                    "secondaryContents": {
                        "sectionListRenderer": {
                            "contents": [{
                                "musicPlaylistShelfRenderer": {
                                    "contents": [{
                                        "musicResponsiveListItemRenderer": {
                                            "playlistItemData": { "videoId": "real_1" },
                                            "flexColumns": [
                                                { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Real Track" }] } } }
                                            ]
                                        }
                                    }]
                                }
                            }],
                            "continuations": [{
                                "nextContinuationData": { "continuation": "SUGGESTIONS_TOKEN" }
                            }]
                        }
                    }
                }
            }
        });

        let (detail_opt, cont) = parse_playlist_detail(&fixture, "VLPLQPIOSeG274s");
        let detail = detail_opt.expect("detail");
        assert_eq!(detail.tracks.len(), 1);
        assert!(cont.is_none());
    }

    #[test]
    fn splits_playlist_two_row_author_and_track_count() {
        let fixture = json!({
            "items": [{
                "musicTwoRowItemRenderer": {
                    "title": { "runs": [{ "text": "Song" }] },
                    "subtitle": {
                        "runs": [
                            { "text": "Cherry MorningStars" },
                            { "text": " • " },
                            { "text": "18 tracks" }
                        ]
                    },
                    "navigationEndpoint": {
                        "browseEndpoint": {
                            "browseId": "VLPLQPIOSeG274s",
                            "browseEndpointContextSupportedConfigs": {
                                "browseEndpointContextMusicConfig": { "pageType": "MUSIC_PAGE_TYPE_PLAYLIST" }
                            }
                        }
                    }
                }
            }]
        });

        let (pls, _) = parse_library_playlists(&fixture);
        assert_eq!(pls.len(), 1);
        assert_eq!(pls[0].author.as_deref(), Some("Cherry MorningStars"));
        assert_eq!(pls[0].track_count.as_deref(), Some("18 tracks"));
    }
}
