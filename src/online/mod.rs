//! Anonymous online music providers.
//!
//! Omatunes' audio engine decodes local files, so online results are resolved
//! and cached on disk before they ever reach `AudioCommand::Play`. The YouTube
//! Music calls here use the same public, anonymous web client surface that
//! command-line players use. No account, cookie import, or authenticated media
//! is supported.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

const YT_BASE: &str = "https://music.youtube.com/youtubei/v1";
const SEARCH_FILTERS: [&str; 4] = [
    "EgWKAQIIAWoMEA4QChADEAQQCRAF",               // songs
    "EgWKAQIYAWoMEA4QChADEAQQCRAF",               // albums
    "Eg-KAQwIABAAGAAgACgBMABqChAEEAMQCRAFEAo%3D", // playlists
    "EgWKAQIgAWoMEA4QChADEAQQCRAF",               // artists
];
const UA: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:128.0) Gecko/20100101 Firefox/128.0";
const DEFAULT_SEARCH_LIMIT: usize = 200;
const DEFAULT_CACHE_FILES: usize = 40;
const THUMB_MAX_BYTES: u64 = 2 * 1024 * 1024;
const SEARCH_CACHE_TTL: Duration = Duration::from_secs(600);
static SEARCH_CACHE: OnceLock<Mutex<HashMap<String, (Instant, SearchPage)>>> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SearchKind {
    Songs,
    Albums,
    Playlists,
    Artists,
}

impl SearchKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Songs => "Songs",
            Self::Albums => "Albums",
            Self::Playlists => "Playlists",
            Self::Artists => "Artists",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Songs => Self::Albums,
            Self::Albums => Self::Playlists,
            Self::Playlists => Self::Artists,
            Self::Artists => Self::Songs,
        }
    }

    fn filter(self) -> &'static str {
        SEARCH_FILTERS[self.index()]
    }

    fn index(self) -> usize {
        match self {
            Self::Songs => 0,
            Self::Albums => 1,
            Self::Playlists => 2,
            Self::Artists => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnlineResult {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: Duration,
    pub thumbnail: String,
    /// Browse id for albums, playlists and artist pages.
    pub browse_id: Option<String>,
    pub source_url: String,
}

impl OnlineResult {
    fn from_yt_dlp(value: &Value) -> Option<Self> {
        let id = value.get("id").and_then(Value::as_str)?.trim().to_string();
        if !is_valid_id(&id) {
            return None;
        }
        let mut artist = value
            .get("artist")
            .or_else(|| value.get("channel"))
            .or_else(|| value.get("uploader"))
            .and_then(Value::as_str)
            .unwrap_or("Unknown artist")
            .trim()
            .to_string();
        if let Some(names) = value.get("artists").and_then(Value::as_array) {
            let credited: Vec<String> = names
                .iter()
                .filter_map(|v| v.get("name").and_then(Value::as_str))
                .map(str::to_string)
                .collect();
            if !credited.is_empty() {
                artist = credited.join(", ");
            }
        }
        artist = artist
            .strip_suffix(" - Topic")
            .unwrap_or(&artist)
            .to_string();
        let duration = value
            .get("duration")
            .and_then(Value::as_f64)
            .map(|secs| Duration::from_secs(secs.max(0.0) as u64))
            .unwrap_or_default();
        let thumb = value
            .get("thumbnail")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        Some(Self {
            source_url: watch_url(&id),
            video_id: id,
            title: value
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("Unknown track")
                .trim()
                .to_string(),
            artist,
            album: value
                .get("album")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string(),
            duration,
            thumbnail: thumb,
            browse_id: None,
        })
    }

    /// Stable local-library id, derived from provider identity rather than the
    /// cache filename (which may have a different extension after a resolver
    /// change).
    pub fn library_id(&self) -> i64 {
        stable_id("youtube", &self.video_id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnlineCollection {
    pub browse_id: String,
    pub title: String,
    pub subtitle: String,
    pub kind: SearchKind,
}

#[derive(Debug, Clone, Default)]
pub struct SearchPage {
    pub tracks: Vec<OnlineResult>,
    pub collections: Vec<OnlineCollection>,
    pub continuation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Lyrics {
    pub synced: bool,
    pub lines: Vec<(Duration, String)>,
}

#[derive(Debug, Clone)]
pub struct OnlineSettings {
    pub ytdlp_path: String,
    pub format: String,
    pub search_limit: usize,
    pub download_dir: PathBuf,
    pub cache_files: usize,
}

impl Default for OnlineSettings {
    fn default() -> Self {
        Self {
            ytdlp_path: "yt-dlp".into(),
            format: "bestaudio/best".into(),
            search_limit: DEFAULT_SEARCH_LIMIT,
            download_dir: dirs_home().join("Music/Online"),
            cache_files: DEFAULT_CACHE_FILES,
        }
    }
}

/// A finished download, ready to be added to the local library by a rescan.
#[derive(Debug, Clone)]
pub struct DownloadedTrack {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
}

pub fn watch_url(id: &str) -> String {
    format!("https://music.youtube.com/watch?v={id}")
}

pub fn is_valid_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn stable_id(provider: &str, key: &str) -> i64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (provider, key).hash(&mut hasher);
    let id = (hasher.finish() & 0x7fff_ffff_ffff_ffff) as i64;
    if id == 0 {
        1
    } else {
        id
    }
}

pub fn cache_dir() -> PathBuf {
    cache_home().join("omatunes/online/youtube")
}

pub fn cache_path(id: &str) -> PathBuf {
    cache_dir().join(format!("{id}.audio"))
}

pub fn cached_audio(id: &str) -> Option<PathBuf> {
    let dir = cache_dir();
    let direct = cache_path(id);
    if audio_file_ready(&direct) {
        return Some(direct);
    }
    let entries = std::fs::read_dir(&dir).ok()?;
    let mut found: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            audio_file_ready(p)
                && p.file_stem()
                    .and_then(|s| s.to_str())
                    .map(|s| s == id)
                    .unwrap_or(false)
        })
        .collect();
    found.sort_by_key(|p| p.metadata().and_then(|m| m.modified()).ok());
    found.pop()
}

/// A downloaded file counts as audio only once it is complete, non-empty and
/// actually audio. The cache also holds `<id>.jpg` artwork sidecars, and an
/// older build happily treated one of those as the song; the audio engine then
/// failed to decode a JPEG and skipped on with nothing on screen.
pub fn audio_file_ready(path: &Path) -> bool {
    const AUDIO_EXTS: [&str; 12] = [
        "m4a", "webm", "weba", "opus", "ogg", "oga", "mp3", "flac", "wav", "aac", "mka", "mp4",
    ];
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    AUDIO_EXTS.contains(&ext.to_ascii_lowercase().as_str())
        && path.is_file()
        && !name.ends_with(".part")
        && !name.ends_with(".ytdl")
        && std::fs::metadata(path).is_ok_and(|m| m.len() > 0)
}

/// Recover the YouTube id from a cache path, including the broken legacy shape
/// where a cover sidecar (`<id>.jpg`) was stored as the track itself.
pub fn video_id_from_cache_path(path: &Path) -> Option<String> {
    if !path.starts_with(cache_dir()) {
        return None;
    }
    let stem = path.file_stem()?.to_str()?;
    is_valid_id(stem).then(|| stem.to_string())
}

pub fn prune_cache(keep: usize) {
    let Ok(entries) = std::fs::read_dir(cache_dir()) else {
        return;
    };
    // Never delete the track that startup will restore or the Webby queue it
    // belongs to, even when the operator replays an older cached result.
    let mut protected: HashSet<PathBuf> = crate::db::get(|db| {
        let mut paths = HashSet::new();
        if let Some(path) = &db.last_track_path {
            paths.insert(path.clone());
        }
        paths.extend(db.last_queue_paths.iter().cloned());
        if let Some(webby) = db.playlists.get("Webby") {
            paths.extend(webby.iter().cloned());
        }
        paths
    });
    // Saved/history results live in Omatunes' own store, not in db.json. Keep
    // their audio as well, or the Webby tab silently loses saved tracks.
    if let Ok(text) = std::fs::read_to_string(crate::paths::online_data()) {
        if let Ok(value) = serde_json::from_str::<Value>(&text) {
            if let Some(tracks) = value.get("tracks").and_then(Value::as_array) {
                for path in tracks
                    .iter()
                    .filter_map(|t| t.get("path").and_then(Value::as_str))
                {
                    protected.insert(PathBuf::from(path));
                }
            }
            if let Some(history) = value.get("history").and_then(Value::as_array) {
                for id in history
                    .iter()
                    .filter_map(|t| t.get("video_id").and_then(Value::as_str))
                {
                    if let Some(path) = cached_audio(id) {
                        protected.insert(path);
                    }
                }
            }
        }
    }
    let mut files: Vec<(SystemTime, PathBuf)> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        // Artwork sidecars are not cache entries; counting them would prune
        // audio without ever reclaiming much space.
        .filter(|p| audio_file_ready(p))
        .filter(|p| !protected.contains(p))
        .filter_map(|p| p.metadata().and_then(|m| m.modified()).ok().map(|t| (t, p)))
        .collect();
    if files.len() <= keep {
        return;
    }
    files.sort_by_key(|(t, _)| *t);
    let excess = files.len() - keep;
    for (_, path) in files.into_iter().take(excess) {
        let _ = std::fs::remove_file(&path);
        for ext in ["jpg", "jpeg", "png", "webp"] {
            let _ = std::fs::remove_file(path.with_extension(ext));
        }
    }
}

pub fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(12))
            .user_agent(UA)
            .build()
    })
}

