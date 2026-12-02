//! App-side glue for anonymous online playback.
//!
//! The provider module does the network work; this module converts results to
//! Omatunes tracks, stages downloads into the local cache, and keeps the
//! online-specific state out of the already enormous main app module.

use super::*;
use crate::online as provider;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum OnlineMode {
    #[default]
    Search,
    Collection,
    History,
}

pub(super) fn is_current_token(token: u64, current: u64) -> bool {
    token == current
}

/// A Webby cache path is playable only when the download finished. A leftover
/// `.part` file is deliberately ignored; the audio engine cannot decode it.
pub(super) fn audio_file_ready(path: &std::path::Path) -> bool {
    provider::audio_file_ready(path)
}

/// Webby's streaming cache is not part of the music library. Writing xLIKE
/// tags into those temporary files is pointless and can disturb a playing
/// file, so likes for them live only in Omatunes' db.
pub(super) fn is_cache_path(path: &std::path::Path) -> bool {
    path.starts_with(provider::cache_dir())
}

/// Older builds recorded a cover sidecar (`<id>.jpg`) as the track itself
/// because every non-empty cache file counted as audio. Resolve the real audio
/// for that video id so stored tracks and saved queue paths heal on load.
pub(super) fn repair_webby_path(path: PathBuf) -> PathBuf {
    if audio_file_ready(&path) {
        return path;
    }
    provider::video_id_from_cache_path(&path)
        .and_then(|id| provider::cached_audio(&id))
        .unwrap_or(path)
}