fn client_version() -> String {
    chrono::Utc::now().format("1.%Y%m%d.01.00").to_string()
}

fn context() -> Value {
    json!({
        "client": {
            "clientName": "WEB_REMIX",
            "clientVersion": client_version(),
            "hl": "en",
            "gl": "US",
        }
    })
}

fn post(path: &str, body: Value) -> Result<Value, String> {
    let url = if path.contains('?') {
        format!("{YT_BASE}/{path}")
    } else {
        format!("{YT_BASE}/{path}?prettyPrint=false")
    };
    let response = agent()
        .post(&url)
        .set("Content-Type", "application/json")
        .set("Origin", "https://music.youtube.com")
        .set("Referer", "https://music.youtube.com/")
        .set("X-Youtube-Client-Name", "67")
        .set("X-Youtube-Client-Version", &client_version())
        .send_json(body)
        .map_err(|e| format!("YouTube request failed: {e}"))?;
    response
        .into_json::<Value>()
        .map_err(|e| format!("YouTube returned unreadable JSON: {e}"))
}

fn search_cache_key(kind: SearchKind, query: &str, limit: usize) -> String {
    format!("{}|{}|{}", kind.label(), query.trim().to_lowercase(), limit)
}

fn cached_search(key: &str) -> Option<SearchPage> {
    let cache = SEARCH_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut cache = cache.lock().ok()?;
    match cache.get(key) {
        Some((at, page)) if at.elapsed() <= SEARCH_CACHE_TTL => Some(page.clone()),
        Some(_) => {
            cache.remove(key);
            None
        }
        None => None,
    }
}

fn cache_search(key: String, page: &SearchPage) {
    let cache = SEARCH_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut cache) = cache.lock() {
        cache.retain(|_, (at, _)| at.elapsed() <= SEARCH_CACHE_TTL);
        cache.insert(key, (Instant::now(), page.clone()));
    }
}

fn post_search_page(
    kind: SearchKind,
    query: &str,
    token: Option<&str>,
) -> Result<SearchPage, String> {
    let (body, path) = if let Some(token) = token {
        (
            json!({ "context": context() }),
            format!("search?prettyPrint=false&ctoken={token}&continuation={token}"),
        )
    } else {
        (
            json!({ "query": query, "params": kind.filter(), "context": context() }),
            "search?prettyPrint=false".to_string(),
        )
    };
    let response = post(&path, body)?;
    Ok(parse_search_response(&response, kind))
}

fn append_search_page(page: &mut SearchPage, chunk: SearchPage, limit: usize) {
    for track in chunk.tracks {
        if page.tracks.len() >= limit {
            break;
        }
        if !page.tracks.iter().any(|t| t.video_id == track.video_id) {
            page.tracks.push(track);
        }
    }
    for collection in chunk.collections {
        if page.collections.len() >= limit {
            break;
        }
        if !page
            .collections
            .iter()
            .any(|c| c.browse_id == collection.browse_id)
        {
            page.collections.push(collection);
        }
    }
    page.continuation = chunk.continuation;
}

/// One fast YouTube Music request, used to paint the result list before the
/// slower continuation pages and `yt-dlp` merge finish.
pub fn search_first(kind: SearchKind, query: &str, limit: usize) -> Result<SearchPage, String> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(SearchPage::default());
    }
    let limit = limit.max(1);
    if let Some(page) = cached_search(&search_cache_key(kind, query, limit)) {
        return Ok(page);
    }
    post_search_page(kind, query, None)
}

/// Fill the rest of the configured result cap and merge YouTube's own public
/// search. Continuation pages and `yt-dlp` run at the same time instead of
/// making the user pay for both waits back-to-back.
pub fn search_deep(
    kind: SearchKind,
    query: &str,
    settings: &OnlineSettings,
    first: SearchPage,
) -> Result<SearchPage, String> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(SearchPage::default());
    }
    let limit = settings.search_limit.max(1);
    let cache_key = search_cache_key(kind, query, limit);
    if let Some(page) = cached_search(&cache_key) {
        return Ok(page);
    }

    let (mut page, youtube) =
        std::thread::scope(|scope| -> Result<(SearchPage, Vec<OnlineResult>), String> {
            let youtube_handle = if kind == SearchKind::Songs {
                Some(scope.spawn(|| yt_dlp_search(query, limit, settings)))
            } else {
                None
            };
            let mut page = first;
            let mut seen_tokens: HashSet<String> = page.continuation.iter().cloned().collect();
            let mut first_error = None;
            loop {
                let enough = match kind {
                    SearchKind::Songs => page.tracks.len() >= limit,
                    _ => page.collections.len() >= limit,
                };
                if enough {
                    break;
                }
                let Some(token) = page.continuation.clone() else {
                    break;
                };
                if !seen_tokens.insert(token.clone()) {
                    page.continuation = None;
                    break;
                }
                match post_search_page(kind, query, Some(&token)) {
                    Ok(chunk) => append_search_page(&mut page, chunk, limit),
                    Err(error) => {
                        if first_error.is_none() {
                            first_error = Some(error);
                        }
                        page.continuation = None;
                        break;
                    }
                }
            }
            let youtube = match youtube_handle {
                Some(handle) => match handle.join() {
                    Ok(Ok(tracks)) => tracks,
                    Ok(Err(error)) => {
                        if page.tracks.is_empty() {
                            return Err(error);
                        }
                        Vec::new()
                    }
                    Err(_) => Vec::new(),
                },
                None => Vec::new(),
            };
            if page.tracks.is_empty() && page.collections.is_empty() {
                if let Some(error) = first_error {
                    return Err(error);
                }
            }
            Ok((page, youtube))
        })?;

    if kind == SearchKind::Songs {
        page.tracks = merge_results(page.tracks, youtube, limit);
    }
    if page.tracks.is_empty() && page.collections.is_empty() {
        return Err("No results found".into());
    }
    cache_search(cache_key, &page);
    Ok(page)
}

pub fn search(
    kind: SearchKind,
    query: &str,
    settings: &OnlineSettings,
) -> Result<SearchPage, String> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(SearchPage::default());
    }
    let first = search_first(kind, query, settings.search_limit)?;
    search_deep(kind, query, settings, first)
}

pub fn search_more(token: &str, kind: SearchKind, limit: usize) -> Result<SearchPage, String> {
    if token.is_empty() {
        return Ok(SearchPage::default());
    }
    let url = format!("{YT_BASE}/search?prettyPrint=false&ctoken={token}&continuation={token}");
    let response = agent()
        .post(&url)
        .set("Content-Type", "application/json")
        .set("Origin", "https://music.youtube.com")
        .set("Referer", "https://music.youtube.com/")
        .set("X-Youtube-Client-Name", "67")
        .set("X-Youtube-Client-Version", &client_version())
        .send_json(json!({ "context": context() }))
        .map_err(|e| format!("YouTube continuation failed: {e}"))?
        .into_json::<Value>()
        .map_err(|e| format!("YouTube continuation returned bad JSON: {e}"))?;
    let mut page = parse_search_response(&response, kind);
    page.tracks.truncate(limit.max(1));
    page.collections.truncate(limit.max(1));
    Ok(page)
}

/// Interleave two result lists so both providers stay visible, drop duplicate
/// video ids, and stop at the caller's cap.
fn merge_results(
    first: Vec<OnlineResult>,
    second: Vec<OnlineResult>,
    limit: usize,
) -> Vec<OnlineResult> {
    let mut seen = HashSet::new();
    let mut merged = Vec::new();
    let mut first = first.into_iter().peekable();
    let mut second = second.into_iter().peekable();
    while merged.len() < limit && (first.peek().is_some() || second.peek().is_some()) {
        if let Some(track) = first.next() {
            if seen.insert(track.video_id.clone()) {
                merged.push(track);
            }
        }
        if merged.len() >= limit {
            break;
        }
        if let Some(track) = second.next() {
            if seen.insert(track.video_id.clone()) {
                merged.push(track);
            }
        }
    }
    merged
}

pub fn browse(browse_id: &str) -> Result<Vec<OnlineResult>, String> {
    if browse_id.is_empty() {
        return Ok(Vec::new());
    }
    let mut tracks = Vec::new();
    let mut seen_ids = HashSet::new();
    let mut seen_tokens = HashSet::new();
    let mut token: Option<String> = None;
    loop {
        let (body, path) = if let Some(ref tok) = token {
            (
                json!({ "context": context() }),
                format!("browse?prettyPrint=false&ctoken={tok}&continuation={tok}"),
            )
        } else {
            (
                json!({ "browseId": browse_id, "context": context() }),
                "browse?prettyPrint=false".to_string(),
            )
        };
        let response = post(&path, body)?;
        for item in find_all(&response, "musicResponsiveListItemRenderer") {
            if let Some(track) = parse_list_item(item) {
                if seen_ids.insert(track.video_id.clone()) {
                    tracks.push(track);
                }
            }
        }
        let next = find_continuation(&response);
        match next {
            Some(next) if seen_tokens.insert(next.clone()) => token = Some(next),
            _ => break,
        }
        if tracks.len() >= 500 {
            break;
        }
    }
    if tracks.is_empty() {
        return Err("Nothing playable was found on that page".into());
    }
    Ok(tracks)
}

pub fn artist_songs(name: &str, popular_first: bool) -> Result<Vec<OnlineResult>, String> {
    let mut tracks = Vec::new();
    let page = search(SearchKind::Artists, name, &OnlineSettings::default())?;
    let artist = page
        .collections
        .iter()
        .find(|c| c.title.eq_ignore_ascii_case(name))
        .or_else(|| page.collections.first());
    if let Some(artist) = artist {
        tracks.extend(browse(&artist.browse_id).unwrap_or_default());
    }
    if popular_first {
        let query = format!("{name} songs");
        let mut found = search(SearchKind::Songs, &query, &OnlineSettings::default())?.tracks;
        found.retain(|t| {
            t.artist.eq_ignore_ascii_case(name)
                || t.artist.split(", ").any(|a| a.eq_ignore_ascii_case(name))
        });
        let mut seen: HashSet<String> = tracks.iter().map(|t| t.video_id.clone()).collect();
        for track in found {
            if seen.insert(track.video_id.clone()) {
                tracks.push(track);
            }
        }
    }
    if tracks.is_empty() {
        return Err(format!("No songs found for {name}"));
    }
    Ok(tracks)
}