fn repair_webby_track(mut track: Track) -> Track {
    let repaired = repair_webby_path(track.path.clone());
    if repaired == track.path {
        return track;
    }
    // The broken path was usually the artwork itself. Keep it as the sleeve for
    // the recovered audio so the last played cover survives the repair.
    let was_image = track
        .path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| {
            matches!(
                e.to_ascii_lowercase().as_str(),
                "jpg" | "jpeg" | "png" | "webp"
            )
        })
        .unwrap_or(false);
    if was_image {
        let sidecar = repaired.with_extension("jpg");
        if !sidecar.exists() {
            let _ = std::fs::copy(&track.path, &sidecar);
        }
    }
    track.path = repaired;
    track
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnlinePrepareIntent {
    Play,
    PlayNext,
    Queue,
    Save,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct OnlineStore {
    #[serde(default)]
    history: Vec<provider::OnlineResult>,
    /// Prepared Webby tracks, kept so a restart can restore a Webby queue
    /// without pretending the streaming cache is part of the music library.
    #[serde(default)]
    tracks: Vec<Track>,
}

fn load_store() -> OnlineStore {
    std::fs::read_to_string(crate::paths::online_data())
        .ok()
        .and_then(|text| serde_json::from_str::<OnlineStore>(&text).ok())
        .unwrap_or_default()
}

fn reconcile_webby_like(mut track: Track) -> Track {
    track.liked = crate::db::get(|db| db.liked.get(&track.path).copied().unwrap_or(track.liked));
    track
}

fn save_store(store: &OnlineStore) {
    let path = crate::paths::online_data();
    let Some(parent) = path.parent() else {
        return;
    };
    let _ = std::fs::create_dir_all(parent);
    let tmp = path.with_extension("json.tmp");
    let Ok(text) = serde_json::to_string_pretty(store) else {
        return;
    };
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

/// The old feature name was written into the user's playlist and cached track
/// metadata. Move it forward once so the UI has no stale "Online" labels.
fn migrate_webby_playlist() {
    let needs_migration = crate::db::get(|db| db.playlists.contains_key("Online"));
    if !needs_migration {
        return;
    }
    crate::db::write(|db| {
        let Some(old) = db.playlists.remove("Online") else {
            return;
        };
        let target = db.playlists.entry("Webby".into()).or_default();
        for path in old {
            if !target.contains(&path) {
                target.push(path);
            }
        }
    });
}

impl AppState {
    pub(super) fn persist_online_queue(&mut self) {
        let queue_paths: Vec<PathBuf> = self.queue.iter().map(|t| t.path.clone()).collect();
        crate::db::write(|db| db.last_queue_paths = queue_paths);
        self.publish_companion();
    }

    pub(super) fn load_online_history(&mut self) {
        migrate_webby_playlist();
        let mut store = load_store();
        self.online_history = store.history.clone();
        self.online_tracks = store
            .tracks
            .iter()
            .cloned()
            .map(reconcile_webby_like)
            .map(repair_webby_track)
            .filter(|track| audio_file_ready(&track.path))
            .collect();
        // Repairing a cover path can land two records on the same audio file.
        let mut seen = std::collections::HashSet::new();
        self.online_tracks
            .retain(|track| seen.insert(track.path.clone()));
        if self.online_tracks.is_empty() {
            // Older builds never recorded prepared tracks. Rebuild the record
            // from public history plus whatever complete cache files remain.
            for result in &store.history {
                let Some(path) = provider::cached_audio(&result.video_id) else {
                    continue;
                };
                if !audio_file_ready(&path) {
                    continue;
                }
                self.online_tracks.push(reconcile_webby_like(online_track(
                    result,
                    path,
                    None,
                    &provider::Lyrics::default(),
                )));
            }
        }
        // Write the healed record back and fix db paths that still point at a
        // cover sidecar, so the last Webby track and queue restore properly.
        store.tracks = self.online_tracks.clone();
        save_store(&store);
        self.repair_saved_webby_paths();
    }

    fn repair_saved_webby_paths(&mut self) {
        let (last_track, last_queue) =
            crate::db::get(|db| (db.last_track_path.clone(), db.last_queue_paths.clone()));
        let last_track = last_track.map(repair_webby_path);
        let last_queue: Vec<PathBuf> = last_queue.into_iter().map(repair_webby_path).collect();
        crate::db::write(|db| {
            db.last_track_path = last_track;
            db.last_queue_paths = last_queue;
        });
    }

    /// Remember prepared Webby tracks in Omatunes' own store so startup can
    /// restore the last Webby track and queue without rescanning the cache dir.
    pub(super) fn remember_webby_tracks(&mut self, tracks: &[Track]) {
        let mut store = load_store();
        for track in tracks {
            if !audio_file_ready(&track.path) {
                continue;
            }
            // Keep the sleeve even when the store deliberately drops the bytes:
            // startup restores artwork from this sidecar, not from online.json.
            if let Some(bytes) = &track.cover_data {
                write_cache_cover(&track.path, bytes);
            }
            if !store.tracks.iter().any(|t| t.path == track.path) {
                let mut stored = reconcile_webby_like(track.clone());
                // Covers are re-read from the per-track sidecar written by
                // prepare_results; recording bytes here would bloat online.json.
                stored.cover_data = None;
                store.tracks.push(stored);
            }
        }
        store.tracks.retain(|t| audio_file_ready(&t.path));
        if store.tracks.len() > 200 {
            store.tracks.drain(0..store.tracks.len() - 200);
        }
        self.online_tracks = store.tracks.clone();
        save_store(&store);
    }

    pub(super) fn show_webby_panel(&mut self) {
        if self.right_panel_tab != Some(super::RightPanelTab::Online) {
            self.right_panel_tab = Some(super::RightPanelTab::Online);
            crate::db::write(|db| db.right_panel_tab = self.right_panel_tab);
        }
    }

    pub(super) fn record_online_history(&mut self, result: &provider::OnlineResult) {
        self.online_history
            .retain(|item| item.video_id != result.video_id);
        self.online_history.insert(0, result.clone());
        self.online_history.truncate(100);
        let mut store = load_store();
        store.history = self.online_history.clone();
        save_store(&store);
    }

    pub(super) fn clear_online_history(&mut self) {
        self.online_history.clear();
        let mut store = load_store();
        store.history.clear();
        save_store(&store);
        if self.online_mode == OnlineMode::History {
            self.online_results.clear();
            self.online_status = "Webby history cleared.".into();
        }
    }

    pub(super) fn online_search(&mut self) -> Task<Message> {
        let query = self.online_query.trim().to_string();
        if query.is_empty() {
            self.online_status = "Type something to search.".into();
            return Task::none();
        }
        let token = self.online_token.wrapping_add(1);
        self.online_token = token;
        self.online_busy = true;
        self.online_status = "Searching…".into();
        self.online_mode = OnlineMode::Search;
        self.online_last_click = None;
        self.online_row_menu = None;
        self.show_webby_panel();
        let kind = self.online_kind;
        let settings = crate::config::get().online_settings();
        let limit = settings.search_limit;
        let task_query = query.clone();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || provider::search_first(kind, &query, limit))
                    .await
                    .unwrap_or_else(|e| Err(format!("Search task failed: {e}")))
            },
            move |result| match result {
                Ok(page) => Message::OnlineSearchFirst {
                    token,
                    kind,
                    query: task_query.clone(),
                    page,
                },
                Err(error) => Message::OnlineFailed { token, error },
            },
        )
    }

    /// Fill the configured result cap in the background once the first page is
    /// already on screen. Continuation pages and `yt-dlp` run together.
    pub(super) fn online_search_deep(
        &mut self,
        token: u64,
        kind: provider::SearchKind,
        query: String,
        first: provider::SearchPage,
    ) -> Task<Message> {
        let settings = crate::config::get().online_settings();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    provider::search_deep(kind, &query, &settings, first)
                })
                .await
                .unwrap_or_else(|e| Err(format!("Search task failed: {e}")))
            },
            move |result| match result {
                Ok(page) => Message::OnlineSearchLoaded { token, page },
                Err(error) => Message::OnlineFailed { token, error },
            },
        )
    }

    pub(super) fn online_more(&mut self) -> Task<Message> {
        let Some(token_text) = self.online_continuation.clone() else {
            return Task::none();
        };
        let token = self.online_token.wrapping_add(1);
        self.online_token = token;
        self.online_busy = true;
        self.online_status = "Loading more…".into();
        self.online_last_click = None;
        self.online_row_menu = None;
        let kind = self.online_kind;
        let settings = crate::config::get().online_settings();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    provider::search_more(&token_text, kind, settings.search_limit)
                })
                .await
                .unwrap_or_else(|e| Err(format!("Continuation task failed: {e}")))
            },
            move |result| match result {
                Ok(page) => Message::OnlineMoreLoaded { token, page },
                Err(error) => Message::OnlineFailed { token, error },
            },
        )
    }

    pub(super) fn online_open_collection(
        &mut self,
        browse_id: String,
        title: String,
    ) -> Task<Message> {
        let token = self.online_token.wrapping_add(1);
        self.online_token = token;
        self.online_busy = true;
        self.online_status = format!("Opening {title}…");
        self.online_mode = OnlineMode::Collection;
        self.online_active_collection = Some(title.clone());
        let task_title = title.clone();
        self.online_results.clear();
        self.online_collections.clear();
        self.online_selected = None;
        self.online_row_menu = None;
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || provider::browse(&browse_id))
                    .await
                    .unwrap_or_else(|e| Err(format!("Browse task failed: {e}")))
            },
            move |result| match result {
                Ok(tracks) => Message::OnlineCollectionLoaded {
                    token,
                    title: task_title.clone(),
                    tracks,
                },
                Err(error) => Message::OnlineFailed { token, error },
            },
        )
    }

    pub(super) fn online_radio(&mut self, seed: String) -> Task<Message> {
        let token = self.online_token.wrapping_add(1);
        self.online_token = token;
        self.online_busy = true;
        self.online_status = "Building a radio…".into();
        self.online_mode = OnlineMode::Search;
        self.online_active_collection = Some("Radio".into());
        self.online_row_menu = None;
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || provider::radio(&seed))
                    .await
                    .unwrap_or_else(|e| Err(format!("Radio task failed: {e}")))
            },
            move |result| match result {
                Ok(tracks) => Message::OnlineCollectionLoaded {
                    token,
                    title: "Radio".into(),
                    tracks,
                },
                Err(error) => Message::OnlineFailed { token, error },
            },
        )
    }

    pub(super) fn online_artist(&mut self, name: String) -> Task<Message> {
        let token = self.online_token.wrapping_add(1);
        self.online_token = token;
        self.online_busy = true;
        self.online_status = format!("Loading {name}…");
        self.online_mode = OnlineMode::Search;
        self.online_active_collection = Some(name.clone());
        self.online_row_menu = None;
        let popular_first = crate::config::get().online_popular_first;
        let task_name = name.clone();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    provider::artist_songs(&task_name, popular_first)
                })
                .await
                .unwrap_or_else(|e| Err(format!("Artist task failed: {e}")))
            },
            move |result| match result {
                Ok(tracks) => Message::OnlineCollectionLoaded {
                    token,
                    title: name.clone(),
                    tracks,
                },
                Err(error) => Message::OnlineFailed { token, error },
            },
        )
    }

    pub(super) fn online_import(&mut self) -> Task<Message> {
        let url = self.online_import_query.trim().to_string();
        if url.is_empty() {
            self.online_status = "Paste a YouTube URL to import.".into();
            return Task::none();
        }
        let token = self.online_token.wrapping_add(1);
        self.online_token = token;
        self.online_busy = true;
        self.online_status = "Importing…".into();
        self.online_row_menu = None;
        let settings = crate::config::get().online_settings();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || provider::import_url(&url, &settings))
                    .await
                    .unwrap_or_else(|e| Err(format!("Import task failed: {e}")))
            },
            move |result| match result {
                Ok(tracks) => Message::OnlineImported { token, tracks },
                Err(error) => Message::OnlineFailed { token, error },
            },
        )
    }

    pub(super) fn online_prepare(
        &mut self,
        intent: OnlinePrepareIntent,
        index: usize,
    ) -> Task<Message> {
        let Some(result) = self.online_results.get(index).cloned() else {
            self.online_status = "Pick a result first.".into();
            return Task::none();
        };
        // Play must not wait on the whole visible page. Queue deliberately
        // stages a short run so preload has real files to work with.
        let upcoming: Vec<provider::OnlineResult> = match intent {
            OnlinePrepareIntent::Queue => self
                .online_results
                .iter()
                .skip(index)
                .take(5)
                .cloned()
                .collect(),
            _ => vec![result.clone()],
        };
        let token = self.online_token.wrapping_add(1);
        self.online_token = token;
        self.online_busy = true;
        self.online_preparing = Some(token);
        self.online_status = "Preparing audio…".into();
        let settings = crate::config::get().online_settings();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || prepare_results(upcoming, &settings))
                    .await
                    .unwrap_or_else(|e| Err(format!("Preparation task failed: {e}")))
            },
            move |result| Message::OnlinePrepareFinished {
                token,
                intent,
                result,
            },
        )
    }

    pub(super) fn online_prefetch(&mut self) -> Task<Message> {
        let Some(current) = self.current_track.as_ref() else {
            return Task::none();
        };
        let Some(index) = self
            .online_results
            .iter()
            .position(|r| r.library_id() == current.id)
        else {
            return Task::none();
        };
        let upcoming: Vec<provider::OnlineResult> = self
            .online_results
            .iter()
            .skip(index + 1)
            .take(3)
            .cloned()
            .collect();
        if upcoming.is_empty() {
            return Task::none();
        }
        let token = self.online_token.wrapping_add(1);
        self.online_token = token;
        let settings = crate::config::get().online_settings();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || prepare_results(upcoming, &settings))
                    .await
                    .unwrap_or_else(|_| Err("Prefetch failed".into()))
            },
            move |result| Message::OnlinePrefetchFinished {
                token,
                tracks: result.map(|(_, _, tracks)| tracks).unwrap_or_default(),
            },
        )
    }

    pub(super) fn online_download(&mut self, index: usize) -> Task<Message> {
        let Some(result) = self.online_results.get(index).cloned() else {
            self.online_status = "Pick a result first.".into();
            return Task::none();
        };
        let token = self.online_token.wrapping_add(1);
        self.online_token = token;
        self.online_busy = true;
        self.online_downloading = Some((token, result.video_id.clone()));
        self.online_status = format!("Downloading {}…", result.title);
        let settings = crate::config::get().online_settings();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || provider::download_track(&result, &settings))
                    .await
                    .unwrap_or_else(|e| Err(format!("Download task failed: {e}")))
            },
            move |result| Message::OnlineDownloadFinished { token, result },
        )
    }
}