pub fn radio(seed: &str) -> Result<Vec<OnlineResult>, String> {
    if !is_valid_id(seed) {
        return Err("That track cannot start a radio".into());
    }
    let initial = json!({
        "videoId": seed,
        "playlistId": format!("RDAMVM{seed}"),
        "params": "wAEB",
        "isAudioOnly": true,
        "enablePersistentPlaylistPanel": true,
        "tunerSettingValue": "AUTOMIX_SETTING_NORMAL",
        "context": context(),
    });
    let mut response = post("next", initial)?;
    let mut tracks = Vec::new();
    let mut seen = HashSet::new();
    let mut tokens = HashSet::new();
    for _ in 0..4 {
        for renderer in find_all(&response, "playlistPanelVideoRenderer") {
            if let Some(track) = parse_panel_item(renderer) {
                if seen.insert(track.video_id.clone()) {
                    tracks.push(track);
                }
            }
        }
        let Some(token) = find_continuation(&response) else {
            break;
        };
        if !tokens.insert(token.clone()) || tracks.len() >= 50 {
            break;
        }
        let url = format!("{YT_BASE}/next?prettyPrint=false&ctoken={token}&continuation={token}");
        response = agent()
            .post(&url)
            .set("Content-Type", "application/json")
            .set("Origin", "https://music.youtube.com")
            .set("Referer", "https://music.youtube.com/")
            .set("X-Youtube-Client-Name", "67")
            .set("X-Youtube-Client-Version", &client_version())
            .send_json(json!({ "context": context() }))
            .map_err(|e| format!("Radio continuation failed: {e}"))?
            .into_json::<Value>()
            .map_err(|e| format!("Radio continuation returned bad JSON: {e}"))?;
    }
    if tracks.is_empty() {
        return Err("No similar songs found".into());
    }
    Ok(tracks)
}

pub fn import_url(url: &str, settings: &OnlineSettings) -> Result<Vec<OnlineResult>, String> {
    if !is_supported_import_url(url) {
        return Err("Only public YouTube and YouTube Music URLs can be imported".into());
    }
    parse_ytdlp_lines(&run_ytdlp(
        settings,
        &[
            "--flat-playlist",
            "--dump-json",
            "--no-warnings",
            "--ignore-errors",
            url,
        ],
    )?)
}

pub fn yt_dlp_search(
    query: &str,
    limit: usize,
    settings: &OnlineSettings,
) -> Result<Vec<OnlineResult>, String> {
    let target = format!("ytsearch{limit}:{query}");
    parse_ytdlp_lines(&run_ytdlp(
        settings,
        &[
            "--flat-playlist",
            "--dump-json",
            "--no-warnings",
            "--ignore-errors",
            &target,
        ],
    )?)
}

pub fn parse_ytdlp_lines(text: &str) -> Result<Vec<OnlineResult>, String> {
    let mut tracks = Vec::new();
    let mut seen = HashSet::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("ERROR:") {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if let Some(track) = OnlineResult::from_yt_dlp(&value) {
            if seen.insert(track.video_id.clone()) {
                tracks.push(track);
            }
        }
    }
    Ok(tracks)
}

pub fn download_audio(id: &str, dir: &Path, settings: &OnlineSettings) -> Result<PathBuf, String> {
    if !is_valid_id(id) {
        return Err("Invalid video id".into());
    }
    let is_stream_cache = dir == cache_dir();
    if is_stream_cache {
        prune_cache(settings.cache_files);
    }
    if let Some(path) = audio_in_dir(dir, id).filter(|p| audio_file_ready(p)) {
        return Ok(path);
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not create audio cache: {e}"))?;
    let dir_text = dir.to_string_lossy().to_string();
    let output = format!("{id}.%(ext)s");
    let url = watch_url(id);
    run_ytdlp(
        settings,
        &[
            "-f",
            &settings.format,
            "--no-playlist",
            "--no-warnings",
            "--no-progress",
            "--no-mtime",
            "--concurrent-fragments",
            "4",
            "--retries",
            "3",
            "--fragment-retries",
            "3",
            "--paths",
            &dir_text,
            "-o",
            &output,
            "--",
            &url,
        ],
    )?;
    audio_in_dir(dir, id)
        .filter(|p| audio_file_ready(p))
        .ok_or_else(|| "yt-dlp finished without an audio file".into())
}

/// Download a Webby result as a real library file: tagged title/artist/album,
/// embedded artwork and lyrics, and a safe filename that keeps the video id so
/// the same song can always be found again.
pub fn download_track(
    result: &OnlineResult,
    settings: &OnlineSettings,
) -> Result<DownloadedTrack, String> {
    if !is_valid_id(&result.video_id) {
        return Err("Invalid video id".into());
    }
    let dir = &settings.download_dir;
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not create download folder: {e}"))?;

    let stem = format!(
        "{} - {} [{}]",
        safe_component(&result.artist, 48),
        safe_component(&result.title, 72),
        result.video_id
    );
    let path = if let Some(path) = audio_with_stem(dir, &stem) {
        path
    } else if let Some(raw) = audio_in_dir(dir, &result.video_id).filter(|p| audio_file_ready(p)) {
        // Older builds saved raw `<video-id>.webm` files. Reuse them instead
        // of pulling the same audio a second time.
        let ext = raw
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("webm")
            .to_string();
        let target = dir.join(format!("{stem}.{ext}"));
        std::fs::rename(&raw, &target)
            .map_err(|e| format!("Could not rename downloaded audio: {e}"))?;
        target
    } else {
        let dir_text = dir.to_string_lossy().to_string();
        let template = dir
            .join(format!("{stem}.%(ext)s"))
            .to_string_lossy()
            .to_string();
        run_ytdlp(
            settings,
            &[
                "-f",
                &settings.format,
                "--no-playlist",
                "--no-warnings",
                "--no-progress",
                "--no-mtime",
                "--extract-audio",
                "--audio-format",
                "m4a",
                "--paths",
                &dir_text,
                "-o",
                &template,
                "--",
                &watch_url(&result.video_id),
            ],
        )?;
        audio_with_stem(dir, &stem)
            .ok_or_else(|| "yt-dlp finished without an audio file".to_string())?
    };
    // yt-dlp is asked for M4A above; this also rescues older WebM downloads so
    // Lofty can embed artwork and LRC lyrics in the file.
    let path = ensure_taggable(&path)?;

    let cover = fetch_thumbnail(result);
    let lyrics = fetch_lyrics(&result.title, &result.artist).unwrap_or_default();
    let album = if result.album.trim().is_empty() {
        "Webby"
    } else {
        result.album.trim()
    }
    .to_string();
    crate::library::write_download_tags(
        &path,
        &result.title,
        &result.artist,
        &album,
        "Webby",
        &lyrics_to_lrc(&lyrics),
        cover.as_deref(),
    )
    .map_err(|e| format!("Could not write download tags: {e}"))?;

    // A previous raw download would otherwise appear as a duplicate library
    // track with the video id as its title.
    for stale in raw_downloads(dir, &result.video_id) {
        if stale != path {
            let _ = std::fs::remove_file(stale);
        }
    }

    Ok(DownloadedTrack {
        path,
        title: result.title.clone(),
        artist: result.artist.clone(),
        album,
    })
}

fn ensure_taggable(path: &Path) -> Result<PathBuf, String> {
    let is_webm = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("webm") || e.eq_ignore_ascii_case("mkv"));
    if !is_webm {
        return Ok(path.to_path_buf());
    }
    let target = path.with_extension("m4a");
    let output = Command::new("ffmpeg")
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-y")
        .arg("-i")
        .arg(path)
        .arg("-c:a")
        .arg("aac")
        .arg("-b:a")
        .arg("192k")
        .arg(&target)
        .output()
        .map_err(|e| format!("Could not start ffmpeg: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(last_error(&stderr, "Could not convert WebM audio to M4A"));
    }
    let _ = std::fs::remove_file(path);
    Ok(target)
}

fn safe_component(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        if ch.is_control()
            || matches!(
                ch,
                '/' | '\\' | '%' | ':' | '*' | '?' | '"' | '<' | '>' | '|'
            )
        {
            continue;
        }
        if ch.is_whitespace() {
            if !out.chars().next_back().is_some_and(char::is_whitespace) {
                out.push(' ');
            }
        } else {
            out.push(ch);
        }
    }
    let cleaned = out.trim().trim_matches('.').to_string();
    let mut cleaned = if cleaned.is_empty() {
        "Unknown".to_string()
    } else {
        cleaned
    };
    if cleaned.chars().count() > max_chars {
        cleaned = cleaned.chars().take(max_chars).collect::<String>();
        cleaned = cleaned.trim_end().to_string();
    }
    cleaned
}

fn audio_with_stem(dir: &Path, stem: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut found: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            audio_file_ready(p)
                && crate::library::is_audio_file(p)
                && p.file_stem().and_then(|s| s.to_str()) == Some(stem)
        })
        .collect();
    found.sort_by_key(|p| p.metadata().and_then(|m| m.modified()).ok());
    found.pop()
}

fn raw_downloads(dir: &Path, id: &str) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| audio_file_ready(p) && p.file_stem().and_then(|s| s.to_str()) == Some(id))
        .collect()
}

pub fn fetch_thumbnail(result: &OnlineResult) -> Option<Vec<u8>> {
    let mut best: Option<(u64, Vec<u8>)> = None;

    for url in thumbnail_urls(result) {
        let Ok(response) = agent().get(&url).call() else {
            continue;
        };
        let mut reader = response.into_reader().take(THUMB_MAX_BYTES + 1);
        let mut bytes = Vec::new();
        if reader.read_to_end(&mut bytes).is_err() {
            continue;
        }
        if bytes.len() as u64 > THUMB_MAX_BYTES {
            continue;
        }
        let Some((width, height)) = jpeg_dimensions(&bytes) else {
            continue;
        };

        // `maxresdefault` can return a valid 120x90 placeholder when no full
        // resolution image exists. Anything bigger than that placeholder is
        // already the best answer, so stop instead of paying for every
        // remaining variant.
        let pixels = u64::from(width) * u64::from(height);
        if pixels > 120 * 90 {
            return Some(bytes);
        }
        if best.as_ref().map_or(true, |(current, _)| pixels > *current) {
            best = Some((pixels, bytes));
        }
    }

    best.map(|(_, bytes)| bytes)
}

pub fn fetch_lyrics(title: &str, artist: &str) -> Result<Lyrics, String> {
    let artist = artist.split(", ").next().unwrap_or(artist);
    let url = format!(
        "https://lrclib.net/api/search?track_name={}&artist_name={}",
        urlencode(title),
        urlencode(artist)
    );
    let value: Value = agent()
        .get(&url)
        .set("Accept", "application/json")
        .call()
        .map_err(|e| format!("Lyrics lookup failed: {e}"))?
        .into_json()
        .map_err(|e| format!("Lyrics response was unreadable: {e}"))?;
    let Some(items) = value.as_array() else {
        return Ok(Lyrics::default());
    };
    for item in items {
        let synced = item
            .get("syncedLyrics")
            .and_then(Value::as_str)
            .map(|s| parse_lrc(s))
            .unwrap_or_default();
        if !synced.is_empty() {
            return Ok(Lyrics {
                synced: true,
                lines: synced,
            });
        }
    }
    if let Some(plain) = items
        .first()
        .and_then(|i| i.get("plainLyrics"))
        .and_then(Value::as_str)
    {
        return Ok(Lyrics {
            synced: false,
            lines: vec![(Duration::ZERO, plain.to_string())],
        });
    }
    Ok(Lyrics::default())
}

/// Render fetched lyrics for Omatunes' LRC-capable track model. Unsynced
/// lyrics stay plain text; inventing `[00:00.00]` for them makes the synced
/// lyric view highlight the whole song at once.
pub fn lyrics_to_lrc(lyrics: &Lyrics) -> String {
    if lyrics.lines.is_empty() {
        return String::new();
    }
    if !lyrics.synced {
        return lyrics
            .lines
            .iter()
            .map(|(_, line)| line.as_str())
            .collect::<Vec<_>>()
            .join("\n");
    }
    lyrics
        .lines
        .iter()
        .map(|(at, line)| {
            let secs = at.as_secs_f64();
            format!(
                "[{:02}:{:05.2}] {}",
                (secs / 60.0) as u64,
                secs % 60.0,
                line
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn parse_lrc(source: &str) -> Vec<(Duration, String)> {
    let mut lines = Vec::new();
    for line in source.lines() {
        let line = line.trim();
        if !line.starts_with('[') {
            continue;
        }
        let Some(close) = line.find(']') else {
            continue;
        };
        let Some(secs) = parse_clock(&line[1..close]) else {
            continue;
        };
        let text = line[close + 1..].trim();
        if !text.is_empty() {
            lines.push((Duration::from_secs_f64(secs), text.to_string()));
        }
    }
    lines.sort_by_key(|(at, _)| *at);
    lines
}

fn parse_clock(text: &str) -> Option<f64> {
    let (mins, secs) = text.split_once(':')?;
    let mins: f64 = mins.trim().parse().ok()?;
    let secs: f64 = secs.trim().parse().ok()?;
    Some(mins * 60.0 + secs)
}

fn run_ytdlp(settings: &OnlineSettings, args: &[&str]) -> Result<String, String> {
    let output = Command::new(&settings.ytdlp_path)
        .arg("--ignore-config")
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("Could not start {}: {e}", settings.ytdlp_path))?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.success() {
        return Ok(stdout);
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    Err(last_error(&format!("{stdout}\n{stderr}"), "yt-dlp failed"))
}

fn last_error(output: &str, fallback: &str) -> String {
    output
        .lines()
        .rev()
        .find_map(|line| line.trim().strip_prefix("ERROR:"))
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .unwrap_or(fallback)
        .to_string()
}

fn audio_in_dir(dir: &Path, id: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            audio_file_ready(p)
                && p.file_stem()
                    .and_then(|s| s.to_str())
                    .map(|s| s == id)
                    .unwrap_or(false)
        })
        .collect();
    files.sort_by_key(|p| p.metadata().and_then(|m| m.modified()).ok());
    files.pop()
}

/// Import accepts public YouTube( Music ) links only. This keeps `yt-dlp` from
/// being handed arbitrary sites or login-bearing endpoints by a stray paste.
pub fn is_supported_import_url(url: &str) -> bool {
    let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') {
        return false;
    }
    let host = authority
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        host.as_str(),
        "youtube.com" | "www.youtube.com" | "music.youtube.com" | "youtu.be"
    )
}