/// Download the listed results into the streaming cache and build local-file
/// tracks that the existing audio engine understands. The first returned track
/// is the one the caller asked to play; the rest are the prefetched queue.
fn prepare_results(
    results: Vec<provider::OnlineResult>,
    settings: &provider::OnlineSettings,
) -> Result<(provider::OnlineResult, Track, Vec<Track>), String> {
    let source = results
        .first()
        .cloned()
        .ok_or_else(|| "No track prepared".to_string())?;

    // Artwork and lyrics are polish, not a prerequisite for sound. Fetch them on
    // their own thread while `yt-dlp` downloads the audio, so the user waits for
    // one slow thing instead of three in a row. Every prepared track gets its
    // sleeve so any of them still shows artwork after a restart.
    let (paths, covers, lyrics) = std::thread::scope(|scope| -> Result<_, String> {
        let primer = source.clone();
        let artwork_for = results.clone();
        let polish = scope.spawn(move || {
            let lyrics = provider::fetch_lyrics(&primer.title, &primer.artist).unwrap_or_default();
            let covers: Vec<Option<Vec<u8>>> =
                artwork_for.iter().map(provider::fetch_thumbnail).collect();
            (covers, lyrics)
        });

        let mut paths = Vec::with_capacity(results.len());
        for result in &results {
            let path = provider::cached_audio(&result.video_id)
                .unwrap_or_else(|| provider::cache_path(&result.video_id));
            if !provider::audio_file_ready(&path) {
                provider::download_audio(&result.video_id, &provider::cache_dir(), settings)?;
            }
            paths.push(provider::cached_audio(&result.video_id).unwrap_or(path));
        }

        let (covers, lyrics) = polish
            .join()
            .unwrap_or_else(|_| (vec![None; paths.len()], provider::Lyrics::default()));
        Ok((paths, covers, lyrics))
    })?;

    let prepared: Vec<Track> = results
        .iter()
        .zip(paths)
        .enumerate()
        .map(|(position, (result, path))| {
            let cover = covers.get(position).cloned().flatten();
            if let Some(bytes) = &cover {
                write_cache_cover(&path, bytes);
            }
            if position == 0 {
                online_track(result, path, cover, &lyrics)
            } else {
                online_track(result, path, cover, &provider::Lyrics::default())
            }
        })
        .collect();

    let first = prepared
        .first()
        .cloned()
        .ok_or_else(|| "No track prepared".to_string())?;
    Ok((source, first, prepared))
}