fn urlencode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn parse_search_response(value: &Value, kind: SearchKind) -> SearchPage {
    let mut page = SearchPage {
        continuation: find_continuation(value),
        ..SearchPage::default()
    };
    let mut seen_tracks = HashSet::new();
    let mut seen_collections = HashSet::new();
    for renderer in find_all(value, "musicResponsiveListItemRenderer") {
        match kind {
            SearchKind::Songs => {
                if let Some(track) = parse_list_item(renderer) {
                    if seen_tracks.insert(track.video_id.clone()) {
                        page.tracks.push(track);
                    }
                }
            }
            _ => {
                if let Some(collection) = parse_collection(renderer, kind) {
                    if seen_collections.insert(collection.browse_id.clone()) {
                        page.collections.push(collection);
                    }
                }
            }
        }
    }
    page
}

fn parse_list_item(renderer: &Value) -> Option<OnlineResult> {
    let columns = renderer.get("flexColumns")?.as_array()?;
    let title = text_from_column(columns.first()?)?;
    let video_id = deep_find_string(columns.first()?, "videoId")
        .or_else(|| deep_find_string(renderer, "videoId"))?;
    if !is_valid_id(&video_id) {
        return None;
    }
    let mut runs = Vec::new();
    if let Some(second) = columns.get(1) {
        runs.extend(text_runs(second));
    }
    if let Some(fixed) = renderer.get("fixedColumns").and_then(Value::as_array) {
        for item in fixed {
            runs.extend(text_runs(item));
        }
    }
    let metadata: Vec<String> = runs
        .iter()
        .map(|(text, _)| clean_run(text))
        .filter(|s| !s.is_empty())
        .collect();
    let duration = metadata
        .iter()
        .rev()
        .find_map(|s| parse_clock(s))
        .map(|secs| Duration::from_secs(secs as u64))
        .unwrap_or_default();
    let artists: Vec<String> = runs
        .iter()
        .filter_map(|(text, browse)| {
            browse
                .as_ref()
                .filter(|id| id.starts_with("UC"))
                .map(|_| clean_run(text))
        })
        .filter(|s| !s.is_empty() && parse_clock(s).is_none())
        .collect();
    let artist = if artists.is_empty() {
        metadata
            .first()
            .cloned()
            .filter(|s| parse_clock(s).is_none())
            .unwrap_or_else(|| "Unknown artist".into())
    } else {
        artists.join(", ")
    };
    let album = metadata
        .iter()
        .find(|s| !s.eq_ignore_ascii_case(&artist))
        .cloned()
        .unwrap_or_default();
    let thumbnail = best_thumbnail(renderer).unwrap_or_else(|| {
        deep_find_string(renderer, "url")
            .unwrap_or_else(|| format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg"))
    });
    Some(OnlineResult {
        source_url: watch_url(&video_id),
        video_id,
        title,
        artist,
        album,
        duration,
        thumbnail,
        browse_id: None,
    })
}

fn parse_panel_item(renderer: &Value) -> Option<OnlineResult> {
    let video_id = renderer.get("videoId")?.as_str()?.to_string();
    if !is_valid_id(&video_id) {
        return None;
    }
    let title = deep_find_string(renderer.get("title")?, "text")?;
    let mut byline = Vec::new();
    if let Some(value) = renderer.get("longBylineText") {
        byline.extend(
            text_runs(value)
                .into_iter()
                .map(|(text, _)| clean_run(&text))
                .filter(|s| !s.is_empty()),
        );
    }
    let duration = renderer
        .get("lengthText")
        .and_then(|v| {
            deep_find_string(v, "text").or_else(|| {
                v.get("simpleText")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
        })
        .and_then(|s| parse_clock(&s))
        .map(|secs| Duration::from_secs(secs as u64))
        .unwrap_or_default();
    let artist = byline
        .first()
        .cloned()
        .unwrap_or_else(|| "Unknown artist".into());
    let album = byline.get(1).cloned().unwrap_or_default();
    let thumbnail = best_thumbnail(renderer)
        .unwrap_or_else(|| format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg"));
    Some(OnlineResult {
        source_url: watch_url(&video_id),
        video_id,
        title,
        artist,
        album,
        duration,
        thumbnail,
        browse_id: None,
    })
}

fn parse_collection(renderer: &Value, kind: SearchKind) -> Option<OnlineCollection> {
    let columns = renderer.get("flexColumns")?.as_array()?;
    let title = text_from_column(columns.first()?)?;
    let browse_id = deep_find_string(renderer, "browseId")?;
    let valid = match kind {
        SearchKind::Albums => browse_id.starts_with("MPRE"),
        SearchKind::Playlists => browse_id.starts_with("VL"),
        SearchKind::Artists => browse_id.starts_with("UC"),
        SearchKind::Songs => false,
    };
    if !valid {
        return None;
    }
    let subtitle = columns
        .get(1)
        .map(|c| {
            text_runs(c)
                .into_iter()
                .map(|(text, _)| clean_run(&text))
                .collect::<Vec<_>>()
                .join(" · ")
        })
        .unwrap_or_default();
    Some(OnlineCollection {
        browse_id,
        title,
        subtitle,
        kind,
    })
}

fn text_from_column(column: &Value) -> Option<String> {
    let text = column
        .get("musicResponsiveListItemFlexColumnRenderer")?
        .get("text")?;
    deep_find_string(text, "text").or_else(|| {
        text.get("simpleText")
            .and_then(Value::as_str)
            .map(str::to_string)
    })
}

fn text_runs(value: &Value) -> Vec<(String, Option<String>)> {
    let text = value
        .get("musicResponsiveListItemFlexColumnRenderer")
        .and_then(|v| v.get("text"))
        .unwrap_or(value);
    let Some(runs) = text.get("runs").and_then(Value::as_array) else {
        return text
            .get("simpleText")
            .and_then(Value::as_str)
            .map(|s| vec![(s.to_string(), None)])
            .unwrap_or_default();
    };
    runs.iter()
        .filter_map(|run| {
            let text = run.get("text")?.as_str()?.to_string();
            let browse = deep_find_string(run, "browseId");
            Some((text, browse))
        })
        .collect()
}

fn clean_run(text: &str) -> String {
    let mut cleaned = text.trim().to_string();
    for prefix in [
        "Song", "Video", "Episode", "Album", "EP", "Single", "Playlist",
    ] {
        if cleaned.starts_with(prefix) {
            cleaned = cleaned[prefix.len()..].trim().to_string();
        }
    }
    cleaned
}

fn collect_by_key<'a>(value: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                if k == key {
                    out.push(v);
                }
                collect_by_key(v, key, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_by_key(item, key, out);
            }
        }
        _ => {}
    }
}

fn find_all<'a>(value: &'a Value, key: &str) -> Vec<&'a Value> {
    let mut out = Vec::new();
    collect_by_key(value, key, &mut out);
    out
}

/// YouTube Music sends several thumbnail sizes per item. The first `url` is
/// usually a 60px smudge, so choose the largest advertised variant instead.
fn best_thumbnail(value: &Value) -> Option<String> {
    fn walk(value: &Value, best: &mut Option<(u64, String)>) {
        match value {
            Value::Object(map) => {
                if let Some(items) = map.get("thumbnails").and_then(Value::as_array) {
                    for item in items {
                        let Some(url) = item.get("url").and_then(Value::as_str) else {
                            continue;
                        };
                        if !url.starts_with("https://") {
                            continue;
                        }
                        let width = item.get("width").and_then(Value::as_u64).unwrap_or(0);
                        let height = item.get("height").and_then(Value::as_u64).unwrap_or(0);
                        let score = width.saturating_mul(height);
                        let better = best.as_ref().map_or(true, |(current, current_url)| {
                            score > *current || (score == *current && url.len() > current_url.len())
                        });
                        if better {
                            *best = Some((score, url.to_string()));
                        }
                    }
                }
                for child in map.values() {
                    walk(child, best);
                }
            }
            Value::Array(items) => {
                for item in items {
                    walk(item, best);
                }
            }
            _ => {}
        }
    }

    let mut best = None;
    walk(value, &mut best);
    best.map(|(_, url)| url)
}

/// Turn whatever thumbnail the API gave us into an ordered list of candidate
/// full-size images. YouTube's `maxresdefault` is attempted first because the
/// Music API's small `lh3` images look dreadful in a full-screen player.
fn thumbnail_urls(result: &OnlineResult) -> Vec<String> {
    let original = if result.thumbnail.starts_with("http") {
        result.thumbnail.clone()
    } else {
        format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", result.video_id)
    };
    let mut urls = Vec::new();

    for name in [
        "maxresdefault",
        "hq720",
        "sddefault",
        "hqdefault",
        "mqdefault",
    ] {
        let candidate = format!("https://i.ytimg.com/vi/{}/{name}.jpg", result.video_id);
        if !urls.contains(&candidate) {
            urls.push(candidate);
        }
    }

    if original.contains("googleusercontent.com") {
        if let Some(pos) = original.rfind('=') {
            let base = &original[..pos];
            let suffix = &original[pos..];
            if suffix.starts_with("=w") || suffix.starts_with("=s") {
                for candidate in [
                    format!("{base}=w1200-h1200-l90-rj"),
                    format!("{base}=s1200"),
                ] {
                    if !urls.contains(&candidate) {
                        urls.push(candidate);
                    }
                }
            }
        }
    }

    if !urls.contains(&original) {
        urls.push(original);
    }
    urls
}

/// Read the image size straight from a JPEG SOF marker. YouTube serves real
/// JPEGs, but missing variants are often valid 120x90 placeholders, so the
/// magic bytes alone are not enough to judge quality.
fn jpeg_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return None;
    }

    let mut at = 2;
    while at < bytes.len() {
        if bytes[at] != 0xFF {
            at += 1;
            continue;
        }
        while at < bytes.len() && bytes[at] == 0xFF {
            at += 1;
        }
        if at >= bytes.len() {
            break;
        }
        let marker = bytes[at];
        at += 1;

        if marker == 0x01 || marker == 0xD8 || (0xD0..=0xD7).contains(&marker) {
            continue;
        }
        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        if at + 2 > bytes.len() {
            break;
        }
        let len = usize::from(u16::from_be_bytes([bytes[at], bytes[at + 1]]));
        if len < 2 {
            break;
        }
        let is_sof = matches!(
            marker,
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
        );
        if is_sof {
            if at + 7 > bytes.len() {
                break;
            }
            let height = u16::from_be_bytes([bytes[at + 3], bytes[at + 4]]);
            let width = u16::from_be_bytes([bytes[at + 5], bytes[at + 6]]);
            if width > 0 && height > 0 {
                return Some((u32::from(width), u32::from(height)));
            }
            break;
        }
        if at + len > bytes.len() {
            break;
        }
        at += len;
    }
    None
}

fn deep_find_string(value: &Value, key: &str) -> Option<String> {
    match value {
        Value::Object(map) => {
            if let Some(found) = map.get(key).and_then(Value::as_str) {
                return Some(found.to_string());
            }
            for child in map.values() {
                if let Some(found) = deep_find_string(child, key) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(items) => items.iter().find_map(|item| deep_find_string(item, key)),
        _ => None,
    }
}

fn find_continuation(value: &Value) -> Option<String> {
    fn walk(value: &Value, out: &mut Vec<String>) {
        match value {
            Value::Object(map) => {
                for (key, child) in map {
                    if matches!(
                        key.as_str(),
                        "continuationCommand"
                            | "nextContinuationData"
                            | "nextRadioContinuationData"
                            | "continuationEndpoint"
                    ) {
                        if let Some(token) = deep_find_string(child, "token") {
                            out.push(token);
                        }
                    }
                    walk(child, out);
                }
            }
            Value::Array(items) => {
                for item in items {
                    walk(item, out);
                }
            }
            _ => {}
        }
    }
    let mut tokens = Vec::new();
    walk(value, &mut tokens);
    tokens.into_iter().next()
}

fn dirs_home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into()))
}