/// Keep a copy of the artwork beside the cached audio. Startup restores the
/// Webby track from `online.json` without cover bytes, and `load_cover()` now
/// checks per-track sidecars before album-wide ones.
fn write_cache_cover(path: &std::path::Path, bytes: &[u8]) {
    let sidecar = path.with_extension("jpg");
    let tmp = sidecar.with_extension("jpg.tmp");
    if std::fs::write(&tmp, bytes).is_ok() {
        let _ = std::fs::rename(&tmp, &sidecar);
    }
}

pub(super) fn online_track(
    result: &provider::OnlineResult,
    path: PathBuf,
    cover: Option<Vec<u8>>,
    lyrics: &provider::Lyrics,
) -> Track {
    Track {
        id: result.library_id(),
        path,
        title: result.title.clone(),
        artist: result.artist.clone(),
        album: if result.album.is_empty() {
            "Webby".into()
        } else {
            result.album.clone()
        },
        album_id: 0,
        track_number: None,
        disc_number: None,
        duration: result.duration,
        cover_data: cover,
        genre: "Webby".into(),
        year: None,
        play_count: 0,
        liked: false,
        date_played: Some(chrono::Utc::now().to_rfc3339()),
        lyrics: provider::lyrics_to_lrc(lyrics),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result() -> provider::OnlineResult {
        provider::OnlineResult {
            video_id: "dQw4w9WgXcQ".into(),
            title: "Never Gonna".into(),
            artist: "Rick".into(),
            album: String::new(),
            duration: Duration::from_secs(211),
            thumbnail: String::new(),
            browse_id: None,
            source_url: provider::watch_url("dQw4w9WgXcQ"),
        }
    }

    #[test]
    fn stale_online_tokens_are_rejected() {
        assert!(is_current_token(7, 7));
        assert!(!is_current_token(6, 7));
    }

    #[test]
    fn cached_online_results_become_local_engine_tracks() {
        let source = result();
        let lyrics = provider::Lyrics {
            synced: true,
            lines: vec![(Duration::from_secs(90), "never gonna".into())],
        };
        let track = online_track(
            &source,
            PathBuf::from("/tmp/omatunes-online/dQw4w9WgXcQ.m4a"),
            Some(vec![1, 2, 3]),
            &lyrics,
        );
        assert_eq!(track.id, source.library_id());
        assert_eq!(track.album, "Webby");
        assert_eq!(track.genre, "Webby");
        assert_eq!(track.lyrics, "[01:30.00] never gonna");
        assert!(track.cover_data.is_some());
    }

    #[test]
    fn legacy_webby_store_loads_without_prepared_tracks() {
        let store: OnlineStore = serde_json::from_str(
            r#"{"history":[{"video_id":"dQw4w9WgXcQ","title":"Never Gonna","artist":"Rick","album":"","duration":{"secs":211,"nanos":0},"thumbnail":"","browse_id":null,"source_url":"https://music.youtube.com/watch?v=dQw4w9WgXcQ"}]}"#,
        )
        .unwrap();
        assert_eq!(store.history.len(), 1);
        assert!(store.tracks.is_empty());
    }

    #[test]
    fn partial_webby_downloads_are_not_playable() {
        let dir = std::env::temp_dir().join(format!("omatunes-webby-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let complete = dir.join("complete.webm");
        let partial = dir.join("partial.webm.part");
        let artwork = dir.join("dQw4w9WgXcQ.jpg");
        std::fs::write(&complete, b"audio").unwrap();
        std::fs::write(&partial, b"audio").unwrap();
        std::fs::write(&artwork, b"jpeg").unwrap();
        assert!(audio_file_ready(&complete));
        assert!(!audio_file_ready(&partial));
        // Artwork sits next to the audio and must never be offered as a track.
        assert!(!audio_file_ready(&artwork));
        assert!(!audio_file_ready(&dir.join("missing.webm")));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn cache_sidecar_paths_recover_their_video_id() {
        let audio = provider::cache_dir().join("dQw4w9WgXcQ.webm");
        let sidecar = provider::cache_dir().join("dQw4w9WgXcQ.jpg");
        assert_eq!(
            provider::video_id_from_cache_path(&sidecar).as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            provider::video_id_from_cache_path(&audio).as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            provider::video_id_from_cache_path(std::path::Path::new("/music/song.flac")),
            None
        );
    }
}