fn cache_home() -> PathBuf {
    PathBuf::from(
        std::env::var("XDG_CACHE_HOME")
            .unwrap_or_else(|_| dirs_home().join(".cache").to_string_lossy().to_string()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_sidecar_paths_recover_their_video_id() {
        let audio = cache_dir().join("dQw4w9WgXcQ.webm");
        let sidecar = cache_dir().join("dQw4w9WgXcQ.jpg");
        assert_eq!(
            video_id_from_cache_path(&sidecar).as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            video_id_from_cache_path(&audio).as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            video_id_from_cache_path(std::path::Path::new("/music/song.flac")),
            None
        );
    }

    #[test]
    fn parses_ytdlp_jsonl_without_cookies_or_fallback_junk() {
        let input = concat!(
            "{\"id\":\"dQw4w9WgXcQ\",\"title\":\"Never Gonna\",\"artist\":\"Rick\",",
            "\"duration\":211.0,\"album\":\"Album\"}\n",
            "not json\n",
            "ERROR: sign in to confirm you are not a bot\n"
        );
        let tracks = parse_ytdlp_lines(input).unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].video_id, "dQw4w9WgXcQ");
        assert_eq!(tracks[0].artist, "Rick");
        assert_eq!(tracks[0].duration, Duration::from_secs(211));
    }

    fn result(id: &str) -> OnlineResult {
        OnlineResult {
            video_id: id.into(),
            title: id.into(),
            artist: "Artist".into(),
            album: String::new(),
            duration: Duration::from_secs(1),
            thumbnail: String::new(),
            browse_id: None,
            source_url: watch_url(id),
        }
    }

    #[test]
    fn merge_results_interleaves_sources_and_drops_duplicates() {
        let merged = merge_results(
            vec![result("aaaaaaaaaaa"), result("bbbbbbbbbbb")],
            vec![result("ccccccccccc"), result("aaaaaaaaaaa")],
            3,
        );
        let ids: Vec<_> = merged.iter().map(|r| r.video_id.as_str()).collect();
        assert_eq!(ids, ["aaaaaaaaaaa", "ccccccccccc", "bbbbbbbbbbb"]);
    }

    #[test]
    fn cached_searches_ignore_case_and_padding() {
        let page = SearchPage {
            tracks: vec![result("dQw4w9WgXcQ")],
            ..SearchPage::default()
        };
        let key = search_cache_key(SearchKind::Songs, "Never Gonna", 20);
        cache_search(key.clone(), &page);
        assert_eq!(
            key,
            search_cache_key(SearchKind::Songs, " never gonna ", 20)
        );
        assert_eq!(cached_search(&key).map(|p| p.tracks.len()), Some(1));
        assert!(cached_search(&search_cache_key(SearchKind::Albums, "never gonna", 20)).is_none());
        assert!(cached_search(&search_cache_key(SearchKind::Songs, "never gonna", 200)).is_none());
    }

    #[test]
    fn appending_a_page_respects_the_result_cap() {
        let mut page = SearchPage {
            tracks: vec![result("aaaaaaaaaaa")],
            ..SearchPage::default()
        };
        let chunk = SearchPage {
            tracks: vec![
                result("aaaaaaaaaaa"),
                result("bbbbbbbbbbb"),
                result("ccccccccccc"),
            ],
            ..SearchPage::default()
        };
        append_search_page(&mut page, chunk, 2);
        let ids: Vec<_> = page.tracks.iter().map(|r| r.video_id.as_str()).collect();
        assert_eq!(ids, ["aaaaaaaaaaa", "bbbbbbbbbbb"]);
    }

    #[test]
    fn parses_lrc_timestamps() {
        let lyrics = parse_lrc("[00:01.50]first\n[00:03.00]second\n[ar: someone]");
        assert_eq!(lyrics.len(), 2);
        assert_eq!(lyrics[0].1, "first");
        assert_eq!(lyrics[1].0, Duration::from_millis(3000));
    }

    #[test]
    fn download_names_are_safe_for_yt_dlp_templates() {
        assert_eq!(safe_component("A/B: C%? *D*", 40), "AB C D");
        assert_eq!(safe_component("   ", 10), "Unknown");
        let long = "x".repeat(100);
        assert_eq!(safe_component(&long, 12).chars().count(), 12);
    }

    #[test]
    fn unsynced_lyrics_stay_plain_text() {
        let plain = Lyrics {
            synced: false,
            lines: vec![(Duration::ZERO, "first line\nsecond line".into())],
        };
        assert_eq!(lyrics_to_lrc(&plain), "first line\nsecond line");

        let synced = Lyrics {
            synced: true,
            lines: vec![(Duration::from_secs(90), "never gonna".into())],
        };
        assert_eq!(lyrics_to_lrc(&synced), "[01:30.00] never gonna");
    }

    #[test]
    fn ids_are_stable_and_unique_per_provider_key() {
        assert_eq!(stable_id("youtube", "abc"), stable_id("youtube", "abc"));
        assert_ne!(stable_id("youtube", "abc"), stable_id("youtube", "abd"));
        assert!(is_valid_id("dQw4w9WgXcQ"));
        assert!(!is_valid_id("nope"));
    }

    #[test]
    fn continuation_tokens_are_found_recursively() {
        let value = json!({"one": {"continuationCommand": {"token": "abc"}}});
        assert_eq!(find_continuation(&value).as_deref(), Some("abc"));
    }

    #[test]
    fn imports_are_limited_to_public_youtube_hosts() {
        assert!(is_supported_import_url(
            "https://music.youtube.com/playlist?list=PL123"
        ));
        assert!(is_supported_import_url(
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
        ));
        assert!(is_supported_import_url("https://youtu.be/dQw4w9WgXcQ"));
        assert!(!is_supported_import_url(
            "https://youtube.com.evil.invalid/watch?v=dQw4w9WgXcQ"
        ));
        assert!(!is_supported_import_url("file:///etc/passwd"));
        assert!(!is_supported_import_url(
            "https://evil.invalid/?next=https://youtube.com"
        ));
    }

    #[test]
    fn cache_paths_are_scoped_per_video_id() {
        let first = cache_path("dQw4w9WgXcQ");
        let second = cache_path("aaaaaaaaaaa");
        assert_ne!(first, second);
        assert_eq!(first.parent(), Some(cache_dir().as_path()));
        assert_eq!(
            first.file_name().and_then(|s| s.to_str()),
            Some("dQw4w9WgXcQ.audio")
        );
    }

    #[test]
    fn picks_largest_thumbnail_advertised_by_youtube_music() {
        let value = json!({"thumbnail": {"thumbnails": [
            {"url": "https://small.invalid/60.jpg", "width": 60, "height": 60},
            {"url": "https://large.invalid/1200.jpg", "width": 1200, "height": 1200}
        ]}});
        assert_eq!(
            best_thumbnail(&value).as_deref(),
            Some("https://large.invalid/1200.jpg")
        );
    }

    #[test]
    fn thumbnail_candidates_try_high_resolution_sources_first() {
        let result = OnlineResult {
            video_id: "dQw4w9WgXcQ".into(),
            title: "Track".into(),
            artist: "Artist".into(),
            album: String::new(),
            duration: Duration::ZERO,
            thumbnail: "https://lh3.googleusercontent.com/abc=w60-h60-l90-rj".into(),
            browse_id: None,
            source_url: watch_url("dQw4w9WgXcQ"),
        };
        let urls = thumbnail_urls(&result);
        assert!(urls[0].contains("maxresdefault.jpg"));
        assert!(urls.iter().any(|url| url.contains("w1200-h1200")));
        assert!(urls.last().unwrap().contains("googleusercontent.com"));
    }

    #[test]
    fn jpeg_dimensions_reads_the_sof_header() {
        let bytes = [
            0xFF, 0xD8, // SOI
            0xFF, 0xC0, // SOF0
            0x00, 0x11, // segment length
            0x08, // precision
            0x01, 0xE0, // height 480
            0x02, 0x80, // width 640
        ];
        assert_eq!(jpeg_dimensions(&bytes), Some((640, 480)));
    }
}
