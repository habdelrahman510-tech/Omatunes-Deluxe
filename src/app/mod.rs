use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use iced::widget::{button, column, container, mouse_area, row, scrollable, stack, Space};
use iced::{Alignment, Element, Length, Subscription, Task, Theme};

use crate::ui::txt::text;
use mpris_server::{LoopStatus, PlaybackStatus};

mod achievements;
mod browse;
mod companion;
mod dnd;
pub mod online;
mod overlays;
mod playback;
mod smart_playlists;
mod tag_editor;

use serde::{Deserialize, Serialize};

use crate::audio::mpris;
use crate::audio::spectrum::SpectrumAnalyzer;
use crate::audio::{
    AudioCommand, AudioEvent, AudioPlayer, MprisCommand, MprisUpdate, PlaybackState,
};
use crate::library::models::Track;
use crate::library::{load_cover, scan_folder, scan_roots};
use crate::ui::{theme, views};

pub const MIN_SIDEBAR_WIDTH: f32 = 180.0;
pub const MAX_SIDEBAR_WIDTH: f32 = 400.0;

pub const MIN_PLAYLIST_HEIGHT: f32 = 80.0;

pub const MIN_VOLUME_SLIDER_WIDTH: f32 = 160.0;
pub const MAX_VOLUME_SLIDER_WIDTH: f32 = 300.0;

// fixed elements in player: cover (216) + spacing (16) + playback controls (460) + volume icon & spacing & padding (64) = 756.0
pub const PLAYER_FIXED_WIDTH: f32 = 756.0;

// Minimum space allocated to left side player controls when right panel is open:
// PLAYER_FIXED_WIDTH + MIN_VOLUME_SLIDER_WIDTH = 916.0.
// Plus separator (1.0) + tab_strip (56.0) + drag_handle (6.0) = 63.0. Total: 979.0
pub const MIN_NON_DRAWER_WIDTH: f32 = 979.0;

#[derive(Debug, Clone)]
pub enum ContextMenuTarget {
    Artist(String),
    Album(String),
    Track(Track),
    MultipleTracks(Vec<Track>),
    Header(crate::db::TableColumn),
    Playlist(String),
    SmartPlaylist(String),
}

/// How the queue repeats after the last track.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RepeatMode {
    #[default]
    Off,
    /// Repeat the whole queue.
    All,
    /// Repeat the current track only.
    One,
}

impl RepeatMode {
    pub fn is_on(self) -> bool {
        !matches!(self, RepeatMode::Off)
    }

    /// Off -> All -> One -> Off, matching the button order in the player.
    pub fn cycle(self) -> Self {
        match self {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        }
    }

    pub fn mpris(self) -> LoopStatus {
        match self {
            RepeatMode::Off => LoopStatus::None,
            RepeatMode::All => LoopStatus::Playlist,
            RepeatMode::One => LoopStatus::Track,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            RepeatMode::Off => "Repeat: Off",
            RepeatMode::All => "Repeat: Queue",
            RepeatMode::One => "Repeat: Track",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode {
    Artists,
    Albums,
    Genres,
    NowPlaying,
    Online,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RightPanelTab {
    Visualizer,
    Equalizer,
    Statistics,
    Lyrics,
    Online,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    LadderClimb,
    EnteredTop10,
    Achievement,
    ThemeError,
    /// Plain confirmation: an import finished, a file was written, and so on.
    Info,
}

#[derive(Debug, Clone)]
pub struct StatsNotification {
    pub id: u64,
    pub title: String,
    pub message: String,
    pub created_at: std::time::Instant,
    pub kind: ToastKind,
    pub artist_name: Option<String>,
    pub positions_climbed: u32,
    pub overtaken_artists: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveFocus {
    SidebarSearch,
    SongSearch,
    SidebarList,
    Tracklist,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SortColumn {
    TrackNumber,
    Title,
    Artist,
    Album,
    Genre,
    Year,
    DiscNumber,
    Duration,
    Plays,
    DatePlayed,
    Liked,
}

#[derive(Debug, Clone)]
pub enum PlaylistDialogMode {
    Create,
    AddTrack(Track),
    CreateWithTrack(Track),
    Rename(String),
}

#[derive(Debug, Clone)]
pub struct PlaylistDialogState {
    pub mode: PlaylistDialogMode,
    pub name_input: String,
    pub selected_playlist: Option<String>,
    pub add_album: bool,
}

/// A file named on the command line, planted by `main()` before the app starts.
/// It cannot be played immediately: `PlayPath` resolves against the library, and
/// the library is still being scanned at that point. `AppState::new` takes it and
/// the scan-complete arm fires it.
static STARTUP_PATH: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// Ask for `path` to be playing once the library is loaded.
pub fn set_startup_path(path: PathBuf) {
    if let Ok(mut slot) = STARTUP_PATH.lock() {
        *slot = Some(path);
    }
}

fn take_startup_path() -> Option<PathBuf> {
    STARTUP_PATH.lock().ok().and_then(|mut slot| slot.take())
}

/// A widget operation that strips keyboard focus from every focusable widget.
///
/// iced's `text_input` only blurs itself when it receives `Escape` or an
/// explicit unfocus task; clicking somewhere else in the window does not
/// release it. That is how a search box ends up swallowing every shortcut
/// until the next `Escape`. Navigation clicks run [`blur_focus`] so the
/// keyboard goes back to the window.
struct BlurFocus;

impl<T: Send + 'static> iced::advanced::widget::Operation<T> for BlurFocus {
    fn container(
        &mut self,
        _id: Option<&iced::advanced::widget::Id>,
        _bounds: iced::Rectangle,
        operate_on_children: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation<T>),
    ) {
        operate_on_children(self);
    }

    fn focusable(
        &mut self,
        state: &mut dyn iced::advanced::widget::operation::Focusable,
        _id: Option<&iced::advanced::widget::Id>,
    ) {
        if state.is_focused() {
            state.unfocus();
        }
    }
}

fn blur_focus() -> Task<Message> {
    iced::advanced::widget::operate(BlurFocus)
}

#[derive(Debug, Clone)]
pub enum Message {
    SelectFolder(PathBuf),
    FolderScanned(PathBuf, Vec<Track>),

    PlayTrack(Track),
    PlayTracks(Vec<Track>),
    /// A file is being dragged over the window (one message per file).
    DragHovered(std::path::PathBuf),
    /// The drag left the window.
    DragHoverLeft,
    /// A file was dropped; batched in `pending_drops` and handled on the tick.
    DragDropped(std::path::PathBuf),
    /// A dropped folder finished scanning on the blocking pool.
    DroppedFolderScanned(Vec<Track>),
    /// A path handed in from outside the app (file manager, `omatunes-open`).
    /// Resolved against the library; if it is not in the library the file's own
    /// tags are read so any audio file can be played on click.
    PlayPath(std::path::PathBuf),
    /// Bring the (possibly hidden) window back on screen. Sent by the companion
    /// when the bar's album art is clicked: a `--background` instance owns a
    /// window that was never mapped, so `focuswindow` has nothing to focus.
    ShowWindow,
    /// The player window went away. The daemon stays alive without it so the
    /// bar companion keeps working; `quit` is the verb that ends the process.
    WindowClosed,
    /// Clean shutdown from the control socket. Unlike a window close, this
    /// ends the engine and lets `main` flush state before returning.
    Quit,
    PlayAlbum(String),
    ToggleAlbumPlayPause(String),
    PlayPause,
    ToggleLikeCurrent,
    NextTrack,
    CommitPendingNext(u64),
    PreviousTrack,
    Seek(Duration),
    VolumeChanged(f32),
    HoverAlbumHeader(Option<String>),
    IncreaseScale,
    DecreaseScale,
    TracklistScrolled(iced::widget::scrollable::Viewport),
    ToggleShuffle,
    ToggleRepeat,
    SetRepeat(RepeatMode),
    SeekRelative(i64),
    VolumeStep(f32),

    SidebarDragStart,
    SidebarDragMove(f32),
    SidebarDragEnd,

    PlaylistDragStart,
    PlaylistDragMove(f32),
    PlaylistDragEnd,

    RightPanelDragStart,
    RightPanelDragMove(f32),
    RightPanelDragEnd,

    SeekToLyric(Duration),

    PollAudio,
    AnimateLyrics,
    PollSpectrum,
    CheckTheme,

    // Omatunes feature additions
    SearchChanged(String),
    ToggleFilterTitle,
    ToggleFilterArtist,
    ToggleFilterAlbum,
    ToggleFilterGenre,
    ToggleLikeTrack(Track),
    AddToPlaylist(String, Track),
    CreatePlaylist(String),
    SelectPlaylist(String),
    OpenTagEditor(Vec<Track>),
    CloseTagEditor,
    CancelTagEditor,
    SearchCoverOnline,
    /// Write the current track's embedded artwork next to the file.
    ExtractCover(std::path::PathBuf),
    /// Take `cover.jpg` from the track's folder and embed it.
    EmbedFolderCover(Track),
    /// Pull the folder artwork into the tag editor's cover field.
    LoadFolderCover,
    UpdateTagFieldTitle(String),
    UpdateTagFieldArtist(String),
    UpdateTagFieldAlbum(String),
    UpdateTagFieldGenre(usize, String),
    UpdateTagFieldTrackNumber(String),
    UpdateTagFieldDiscNumber(String),
    UpdateTagFieldCoverPath(String),
    UpdateTagFieldApplyToAlbum(bool),
    UpdateTagFieldYear(String),
    ToggleTagFieldApplyTitle(bool),
    ToggleTagFieldApplyArtist(bool),
    ToggleTagFieldApplyAlbum(bool),
    ToggleTagFieldApplyYear(bool),
    ToggleTagFieldApplyGenre(usize, bool),
    ToggleTagFieldApplyTrackNum(bool),
    ToggleTagFieldApplyDiscNum(bool),
    ToggleTagFieldApplyCover(bool),
    SelectTagEditorTab(TagEditorTab),
    UpdateTagFieldLyrics(iced::widget::text_editor::Action),
    ToggleTagFieldApplyLyrics(bool),
    SearchLyricsOnline,
    ChangePendingLyricOffset(f64),
    ApplyPendingLyricOffset,
    ResetPendingLyricOffset,
    SaveTags,
    AddGenreField,
    RemoveGenreField(usize),
    TagEditorPrevTrack,
    TagEditorNextTrack,
    LibraryScanned(Vec<Track>),
    RescanLibrary,
    KeyboardLike,
    KeyboardEdit,
    KeyboardAdd,
    OpenLocalFolder(std::path::PathBuf),

    // Omatunes enhancements
    SelectViewMode(ViewMode),
    SelectArtist(String),
    SelectAlbum(String),
    SelectAllArtists,
    SelectAllAlbums,
    SelectAllGenres,
    SortBy(SortColumn),
    OpenPlaylistDialog(PlaylistDialogMode),
    ClosePlaylistDialog,
    PlaylistInputChanged(String),
    PlaylistDialogSelect(String),
    PlaylistDialogToggleAddAlbum(bool),
    PlaylistDialogSubmit,
    PlaylistCreateWithTrack(Track),
    WindowResized(f32, f32),
    HoverTracklist(bool),
    HoverSidebarList(bool),
    KeyboardArrowUp,
    KeyboardArrowDown,
    DeletePlaylist(String),
    RenamePlaylist(String, String),
    GroupByHoverEnter,
    GroupByHoverExit,
    GroupByCollapseTimeout(u32),
    GroupBySelected(crate::db::GroupBy),
    GroupByCleared,
    GroupByAnimationTick(std::time::Instant),
    SelectTrack(Track),
    SidebarSearchChanged(String),
    OpenShortcuts,
    CloseShortcuts,
    KeyPressed(iced::keyboard::Key),
    /// `Escape` observed at the window level, even when a widget captured it.
    EscapePressed,

    DoubleClickTrack(Track),
    DoubleClickArtist(String),
    DoubleClickAlbum(String),
    DoubleClickPlaylist(String),
    ReturnToActiveSource,
    FocusSongName,
    FocusArtistName,
    FocusAlbumName,

    SelectGenre(String),
    DoubleClickGenre(String),
    HoverPlaylist(Option<String>),
    ToggleContextMenu(Option<ContextMenuTarget>),
    HideAlbumOrArtist(String, bool),    // (Name, IsArtistOrAlbum)
    AddAlbumToPlaylist(String, String), // (AlbumName, PlaylistName)

    HoverSidebarResizer(bool),
    HoverPlaylistResizer(bool),
    HoverRightPanelResizer(bool),
    RestoreHiddenItems,
    CreatePlaylistFromContext(String, bool),
    ModifiersChanged(iced::keyboard::Modifiers),
    AddTracksToPlaylist(String, Vec<Track>),
    RemoveTrackFromPlaylist(String, Track),
    TogglePlaylistMenuExpanded,
    CreatePlaylistWithTracks(String, Vec<Track>),
    ToggleColumnVisibility(crate::db::TableColumn),
    ToggleColumnSort(crate::db::TableColumn),
    MoveColumnLeft(crate::db::TableColumn),
    MoveColumnRight(crate::db::TableColumn),
    ResetColumnOrder,
    ResetDefaultVisibility,
    ContextColumnDragStart(crate::db::TableColumn),
    ContextColumnDragOver(crate::db::TableColumn),
    ContextColumnDragEnd,
    SelectPlaylistTab(PlaylistTab),
    ToggleRightPanelTab(RightPanelTab),

    // Anonymous online music
    OnlineQueryChanged(String),
    OnlineImportChanged(String),
    OnlineKindNext,
    OnlineSearch,
    OnlineSearchFirst {
        token: u64,
        kind: crate::online::SearchKind,
        query: String,
        page: crate::online::SearchPage,
    },
    OnlineSearchLoaded {
        token: u64,
        page: crate::online::SearchPage,
    },
    OnlineMore,
    OnlineMoreLoaded {
        token: u64,
        page: crate::online::SearchPage,
    },
    OnlineFailed {
        token: u64,
        error: String,
    },
    OnlineSelect(usize),
    OnlineRowMenu(usize),
    OnlinePlaySelected(usize),
    OnlinePlayNextSelected(usize),
    OnlineQueueSelected(usize),
    OnlineSaveSelected(usize),
    OnlineDownloadSelected(usize),
    OnlineRadioSelected(usize),
    OnlineArtistSelected(usize),
    OnlineOpenCollection(crate::online::OnlineCollection),
    OnlineCollectionLoaded {
        token: u64,
        title: String,
        tracks: Vec<crate::online::OnlineResult>,
    },
    OnlineImport,
    OnlineImported {
        token: u64,
        tracks: Vec<crate::online::OnlineResult>,
    },
    OnlineHistory,
    OnlineClear,
    OnlinePrepareFinished {
        token: u64,
        intent: online::OnlinePrepareIntent,
        result: Result<(crate::online::OnlineResult, Track, Vec<Track>), String>,
    },
    OnlinePrefetchFinished {
        token: u64,
        tracks: Vec<Track>,
    },
    OnlineDownloadFinished {
        token: u64,
        result: Result<crate::online::DownloadedTrack, String>,
    },

    // Equalizer
    EqToggled(bool),
    EqBandChanged(usize, f32),
    EqPreampChanged(f32),
    EqPresetSelected(String),
    EqReset,
    SelectVisualizerMode(usize),
    SelectRandomVisualizerMode,
    ToggleSongSearch,
    ToggleSidebarSearch,
    HoverSidebarSearch(bool),
    GlobalCursorMoved(iced::Point),
    GlobalClick,
    DismissNotification(u64),
    ToastClicked(u64),
    ShowPeriodBreakdown(usize),
    ClosePeriodBreakdown,
    SelectArtistFromBreakdown(String),
    SelectAlbumFromBreakdown(String),
    SelectGenreFromBreakdown(String),
    CloseBreakdownSongView,
    SelectStatsModalTab(StatsModalTab),

    SelectAchievementsSubTab(AchievementsSubTab),
    SelectAchievementsSort(AchievementsSort),
    ShowMoreAchievements,
    ShowPreviousAchievements,
    AchievementsSearchChanged(String),
    Noop,
    /// Advance the shared busy spinner one frame.
    SpinnerTick,

    OpenSettings,
    CloseSettings,
    SettingsMusicDirChanged(String),
    SettingsMusicRootAdded,
    SettingsMusicRootRemoved(usize),
    SettingsWatchLibraryChanged(bool),
    SettingsLanguageChanged(String),
    SettingsSeekStepChanged(String),
    SettingsVolumeStepChanged(f32),
    SettingsFontScaleChanged(f32),
    SettingsShowAchievementsInUiChanged(bool),
    SettingsShowToastsChanged(bool),
    SettingsSave,
    SettingsThemeSourceChanged(String),
    SettingsThemePresetChanged(String),
    SettingsCustomColorChanged(String, String),
    SettingsColorPickerToggle(String),
    SettingsColorPickerRChanged(f32),
    SettingsColorPickerGChanged(f32),
    SettingsColorPickerBChanged(f32),
    SettingsTabChanged(SettingsTab),
    SettingsInitialVolumeChanged(f32),
    SettingsPlaybackDefaultChanged(String, String, bool),
    SettingsAutoScanModeChanged(String),
    SettingsAutoScanIntervalChanged(String),
    SettingsVisualizerSensitivityChanged(f32),
    SettingsGhostTrailLengthChanged(usize),
    SettingsGhostDecayChanged(f32),
    SettingsColorShiftSpeedChanged(f32),
    SettingsSpectrographBarCountChanged(usize),
    SettingsVisualizerSettingsModeSelected(usize),
    SettingsVisualizerBgModeChanged(usize),
    SettingsVisualizerBgColorChanged(String),
    SettingsAuroraPresetChanged(usize),
    SettingsDepthWarpSpeedChanged(f32),
    SettingsKaleidoscopeAxesChanged(usize),
    SettingsCrossfadeChanged(f32),
    SettingsReplayGainChanged(crate::audio::ReplayGainMode),
    SettingsYtdlpPathChanged(String),
    SettingsOnlineFormatChanged(String),
    SettingsOnlineSearchLimitChanged(String),
    SettingsOnlineDownloadDirChanged(String),
    SettingsOnlineCacheFilesChanged(String),
    SettingsOnlinePopularFirstChanged(bool),
    PickMusicFolder,
    MusicFolderPicked(Option<std::path::PathBuf>),
    PickCoverImage,
    CoverFilePicked(Option<std::path::PathBuf>),
    PasteCoverImage,
    CoverImagePasted(Result<std::path::PathBuf, String>),

    PlayNext(Vec<Track>),
    AddToQueue(Vec<Track>),
    PlayQueueTrack(usize),
    SelectQueueTrack(usize, Track),
    RemoveQueueTrack(usize),
    MoveQueueTrackUp(usize),
    MoveQueueTrackDown(usize),
    ClearQueue,
    QueueDragStart(usize),
    QueueDragOver(usize),
    QueueDragEnd,
    PlaylistSidebarDragStart(PlaylistTab, usize),
    PlaylistSidebarDragOver(PlaylistTab, usize),
    PlaylistSidebarDragEnd,
    TrackListDragStart(usize),
    TrackListDragOver(usize),
    TrackListDragEnd,
    ResetPlaylistSongOrder,
    NewSmartPlaylist,
    EditSmartPlaylist(String),
    DeleteSmartPlaylist(String),
    SmartPlaylistBuilderMsg(SmartPlaylistBuilderEvent),

    PlayerDragStart,
    PlayerDragMove(f32),
    PlayerDragEnd,
    HoverPlayerResizer(bool),
    ToggleQueuePopover,
    CloseQueuePopover,
    ToggleLyricsExpanded,
    LyricsPopupDragStart,
    LyricsPopupDragEnd,
    LyricsPopupResize(iced::Point),
    FlushBuffers,
    CoverLoaded(i64, Option<Vec<u8>>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum SettingsTab {
    Library,
    Playback,
    Display,
    Theme,
    Visualizer,
    Online,
    Shortcuts,
}

#[derive(Debug, Clone)]
pub struct SettingsState {
    /// Draft value for the "add a root" input; the real list is `music_dirs`.
    pub music_dir: String,
    pub music_dirs: Vec<String>,
    pub watch_library: bool,
    pub language: String,
    pub seek_step: String,
    pub volume_step: f32,
    pub font_scale: f32,
    pub initial_volume: f32,
    pub playback_defaults: crate::config::PlaybackDefaults,
    pub auto_scan: crate::config::AutoScanConfig,
    pub theme_source: String,
    pub theme_preset: String,
    pub custom_theme: crate::config::CustomThemeConfig,
    pub custom_validation_errors: std::collections::HashMap<String, String>,
    pub confirm_save_anyway: bool,
    pub selected_tab: SettingsTab,
    pub color_picker_token: Option<String>,
    pub color_picker_r: f32,
    pub color_picker_g: f32,
    pub color_picker_b: f32,
    pub show_achievements_in_ui: bool,
    pub show_toasts: bool,
    pub visualizer_sensitivity: f32,
    pub ghost_trail_length: usize,
    pub ghost_decay: f32,
    pub color_shift_speed: f32,
    pub spectrograph_bar_count: usize,
    pub selected_visualizer_settings_mode: usize,
    pub visualizer_bg_mode: usize,
    pub visualizer_bg_color: String,
    pub aurora_preset: usize,
    pub depth_warp_speed: f32,
    pub kaleidoscope_axes: usize,
    pub crossfade_secs: f32,
    pub replaygain: crate::audio::ReplayGainMode,
    pub ytdlp_path: String,
    pub online_audio_format: String,
    pub online_search_limit: String,
    pub online_download_dir: String,
    pub online_cache_files: String,
    pub online_popular_first: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayingContext {
    Playlist(String),
    SmartPlaylist(String),
    Artist(String),
    Album(String),
    Autoplaylist(String),
    Genre(String),
}

#[derive(Debug, Clone)]
pub struct SavedViewState {
    pub view_mode: ViewMode,
    pub selected_playlist: Option<String>,
    pub selected_artist: Option<String>,
    pub selected_album: Option<String>,
    pub selected_genre: Option<String>,
    pub playlist_tab: PlaylistTab,
}

#[derive(Debug, Clone)]
pub enum SmartPlaylistBuilderEvent {
    NameChanged(String),
    AddRule,
    RemoveRule(usize),
    UpdateRuleField(usize, crate::library::smart_playlist::RuleField),
    UpdateRuleOperator(usize, crate::library::smart_playlist::RuleOperator),
    UpdateRuleValue(usize, String),
    UpdateRuleValue2(usize, String),
    UpdateRuleDateUnit(usize, crate::library::smart_playlist::DateUnit),
    UpdateRuleBoolean(usize, bool),
    ToggleLimit(bool),
    LimitStrChanged(String),
    UpdateOrderBy(crate::library::smart_playlist::SmartPlaylistOrder),
    ToggleLive(bool),
    Save,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaylistTab {
    Playlists,
    Autoplaylists,
    Smart,
}

// ── Estado global ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagEditorTab {
    Main,
    Lyrics,
}

#[derive(Debug)]
pub struct TagEditorState {
    pub tracks: Vec<Track>,
    pub original_tracks: std::collections::HashMap<std::path::PathBuf, Track>,
    pub is_saved: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genres: Vec<String>,
    pub genres_original: Vec<String>,
    pub track_number: String,
    pub disc_number: String,
    pub cover_path: Option<String>,
    pub apply_to_album: bool,
    pub year: String,
    pub apply_title: bool,
    pub apply_artist: bool,
    pub apply_album: bool,
    pub apply_year: bool,
    pub apply_genres: Vec<bool>,
    pub apply_track_num: bool,
    pub apply_disc_num: bool,
    pub apply_cover: bool,
    pub apply_lyrics: bool,
    pub lyrics: String,
    pub lyrics_content: iced::widget::text_editor::Content,
    pub active_tab: TagEditorTab,
    pub focused_field: Option<usize>,
    pub pending_offset: f64,
    pub just_saved: HashSet<String>,
    pub removed_genres: Vec<String>,
}

impl Clone for TagEditorState {
    fn clone(&self) -> Self {
        TagEditorState {
            tracks: self.tracks.clone(),
            original_tracks: self.original_tracks.clone(),
            is_saved: self.is_saved,
            title: self.title.clone(),
            artist: self.artist.clone(),
            album: self.album.clone(),
            genres: self.genres.clone(),
            genres_original: self.genres_original.clone(),
            track_number: self.track_number.clone(),
            disc_number: self.disc_number.clone(),
            cover_path: self.cover_path.clone(),
            apply_to_album: self.apply_to_album,
            year: self.year.clone(),
            apply_title: self.apply_title,
            apply_artist: self.apply_artist,
            apply_album: self.apply_album,
            apply_year: self.apply_year,
            apply_genres: self.apply_genres.clone(),
            apply_track_num: self.apply_track_num,
            apply_disc_num: self.apply_disc_num,
            apply_cover: self.apply_cover,
            apply_lyrics: self.apply_lyrics,
            lyrics: self.lyrics.clone(),
            lyrics_content: iced::widget::text_editor::Content::with_text(
                &self.lyrics_content.text(),
            ),
            active_tab: self.active_tab,
            focused_field: self.focused_field,
            pending_offset: self.pending_offset,
            just_saved: self.just_saved.clone(),
            removed_genres: self.removed_genres.clone(),
        }
    }
}

pub struct CoverCache {
    pub id: Option<i64>,
    pub version: u64,
    pub handle: Option<iced::widget::image::Handle>,
}

pub struct AppState {
    pub playback_state: PlaybackState,
    pub current_track: Option<Track>,
    /// Next waits briefly for a second press before it touches the audio.
    pending_next_token: u64,
    pending_next_anchor: Option<Track>,
    pub queue: Vec<Track>,
    /// Queue order captured before shuffle so turning shuffle off restores the
    /// user's actual queue (including Webby tracks) instead of the whole library.
    unshuffled_queue: Vec<Track>,
    pub position: Duration,
    pub duration: Duration,
    pub volume: f32,
    pub shuffle: bool,
    pub repeat: RepeatMode,

    pub folders: Vec<PathBuf>,
    pub selected_folder: Option<PathBuf>,
    pub tracks: Arc<Vec<Track>>,
    folder_cache: HashMap<PathBuf, Vec<Track>>,

    pub sidebar_width: f32,
    pub dragging_sidebar: bool,

    pub player_height: f32,
    pub dragging_player_split: bool,
    pub is_hovering_player_resizer: bool,

    pub right_panel_width: f32,
    pub right_panel_width_initialized: bool,
    pub dragging_right_panel: bool,
    pub is_hovering_right_panel_resizer: bool,
    pub window_width: f32,

    pub iced_theme: iced::Theme,
    loaded_theme_name: String,

    pub strings: &'static crate::locale::Strings,

    // Omatunes feature additions
    pub all_tracks: Arc<Vec<Track>>,
    /// File requested on the command line, played when the first scan lands.
    pending_play_path: Option<PathBuf>,
    pub search_query: String,
    pub filter_title: bool,
    pub filter_artist: bool,
    pub filter_album: bool,
    pub filter_genre: bool,
    pub selected_playlist: Option<String>,
    pub show_tag_editor: Option<TagEditorState>,
    pub show_settings: Option<SettingsState>,

    // Anonymous online music
    pub online_query: String,
    pub online_import_query: String,
    pub online_kind: crate::online::SearchKind,
    pub online_mode: online::OnlineMode,
    pub online_results: Vec<crate::online::OnlineResult>,
    pub online_collections: Vec<crate::online::OnlineCollection>,
    pub online_history: Vec<crate::online::OnlineResult>,
    pub online_tracks: Vec<Track>,
    pub online_selected: Option<usize>,
    pub online_row_menu: Option<usize>,
    pub online_continuation: Option<String>,
    pub online_active_collection: Option<String>,
    pub online_status: String,
    pub online_busy: bool,
    pub online_token: u64,
    pub online_last_click: Option<(usize, std::time::Instant)>,
    /// Shared braille spinner cadence, advanced while any slow work is live.
    pub spinner_frame: usize,
    /// Token of the track currently being prepared for playback. The transport
    /// button shows a spinner instead of play/pause for exactly this long.
    pub online_preparing: Option<u64>,
    /// Token and video id of the result being downloaded to the music folder.
    pub online_downloading: Option<(u64, String)>,

    // Omatunes enhancements
    pub dragging_queue_index: Option<usize>,
    pub dragging_playlist_sidebar: Option<(PlaylistTab, usize)>,
    pub dragging_track_index: Option<usize>,
    pub last_browsing_view: ViewMode,
    pub view_mode: ViewMode,
    pub selected_artist: Option<String>,
    pub selected_album: Option<String>,
    pub selected_genre: Option<String>,
    pub playlist_height: f32,
    pub playlist_height_initialized: bool,
    pub dragging_playlist_split: bool,
    pub active_focus: Option<ActiveFocus>,
    pub window_height: f32,
    pub sort_column: Option<SortColumn>,
    pub sort_ascending: bool,
    pub playlist_dialog: Option<PlaylistDialogState>,
    pub current_track_play_counted: bool,

    pub selected_track: Option<Track>,
    pub is_hovering_tracklist: bool,
    pub is_hovering_sidebar_list: bool,
    pub is_hovering_sidebar_resizer: bool,
    pub is_hovering_playlist_resizer: bool,
    pub group_by: crate::db::GroupBy,
    pub group_by_state: GroupByControlState,
    pub sidebar_search: String,
    pub show_shortcuts: bool,

    pub last_click_track: Option<(i64, std::time::Instant)>,
    pub last_click_artist: Option<(String, std::time::Instant)>,
    pub last_click_album: Option<(String, std::time::Instant)>,
    pub last_click_playlist: Option<(String, std::time::Instant)>,
    pub last_click_genre: Option<(String, std::time::Instant)>,

    pub hovered_playlist: Option<String>,
    pub show_context_menu: Option<ContextMenuTarget>,
    pub context_dragging_column: Option<crate::db::TableColumn>,
    pub context_drag_hover_column: Option<crate::db::TableColumn>,
    pub playlist_menu_expanded: bool,
    pub modifiers: iced::keyboard::Modifiers,
    pub selected_tracks: Arc<Vec<Track>>,
    pub last_clicked_track: Option<Track>,
    pub hidden_artists_albums: Vec<(String, bool)>, // (Name, IsArtistOrAlbum)

    pub playlist_tab: PlaylistTab,
    pub right_panel_tab: Option<RightPanelTab>,
    pub equalizer: crate::audio::eq::EqSettings,
    /// Last companion snapshot body written; avoids redundant disk writes.
    companion_last_body: Option<String>,
    /// Monotonic companion snapshot revision.
    companion_revision: u64,
    pub crossfade_secs: f32,
    pub replaygain: crate::audio::ReplayGainMode,
    /// Path already handed to the engine as the next deck, so we don't
    /// re-issue the same preload on every progress tick.
    preloaded_path: Option<PathBuf>,
    pub visualizer_mode: usize,
    pub visualizer_sensitivity: f32,
    pub ghost_trail_length: usize,
    pub ghost_decay: f32,
    pub color_shift_speed: f32,
    pub spectrograph_bar_count: usize,
    pub visualizer_bg_mode: usize,
    pub visualizer_bg_color: String,
    pub aurora_preset: usize,
    pub depth_warp_speed: f32,
    pub kaleidoscope_axes: usize,
    pub spectrum_history: std::collections::VecDeque<[f32; crate::audio::spectrum::NUM_BANDS]>,
    pub right_panel_tab_user_scrolled: bool,
    pub show_song_search: bool,
    pub show_sidebar_search: bool,
    pub is_hovering_sidebar_search: bool,
    pub cursor_position: iced::Point,
    pub lyrics_scroll_id: scrollable::Id,
    pub lyrics_expanded: bool,
    pub lyrics_expanded_scroll_id: scrollable::Id,
    pub lyrics_popup_width: f32,
    pub lyrics_popup_height: f32,
    pub dragging_lyrics_popup: bool,
    pub last_active_lyric_idx: Option<usize>,
    pub lyric_transition_from: Option<usize>,
    pub lyric_transition_track: Option<std::path::PathBuf>,
    pub lyric_transition_t: f32,
    pub lyric_transition_started: Option<std::time::Instant>,
    pub lyrics_scroll_fraction: f32,
    pub lyrics_scroll_from: f32,
    pub lyrics_scroll_target: f32,
    pub lyrics_scroll_started: Option<std::time::Instant>,
    pub spectrum_bands: [f32; crate::audio::spectrum::NUM_BANDS],
    spectrum_analyzer: SpectrumAnalyzer,
    audio: AudioPlayer,
    /// Filesystem watcher signal, drained on the timer tick.
    watch_rx: tokio::sync::mpsc::UnboundedReceiver<()>,
    watch_tx: tokio::sync::mpsc::UnboundedSender<()>,
    watcher: Option<crate::library::watcher::LibraryWatcher>,
    mpris_cmd_rx: tokio::sync::mpsc::UnboundedReceiver<MprisCommand>,
    mpris_update_tx: tokio::sync::mpsc::UnboundedSender<MprisUpdate>,
    pub cover_cache: std::sync::Mutex<CoverCache>,
    pub cover_cache_version: u64,
    pub font_scale: f32,
    pub hovered_album_header: Option<String>,
    pub track_list_start: usize,
    pub track_list_end: usize,
    pub smart_playlist_builder:
        Option<crate::ui::components::smart_playlist_builder::SmartPlaylistBuilderState>,
    pub previous_view_state: Option<SavedViewState>,
    pub playing_context: Option<PlayingContext>,
    pub animation_tick: u32,
    pub show_queue_popover: bool,
    pub queue_scroll_id: scrollable::Id,
    pub last_accumulated_position: Duration,
    pub show_period_breakdown: Option<crate::stats::PeriodBreakdown>,
    pub breakdown_period_idx: usize,
    pub breakdown_song_view: Option<(String, String)>,
    pub active_notifications: Vec<StatsNotification>,
    pub next_notification_id: u64,
    pub last_checked_hour: Option<u32>,
    pub stats_modal_tab: StatsModalTab,

    pub achievements_sub_tab: AchievementsSubTab,
    pub achievements_sort: AchievementsSort,
    pub achievements_offset: usize,
    pub achievements_search_query: String,
    pub achievements_cover_cache:
        std::sync::Mutex<std::collections::HashMap<String, iced::widget::image::Handle>>,
    pub achievements_items: Vec<AchievementItem>,
    pub is_scanning: bool,
    pub show_scan_indicator: bool,
    pub last_scan_finished: Option<std::time::Instant>,
    pub pending_watch_rescan: bool,
    /// Files hovering over the window; drives the drop overlay.
    pub drag_hovered: Option<Vec<PathBuf>>,
    /// Files dropped since the last timer tick, flushed in one batch.
    pending_drops: Vec<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct AchievementItem {
    pub name: String,
    pub plays: u32,
    pub highest_tier_score: u32,
    pub num_awards: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatsModalTab {
    Leaderboard,
    Achievements,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AchievementsSubTab {
    Artists,
    Albums,
    Genres,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AchievementsSort {
    Alphabetical,
    AchievementLevel,
}

pub struct GroupByControlState {
    pub active: crate::db::GroupBy,
    pub hover_progress: f32,
    pub is_cluster_hovered: bool,
    pub force_collapsing: bool,
    pub collapse_deadline: Option<std::time::Instant>,
    pub collapse_token: u32,
}

impl GroupByControlState {
    pub fn target(&self) -> f32 {
        let should_be_expanded = self.is_cluster_hovered
            || matches!(self.collapse_deadline, Some(d) if std::time::Instant::now() < d);
        if self.force_collapsing {
            0.0
        } else if should_be_expanded {
            1.0
        } else {
            0.0
        }
    }
}

impl AppState {
    fn new(background: bool) -> (Self, Task<Message>) {
        let audio = AudioPlayer::spawn();
        let spectrum_analyzer = SpectrumAnalyzer::new(audio.sample_buffer.clone());

        let cfg = crate::config::get();
        let folders = music_subfolders(&cfg.music_path());

        let (mpris_cmd_tx, mpris_cmd_rx) = tokio::sync::mpsc::unbounded_channel();
        let (mpris_update_tx, mpris_update_rx) = tokio::sync::mpsc::unbounded_channel();
        mpris::launch(mpris_cmd_tx, mpris_update_rx);
        let _ = mpris_update_tx.send(crate::audio::mpris::MprisUpdate::Volume(
            cfg.volume.clamp(0.0, 1.0) as f64,
        ));

        let loaded_theme_name = crate::ui::theme::read_current_theme_name();
        let iced_theme = build_iced_theme();

        let (
            db_sidebar_width,
            db_playlist_height,
            db_right_panel_width,
            db_right_panel_tab,
            db_player_height,
            db_equalizer,
        ) = crate::db::get(|db| {
            (
                db.sidebar_width,
                db.playlist_height,
                db.right_panel_width,
                db.right_panel_tab,
                db.player_height,
                db.equalizer,
            )
        });

        // Hand the persisted curve to the audio thread before it starts playing.
        audio.eq.update(db_equalizer);
        audio.send(AudioCommand::SetCrossfade(cfg.crossfade_secs));
        audio.send(AudioCommand::SetReplayGain(cfg.replaygain));

        crate::db::write(|db| {
            if db.playlist_order.is_empty() && !db.playlists.is_empty() {
                let mut names: Vec<String> = db.playlists.keys().cloned().collect();
                names.sort();
                db.playlist_order = names;
            }
            if db.smart_playlist_order.is_empty() && !db.smart_playlists.is_empty() {
                let mut names: Vec<String> = db.smart_playlists.keys().cloned().collect();
                names.sort();
                db.smart_playlist_order = names;
            }
        });

        let music_roots = cfg.music_paths();
        let scan_roots_task = music_roots.clone();
        let scan_task = Task::perform(
            async move {
                tokio::task::spawn_blocking(move || scan_roots(&scan_roots_task))
                    .await
                    .unwrap_or_default()
            },
            Message::LibraryScanned,
        );

        let (watch_tx, watch_rx) = tokio::sync::mpsc::unbounded_channel();
        let watcher = if cfg.watch_library {
            crate::library::watcher::LibraryWatcher::spawn(music_roots.clone(), watch_tx.clone())
        } else {
            None
        };

        let cached_tracks = crate::library::load_cache().unwrap_or_default();
        let initial_all_tracks = Arc::new(cached_tracks);

        let mut initial_folder_cache: HashMap<PathBuf, Vec<Track>> = HashMap::new();
        for track in initial_all_tracks.iter() {
            if let Some(parent) = track.path.parent() {
                initial_folder_cache
                    .entry(parent.to_path_buf())
                    .or_default()
                    .push(track.clone());
            }
        }
        let mut initial_folders: Vec<PathBuf> = initial_folder_cache.keys().cloned().collect();
        initial_folders.sort();

        let db_group_by = crate::db::get(|db| db.group_by.unwrap_or(crate::db::GroupBy::None));

        let mut state = AppState {
            playback_state: PlaybackState::Stopped,

            current_track: None,
            pending_next_token: 0,
            pending_next_anchor: None,
            queue: Vec::new(),
            unshuffled_queue: Vec::new(),
            position: Duration::ZERO,
            duration: Duration::ZERO,
            volume: cfg.volume.clamp(0.0, 1.0),
            shuffle: cfg.playback_defaults.album.shuffle,
            repeat: if cfg.playback_defaults.album.repeat {
                RepeatMode::All
            } else {
                RepeatMode::Off
            },
            folders: if initial_folders.is_empty() {
                folders
            } else {
                initial_folders
            },
            selected_folder: None,
            tracks: Arc::new(Vec::new()),
            folder_cache: initial_folder_cache,

            sidebar_width: db_sidebar_width
                .unwrap_or(200.0)
                .clamp(MIN_SIDEBAR_WIDTH, MAX_SIDEBAR_WIDTH),
            dragging_sidebar: false,
            player_height: db_player_height.unwrap_or(330.0).clamp(330.0, 458.0),
            dragging_player_split: false,
            is_hovering_player_resizer: false,
            right_panel_width: db_right_panel_width
                .unwrap_or(960.0f32 * 0.33)
                .clamp(450.0, 960.0),
            right_panel_width_initialized: db_right_panel_width.is_some(),
            dragging_right_panel: false,
            is_hovering_right_panel_resizer: false,
            window_width: 960.0,
            iced_theme,
            loaded_theme_name,
            strings: crate::locale::get(),
            all_tracks: initial_all_tracks,
            pending_play_path: take_startup_path(),
            search_query: String::new(),
            filter_title: true,
            filter_artist: true,
            filter_album: true,
            filter_genre: true,
            selected_playlist: None,
            show_tag_editor: None,
            show_settings: None,
            online_query: String::new(),
            online_import_query: String::new(),
            online_kind: crate::online::SearchKind::Songs,
            online_mode: online::OnlineMode::Search,
            online_results: Vec::new(),
            online_collections: Vec::new(),
            online_history: Vec::new(),
            online_tracks: Vec::new(),
            online_selected: None,
            online_row_menu: None,
            online_continuation: None,
            online_active_collection: None,
            online_status: "Search for music.".into(),
            online_busy: false,
            online_token: 0,
            online_last_click: None,
            spinner_frame: 0,
            online_preparing: None,
            online_downloading: None,
            dragging_queue_index: None,
            dragging_playlist_sidebar: None,
            dragging_track_index: None,
            last_browsing_view: ViewMode::Artists,
            view_mode: ViewMode::Artists,
            selected_artist: None,
            selected_album: None,
            selected_genre: None,
            playlist_height: db_playlist_height.unwrap_or(114.0),
            playlist_height_initialized: db_playlist_height.is_some(),
            dragging_playlist_split: false,
            active_focus: None,
            window_height: 640.0,
            sort_column: None,
            sort_ascending: true,
            playlist_dialog: None,
            current_track_play_counted: false,
            selected_track: None,
            is_hovering_tracklist: false,
            is_hovering_sidebar_list: false,
            is_hovering_sidebar_resizer: false,
            is_hovering_playlist_resizer: false,
            group_by: db_group_by,
            group_by_state: GroupByControlState {
                active: db_group_by,
                hover_progress: 0.0,
                is_cluster_hovered: false,
                force_collapsing: false,
                collapse_deadline: None,
                collapse_token: 0,
            },
            sidebar_search: String::new(),
            show_shortcuts: false,
            last_click_track: None,
            last_click_artist: None,
            last_click_album: None,
            last_click_playlist: None,
            last_click_genre: None,
            hovered_playlist: None,
            show_context_menu: None,
            context_dragging_column: None,
            context_drag_hover_column: None,
            playlist_menu_expanded: false,
            modifiers: Default::default(),
            selected_tracks: Arc::new(Vec::new()),
            last_clicked_track: None,
            hidden_artists_albums: crate::db::get(|db| db.hidden_artists_albums.clone()),
            playlist_tab: PlaylistTab::Playlists,
            right_panel_tab: db_right_panel_tab.and_then(|t| {
                if matches!(t, RightPanelTab::Statistics) {
                    None
                } else {
                    Some(t)
                }
            }),
            equalizer: db_equalizer,
            companion_last_body: None,
            companion_revision: 0,
            crossfade_secs: cfg.crossfade_secs,
            replaygain: cfg.replaygain,
            preloaded_path: None,
            visualizer_mode: cfg.visualizer_mode,
            visualizer_sensitivity: cfg.visualizer_sensitivity,
            ghost_trail_length: cfg.ghost_trail_length,
            ghost_decay: cfg.ghost_decay,
            color_shift_speed: cfg.color_shift_speed,
            spectrograph_bar_count: cfg.spectrograph_bar_count,
            visualizer_bg_mode: cfg.visualizer_bg_mode,
            visualizer_bg_color: cfg.visualizer_bg_color.clone(),
            aurora_preset: cfg.aurora_preset,
            depth_warp_speed: cfg.depth_warp_speed,
            kaleidoscope_axes: cfg.kaleidoscope_axes,
            spectrum_history: std::collections::VecDeque::with_capacity(16),
            right_panel_tab_user_scrolled: false,
            show_song_search: false,
            show_sidebar_search: false,
            is_hovering_sidebar_search: false,
            cursor_position: iced::Point::ORIGIN,
            lyrics_scroll_id: scrollable::Id::unique(),
            lyrics_expanded: false,
            lyrics_expanded_scroll_id: scrollable::Id::unique(),
            lyrics_popup_width: 960.0,
            lyrics_popup_height: 640.0,
            dragging_lyrics_popup: false,
            last_active_lyric_idx: None,
            lyric_transition_from: None,
            lyric_transition_track: None,
            lyric_transition_t: 1.0,
            lyric_transition_started: None,
            lyrics_scroll_fraction: 0.0,
            lyrics_scroll_from: 0.0,
            lyrics_scroll_target: 0.0,
            lyrics_scroll_started: None,
            spectrum_bands: [0.0; crate::audio::spectrum::NUM_BANDS],
            spectrum_analyzer,
            audio,
            watch_rx,
            watch_tx,
            watcher,
            mpris_cmd_rx,
            mpris_update_tx,
            cover_cache_version: 0,
            cover_cache: std::sync::Mutex::new(CoverCache {
                id: None,
                version: 0,
                handle: None,
            }),
            font_scale: cfg.font_scale(),
            hovered_album_header: None,
            track_list_start: 0,
            track_list_end: 500,
            smart_playlist_builder: None,
            previous_view_state: None,
            playing_context: None,
            animation_tick: 0,
            show_queue_popover: false,
            queue_scroll_id: scrollable::Id::unique(),
            last_accumulated_position: Duration::ZERO,
            show_period_breakdown: None,
            breakdown_period_idx: 0,
            breakdown_song_view: None,
            active_notifications: Vec::new(),
            next_notification_id: 0,
            last_checked_hour: {
                use chrono::Timelike;
                Some(chrono::Local::now().hour())
            },
            stats_modal_tab: StatsModalTab::Leaderboard,

            achievements_sub_tab: AchievementsSubTab::Artists,
            achievements_sort: AchievementsSort::AchievementLevel,
            achievements_offset: 0,
            achievements_search_query: String::new(),
            achievements_cover_cache: std::sync::Mutex::new(std::collections::HashMap::new()),
            achievements_items: Vec::new(),
            is_scanning: true,
            show_scan_indicator: true,
            last_scan_finished: None,
            pending_watch_rescan: false,
            drag_hovered: None,
            pending_drops: Vec::new(),
        };

        state.load_online_history();

        if let Some(cached_tracks) = crate::library::load_cache() {
            if !cached_tracks.is_empty() {
                state.all_tracks = Arc::new(cached_tracks);
                let mut cache: std::collections::HashMap<PathBuf, Vec<Track>> =
                    std::collections::HashMap::new();
                for track in state.all_tracks.iter() {
                    if let Some(parent) = track.path.parent() {
                        cache
                            .entry(parent.to_path_buf())
                            .or_default()
                            .push(track.clone());
                    }
                }
                state.folder_cache = cache;
                let mut keys: Vec<PathBuf> = state.folder_cache.keys().cloned().collect();
                keys.sort();
                state.folders = keys;

                let saved = crate::db::get(|db| {
                    (
                        db.last_view_mode,
                        db.last_selected_playlist.clone(),
                        db.last_selected_folder.clone(),
                        db.last_selected_artist.clone(),
                        db.last_selected_album.clone(),
                        db.last_selected_genre.clone(),
                        db.last_playlist_tab,
                        db.last_track_path.clone(),
                        db.last_queue_paths.clone(),
                        db.last_position_secs,
                    )
                });

                if let (
                    Some(vm),
                    sel_playlist,
                    sel_folder,
                    sel_artist,
                    sel_album,
                    sel_genre,
                    sel_tab,
                    last_track,
                    last_queue,
                    last_pos,
                ) = saved
                {
                    let restore_vm = if vm == ViewMode::NowPlaying {
                        ViewMode::Artists
                    } else {
                        vm
                    };
                    state.view_mode = restore_vm;
                    state.last_browsing_view = restore_vm;
                    state.selected_playlist = sel_playlist;
                    state.selected_folder = sel_folder;
                    state.selected_artist = sel_artist;
                    state.selected_album = sel_album;
                    state.selected_genre = sel_genre;
                    state.playlist_tab = sel_tab.unwrap_or(PlaylistTab::Playlists);

                    // No auto-selection here. An empty saved selection means the
                    // user was looking at all songs, not at the first artist in
                    // the alphabet; inventing one is what made every launch
                    // start on a stray artist.
                    state.sanitize_browse_selection();

                    state.update_filtered_tracks();

                    let mut restored_queue = Vec::new();
                    for path in last_queue {
                        let restored = state
                            .all_tracks
                            .iter()
                            .find(|track| track.path == path)
                            .cloned()
                            .or_else(|| {
                                state
                                    .online_tracks
                                    .iter()
                                    .find(|track| track.path == path)
                                    .cloned()
                            });
                        if let Some(track) = restored.filter(|t| online::audio_file_ready(&t.path))
                        {
                            restored_queue.push(track);
                        }
                    }
                    if !restored_queue.is_empty() {
                        state.queue = restored_queue;
                    } else {
                        state.queue = (*state.tracks).clone();
                    }

                    if let Some(track_path) = last_track {
                        let restored = state
                            .all_tracks
                            .iter()
                            .find(|t| t.path == track_path)
                            .cloned()
                            .or_else(|| {
                                state
                                    .online_tracks
                                    .iter()
                                    .find(|t| t.path == track_path)
                                    .cloned()
                            });
                        if let Some(track) = restored.filter(|t| online::audio_file_ready(&t.path))
                        {
                            let cover_data = load_cover(&track.path);
                            let t = Track {
                                cover_data,
                                ..track.clone()
                            };
                            state.current_track = Some(t.clone());
                            state.selected_track = Some(t.clone());
                            state.playback_state = PlaybackState::Paused;
                            state.position = Duration::from_secs(last_pos);
                            state.duration = t.duration;
                            state.current_track_play_counted = false;
                            state.notify_mpris_track(PlaybackStatus::Paused);

                            state.audio.send(AudioCommand::Play(t.path.clone()));
                            state
                                .audio
                                .send(AudioCommand::Seek(Duration::from_secs(last_pos)));
                            state.audio.send(AudioCommand::Pause);
                        } else {
                            // A pruned or half-finished Webby cache file must not
                            // be handed to the audio engine on every launch.
                            crate::db::write(|db| {
                                db.last_track_path = None;
                                db.last_position_secs = 0;
                            });
                        }
                    }
                } else {
                    state.update_filtered_tracks();
                }
            }
        }

        if crate::ui::theme::did_theme_load_fail() && crate::config::get().theme_source == "System"
        {
            state.active_notifications.push(StatsNotification {
                id: state.next_notification_id,
                title: "System Theme Unavailable".to_string(),
                message: "Could not load Omarchy theme from ~/.local/state/omarchy/current/theme/colors.toml — using lavender fallback. Check theme file and permissions.".to_string(),
                created_at: std::time::Instant::now(),
                kind: ToastKind::ThemeError,
                artist_name: None,
                positions_climbed: 0,
                overtaken_artists: Vec::new(),
            });
            state.next_notification_id += 1;
        }

        // Publish the companion snapshot once at start-up so a widget opened
        // before anything has changed still sees the restored queue.
        state.publish_companion();

        // A daemon starts with no window at all; a normal start opens the one.
        let window_task = if background {
            Task::none()
        } else {
            show_player_window()
        };

        (state, Task::batch([scan_task, window_task]))
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SelectFolder(path) => {
                self.selected_folder = Some(path);
                self.selected_playlist = None;
                self.search_query.clear();
                self.update_filtered_tracks();
                self.persist_browse_state();
                blur_focus()
            }

            Message::FolderScanned(_, _) => Task::none(),

            Message::PlayTrack(track) => {
                self.queue = self.tracks.to_vec();
                let anchor = Some(track.id);
                self.maybe_shuffle_queue(anchor);
                self.set_playing_context_from_current_view();
                Task::batch([blur_focus(), self.play_track_internal(track)])
            }

            Message::DragHovered(path) => {
                let hovered = self.drag_hovered.get_or_insert_with(Vec::new);
                if !hovered.contains(&path) {
                    hovered.push(path);
                }
                Task::none()
            }

            Message::DragHoverLeft => {
                self.drag_hovered = None;
                Task::none()
            }

            Message::DragDropped(path) => {
                // iced sends one of these per file; collect them and act once.
                self.drag_hovered = None;
                if !self.pending_drops.contains(&path) {
                    self.pending_drops.push(path);
                }
                Task::none()
            }

            Message::DroppedFolderScanned(tracks) => {
                if tracks.is_empty() {
                    self.push_toast(
                        "Nothing to play",
                        "That folder holds no audio files.",
                        ToastKind::Info,
                    );
                    Task::none()
                } else {
                    self.play_dropped_queue(tracks)
                }
            }

            Message::ShowWindow => show_player_window(),

            // Wayland cannot hide a mapped window, so closing it simply leaves
            // the daemon with no window. The bar still owns MPRIS and the socket.
            Message::WindowClosed => Task::none(),

            Message::Quit => iced::exit(),

            Message::PlayPath(path) => {
                // Prefer the library copy: it carries the persisted like state and
                // play counts. Fall back to reading the file's tags so a track from
                // outside music_dir still starts instead of silently doing nothing.
                let known = self.all_tracks.iter().find(|t| t.path == path).cloned();
                let track = known.or_else(|| {
                    let dir = path.parent()?;
                    crate::library::scanner::scan_folder(dir)
                        .into_iter()
                        .find(|t| t.path == path)
                });

                match track {
                    Some(track) => {
                        self.queue = self.all_tracks.to_vec();
                        let anchor = Some(track.id);
                        self.maybe_shuffle_queue(anchor);
                        self.set_playing_context_from_current_view();
                        self.play_track_internal(track)
                    }
                    None => Task::none(),
                }
            }

            Message::PlayTracks(tracks) => {
                if !tracks.is_empty() {
                    self.queue = tracks;
                    self.maybe_shuffle_queue(None);
                    let play_first = self.queue.first().cloned().unwrap();
                    self.set_playing_context_from_current_view();
                    self.play_track_internal(play_first)
                } else {
                    Task::none()
                }
            }

            Message::PlayAlbum(album_name) => {
                self.selected_album = Some(album_name.clone());
                self.selected_playlist = None;
                self.search_query.clear();
                self.update_filtered_tracks();
                self.playing_context = Some(PlayingContext::Album(album_name));
                let tracks_to_play = self.tracks.to_vec();
                if !tracks_to_play.is_empty() {
                    self.queue = tracks_to_play;
                    self.maybe_shuffle_queue(None);
                    let play_first = self.queue.first().cloned().unwrap();
                    self.play_track_internal(play_first)
                } else {
                    Task::none()
                }
            }

            Message::ToggleAlbumPlayPause(album_name) => {
                let is_current_album_playing =
                    self.current_track.as_ref().map(|t| &t.album) == Some(&album_name);
                if is_current_album_playing {
                    match self.playback_state {
                        PlaybackState::Playing => {
                            self.audio.send(AudioCommand::Pause);
                            self.playback_state = PlaybackState::Paused;
                            self.send_mpris(MprisUpdate::Status(PlaybackStatus::Paused));
                        }
                        PlaybackState::Paused => {
                            self.audio.send(AudioCommand::Resume);
                            self.playback_state = PlaybackState::Playing;
                            self.send_mpris(MprisUpdate::Status(PlaybackStatus::Playing));
                        }
                        PlaybackState::Stopped => {
                            self.view_mode = ViewMode::Albums;
                            self.selected_album = Some(album_name);
                            self.selected_playlist = None;
                            self.selected_folder = None;
                            self.selected_artist = None;
                            self.search_query.clear();
                            self.update_filtered_tracks();
                            let tracks_to_play = self.tracks.to_vec();
                            if !tracks_to_play.is_empty() {
                                self.queue = tracks_to_play;
                                self.maybe_shuffle_queue(None);
                                let play_first = self.queue.first().cloned().unwrap();
                                return self.play_track_internal(play_first);
                            }
                        }
                    }
                } else {
                    self.view_mode = ViewMode::Albums;
                    self.selected_album = Some(album_name);
                    self.selected_playlist = None;
                    self.selected_folder = None;
                    self.selected_artist = None;
                    self.search_query.clear();
                    self.update_filtered_tracks();
                    let tracks_to_play = self.tracks.to_vec();
                    if !tracks_to_play.is_empty() {
                        self.queue = tracks_to_play;
                        self.maybe_shuffle_queue(None);
                        let play_first = self.queue.first().cloned().unwrap();
                        return self.play_track_internal(play_first);
                    }
                }
                Task::none()
            }

            Message::HoverAlbumHeader(album) => {
                self.hovered_album_header = album;
                Task::none()
            }

            Message::IncreaseScale => {
                self.font_scale = (self.font_scale + 0.05).min(3.0);
                crate::config::update_font_scale(self.font_scale);
                Task::none()
            }

            Message::DecreaseScale => {
                self.font_scale = (self.font_scale - 0.05).max(0.5);
                crate::config::update_font_scale(self.font_scale);
                Task::none()
            }

            Message::TracklistScrolled(viewport) => {
                let rel_y = viewport.relative_offset().y;
                let absolute_y = viewport.absolute_offset().y;
                let content_height = viewport.content_bounds().height;
                let bounds_height = viewport.bounds().height;
                let total_tracks = self.tracks.len();

                let near_bottom =
                    rel_y > 0.75 || (absolute_y + bounds_height >= content_height - 1000.0);

                if near_bottom && self.track_list_end < total_tracks {
                    self.track_list_end = (self.track_list_end + 200).min(total_tracks);
                }
                Task::none()
            }

            Message::PlayPause => match self.playback_state {
                PlaybackState::Playing => {
                    if let Some(sel) = self.selected_track.clone() {
                        if self.current_track.as_ref().map(|ct| ct.id) != Some(sel.id) {
                            self.queue = (*self.tracks).clone();
                            self.maybe_shuffle_queue(Some(sel.id));
                            return self.play_track_internal(sel);
                        }
                    }
                    self.audio.send(AudioCommand::Pause);
                    self.playback_state = PlaybackState::Paused;
                    self.send_mpris(MprisUpdate::Status(PlaybackStatus::Paused));
                    Task::none()
                }
                PlaybackState::Paused => {
                    if let Some(sel) = self.selected_track.clone() {
                        if self.current_track.as_ref().map(|ct| ct.id) != Some(sel.id) {
                            self.queue = (*self.tracks).clone();
                            self.maybe_shuffle_queue(Some(sel.id));
                            return self.play_track_internal(sel);
                        }
                    }
                    self.audio.send(AudioCommand::Resume);
                    self.playback_state = PlaybackState::Playing;
                    self.send_mpris(MprisUpdate::Status(PlaybackStatus::Playing));
                    Task::none()
                }
                PlaybackState::Stopped => {
                    if let Some(sel) = self.selected_track.clone() {
                        self.queue = (*self.tracks).clone();
                        self.maybe_shuffle_queue(Some(sel.id));
                        self.set_playing_context_from_current_view();
                        self.play_track_internal(sel)
                    } else if !self.tracks.is_empty() {
                        self.queue = (*self.tracks).clone();
                        self.maybe_shuffle_queue(None);
                        let play_first = self.queue.first().cloned().unwrap();
                        self.set_playing_context_from_current_view();
                        self.play_track_internal(play_first)
                    } else {
                        Task::none()
                    }
                }
            },

            Message::NextTrack => self.press_next(),
            Message::CommitPendingNext(token) => {
                if token == self.pending_next_token {
                    self.pending_next_anchor = None;
                    self.advance_track(1)
                } else {
                    Task::none()
                }
            }
            Message::PreviousTrack => {
                self.clear_pending_next();
                self.advance_track(-1)
            }

            Message::Seek(dur) => {
                if let Some(ref ct) = self.current_track {
                    let p = ct.path.clone();
                    crate::library::pending::flush_one(&p);
                }
                self.audio.send(AudioCommand::Seek(dur));
                self.position = dur;
                self.last_accumulated_position = dur;
                Task::none()
            }

            Message::SeekToLyric(dur) => {
                if let Some(ref ct) = self.current_track {
                    let p = ct.path.clone();
                    crate::library::pending::flush_one(&p);
                }
                self.audio.send(AudioCommand::Seek(dur));
                self.position = dur;
                self.last_accumulated_position = dur;
                self.right_panel_tab_user_scrolled = false;
                Task::none()
            }

            Message::SeekRelative(delta_secs) => {
                let new_pos = if delta_secs < 0 {
                    self.position
                        .saturating_sub(Duration::from_secs(delta_secs.unsigned_abs()))
                } else {
                    (self.position + Duration::from_secs(delta_secs as u64)).min(self.duration)
                };
                if let Some(ref ct) = self.current_track {
                    let p = ct.path.clone();
                    crate::library::pending::flush_one(&p);
                }
                self.audio.send(AudioCommand::Seek(new_pos));
                self.position = new_pos;
                self.last_accumulated_position = new_pos;
                Task::none()
            }

            Message::VolumeChanged(v) => {
                self.volume = v;
                self.audio.send(AudioCommand::SetVolume(v));
                self.send_mpris(MprisUpdate::Volume(v as f64));
                Task::none()
            }

            Message::VolumeStep(delta) => {
                let v = (self.volume + delta).clamp(0.0, 1.0);
                self.volume = v;
                self.audio.send(AudioCommand::SetVolume(v));
                self.send_mpris(MprisUpdate::Volume(v as f64));
                Task::none()
            }

            Message::ToggleShuffle => {
                self.shuffle = !self.shuffle;
                self.send_mpris(MprisUpdate::Shuffle(self.shuffle));
                if self.shuffle && !self.queue.is_empty() {
                    // Shuffling queue in-place, keeping the current track at index 0
                    self.unshuffled_queue = self.queue.clone();
                    use rand::seq::SliceRandom;
                    let mut rng = rand::thread_rng();
                    let current_track_id = self.current_track.as_ref().map(|t| t.id);
                    if let Some(ct_id) = current_track_id {
                        if let Some(pos) = self.queue.iter().position(|t| t.id == ct_id) {
                            let current_item = self.queue.remove(pos);
                            self.queue.shuffle(&mut rng);
                            self.queue.insert(0, current_item);
                        } else {
                            self.queue.shuffle(&mut rng);
                        }
                    } else {
                        self.queue.shuffle(&mut rng);
                    }
                    let queue_paths: Vec<PathBuf> =
                        self.queue.iter().map(|t| t.path.clone()).collect();
                    crate::db::write(|db| {
                        db.last_queue_paths = queue_paths;
                    });
                } else if !self.shuffle && !self.queue.is_empty() {
                    // Restore the order captured before shuffling, keeping any
                    // tracks added while shuffle was on at the end. The library
                    // list is deliberately not a substitute for the real queue.
                    let mut restored = Vec::new();
                    for track in &self.unshuffled_queue {
                        if self.queue.iter().any(|t| t.id == track.id) {
                            restored.push(track.clone());
                        }
                    }
                    for track in &self.queue {
                        if !restored.iter().any(|t| t.id == track.id) {
                            restored.push(track.clone());
                        }
                    }
                    self.queue = if restored.is_empty() {
                        self.queue.clone()
                    } else {
                        restored
                    };
                    let queue_paths: Vec<PathBuf> =
                        self.queue.iter().map(|t| t.path.clone()).collect();
                    crate::db::write(|db| {
                        db.last_queue_paths = queue_paths;
                    });
                }
                self.write_current_liked_status();
                self.publish_companion();
                Task::none()
            }

            Message::ToggleRepeat => {
                self.repeat = self.repeat.cycle();
                self.send_mpris(MprisUpdate::Loop(self.repeat.mpris()));
                self.preloaded_path = None;
                self.preload_next();
                self.write_current_liked_status();
                self.publish_companion();
                Task::none()
            }

            Message::SetRepeat(mode) => {
                // Idempotent: the companion re-asserts the mode it read, so a
                // write that asks for the state we are already in must not
                // disturb preloading or bump the companion revision.
                if self.repeat != mode {
                    self.repeat = mode;
                    self.send_mpris(MprisUpdate::Loop(self.repeat.mpris()));
                    self.preloaded_path = None;
                    self.preload_next();
                    self.write_current_liked_status();
                    self.publish_companion();
                }
                Task::none()
            }

            Message::SidebarDragStart => {
                self.dragging_sidebar = true;
                Task::none()
            }

            Message::SidebarDragMove(x) => {
                self.sidebar_width = x.clamp(MIN_SIDEBAR_WIDTH, MAX_SIDEBAR_WIDTH);
                Task::none()
            }

            Message::SidebarDragEnd => {
                self.dragging_sidebar = false;
                crate::db::write(|db| db.sidebar_width = Some(self.sidebar_width));
                Task::none()
            }

            Message::RightPanelDragStart => {
                self.dragging_right_panel = true;
                Task::none()
            }

            Message::RightPanelDragMove(x) => {
                let max_drawer_width = (self.window_width - MIN_NON_DRAWER_WIDTH).max(450.0);
                let new_width = (self.window_width - x).clamp(450.0, max_drawer_width);
                self.right_panel_width = new_width;
                Task::none()
            }

            Message::RightPanelDragEnd => {
                self.dragging_right_panel = false;
                crate::db::write(|db| db.right_panel_width = Some(self.right_panel_width));
                Task::none()
            }

            Message::PlayerDragStart => {
                self.dragging_player_split = true;
                Task::none()
            }

            Message::PlayerDragMove(y) => {
                self.player_height = y.clamp(330.0, 458.0);
                Task::none()
            }

            Message::PlayerDragEnd => {
                self.dragging_player_split = false;
                crate::db::write(|db| db.player_height = Some(self.player_height));
                Task::none()
            }

            Message::HoverPlayerResizer(val) => {
                self.is_hovering_player_resizer = val;
                Task::none()
            }

            Message::PollAudio => {
                // Hourly check
                let current_hour = {
                    use chrono::Timelike;
                    chrono::Local::now().hour()
                };
                if self.last_checked_hour.is_none() {
                    self.last_checked_hour = Some(current_hour);
                } else if self.last_checked_hour != Some(current_hour) {
                    self.last_checked_hour = Some(current_hour);
                }

                let mut tasks = Vec::new();

                // Filesystem watcher: one debounced signal per burst of
                // changes. Rescans are incremental, so this is cheap.
                let watch_signal = self.watch_rx.try_recv().is_ok();
                if watch_signal {
                    // Drain any extra bursts so we only schedule one scan.
                    while self.watch_rx.try_recv().is_ok() {}
                }
                // Files dropped since the last tick become one action.
                if !self.pending_drops.is_empty() {
                    let dropped = std::mem::take(&mut self.pending_drops);
                    tasks.push(self.handle_drops(dropped));
                }

                let cooldown_ready = !crate::library::watcher::is_suppressed()
                    && self
                        .last_scan_finished
                        .map(|t| t.elapsed() >= std::time::Duration::from_secs(8))
                        .unwrap_or(true);
                let can_scan_now = !self.is_scanning && cooldown_ready;

                if watch_signal && can_scan_now {
                    self.pending_watch_rescan = false;
                    self.is_scanning = true;
                    // Silent: watcher rescans are background housekeeping.
                    self.show_scan_indicator = false;
                    let roots = crate::config::get().music_paths();
                    tasks.push(Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || scan_roots(&roots))
                                .await
                                .unwrap_or_default()
                        },
                        Message::LibraryScanned,
                    ));
                } else if watch_signal && !self.is_scanning {
                    // In cooldown/suppressed window: defer so a real external change
                    // is not lost, but don't thrash rescans.
                    self.pending_watch_rescan = true;
                    self.show_scan_indicator = false;
                } else if self.pending_watch_rescan && can_scan_now {
                    self.pending_watch_rescan = false;
                    self.is_scanning = true;
                    self.show_scan_indicator = false;
                    let roots = crate::config::get().music_paths();
                    tasks.push(Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || scan_roots(&roots))
                                .await
                                .unwrap_or_default()
                        },
                        Message::LibraryScanned,
                    ));
                }

                while let Ok(event) = self.audio.event_rx.try_recv() {
                    match event {
                        AudioEvent::Progress { position, duration } => {
                            self.position = position;
                            self.duration = duration;
                            self.send_mpris(MprisUpdate::Position(position));
                            // Keep the idle deck fed. The engine ignores a
                            // repeat, and we skip if the target is unchanged,
                            // so this is safe to call every tick.
                            self.preload_next();

                            let current_secs = position.as_secs();
                            let old_secs = crate::db::get(|db| db.last_position_secs);
                            if current_secs != old_secs {
                                crate::db::write(|db| db.last_position_secs = current_secs);
                            }

                            // Accumulate playback time
                            if self.playback_state == PlaybackState::Playing {
                                let diff = position.saturating_sub(self.last_accumulated_position);
                                if diff > Duration::ZERO && diff <= Duration::from_secs(1) {
                                    if let Some(ref track) = self.current_track {
                                        let (new_awards, ladder_toasts) =
                                            crate::stats::add_playback_time(
                                                &track.artist,
                                                &track.album,
                                                &track.genre,
                                                diff.as_secs_f64(),
                                            );
                                        for award in new_awards {
                                            let nid = self.next_notification_id;
                                            self.next_notification_id += 1;
                                            let award_name = match award.period.as_str() {
                                                "Daily" => "Ribbon",
                                                "Weekly" => "Medal",
                                                "Monthly" => "Crown",
                                                "Yearly" => "Trophy",
                                                "All-Time" => "Diamond",
                                                _ => "Award",
                                            };
                                            if crate::config::get().show_toasts {
                                                self.active_notifications.push(StatsNotification {
                                                    id: nid,
                                                    title: format!("{} Earned!", award_name),
                                                    message: format!(
                                                        "You've unlocked a {} {} ({}) for **{}**!",
                                                        award.tier,
                                                        award_name,
                                                        award.period,
                                                        award.entity_name
                                                    ),
                                                    created_at: std::time::Instant::now(),
                                                    kind: ToastKind::Achievement,
                                                    artist_name: None,
                                                    positions_climbed: 0,
                                                    overtaken_artists: Vec::new(),
                                                });
                                            }
                                        }
                                        if crate::config::get().show_toasts {
                                            for (title, msg, artist_name, displaced, new_pos) in
                                                ladder_toasts
                                            {
                                                if title == "LADDER CHANGE" {
                                                    // Consolidate: find existing ladder toast for same artist
                                                    if let Some(existing) = self
                                                        .active_notifications
                                                        .iter_mut()
                                                        .find(|n| {
                                                            n.kind == ToastKind::LadderClimb
                                                                && n.artist_name == artist_name
                                                        })
                                                    {
                                                        existing.positions_climbed += 1;
                                                        if !displaced.is_empty() {
                                                            existing
                                                                .overtaken_artists
                                                                .push(displaced);
                                                        }
                                                        let pos = existing.positions_climbed;
                                                        let a = existing
                                                            .artist_name
                                                            .clone()
                                                            .unwrap_or_default();
                                                        let overtaken =
                                                            existing.overtaken_artists.clone();
                                                        existing.title =
                                                            crate::stats::ladder_title_for_tier(
                                                                pos,
                                                            );
                                                        existing.message =
                                                            crate::stats::generate_ladder_message(
                                                                &a, pos, new_pos, &overtaken,
                                                            );
                                                    } else {
                                                        let nid = self.next_notification_id;
                                                        self.next_notification_id += 1;
                                                        self.active_notifications
                                                            .push(StatsNotification {
                                                            id: nid,
                                                            title:
                                                                crate::stats::ladder_title_for_tier(
                                                                    1,
                                                                ),
                                                            message: msg,
                                                            created_at: std::time::Instant::now(),
                                                            kind: ToastKind::LadderClimb,
                                                            artist_name,
                                                            positions_climbed: 1,
                                                            overtaken_artists: if displaced
                                                                .is_empty()
                                                            {
                                                                Vec::new()
                                                            } else {
                                                                vec![displaced]
                                                            },
                                                        });
                                                    }
                                                } else {
                                                    // Entered Top 10 or Achievement — always new toast
                                                    let nid = self.next_notification_id;
                                                    self.next_notification_id += 1;
                                                    let kind = if title == "ENTERED TOP 10!" {
                                                        ToastKind::EnteredTop10
                                                    } else {
                                                        ToastKind::Achievement
                                                    };
                                                    self.active_notifications.push(
                                                        StatsNotification {
                                                            id: nid,
                                                            title,
                                                            message: msg,
                                                            created_at: std::time::Instant::now(),
                                                            kind,
                                                            artist_name,
                                                            positions_climbed: 0,
                                                            overtaken_artists: Vec::new(),
                                                        },
                                                    );
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            self.last_accumulated_position = position;

                            if !self.current_track_play_counted && duration > Duration::ZERO {
                                let is_estimated = duration == position;
                                let threshold = if is_estimated {
                                    Duration::from_secs(60)
                                } else {
                                    duration / 2
                                };
                                if position >= threshold {
                                    if let Some(ref mut track) = self.current_track {
                                        let count =
                                            crate::db::increment_play_count(track.path.clone());
                                        track.play_count = count;

                                        let toasts = crate::stats::on_track_play(
                                            &track.artist,
                                            &track.genre,
                                            &track.album,
                                            track.path.clone(),
                                            &self.all_tracks,
                                        );
                                        if crate::config::get().show_toasts {
                                            for (title, msg, artist_name, displaced, new_pos) in
                                                toasts
                                            {
                                                if title == "LADDER CHANGE" {
                                                    // Consolidate: find existing ladder toast for same artist
                                                    if let Some(existing) = self
                                                        .active_notifications
                                                        .iter_mut()
                                                        .find(|n| {
                                                            n.kind == ToastKind::LadderClimb
                                                                && n.artist_name == artist_name
                                                        })
                                                    {
                                                        existing.positions_climbed += 1;
                                                        if !displaced.is_empty() {
                                                            existing
                                                                .overtaken_artists
                                                                .push(displaced);
                                                        }
                                                        let pos = existing.positions_climbed;
                                                        let a = existing
                                                            .artist_name
                                                            .clone()
                                                            .unwrap_or_default();
                                                        let overtaken =
                                                            existing.overtaken_artists.clone();
                                                        existing.title =
                                                            crate::stats::ladder_title_for_tier(
                                                                pos,
                                                            );
                                                        existing.message =
                                                            crate::stats::generate_ladder_message(
                                                                &a, pos, new_pos, &overtaken,
                                                            );
                                                    } else {
                                                        let nid = self.next_notification_id;
                                                        self.next_notification_id += 1;
                                                        self.active_notifications
                                                            .push(StatsNotification {
                                                            id: nid,
                                                            title:
                                                                crate::stats::ladder_title_for_tier(
                                                                    1,
                                                                ),
                                                            message: msg,
                                                            created_at: std::time::Instant::now(),
                                                            kind: ToastKind::LadderClimb,
                                                            artist_name,
                                                            positions_climbed: 1,
                                                            overtaken_artists: if displaced
                                                                .is_empty()
                                                            {
                                                                Vec::new()
                                                            } else {
                                                                vec![displaced]
                                                            },
                                                        });
                                                    }
                                                } else {
                                                    // Entered Top 10 or Achievement — always new toast
                                                    let nid = self.next_notification_id;
                                                    self.next_notification_id += 1;
                                                    let kind = if title == "ENTERED TOP 10!" {
                                                        ToastKind::EnteredTop10
                                                    } else {
                                                        ToastKind::Achievement
                                                    };
                                                    self.active_notifications.push(
                                                        StatsNotification {
                                                            id: nid,
                                                            title,
                                                            message: msg,
                                                            created_at: std::time::Instant::now(),
                                                            kind,
                                                            artist_name,
                                                            positions_climbed: 0,
                                                            overtaken_artists: Vec::new(),
                                                        },
                                                    );
                                                }
                                            }
                                        }

                                        if let Some(t) = Arc::make_mut(&mut self.all_tracks)
                                            .iter_mut()
                                            .find(|t| t.path == track.path)
                                        {
                                            t.play_count = count;
                                        }
                                        if let Some(t) = Arc::make_mut(&mut self.tracks)
                                            .iter_mut()
                                            .find(|t| t.path == track.path)
                                        {
                                            t.play_count = count;
                                        }
                                    }
                                    self.current_track_play_counted = true;
                                }
                            }
                        }

                        AudioEvent::Paused => {
                            self.playback_state = PlaybackState::Paused;
                        }
                        AudioEvent::Stopped => {
                            self.playback_state = PlaybackState::Stopped;
                            self.position = Duration::ZERO;
                            self.last_accumulated_position = Duration::ZERO;
                            self.send_mpris(MprisUpdate::Status(PlaybackStatus::Stopped));
                        }
                        AudioEvent::TrackEnded => {
                            // Flush pending liked tag for the track that just ended (fd already closed before event)
                            if let Some(ref ct) = self.current_track {
                                let p = ct.path.clone();
                                if crate::library::pending::flush_one(&p) {
                                    eprintln!("Flushed pending liked for {}", p.display());
                                }
                            }
                            if self.repeat == RepeatMode::One {
                                // Replay the same track: restart it in place.
                                if let Some(track) = self.current_track.clone() {
                                    tasks.push(self.play_track_internal(track));
                                }
                            } else if self.repeat == RepeatMode::All {
                                tasks.push(self.advance_track(1));
                            } else {
                                let current_idx = self
                                    .current_track
                                    .as_ref()
                                    .and_then(|ct| self.queue.iter().position(|t| t.id == ct.id));
                                let is_last = match current_idx {
                                    Some(idx) => idx + 1 >= self.queue.len(),
                                    None => true,
                                };
                                if is_last && !self.shuffle {
                                    self.audio.send(AudioCommand::Stop);
                                    self.playback_state = PlaybackState::Stopped;
                                    self.position = Duration::ZERO;
                                    self.send_mpris(MprisUpdate::Status(PlaybackStatus::Stopped));
                                } else {
                                    tasks.push(self.advance_track(1));
                                }
                            }
                        }
                        AudioEvent::Error(e) => eprintln!("Audio error: {e}"),
                        AudioEvent::Spliced { path } => {
                            tasks.push(self.on_spliced(path));
                        }
                        AudioEvent::Playing { .. } => {
                            self.playback_state = PlaybackState::Playing;
                        }
                    }
                }

                while let Ok(cmd) = self.mpris_cmd_rx.try_recv() {
                    match cmd {
                        MprisCommand::Play => {
                            if !matches!(self.playback_state, PlaybackState::Playing) {
                                self.audio.send(AudioCommand::Resume);
                                self.playback_state = PlaybackState::Playing;
                                self.send_mpris(MprisUpdate::Status(PlaybackStatus::Playing));
                            }
                        }
                        MprisCommand::Pause => {
                            if matches!(self.playback_state, PlaybackState::Playing) {
                                self.audio.send(AudioCommand::Pause);
                                self.playback_state = PlaybackState::Paused;
                                self.send_mpris(MprisUpdate::Status(PlaybackStatus::Paused));
                            }
                        }
                        MprisCommand::PlayPause => match self.playback_state {
                            PlaybackState::Playing => {
                                self.audio.send(AudioCommand::Pause);
                                self.playback_state = PlaybackState::Paused;
                                self.send_mpris(MprisUpdate::Status(PlaybackStatus::Paused));
                            }
                            _ => {
                                self.audio.send(AudioCommand::Resume);
                                self.playback_state = PlaybackState::Playing;
                                self.send_mpris(MprisUpdate::Status(PlaybackStatus::Playing));
                            }
                        },
                        MprisCommand::Next => {
                            tasks.push(self.advance_track(1));
                        }
                        MprisCommand::Previous => {
                            tasks.push(self.advance_track(-1));
                        }
                        MprisCommand::Stop => {
                            if let Some(ref ct) = self.current_track {
                                let p = ct.path.clone();
                                crate::library::pending::flush_one(&p);
                            }
                            self.audio.send(AudioCommand::Stop);
                            self.playback_state = PlaybackState::Stopped;
                            self.position = Duration::ZERO;
                            self.send_mpris(MprisUpdate::Status(PlaybackStatus::Stopped));
                        }
                        MprisCommand::SetVolume(v) => {
                            let clamped = v.clamp(0.0, 1.0) as f32;
                            self.volume = clamped;
                            self.audio.send(AudioCommand::SetVolume(clamped));
                            self.send_mpris(MprisUpdate::Volume(v));
                        }
                        MprisCommand::SeekTo(dur) => {
                            if let Some(ref ct) = self.current_track {
                                let p = ct.path.clone();
                                crate::library::pending::flush_one(&p);
                            }
                            self.audio.send(AudioCommand::Seek(dur));
                            self.position = dur;
                            self.last_accumulated_position = dur;
                            self.send_mpris(MprisUpdate::Seeked(dur));
                        }
                        MprisCommand::SeekRelative(offset_micros) => {
                            let new_pos = if offset_micros >= 0 {
                                self.position
                                    .saturating_add(Duration::from_micros(offset_micros as u64))
                                    .min(self.duration)
                            } else {
                                self.position
                                    .saturating_sub(Duration::from_micros((-offset_micros) as u64))
                            };
                            if let Some(ref ct) = self.current_track {
                                let p = ct.path.clone();
                                crate::library::pending::flush_one(&p);
                            }
                            self.audio.send(AudioCommand::Seek(new_pos));
                            self.position = new_pos;
                            self.last_accumulated_position = new_pos;
                            self.send_mpris(MprisUpdate::Seeked(new_pos));
                        }
                    }
                }

                // Auto-scroll lyrics if the active lyric line has changed
                if self.right_panel_tab == Some(RightPanelTab::Lyrics) {
                    if let Some(track) = self.current_track.as_ref() {
                        if !track.lyrics.trim().is_empty() {
                            let lrc_lines = crate::ui::views::player::parse_lrc(&track.lyrics);
                            if !lrc_lines.is_empty() {
                                let adjusted_pos = self
                                    .position
                                    .saturating_sub(crate::ui::views::player::LYRICS_OFFSET);
                                let active_idx = lrc_lines
                                    .iter()
                                    .position(|l| l.time > adjusted_pos)
                                    .map(|idx| if idx > 0 { idx - 1 } else { 0 })
                                    .unwrap_or_else(|| lrc_lines.len() - 1);

                                if self.last_active_lyric_idx != Some(active_idx) {
                                    let previous = self.last_active_lyric_idx;
                                    self.last_active_lyric_idx = Some(active_idx);

                                    let total = lrc_lines.len();
                                    let target_fraction = if total <= 1 {
                                        0.0
                                    } else {
                                        (active_idx as f32 + 0.5) / total as f32
                                    };

                                    if let Some(from) = previous {
                                        self.lyric_transition_from = Some(from);
                                        self.lyric_transition_track = Some(track.path.clone());
                                        self.lyric_transition_t = 0.0;
                                        self.lyric_transition_started =
                                            Some(std::time::Instant::now());
                                        self.lyrics_scroll_from = self.lyrics_scroll_fraction;
                                        self.lyrics_scroll_target = target_fraction;
                                        self.lyrics_scroll_started =
                                            Some(std::time::Instant::now());
                                    } else {
                                        self.lyrics_scroll_fraction = target_fraction;
                                        tasks.push(scrollable::snap_to(
                                            self.lyrics_scroll_id.clone(),
                                            scrollable::RelativeOffset {
                                                x: 0.0,
                                                y: target_fraction,
                                            },
                                        ));
                                        if self.lyrics_expanded {
                                            tasks.push(scrollable::snap_to(
                                                self.lyrics_expanded_scroll_id.clone(),
                                                scrollable::RelativeOffset {
                                                    x: 0.0,
                                                    y: target_fraction,
                                                },
                                            ));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Update spectrum when visualizer panel is open and playing
                if self.right_panel_tab == Some(RightPanelTab::Visualizer)
                    && matches!(self.playback_state, PlaybackState::Playing)
                {
                    self.spectrum_bands = self.spectrum_analyzer.compute();
                    self.spectrum_history.push_back(self.spectrum_bands);
                    let max_len = self.ghost_trail_length.clamp(2, 16);
                    while self.spectrum_history.len() > max_len {
                        self.spectrum_history.pop_front();
                    }
                }

                if tasks.is_empty() {
                    Task::none()
                } else {
                    Task::batch(tasks)
                }
            }

            Message::AnimateLyrics => {
                let now = std::time::Instant::now();
                let mut tasks = Vec::new();

                if let Some(started) = self.lyric_transition_started {
                    let raw = now.duration_since(started).as_secs_f32()
                        / crate::ui::views::player::LYRIC_HANDOFF_SECS;
                    self.lyric_transition_t = 1.0 - (1.0 - raw.min(1.0)).powi(3);
                    if raw >= 1.0 {
                        self.lyric_transition_from = None;
                        self.lyric_transition_track = None;
                        self.lyric_transition_started = None;
                        self.lyric_transition_t = 1.0;
                    }
                }

                if let Some(started) = self.lyrics_scroll_started {
                    let raw = now.duration_since(started).as_secs_f32()
                        / crate::ui::views::player::LYRIC_HANDOFF_SECS;
                    let eased = 1.0 - (1.0 - raw.min(1.0)).powi(3);
                    self.lyrics_scroll_fraction = self.lyrics_scroll_from
                        + (self.lyrics_scroll_target - self.lyrics_scroll_from) * eased;
                    let offset = scrollable::RelativeOffset {
                        x: 0.0,
                        y: self.lyrics_scroll_fraction,
                    };
                    tasks.push(scrollable::snap_to(self.lyrics_scroll_id.clone(), offset));
                    if self.lyrics_expanded {
                        tasks.push(scrollable::snap_to(
                            self.lyrics_expanded_scroll_id.clone(),
                            offset,
                        ));
                    }
                    if raw >= 1.0 {
                        self.lyrics_scroll_started = None;
                    }
                }

                if tasks.is_empty() {
                    Task::none()
                } else {
                    Task::batch(tasks)
                }
            }

            Message::PollSpectrum => {
                if matches!(self.playback_state, PlaybackState::Playing) {
                    self.animation_tick = self.animation_tick.wrapping_add(1);
                }
                if self.right_panel_tab == Some(RightPanelTab::Visualizer) {
                    if matches!(self.playback_state, PlaybackState::Playing) {
                        self.spectrum_bands = self.spectrum_analyzer.compute();
                        self.spectrum_history.push_back(self.spectrum_bands);
                        let max_len = self.ghost_trail_length.clamp(2, 16);
                        while self.spectrum_history.len() > max_len {
                            self.spectrum_history.pop_front();
                        }
                    } else {
                        self.spectrum_bands = [0.0; crate::audio::spectrum::NUM_BANDS];
                        self.spectrum_history.clear();
                    }
                }
                Task::none()
            }

            Message::CheckTheme => {
                if crate::config::get().theme_source == "System" {
                    let current = crate::ui::theme::read_current_theme_name();
                    let needs_reload = !current.is_empty() && current != self.loaded_theme_name;
                    if needs_reload {
                        crate::ui::theme::reload_system_theme();
                        self.iced_theme = build_iced_theme();
                        self.loaded_theme_name = current;
                    }
                    if crate::ui::theme::did_theme_load_fail() {
                        let already = self
                            .active_notifications
                            .iter()
                            .any(|n| n.kind == ToastKind::ThemeError);
                        if !already {
                            self.active_notifications.push(StatsNotification {
                                id: self.next_notification_id,
                                title: "System Theme Unavailable".to_string(),
                                message: "Could not load Omarchy theme from ~/.local/state/omarchy/current/theme/colors.toml — using lavender fallback. Check theme file and permissions.".to_string(),
                                created_at: std::time::Instant::now(),
                                kind: ToastKind::ThemeError,
                                artist_name: None,
                                positions_climbed: 0,
                                overtaken_artists: Vec::new(),
                            });
                            self.next_notification_id += 1;
                        }
                    }
                }
                Task::none()
            }

            Message::FlushBuffers => {
                crate::db::flush();
                crate::stats::flush();
                Task::none()
            }

            Message::SearchChanged(val) => {
                self.search_query = val;
                self.active_focus = Some(ActiveFocus::SongSearch);
                self.update_filtered_tracks();
                Task::none()
            }

            Message::ToggleFilterTitle => {
                self.filter_title = !self.filter_title;
                self.update_filtered_tracks();
                Task::none()
            }

            Message::ToggleFilterArtist => {
                self.filter_artist = !self.filter_artist;
                self.update_filtered_tracks();
                Task::none()
            }

            Message::ToggleFilterAlbum => {
                self.filter_album = !self.filter_album;
                self.update_filtered_tracks();
                Task::none()
            }

            Message::ToggleFilterGenre => {
                self.filter_genre = !self.filter_genre;
                self.update_filtered_tracks();
                Task::none()
            }

            Message::ToggleLikeCurrent => {
                if let Some(track) = self.current_track.clone() {
                    return Task::done(Message::ToggleLikeTrack(track));
                }
                Task::none()
            }

            Message::ToggleLikeTrack(track) => {
                self.show_context_menu = None;
                let liked = !track.liked;
                // In-memory + db.json immediate (zero file I/O on audio file, jump-free)
                if let Some(t) = Arc::make_mut(&mut self.all_tracks)
                    .iter_mut()
                    .find(|t| t.path == track.path)
                {
                    t.liked = liked;
                }
                if let Some(t) = Arc::make_mut(&mut self.tracks)
                    .iter_mut()
                    .find(|t| t.path == track.path)
                {
                    t.liked = liked;
                }
                for t in self.queue.iter_mut() {
                    if t.path == track.path {
                        t.liked = liked;
                    }
                }
                if let Some(ref mut ct) = self.current_track {
                    if ct.path == track.path {
                        ct.liked = liked;
                    }
                }
                crate::db::write(|db| {
                    db.liked.insert(track.path.clone(), liked);
                });
                crate::db::flush();
                self.update_filtered_tracks();
                self.write_current_liked_status();
                // Queue vs immediate atomic write
                let is_playing = self
                    .current_track
                    .as_ref()
                    .map(|t| t.path == track.path)
                    .unwrap_or(false)
                    && !matches!(self.playback_state, crate::audio::PlaybackState::Stopped);
                if online::is_cache_path(&track.path) {
                    // Streaming cache is temporary; db.json is the only store.
                } else if is_playing {
                    // Defer until safe: TrackEnded/advance/Stop/Seek/exit
                    crate::library::pending::queue(track.path.clone(), liked);
                } else {
                    crate::library::watcher::suppress_for(10);
                    if let Err(e) =
                        crate::library::scanner::write_like_status_atomic(&track.path, liked)
                    {
                        eprintln!("Failed to write like status to file: {e}");
                        crate::library::pending::queue(track.path.clone(), liked);
                    }
                }
                Task::none()
            }

            Message::AddToPlaylist(playlist_name, track) => {
                crate::db::add_to_playlist(playlist_name, track.path);
                self.update_filtered_tracks();
                Task::none()
            }

            Message::CreatePlaylist(name) => {
                crate::db::create_playlist(name);
                Task::none()
            }

            Message::SelectPlaylistTab(tab) => {
                self.playlist_tab = tab;
                self.selected_artist = None;
                self.selected_album = None;
                self.selected_genre = None;
                self.selected_folder = None;
                self.active_focus = Some(ActiveFocus::SidebarList);
                self.search_query.clear();
                match tab {
                    PlaylistTab::Playlists => {
                        let custom_playlists = crate::db::get(|db| {
                            db.playlists.keys().cloned().collect::<Vec<String>>()
                        });
                        if let Some(first) = custom_playlists.first() {
                            self.selected_playlist = Some(first.clone());
                        } else {
                            self.selected_playlist = None;
                        }
                    }
                    PlaylistTab::Autoplaylists => {
                        self.selected_playlist = Some("Liked Songs".to_string());
                    }
                    PlaylistTab::Smart => {
                        self.selected_playlist = None;
                    }
                }
                self.update_filtered_tracks();
                self.persist_browse_state();
                blur_focus()
            }

            Message::SelectPlaylist(name) => {
                if name == "Liked Songs"
                    || name == "Recently Played"
                    || name == "Most Played"
                    || name == "New Music"
                    || name == "Duplicates"
                {
                    self.playlist_tab = PlaylistTab::Autoplaylists;
                } else if crate::db::get(|db| db.smart_playlists.contains_key(&name)) {
                    self.playlist_tab = PlaylistTab::Smart;
                } else {
                    self.playlist_tab = PlaylistTab::Playlists;
                }
                let now = std::time::Instant::now();
                if let Some((ref prev_name, last_time)) = self.last_click_playlist {
                    if prev_name == &name
                        && now.duration_since(last_time) < std::time::Duration::from_millis(350)
                    {
                        self.last_click_playlist = None;
                        return Task::done(Message::DoubleClickPlaylist(name));
                    }
                }
                self.last_click_playlist = Some((name.clone(), now));
                self.selected_playlist = Some(name);
                self.selected_folder = None;
                self.active_focus = Some(ActiveFocus::SidebarList);
                self.search_query.clear();
                self.update_filtered_tracks();
                self.persist_browse_state();
                blur_focus()
            }

            Message::OpenTagEditor(tracks) => {
                self.show_context_menu = None;
                if tracks.is_empty() {
                    return Task::none();
                }

                let first = &tracks[0];
                let all_same_title = tracks.iter().all(|t| t.title == first.title);
                let all_same_artist = tracks.iter().all(|t| t.artist == first.artist);
                let all_same_album = tracks.iter().all(|t| t.album == first.album);
                let _all_same_genre = tracks.iter().all(|t| t.genre == first.genre);
                let all_same_track_num =
                    tracks.iter().all(|t| t.track_number == first.track_number);
                let all_same_disc_num = tracks.iter().all(|t| t.disc_number == first.disc_number);
                let all_same_year = tracks.iter().all(|t| t.year == first.year);
                let all_same_lyrics = tracks.iter().all(|t| t.lyrics == first.lyrics);

                let mut original_tracks = std::collections::HashMap::new();
                for t in &tracks {
                    original_tracks.insert(t.path.clone(), t.clone());
                }

                // Find genres that appear in EVERY selected track (value-based, not position-based)
                let all_genre_values: Vec<Vec<&str>> = tracks.iter().map(|t| t.genres()).collect();
                let mut unique_common: Vec<&str> = Vec::new();
                for val in all_genre_values.iter().flat_map(|v| v.iter()).copied() {
                    if !val.is_empty()
                        && !unique_common.contains(&val)
                        && all_genre_values
                            .iter()
                            .all(|track_vals| track_vals.contains(&val))
                    {
                        unique_common.push(val);
                    }
                }
                let mut genres: Vec<String> = unique_common.iter().map(|s| s.to_string()).collect();
                // Always show at least 2 genre boxes
                while genres.len() < 2 {
                    genres.push(String::new());
                }
                let genres_original: Vec<String> = genres.clone();
                let apply_genres: Vec<bool> = vec![false; genres.len()];

                self.show_tag_editor = Some(TagEditorState {
                    tracks: tracks.clone(),
                    original_tracks,
                    is_saved: false,
                    title: if all_same_title {
                        first.title.clone()
                    } else {
                        String::new()
                    },
                    artist: if all_same_artist {
                        first.artist.clone()
                    } else {
                        String::new()
                    },
                    album: if all_same_album {
                        first.album.clone()
                    } else {
                        String::new()
                    },
                    genres,
                    genres_original,
                    apply_genres,
                    track_number: if all_same_track_num {
                        first
                            .track_number
                            .map(|n| n.to_string())
                            .unwrap_or_default()
                    } else {
                        String::new()
                    },
                    disc_number: if all_same_disc_num {
                        first.disc_number.map(|n| n.to_string()).unwrap_or_default()
                    } else {
                        String::new()
                    },
                    cover_path: None,
                    apply_to_album: false,
                    year: if all_same_year {
                        first.year.map(|n| n.to_string()).unwrap_or_default()
                    } else {
                        String::new()
                    },
                    apply_title: false,
                    apply_artist: false,
                    apply_album: false,
                    apply_year: false,
                    apply_track_num: false,
                    apply_disc_num: false,
                    apply_cover: false,
                    apply_lyrics: false,
                    lyrics: if all_same_lyrics {
                        first.lyrics.clone()
                    } else {
                        String::new()
                    },
                    lyrics_content: iced::widget::text_editor::Content::with_text(
                        if all_same_lyrics { &first.lyrics } else { "" },
                    ),
                    active_tab: TagEditorTab::Main,
                    focused_field: Some(0),
                    pending_offset: 0.0,
                    just_saved: HashSet::new(),
                    removed_genres: Vec::new(),
                });
                iced::widget::text_input::focus(iced::widget::text_input::Id::new("id3_title"))
            }

            Message::OpenLocalFolder(path) => {
                self.show_context_menu = None;
                if let Some(parent) = path.parent() {
                    let folder_to_open = parent
                        .canonicalize()
                        .unwrap_or_else(|_| parent.to_path_buf());
                    let mut opened = false;
                    for fm in &["nautilus", "thunar", "dolphin", "nemo", "pcmanfm"] {
                        if std::process::Command::new(fm)
                            .arg(&folder_to_open)
                            .spawn()
                            .is_ok()
                        {
                            opened = true;
                            break;
                        }
                    }
                    if !opened {
                        let _ = std::process::Command::new("xdg-open")
                            .arg(&folder_to_open)
                            .spawn();
                    }
                }
                Task::none()
            }

            Message::CloseTagEditor => {
                self.show_tag_editor = None;
                Task::none()
            }

            Message::CancelTagEditor => {
                if let Some(state) = self.show_tag_editor.take() {
                    crate::library::watcher::suppress_for(10);
                    for (_, original_track) in state.original_tracks {
                        let res = crate::library::write_tags(
                            &original_track.path,
                            &original_track.title,
                            &original_track.artist,
                            &original_track.album,
                            &original_track.genre,
                            original_track.track_number,
                            original_track.disc_number,
                            None,
                            original_track.year,
                            Some(&original_track.lyrics),
                        );
                        if let Err(e) = res {
                            eprintln!(
                                "Error restoring tags for {}: {e}",
                                original_track.path.display()
                            );
                        } else {
                            if let Some(t) = Arc::make_mut(&mut self.all_tracks)
                                .iter_mut()
                                .find(|t| t.path == original_track.path)
                            {
                                *t = original_track.clone();
                            }
                            if let Some(t) = Arc::make_mut(&mut self.tracks)
                                .iter_mut()
                                .find(|t| t.path == original_track.path)
                            {
                                *t = original_track.clone();
                            }
                            if let Some(ref mut ct) = self.current_track {
                                if ct.path == original_track.path {
                                    *ct = original_track.clone();
                                }
                            }
                            if let Some(ref mut st) = self.selected_track {
                                if st.path == original_track.path {
                                    *st = original_track.clone();
                                }
                            }
                            if let Some(t) = Arc::make_mut(&mut self.selected_tracks)
                                .iter_mut()
                                .find(|t| t.path == original_track.path)
                            {
                                *t = original_track.clone();
                            }
                        }
                    }
                }
                self.update_filtered_tracks();
                Task::none()
            }

            Message::SearchCoverOnline => {
                if let Some(ref state) = self.show_tag_editor {
                    let artist = state.artist.trim();
                    let album = state.album.trim();
                    let query_raw = if !artist.is_empty() && !album.is_empty() {
                        format!("{} {}", artist, album)
                    } else if !album.is_empty() {
                        album.to_string()
                    } else if !artist.is_empty() {
                        artist.to_string()
                    } else {
                        state.title.trim().to_string()
                    };
                    let encoded: String = query_raw
                        .chars()
                        .map(|c| {
                            if c.is_alphanumeric() {
                                c.to_string()
                            } else if c == ' ' {
                                "+".to_string()
                            } else {
                                format!("%{:02X}", c as u32)
                            }
                        })
                        .collect();
                    // Bendodson Apple Music Artwork Finder: query + storefront
                    let url = format!(
                        "https://bendodson.com/projects/apple-music-artwork-finder/?query={}&storefront=us",
                        encoded
                    );
                    open_url(&url);
                }
                Task::none()
            }

            Message::UpdateTagFieldTitle(val) => {
                if let Some(ref mut state) = self.show_tag_editor {
                    state.title = val;
                    state.apply_title = true;
                    state.is_saved = false;
                    state.just_saved.remove("title");
                }
                Task::none()
            }

            Message::UpdateTagFieldArtist(val) => {
                if let Some(ref mut state) = self.show_tag_editor {
                    state.artist = val;
                    state.apply_artist = true;
                    state.is_saved = false;
                    state.just_saved.remove("artist");
                }
                Task::none()
            }

            Message::UpdateTagFieldAlbum(val) => {
                if let Some(ref mut state) = self.show_tag_editor {
                    state.album = val;
                    state.apply_album = true;
                    state.is_saved = false;
                    state.just_saved.remove("album");
                }
                Task::none()
            }

            Message::UpdateTagFieldGenre(slot, val) => {
                if let Some(ref mut state) = self.show_tag_editor {
                    if slot < state.genres.len() {
                        state.genres[slot] = val;
                        state.apply_genres[slot] = true;
                        state.is_saved = false;
                        state.just_saved.remove(&format!("genre{}", slot));
                    }
                }
                Task::none()
            }

            Message::UpdateTagFieldTrackNumber(val) => {
                if let Some(ref mut state) = self.show_tag_editor {
                    state.track_number = val;
                    state.apply_track_num = true;
                    state.is_saved = false;
                    state.just_saved.remove("track");
                }
                Task::none()
            }

            Message::UpdateTagFieldDiscNumber(val) => {
                if let Some(ref mut state) = self.show_tag_editor {
                    state.disc_number = val;
                    state.apply_disc_num = true;
                    state.is_saved = false;
                    state.just_saved.remove("disc");
                }
                Task::none()
            }

            Message::UpdateTagFieldCoverPath(val) => {
                if let Some(ref mut state) = self.show_tag_editor {
                    state.cover_path = Some(val);
                    state.apply_cover = true;
                    state.is_saved = false;
                    state.just_saved.remove("cover");
                }
                Task::none()
            }

            Message::UpdateTagFieldApplyToAlbum(val) => {
                if let Some(ref mut state) = self.show_tag_editor {
                    state.apply_to_album = val;
                    state.is_saved = false;
                }
                Task::none()
            }

            Message::UpdateTagFieldYear(val) => {
                if let Some(ref mut state) = self.show_tag_editor {
                    state.year = val;
                    state.apply_year = true;
                    state.is_saved = false;
                    state.just_saved.remove("year");
                }
                Task::none()
            }

            Message::ToggleTagFieldApplyTitle(val) => {
                if let Some(ref mut state) = self.show_tag_editor {
                    state.apply_title = val;
                    state.is_saved = false;
                    if !val {
                        state.just_saved.remove("title");
                    }
                }
                Task::none()
            }

            Message::ToggleTagFieldApplyArtist(val) => {
                if let Some(ref mut state) = self.show_tag_editor {
                    state.apply_artist = val;
                    state.is_saved = false;
                    if !val {
                        state.just_saved.remove("artist");
                    }
                }
                Task::none()
            }

            Message::ToggleTagFieldApplyAlbum(val) => {
                if let Some(ref mut state) = self.show_tag_editor {
                    state.apply_album = val;
                    state.is_saved = false;
                    if !val {
                        state.just_saved.remove("album");
                    }
                }
                Task::none()
            }

            Message::ToggleTagFieldApplyYear(val) => {
                if let Some(ref mut state) = self.show_tag_editor {
                    state.apply_year = val;
                    state.is_saved = false;
                    if !val {
                        state.just_saved.remove("year");
                    }
                }
                Task::none()
            }

            Message::ToggleTagFieldApplyGenre(slot, val) => {
                if let Some(ref mut state) = self.show_tag_editor {
                    if slot < state.apply_genres.len() {
                        state.apply_genres[slot] = val;
                        state.is_saved = false;
                        if !val {
                            state.just_saved.remove(&format!("genre{}", slot));
                        }
                    }
                }
                Task::none()
            }

            Message::ToggleTagFieldApplyTrackNum(val) => {
                if let Some(ref mut state) = self.show_tag_editor {
                    state.apply_track_num = val;
                    state.is_saved = false;
                    if !val {
                        state.just_saved.remove("track");
                    }
                }
                Task::none()
            }

            Message::ToggleTagFieldApplyDiscNum(val) => {
                if let Some(ref mut state) = self.show_tag_editor {
                    state.apply_disc_num = val;
                    state.is_saved = false;
                    if !val {
                        state.just_saved.remove("disc");
                    }
                }
                Task::none()
            }

            Message::ToggleTagFieldApplyCover(val) => {
                if let Some(ref mut state) = self.show_tag_editor {
                    state.apply_cover = val;
                    state.is_saved = false;
                    if !val {
                        state.just_saved.remove("cover");
                    }
                }
                Task::none()
            }

            Message::ExtractCover(path) => {
                crate::library::watcher::suppress_for(10);
                match crate::library::scanner::extract_cover_to_folder(&path) {
                    Ok(Some(dest)) => self.push_toast(
                        "Cover saved",
                        &dest.to_string_lossy().to_string(),
                        ToastKind::Info,
                    ),
                    Ok(None) => self.push_toast(
                        "No artwork",
                        "That file has no embedded cover.",
                        ToastKind::Info,
                    ),
                    Err(err) => self.push_toast(
                        "Could not save cover",
                        &format!("{err}"),
                        ToastKind::ThemeError,
                    ),
                }
                Task::none()
            }

            Message::EmbedFolderCover(track) => {
                let Some(cover) = crate::library::folder_cover(&track.path) else {
                    self.push_toast(
                        "No folder artwork",
                        "Drop a cover.jpg next to the track or search online.",
                        ToastKind::Info,
                    );
                    return Task::none();
                };
                let cover_str = cover.to_string_lossy().to_string();
                let was_playing = self
                    .current_track
                    .as_ref()
                    .map(|t| t.path == track.path)
                    .unwrap_or(false)
                    && matches!(self.playback_state, PlaybackState::Playing);
                let saved_pos = self.position;
                if was_playing {
                    // Do not let the decoder hold an open handle while the file
                    // is rewritten.
                    self.audio.send(AudioCommand::Pause);
                }
                let result = crate::library::write_tags(
                    &track.path,
                    &track.title,
                    &track.artist,
                    &track.album,
                    &track.genre,
                    track.track_number,
                    track.disc_number,
                    Some(&cover_str),
                    track.year,
                    None,
                );
                if was_playing {
                    self.audio.send(AudioCommand::Seek(saved_pos));
                }
                match result {
                    Ok(()) => {
                        self.refresh_track_cover(&track.path);
                        self.cover_cache_version = self.cover_cache_version.wrapping_add(1);
                        self.update_filtered_tracks();
                        self.push_toast("Artwork embedded", &cover_str, ToastKind::Info);
                    }
                    Err(err) => self.push_toast(
                        "Could not embed artwork",
                        &format!("{err}"),
                        ToastKind::ThemeError,
                    ),
                }
                Task::none()
            }

            Message::LoadFolderCover => {
                let folder_cover = self
                    .show_tag_editor
                    .as_ref()
                    .and_then(|state| state.tracks.first())
                    .and_then(|track| crate::library::folder_cover(&track.path));
                match folder_cover {
                    Some(path) => {
                        if let Some(state) = self.show_tag_editor.as_mut() {
                            state.cover_path = Some(path.to_string_lossy().to_string());
                            state.apply_cover = true;
                            state.is_saved = false;
                            state.just_saved.remove("cover");
                        }
                    }
                    None => self.push_toast(
                        "No folder artwork",
                        "There is no cover.jpg or cover.png beside this track.",
                        ToastKind::Info,
                    ),
                }
                Task::none()
            }

            Message::SaveTags => {
                // Files actually rewritten, and files whose tags already matched.
                let mut written = 0usize;
                let mut skipped = 0usize;
                if let Some(ref state) = self.show_tag_editor {
                    let track_num = state.track_number.trim().parse::<u32>().ok();
                    let disc_num = state.disc_number.trim().parse::<u32>().ok();
                    let year_num = state.year.trim().parse::<u32>().ok();
                    let lyrics_text = state.lyrics_content.text();

                    let mut tracks_to_update = Vec::new();
                    if state.apply_to_album {
                        let albums: Vec<String> =
                            state.tracks.iter().map(|t| t.album.clone()).collect();
                        for t in self.all_tracks.iter() {
                            if albums.contains(&t.album) {
                                tracks_to_update.push(t.clone());
                            }
                        }
                    } else {
                        tracks_to_update = state.tracks.clone();
                    }

                    println!(
                        "SaveTags: apply_to_album={}, updating {} tracks.",
                        state.apply_to_album,
                        tracks_to_update.len()
                    );

                    let is_playing_in_update =
                        tracks_to_update.iter().any(|t| {
                            self.current_track
                                .as_ref()
                                .map(|ct| ct.path == t.path)
                                .unwrap_or(false)
                        }) && matches!(self.playback_state, PlaybackState::Playing);
                    let saved_pos = self.position;
                    if is_playing_in_update {
                        // Pause decoder before touching the file to avoid concurrent truncate
                        self.audio.send(AudioCommand::Pause);
                    }

                    for track in tracks_to_update {
                        let title = if state.apply_title {
                            &state.title
                        } else {
                            &track.title
                        };
                        let artist = if state.apply_artist {
                            &state.artist
                        } else {
                            &track.artist
                        };
                        let album = if state.apply_album {
                            &state.album
                        } else {
                            &track.album
                        };
                        let genre: String = if state.apply_genres.iter().any(|a| *a) {
                            let mut original_parts: Vec<String> =
                                track.genres().into_iter().map(|s| s.to_string()).collect();
                            for i in 0..state.genres.len() {
                                if i < state.apply_genres.len() && state.apply_genres[i] {
                                    if i < state.genres_original.len()
                                        && !state.genres_original[i].is_empty()
                                    {
                                        // Replace first occurrence of original value
                                        if let Some(pos) = original_parts
                                            .iter()
                                            .position(|p| *p == state.genres_original[i])
                                        {
                                            if state.genres[i].is_empty() {
                                                original_parts.remove(pos);
                                            } else {
                                                original_parts[pos] = state.genres[i].clone();
                                            }
                                        }
                                    } else if !state.genres[i].is_empty() {
                                        // New genre: append
                                        original_parts.push(state.genres[i].clone());
                                    }
                                }
                            }
                            for removed in &state.removed_genres {
                                if let Some(pos) = original_parts.iter().position(|p| p == removed)
                                {
                                    original_parts.remove(pos);
                                }
                            }
                            original_parts.retain(|p| !p.is_empty());
                            original_parts.join("; ")
                        } else {
                            track.genre.clone()
                        };
                        let track_number = if state.apply_track_num {
                            track_num
                        } else {
                            track.track_number
                        };
                        let disc_number = if state.apply_disc_num {
                            disc_num
                        } else {
                            track.disc_number
                        };
                        let year = if state.apply_year {
                            year_num
                        } else {
                            track.year
                        };
                        let cover_path = if state.apply_cover {
                            state.cover_path.as_deref()
                        } else {
                            None
                        };
                        let lyrics_val = if state.apply_lyrics {
                            Some(lyrics_text.as_str())
                        } else {
                            None
                        };

                        // Diff against what is already on disk: rewriting
                        // unchanged tags would bump mtime, and the watcher would
                        // then rescan the whole library for nothing.
                        let cover_changed = state.apply_cover && cover_path.is_some();
                        let lyrics_changed = state.apply_lyrics && lyrics_text != track.lyrics;
                        let unchanged = title == &track.title
                            && artist == &track.artist
                            && album == &track.album
                            && genre == track.genre
                            && track_number == track.track_number
                            && disc_number == track.disc_number
                            && year == track.year
                            && !cover_changed
                            && !lyrics_changed;
                        if unchanged {
                            skipped += 1;
                            continue;
                        }
                        written += 1;

                        crate::library::watcher::suppress_for(10);
                        let res = crate::library::write_tags(
                            &track.path,
                            title,
                            artist,
                            album,
                            &genre,
                            track_number,
                            disc_number,
                            cover_path,
                            year,
                            lyrics_val,
                        );
                        if let Err(e) = res {
                            eprintln!("Error saving tags for {}: {e}", track.path.display());
                        } else {
                            if let Some(t) = Arc::make_mut(&mut self.all_tracks)
                                .iter_mut()
                                .find(|t| t.path == track.path)
                            {
                                t.title = title.clone();
                                t.artist = artist.clone();
                                t.album = album.clone();
                                t.genre = genre.clone();
                                t.track_number = track_number;
                                t.disc_number = disc_number;
                                t.year = year;
                                if state.apply_lyrics {
                                    t.lyrics = lyrics_text.clone();
                                }
                                if cover_path.is_some() {
                                    t.cover_data = load_cover(&t.path);
                                }
                            }
                            if let Some(t) = Arc::make_mut(&mut self.tracks)
                                .iter_mut()
                                .find(|t| t.path == track.path)
                            {
                                t.title = title.clone();
                                t.artist = artist.clone();
                                t.album = album.clone();
                                t.genre = genre.clone();
                                t.track_number = track_number;
                                t.disc_number = disc_number;
                                t.year = year;
                                if state.apply_lyrics {
                                    t.lyrics = lyrics_text.clone();
                                }
                                if cover_path.is_some() {
                                    t.cover_data = load_cover(&t.path);
                                }
                            }
                            if let Some(ref mut ct) = self.current_track {
                                if ct.path == track.path {
                                    ct.title = title.clone();
                                    ct.artist = artist.clone();
                                    ct.album = album.clone();
                                    ct.genre = genre.clone();
                                    ct.track_number = track_number;
                                    ct.disc_number = disc_number;
                                    ct.year = year;
                                    if state.apply_lyrics {
                                        ct.lyrics = lyrics_text.clone();
                                    }
                                    if cover_path.is_some() {
                                        ct.cover_data = load_cover(&ct.path);
                                    }
                                }
                            }
                            if let Some(ref mut st) = self.selected_track {
                                if st.path == track.path {
                                    st.title = title.clone();
                                    st.artist = artist.clone();
                                    st.album = album.clone();
                                    st.genre = genre.clone();
                                    st.track_number = track_number;
                                    st.disc_number = disc_number;
                                    st.year = year;
                                    if state.apply_lyrics {
                                        st.lyrics = lyrics_text.clone();
                                    }
                                    if cover_path.is_some() {
                                        st.cover_data = load_cover(&st.path);
                                    }
                                }
                            }
                            if let Some(t) = Arc::make_mut(&mut self.selected_tracks)
                                .iter_mut()
                                .find(|t| t.path == track.path)
                            {
                                t.title = title.clone();
                                t.artist = artist.clone();
                                t.album = album.clone();
                                t.genre = genre.clone();
                                t.track_number = track_number;
                                t.disc_number = disc_number;
                                t.year = year;
                                if state.apply_lyrics {
                                    t.lyrics = lyrics_text.clone();
                                }
                                if cover_path.is_some() {
                                    t.cover_data = load_cover(&t.path);
                                }
                            }

                            // The queue is a snapshot of the track list taken
                            // when playback started. Without this, advancing to
                            // a track you just edited (lyrics especially) hands
                            // the player the version from before the edit.
                            if let Some(fresh) = self
                                .all_tracks
                                .iter()
                                .find(|t| t.path == track.path)
                                .cloned()
                            {
                                for queued in self.queue.iter_mut() {
                                    if queued.path == fresh.path {
                                        queued.refresh_tags_from(&fresh);
                                    }
                                }
                            }
                        }
                    }
                    if is_playing_in_update {
                        self.audio.send(AudioCommand::Seek(saved_pos));
                    }
                }
                if skipped > 0 {
                    let message = match written {
                        0 => format!("{skipped} file(s) already matched — nothing written."),
                        n => format!("{n} file(s) written, {skipped} already matched."),
                    };
                    self.push_toast("Tags saved", &message, ToastKind::Info);
                }
                if let Some(ref mut state) = self.show_tag_editor {
                    for track in &mut state.tracks {
                        if let Some(updated_track) =
                            self.all_tracks.iter().find(|t| t.path == track.path)
                        {
                            *track = updated_track.clone();
                        }
                    }
                    let mut saved = HashSet::new();
                    if state.apply_title {
                        saved.insert("title".to_string());
                    }
                    if state.apply_artist {
                        saved.insert("artist".to_string());
                    }
                    if state.apply_album {
                        saved.insert("album".to_string());
                    }
                    if state.apply_year {
                        saved.insert("year".to_string());
                    }
                    if state.apply_track_num {
                        saved.insert("track".to_string());
                    }
                    if state.apply_disc_num {
                        saved.insert("disc".to_string());
                    }
                    if state.apply_cover {
                        saved.insert("cover".to_string());
                    }
                    if state.apply_lyrics {
                        saved.insert("lyrics".to_string());
                    }
                    for (i, applied) in state.apply_genres.iter().enumerate() {
                        if *applied {
                            saved.insert(format!("genre{}", i));
                        }
                    }
                    if !state.removed_genres.is_empty() {
                        // Mark removal as saved for feedback even though field no longer exists
                        saved.insert("genre_removed".to_string());
                    }
                    state.just_saved = saved;
                    state.apply_title = false;
                    state.apply_artist = false;
                    state.apply_album = false;
                    state.apply_year = false;
                    for a in &mut state.apply_genres {
                        *a = false;
                    }
                    state.apply_track_num = false;
                    state.apply_disc_num = false;
                    state.apply_cover = false;
                    state.apply_lyrics = false;
                    state.removed_genres.clear();
                    state.is_saved = true;
                }
                self.cover_cache_version = self.cover_cache_version.wrapping_add(1);
                self.update_filtered_tracks();
                Task::none()
            }

            Message::AddGenreField => {
                if let Some(ref mut state) = self.show_tag_editor {
                    state.genres.push(String::new());
                    state.genres_original.push(String::new());
                    state.apply_genres.push(true);
                    state.is_saved = false;
                    state.just_saved.clear();
                }
                Task::none()
            }

            Message::RemoveGenreField(idx) => {
                if let Some(ref mut state) = self.show_tag_editor {
                    if state.genres.len() > 1 && idx < state.genres.len() {
                        let removed_original = if idx < state.genres_original.len() {
                            let orig = state.genres_original[idx].clone();
                            if !orig.is_empty() {
                                Some(orig)
                            } else {
                                None
                            }
                        } else {
                            None
                        };
                        if let Some(orig) = removed_original {
                            if !state.removed_genres.contains(&orig) {
                                state.removed_genres.push(orig);
                            }
                        }
                        state.genres.remove(idx);
                        if idx < state.genres_original.len() {
                            state.genres_original.remove(idx);
                        }
                        if idx < state.apply_genres.len() {
                            state.apply_genres.remove(idx);
                        }
                        state.just_saved.remove(&format!("genre{}", idx));
                        // Rebuild just_saved keys after removal to keep indices consistent
                        let old: HashSet<String> = std::mem::take(&mut state.just_saved);
                        let mut new_set = HashSet::new();
                        for key in old {
                            if let Some(num_str) = key.strip_prefix("genre") {
                                if let Ok(n) = num_str.parse::<usize>() {
                                    if n < idx {
                                        new_set.insert(key);
                                    } else if n > idx {
                                        new_set.insert(format!("genre{}", n - 1));
                                    }
                                } else {
                                    new_set.insert(key);
                                }
                            } else {
                                new_set.insert(key);
                            }
                        }
                        state.just_saved = new_set;
                        state.is_saved = false;
                    }
                }
                Task::none()
            }

            Message::NewSmartPlaylist => {
                let saved_view = SavedViewState {
                    view_mode: self.view_mode,
                    selected_playlist: self.selected_playlist.clone(),
                    selected_artist: self.selected_artist.clone(),
                    selected_album: self.selected_album.clone(),
                    selected_genre: self.selected_genre.clone(),
                    playlist_tab: self.playlist_tab,
                };
                self.previous_view_state = Some(saved_view);
                self.smart_playlist_builder = Some(
                    crate::ui::components::smart_playlist_builder::SmartPlaylistBuilderState {
                        name: String::new(),
                        rules: vec![
                            crate::ui::components::smart_playlist_builder::RuleRowState::new(
                                crate::library::smart_playlist::RuleField::Title,
                            ),
                        ],
                        limit_enabled: false,
                        limit_str: "25".to_string(),
                        order_by: crate::library::smart_playlist::SmartPlaylistOrder::Random,
                        live_updating: true,
                        editing_name: None,
                    },
                );
                self.selected_playlist = None;
                self.selected_artist = None;
                self.selected_album = None;
                self.selected_genre = None;
                self.active_focus = None;
                Task::none()
            }

            Message::EditSmartPlaylist(name) => {
                if let Some(sp) = crate::db::get(|db| db.smart_playlists.get(&name).cloned()) {
                    let saved_view = SavedViewState {
                        view_mode: self.view_mode,
                        selected_playlist: self.selected_playlist.clone(),
                        selected_artist: self.selected_artist.clone(),
                        selected_album: self.selected_album.clone(),
                        selected_genre: self.selected_genre.clone(),
                        playlist_tab: self.playlist_tab,
                    };
                    self.previous_view_state = Some(saved_view);

                    let rules = sp
                        .rules
                        .iter()
                        .map(|r| {
                            crate::ui::components::smart_playlist_builder::RuleRowState::from_rule(
                                r,
                            )
                        })
                        .collect();
                    self.smart_playlist_builder = Some(
                        crate::ui::components::smart_playlist_builder::SmartPlaylistBuilderState {
                            name: sp.name.clone(),
                            rules,
                            limit_enabled: sp.limit.is_some(),
                            limit_str: sp
                                .limit
                                .map(|l| l.to_string())
                                .unwrap_or_else(|| "25".to_string()),
                            order_by: sp.order_by,
                            live_updating: sp.live_updating,
                            editing_name: Some(sp.name.clone()),
                        },
                    );
                    self.selected_playlist = None;
                    self.selected_artist = None;
                    self.selected_album = None;
                    self.selected_genre = None;
                    self.active_focus = None;
                }
                Task::none()
            }

            Message::DeleteSmartPlaylist(name) => {
                crate::db::delete_smart_playlist(name.clone());
                if self.selected_playlist.as_ref() == Some(&name) {
                    self.selected_playlist = None;
                    self.update_filtered_tracks();
                }
                Task::none()
            }

            Message::SmartPlaylistBuilderMsg(event) => {
                if let Some(ref mut builder) = self.smart_playlist_builder {
                    match event {
                        SmartPlaylistBuilderEvent::NameChanged(s) => {
                            builder.name = s;
                        }
                        SmartPlaylistBuilderEvent::AddRule => {
                            builder.rules.push(
                                crate::ui::components::smart_playlist_builder::RuleRowState::new(
                                    crate::library::smart_playlist::RuleField::Title,
                                ),
                            );
                        }
                        SmartPlaylistBuilderEvent::RemoveRule(idx) => {
                            if idx < builder.rules.len() {
                                builder.rules.remove(idx);
                            }
                        }
                        SmartPlaylistBuilderEvent::UpdateRuleField(idx, f) => {
                            if idx < builder.rules.len() {
                                builder.rules[idx] = crate::ui::components::smart_playlist_builder::RuleRowState::new(f);
                            }
                        }
                        SmartPlaylistBuilderEvent::UpdateRuleOperator(idx, o) => {
                            if idx < builder.rules.len() {
                                builder.rules[idx].operator = o;
                            }
                        }
                        SmartPlaylistBuilderEvent::UpdateRuleValue(idx, v) => {
                            if idx < builder.rules.len() {
                                builder.rules[idx].value = v;
                            }
                        }
                        SmartPlaylistBuilderEvent::UpdateRuleValue2(idx, v) => {
                            if idx < builder.rules.len() {
                                builder.rules[idx].value2 = v;
                            }
                        }
                        SmartPlaylistBuilderEvent::UpdateRuleDateUnit(idx, u) => {
                            if idx < builder.rules.len() {
                                builder.rules[idx].date_unit = u;
                            }
                        }
                        SmartPlaylistBuilderEvent::UpdateRuleBoolean(idx, b) => {
                            if idx < builder.rules.len() {
                                builder.rules[idx].boolean_value = b;
                            }
                        }
                        SmartPlaylistBuilderEvent::ToggleLimit(b) => {
                            builder.limit_enabled = b;
                        }
                        SmartPlaylistBuilderEvent::LimitStrChanged(s) => {
                            builder.limit_str = s;
                        }
                        SmartPlaylistBuilderEvent::UpdateOrderBy(o) => {
                            builder.order_by = o;
                        }
                        SmartPlaylistBuilderEvent::ToggleLive(b) => {
                            builder.live_updating = b;
                        }
                        SmartPlaylistBuilderEvent::Cancel => {
                            self.smart_playlist_builder = None;
                            if let Some(prev) = self.previous_view_state.take() {
                                self.view_mode = prev.view_mode;
                                self.selected_playlist = prev.selected_playlist;
                                self.selected_artist = prev.selected_artist;
                                self.selected_album = prev.selected_album;
                                self.selected_genre = prev.selected_genre;
                                self.playlist_tab = prev.playlist_tab;
                                self.update_filtered_tracks();
                            }
                        }
                        SmartPlaylistBuilderEvent::Save => {
                            let name = builder.name.clone();
                            let rules: Vec<crate::library::smart_playlist::SmartPlaylistRule> =
                                builder.rules.iter().map(|r| r.to_rule()).collect();
                            let limit = if builder.limit_enabled {
                                builder.limit_str.trim().parse::<usize>().ok()
                            } else {
                                None
                            };
                            let order_by = builder.order_by;
                            let live_updating = builder.live_updating;
                            let editing_name = builder.editing_name.clone();

                            if !name.trim().is_empty() {
                                let mut sp = crate::library::smart_playlist::SmartPlaylist {
                                    name: name.clone(),
                                    rules,
                                    limit,
                                    order_by,
                                    live_updating,
                                    tracks: Vec::new(),
                                };

                                // Evaluate immediately
                                let evaluated_tracks = self.evaluate_smart_playlist(&sp);
                                sp.tracks =
                                    evaluated_tracks.iter().map(|t| t.path.clone()).collect();

                                // Delete old name if renamed
                                if let Some(ref old_name) = editing_name {
                                    if old_name != &sp.name {
                                        crate::db::delete_smart_playlist(old_name.clone());
                                    }
                                }

                                crate::db::save_smart_playlist(sp.name.clone(), sp);

                                self.smart_playlist_builder = None;
                                self.previous_view_state = None;

                                // Select it
                                self.selected_playlist = Some(name);
                                self.playlist_tab = PlaylistTab::Smart;
                                self.update_filtered_tracks();
                            }
                        }
                    }
                }
                Task::none()
            }

            Message::TagEditorPrevTrack => {
                if let Some(ref state) = self.show_tag_editor {
                    if let Some(first_track) = state.tracks.first() {
                        if let Some(pos) =
                            self.tracks.iter().position(|t| t.path == first_track.path)
                        {
                            let prev_idx = if pos == 0 {
                                self.tracks.len() - 1
                            } else {
                                pos - 1
                            };
                            if let Some(track) = self.tracks.get(prev_idx).cloned() {
                                self.load_track_in_tag_editor(track);
                                return iced::widget::text_input::focus(
                                    iced::widget::text_input::Id::new("id3_title"),
                                );
                            }
                        }
                    }
                }
                Task::none()
            }

            Message::TagEditorNextTrack => {
                if let Some(ref state) = self.show_tag_editor {
                    if let Some(first_track) = state.tracks.first() {
                        if let Some(pos) =
                            self.tracks.iter().position(|t| t.path == first_track.path)
                        {
                            let next_idx = (pos + 1) % self.tracks.len();
                            if let Some(track) = self.tracks.get(next_idx).cloned() {
                                self.load_track_in_tag_editor(track);
                                return iced::widget::text_input::focus(
                                    iced::widget::text_input::Id::new("id3_title"),
                                );
                            }
                        }
                    }
                }
                Task::none()
            }

            Message::LibraryScanned(tracks) => {
                self.is_scanning = false;
                self.show_scan_indicator = false;
                self.last_scan_finished = Some(std::time::Instant::now());
                // Drop watcher noise produced by our own reconciliation/tag writes.
                while self.watch_rx.try_recv().is_ok() {}
                crate::library::save_cache(&tracks);
                let had_existing_tracks = !self.all_tracks.is_empty();
                self.all_tracks = Arc::new(tracks);

                // Liked reconciliation: db.json is source of truth, file tag is eventual mirror (mandatory every scan)
                {
                    let current_path = self.current_track.as_ref().map(|t| t.path.clone());
                    let mut pending_updates: Vec<(PathBuf, bool, bool)> = Vec::new();
                    for track in self.all_tracks.iter() {
                        if let Some(db_liked) =
                            crate::db::get(|db| db.liked.get(&track.path).copied())
                        {
                            if db_liked != track.liked {
                                let is_playing = Some(&track.path) == current_path.as_ref();
                                pending_updates.push((track.path.clone(), db_liked, is_playing));
                            }
                        }
                    }
                    for (path, db_liked, is_playing) in pending_updates {
                        if let Some(t) = Arc::make_mut(&mut self.all_tracks)
                            .iter_mut()
                            .find(|t| t.path == path)
                        {
                            t.liked = db_liked;
                        }
                        if let Some(t) = Arc::make_mut(&mut self.tracks)
                            .iter_mut()
                            .find(|t| t.path == path)
                        {
                            t.liked = db_liked;
                        }
                        for t in self.queue.iter_mut() {
                            if t.path == path {
                                t.liked = db_liked;
                            }
                        }
                        if let Some(ref mut ct) = self.current_track {
                            if ct.path == path {
                                ct.liked = db_liked;
                            }
                        }
                        if let Some(ref mut st) = self.selected_track {
                            if st.path == path {
                                st.liked = db_liked;
                            }
                        }
                        if let Some(t) = Arc::make_mut(&mut self.selected_tracks)
                            .iter_mut()
                            .find(|t| t.path == path)
                        {
                            t.liked = db_liked;
                        }
                        // Defer the file-tag mirror. Writing here would touch real
                        // audio files and make the library watcher trigger another scan
                        // (the "updating library" loop). The pending queue is flushed on
                        // track changes and on exit.
                        crate::library::pending::queue(path, db_liked);
                    }
                    self.write_current_liked_status();
                }

                // The scan is the freshest view of every file on disk. Carry it
                // into the queue and the selection, not just the library list.
                self.sync_snapshots_with_library();

                crate::stats::backfill_album_data(&self.all_tracks);
                crate::stats::backfill_achievements(&self.all_tracks);
                self.update_live_smart_playlists();
                let mut cache: HashMap<PathBuf, Vec<Track>> = HashMap::new();
                for track in self.all_tracks.iter() {
                    if let Some(parent) = track.path.parent() {
                        cache
                            .entry(parent.to_path_buf())
                            .or_default()
                            .push(track.clone());
                    }
                }
                self.folder_cache = cache;
                let mut keys: Vec<PathBuf> = self.folder_cache.keys().cloned().collect();
                keys.sort();
                self.folders = keys;

                self.update_filtered_tracks();

                if !had_existing_tracks {
                    let saved = crate::db::get(|db| {
                        (
                            db.last_view_mode,
                            db.last_selected_playlist.clone(),
                            db.last_selected_folder.clone(),
                            db.last_selected_artist.clone(),
                            db.last_selected_album.clone(),
                            db.last_selected_genre.clone(),
                            db.last_playlist_tab,
                            db.last_track_path.clone(),
                            db.last_queue_paths.clone(),
                            db.last_position_secs,
                        )
                    });

                    if let (
                        Some(vm),
                        sel_playlist,
                        sel_folder,
                        sel_artist,
                        sel_album,
                        sel_genre,
                        sel_tab,
                        last_track,
                        last_queue,
                        last_pos,
                    ) = saved
                    {
                        let restore_vm = if vm == ViewMode::NowPlaying {
                            ViewMode::Artists
                        } else {
                            vm
                        };
                        self.view_mode = restore_vm;
                        self.last_browsing_view = restore_vm;
                        self.selected_playlist = sel_playlist;
                        self.selected_folder = sel_folder;
                        self.selected_artist = sel_artist;
                        self.selected_album = sel_album;
                        self.selected_genre = sel_genre;
                        self.playlist_tab = sel_tab.unwrap_or(PlaylistTab::Playlists);

                        // See `AppState::new`: never invent a browsing selection.
                        self.sanitize_browse_selection();

                        self.update_filtered_tracks();

                        let mut restored_queue = Vec::new();
                        for path in last_queue {
                            let restored = self
                                .all_tracks
                                .iter()
                                .find(|track| track.path == path)
                                .cloned()
                                .or_else(|| {
                                    self.online_tracks
                                        .iter()
                                        .find(|track| track.path == path)
                                        .cloned()
                                });
                            if let Some(track) =
                                restored.filter(|t| online::audio_file_ready(&t.path))
                            {
                                restored_queue.push(track);
                            }
                        }
                        if !restored_queue.is_empty() {
                            self.queue = restored_queue;
                        } else {
                            self.queue = (*self.tracks).clone();
                        }

                        if let Some(track_path) = last_track {
                            let restored = self
                                .all_tracks
                                .iter()
                                .find(|t| t.path == track_path)
                                .cloned()
                                .or_else(|| {
                                    self.online_tracks
                                        .iter()
                                        .find(|t| t.path == track_path)
                                        .cloned()
                                });
                            if let Some(track) =
                                restored.filter(|t| online::audio_file_ready(&t.path))
                            {
                                let cover_data = load_cover(&track.path);
                                let t = Track {
                                    cover_data,
                                    ..track.clone()
                                };
                                self.current_track = Some(t.clone());
                                self.selected_track = Some(t.clone());
                                self.playback_state = PlaybackState::Paused;
                                self.position = Duration::from_secs(last_pos);
                                self.duration = t.duration;
                                self.current_track_play_counted = false;
                                self.notify_mpris_track(PlaybackStatus::Paused);

                                self.audio.send(AudioCommand::Play(t.path.clone()));
                                self.audio
                                    .send(AudioCommand::Seek(Duration::from_secs(last_pos)));
                                self.audio.send(AudioCommand::Pause);
                            } else {
                                crate::db::write(|db| {
                                    db.last_track_path = None;
                                    db.last_position_secs = 0;
                                });
                            }
                        }
                    }
                }

                // A file named on the command line plays now that the library is
                // loaded. Deliberately after the resume block above: the file the
                // user asked for wins over whatever was last playing.
                match self.pending_play_path.take() {
                    Some(path) => Task::done(Message::PlayPath(path)),
                    None => Task::none(),
                }
            }

            Message::RescanLibrary => {
                if self.is_scanning {
                    return Task::none();
                }
                self.is_scanning = true;
                self.show_scan_indicator = true;
                self.pending_watch_rescan = false;
                crate::library::watcher::suppress_for(10);
                let roots = crate::config::get().music_paths();
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || scan_roots(&roots))
                            .await
                            .unwrap_or_default()
                    },
                    Message::LibraryScanned,
                )
            }

            Message::KeyboardLike => {
                if let Some(ref track) = self.current_track {
                    let mut t = track.clone();
                    // Strip cover data for messaging to keep it light
                    t.cover_data = None;
                    return Task::done(Message::ToggleLikeTrack(t));
                }
                Task::none()
            }

            Message::KeyboardEdit => {
                let tracks_to_edit = if !self.selected_tracks.is_empty() {
                    (*self.selected_tracks).clone()
                } else if let Some(ref track) = self.current_track {
                    vec![track.clone()]
                } else {
                    Vec::new()
                };
                if !tracks_to_edit.is_empty() {
                    let mut cleaned = tracks_to_edit;
                    for t in &mut cleaned {
                        t.cover_data = None;
                    }
                    return Task::done(Message::OpenTagEditor(cleaned));
                }
                Task::none()
            }

            Message::KeyboardAdd => {
                if let Some(ref track) = self.current_track {
                    let mut t = track.clone();
                    t.cover_data = None;
                    return Task::done(Message::OpenPlaylistDialog(PlaylistDialogMode::AddTrack(
                        t,
                    )));
                }
                Task::none()
            }

            Message::PlaylistDragStart => {
                self.dragging_playlist_split = true;
                Task::none()
            }

            Message::PlaylistDragMove(y) => {
                self.playlist_height = (self.window_height - y - 60.0).clamp(
                    MIN_PLAYLIST_HEIGHT,
                    (self.window_height - 300.0).max(MIN_PLAYLIST_HEIGHT),
                );
                Task::none()
            }

            Message::PlaylistDragEnd => {
                self.dragging_playlist_split = false;
                crate::db::write(|db| db.playlist_height = Some(self.playlist_height));
                Task::none()
            }

            Message::SelectViewMode(mode) => {
                if mode != ViewMode::NowPlaying {
                    self.last_browsing_view = mode;
                    self.view_mode = mode;
                    self.show_queue_popover = false;
                    self.selected_playlist = None;
                    self.selected_folder = None;
                    self.selected_artist = None;
                    self.selected_album = None;
                    self.selected_genre = None;
                    Arc::make_mut(&mut self.selected_tracks).clear();
                    self.search_query.clear();
                    self.update_filtered_tracks();
                    self.persist_browse_state();
                    if mode == ViewMode::Online {
                        self.show_webby_panel();
                    }
                }
                blur_focus()
            }

            Message::ToggleQueuePopover => {
                self.show_queue_popover = !self.show_queue_popover;
                if self.show_queue_popover {
                    let current_track_id = self.current_track.as_ref().map(|t| t.id);
                    if let Some(ct_id) = current_track_id {
                        if let Some(idx) = self.queue.iter().position(|t| t.id == ct_id) {
                            // Each item is approx 42px tall, scroll to center it (subtracting half height of viewport, ~200px)
                            let offset_y = (idx as f32 * 42.0 - 150.0).max(0.0);
                            return scrollable::scroll_to(
                                self.queue_scroll_id.clone(),
                                scrollable::AbsoluteOffset {
                                    x: 0.0,
                                    y: offset_y,
                                },
                            );
                        }
                    }
                }
                Task::none()
            }

            Message::CloseQueuePopover => {
                self.show_queue_popover = false;
                Task::none()
            }

            Message::SelectAllArtists => {
                self.selected_artist = None;
                self.selected_playlist = None;
                self.selected_folder = None;
                self.selected_album = None;
                self.selected_genre = None;
                self.active_focus = Some(ActiveFocus::SidebarList);
                self.search_query.clear();
                self.update_filtered_tracks();
                Task::none()
            }

            Message::SelectAllAlbums => {
                self.selected_album = None;
                self.selected_playlist = None;
                self.selected_folder = None;
                self.selected_artist = None;
                self.selected_genre = None;
                self.active_focus = Some(ActiveFocus::SidebarList);
                self.search_query.clear();
                self.update_filtered_tracks();
                Task::none()
            }

            Message::SelectAllGenres => {
                self.selected_genre = None;
                self.selected_playlist = None;
                self.selected_folder = None;
                self.selected_artist = None;
                self.selected_album = None;
                self.active_focus = Some(ActiveFocus::SidebarList);
                self.search_query.clear();
                self.update_filtered_tracks();
                Task::none()
            }

            Message::SelectArtist(artist) => {
                let now = std::time::Instant::now();
                if let Some((ref prev_artist, last_time)) = self.last_click_artist {
                    if prev_artist == &artist
                        && now.duration_since(last_time) < std::time::Duration::from_millis(350)
                    {
                        self.last_click_artist = None;
                        return Task::done(Message::DoubleClickArtist(artist));
                    }
                }
                self.last_click_artist = Some((artist.clone(), now));
                self.selected_artist = Some(artist);
                self.view_mode = ViewMode::Artists;
                self.selected_playlist = None;
                self.selected_folder = None;
                self.selected_album = None;
                self.active_focus = Some(ActiveFocus::SidebarList);
                self.search_query.clear();
                self.update_filtered_tracks();
                self.persist_browse_state();
                blur_focus()
            }

            Message::SelectAlbum(album) => {
                let now = std::time::Instant::now();
                if let Some((ref prev_album, last_time)) = self.last_click_album {
                    if prev_album == &album
                        && now.duration_since(last_time) < std::time::Duration::from_millis(350)
                    {
                        self.last_click_album = None;
                        return Task::done(Message::DoubleClickAlbum(album));
                    }
                }
                self.last_click_album = Some((album.clone(), now));
                self.selected_album = Some(album);
                self.view_mode = ViewMode::Albums;
                self.selected_playlist = None;
                self.selected_folder = None;
                self.selected_artist = None;
                self.active_focus = Some(ActiveFocus::SidebarList);
                self.search_query.clear();
                self.update_filtered_tracks();
                self.persist_browse_state();
                blur_focus()
            }

            Message::SortBy(col) => {
                if self.sort_column == Some(col) {
                    self.sort_ascending = !self.sort_ascending;
                } else {
                    self.sort_column = Some(col);
                    self.sort_ascending = true;
                }
                self.update_filtered_tracks();
                Task::none()
            }

            Message::OpenPlaylistDialog(mode) => {
                self.show_context_menu = None;
                let initial_name = match &mode {
                    PlaylistDialogMode::Create => "My Playlist".to_string(),
                    PlaylistDialogMode::AddTrack(_) => String::new(),
                    PlaylistDialogMode::CreateWithTrack(track) => {
                        format!("{} Playlist", track.title)
                    }
                    PlaylistDialogMode::Rename(old_name) => old_name.clone(),
                };
                let custom_playlists =
                    crate::db::get(|db| db.playlists.keys().cloned().collect::<Vec<String>>());
                let first_playlist = custom_playlists.first().cloned();
                self.playlist_dialog = Some(PlaylistDialogState {
                    mode,
                    name_input: initial_name,
                    selected_playlist: first_playlist,
                    add_album: false,
                });
                Task::none()
            }

            Message::ClosePlaylistDialog => {
                self.playlist_dialog = None;
                Task::none()
            }

            Message::PlaylistCreateWithTrack(track) => {
                if let Some(ref mut dialog) = self.playlist_dialog {
                    dialog.mode = PlaylistDialogMode::CreateWithTrack(track.clone());
                    dialog.name_input = format!("{} Playlist", track.title);
                }
                Task::none()
            }

            Message::PlaylistInputChanged(val) => {
                if let Some(ref mut dialog) = self.playlist_dialog {
                    dialog.name_input = val;
                }
                Task::none()
            }

            Message::PlaylistDialogSelect(name) => {
                if let Some(ref mut dialog) = self.playlist_dialog {
                    dialog.selected_playlist = Some(name);
                }
                Task::none()
            }

            Message::PlaylistDialogToggleAddAlbum(val) => {
                if let Some(ref mut dialog) = self.playlist_dialog {
                    dialog.add_album = val;
                }
                Task::none()
            }

            Message::PlaylistDialogSubmit => {
                if let Some(dialog) = self.playlist_dialog.clone() {
                    match dialog.mode {
                        PlaylistDialogMode::Create => {
                            let name = dialog.name_input.trim().to_string();
                            if !name.is_empty() {
                                crate::db::create_playlist(name);
                            }
                        }
                        PlaylistDialogMode::CreateWithTrack(track) => {
                            let name = dialog.name_input.trim().to_string();
                            if !name.is_empty() {
                                crate::db::create_playlist(name.clone());
                                crate::db::add_to_playlist(name, track.path);
                            }
                        }
                        PlaylistDialogMode::AddTrack(track) => {
                            if let Some(playlist_name) = dialog.selected_playlist {
                                if dialog.add_album {
                                    let album_tracks: Vec<Track> = self
                                        .all_tracks
                                        .iter()
                                        .filter(|t| t.album == track.album)
                                        .cloned()
                                        .collect();
                                    for t in album_tracks {
                                        crate::db::add_to_playlist(playlist_name.clone(), t.path);
                                    }
                                } else {
                                    crate::db::add_to_playlist(playlist_name, track.path);
                                }
                            }
                        }
                        PlaylistDialogMode::Rename(old_name) => {
                            let new_name = dialog.name_input.trim().to_string();
                            if !new_name.is_empty() && new_name != old_name {
                                crate::db::rename_playlist(old_name.clone(), new_name.clone());
                                if self.selected_playlist.as_ref() == Some(&old_name) {
                                    self.selected_playlist = Some(new_name);
                                }
                            }
                        }
                    }
                    self.playlist_dialog = None;
                    self.update_filtered_tracks();
                }
                Task::none()
            }

            Message::WindowResized(w, h) => {
                self.window_height = h;
                self.window_width = w;
                if !self.playlist_height_initialized {
                    self.playlist_height = ((h - 212.0) * 0.27).max(MIN_PLAYLIST_HEIGHT);
                    self.playlist_height_initialized = true;
                }
                let max_drawer_width = (w - MIN_NON_DRAWER_WIDTH).max(450.0);
                if !self.right_panel_width_initialized {
                    self.right_panel_width = (w * 0.33).clamp(450.0, max_drawer_width);
                    self.right_panel_width_initialized = true;
                } else {
                    self.right_panel_width = self.right_panel_width.clamp(450.0, max_drawer_width);
                }
                let max_lyrics_width = (w - 80.0).max(420.0);
                let max_lyrics_height = (h - 80.0).max(320.0);
                self.lyrics_popup_width = self.lyrics_popup_width.clamp(420.0, max_lyrics_width);
                self.lyrics_popup_height = self.lyrics_popup_height.clamp(320.0, max_lyrics_height);
                Task::none()
            }

            Message::HoverTracklist(val) => {
                self.is_hovering_tracklist = val;
                Task::none()
            }

            Message::HoverSidebarList(val) => {
                self.is_hovering_sidebar_list = val;
                Task::none()
            }

            Message::HoverRightPanelResizer(val) => {
                self.is_hovering_right_panel_resizer = val;
                Task::none()
            }

            Message::HoverSidebarResizer(val) => {
                self.is_hovering_sidebar_resizer = val;
                Task::none()
            }

            Message::HoverPlaylistResizer(val) => {
                self.is_hovering_playlist_resizer = val;
                Task::none()
            }

            Message::KeyboardArrowUp => {
                if self.view_mode == ViewMode::Online && !self.online_results.is_empty() {
                    let next =
                        step_online_selection(self.online_selected, self.online_results.len(), -1)
                            .unwrap_or(0);
                    self.online_selected = Some(next);
                    self.online_row_menu = None;
                    return iced::widget::scrollable::scroll_to(
                        iced::widget::scrollable::Id::new("online_results_scroll"),
                        iced::widget::scrollable::AbsoluteOffset {
                            x: 0.0,
                            y: (next as f32 * 52.0 - 160.0).max(0.0),
                        },
                    );
                }
                if (self.is_hovering_tracklist || self.active_focus == Some(ActiveFocus::Tracklist))
                    && !self.tracks.is_empty()
                {
                    let current_idx = self
                        .selected_track
                        .as_ref()
                        .and_then(|st| self.tracks.iter().position(|t| t.id == st.id));
                    let next_idx = match current_idx {
                        Some(i) => {
                            if i == 0 {
                                self.tracks.len() - 1
                            } else {
                                i - 1
                            }
                        }
                        None => 0,
                    };
                    if let Some(track) = self.tracks.get(next_idx).cloned() {
                        let cover_data = load_cover(&track.path);
                        let track = Track {
                            cover_data,
                            ..track
                        };
                        self.selected_track = Some(track.clone());
                        self.selected_tracks = Arc::new(vec![track.clone()]);
                        self.last_clicked_track = Some(track.clone());
                        if let Some(y) = self.calculate_scroll_offset(track.id) {
                            let target_y = (y - 120.0).max(0.0);
                            return iced::widget::scrollable::scroll_to(
                                iced::widget::scrollable::Id::new("tracklist_scroll"),
                                iced::widget::scrollable::AbsoluteOffset {
                                    x: 0.0,
                                    y: target_y,
                                },
                            );
                        }
                    }
                } else if self.is_hovering_sidebar_list
                    || self.active_focus == Some(ActiveFocus::SidebarList)
                {
                    match self.view_mode {
                        ViewMode::Artists => {
                            let artists = self.artists();
                            if !artists.is_empty() {
                                let current_idx = self
                                    .selected_artist
                                    .as_ref()
                                    .and_then(|sa| artists.iter().position(|a| a == sa));
                                let next_idx = match current_idx {
                                    Some(i) => {
                                        if i == 0 {
                                            artists.len() - 1
                                        } else {
                                            i - 1
                                        }
                                    }
                                    None => 0,
                                };
                                if let Some(artist) = artists.get(next_idx).cloned() {
                                    self.selected_artist = Some(artist);
                                    self.update_filtered_tracks();
                                }
                            }
                        }
                        ViewMode::Albums => {
                            let albums = self.albums();
                            if !albums.is_empty() {
                                let current_idx = self
                                    .selected_album
                                    .as_ref()
                                    .and_then(|sa| albums.iter().position(|a| a == sa));
                                let next_idx = match current_idx {
                                    Some(i) => {
                                        if i == 0 {
                                            albums.len() - 1
                                        } else {
                                            i - 1
                                        }
                                    }
                                    None => 0,
                                };
                                if let Some(album) = albums.get(next_idx).cloned() {
                                    self.selected_album = Some(album);
                                    self.update_filtered_tracks();
                                }
                            }
                        }
                        ViewMode::Genres => {
                            let genres = self.genres();
                            if !genres.is_empty() {
                                let current_idx = self
                                    .selected_genre
                                    .as_ref()
                                    .and_then(|sg| genres.iter().position(|g| g == sg));
                                let next_idx = match current_idx {
                                    Some(i) => {
                                        if i == 0 {
                                            genres.len() - 1
                                        } else {
                                            i - 1
                                        }
                                    }
                                    None => 0,
                                };
                                if let Some(genre) = genres.get(next_idx).cloned() {
                                    self.selected_genre = Some(genre);
                                    self.update_filtered_tracks();
                                }
                            }
                        }
                        ViewMode::NowPlaying => {}
                        ViewMode::Online => {
                            if !self.online_results.is_empty() {
                                let next = self
                                    .online_selected
                                    .map(|i| {
                                        if i == 0 {
                                            self.online_results.len() - 1
                                        } else {
                                            i - 1
                                        }
                                    })
                                    .unwrap_or(0);
                                self.online_selected = Some(next);
                            }
                        }
                    }
                }
                Task::none()
            }

            Message::KeyboardArrowDown => {
                if self.view_mode == ViewMode::Online && !self.online_results.is_empty() {
                    let next =
                        step_online_selection(self.online_selected, self.online_results.len(), 1)
                            .unwrap_or(0);
                    self.online_selected = Some(next);
                    self.online_row_menu = None;
                    return iced::widget::scrollable::scroll_to(
                        iced::widget::scrollable::Id::new("online_results_scroll"),
                        iced::widget::scrollable::AbsoluteOffset {
                            x: 0.0,
                            y: (next as f32 * 52.0 - 160.0).max(0.0),
                        },
                    );
                }
                if (self.is_hovering_tracklist || self.active_focus == Some(ActiveFocus::Tracklist))
                    && !self.tracks.is_empty()
                {
                    let current_idx = self
                        .selected_track
                        .as_ref()
                        .and_then(|st| self.tracks.iter().position(|t| t.id == st.id));
                    let next_idx = match current_idx {
                        Some(i) => (i + 1) % self.tracks.len(),
                        None => 0,
                    };
                    if let Some(track) = self.tracks.get(next_idx).cloned() {
                        let cover_data = load_cover(&track.path);
                        let track = Track {
                            cover_data,
                            ..track
                        };
                        self.selected_track = Some(track.clone());
                        self.selected_tracks = Arc::new(vec![track.clone()]);
                        self.last_clicked_track = Some(track.clone());
                        if let Some(y) = self.calculate_scroll_offset(track.id) {
                            let target_y = (y - 120.0).max(0.0);
                            return iced::widget::scrollable::scroll_to(
                                iced::widget::scrollable::Id::new("tracklist_scroll"),
                                iced::widget::scrollable::AbsoluteOffset {
                                    x: 0.0,
                                    y: target_y,
                                },
                            );
                        }
                    }
                } else if self.is_hovering_sidebar_list
                    || self.active_focus == Some(ActiveFocus::SidebarList)
                {
                    match self.view_mode {
                        ViewMode::Artists => {
                            let artists = self.artists();
                            if !artists.is_empty() {
                                let current_idx = self
                                    .selected_artist
                                    .as_ref()
                                    .and_then(|sa| artists.iter().position(|a| a == sa));
                                let next_idx = match current_idx {
                                    Some(i) => (i + 1) % artists.len(),
                                    None => 0,
                                };
                                if let Some(artist) = artists.get(next_idx).cloned() {
                                    self.selected_artist = Some(artist);
                                    self.update_filtered_tracks();
                                }
                            }
                        }
                        ViewMode::Albums => {
                            let albums = self.albums();
                            if !albums.is_empty() {
                                let current_idx = self
                                    .selected_album
                                    .as_ref()
                                    .and_then(|sa| albums.iter().position(|a| a == sa));
                                let next_idx = match current_idx {
                                    Some(i) => (i + 1) % albums.len(),
                                    None => 0,
                                };
                                if let Some(album) = albums.get(next_idx).cloned() {
                                    self.selected_album = Some(album);
                                    self.update_filtered_tracks();
                                }
                            }
                        }
                        ViewMode::Genres => {
                            let genres = self.genres();
                            if !genres.is_empty() {
                                let current_idx = self
                                    .selected_genre
                                    .as_ref()
                                    .and_then(|sg| genres.iter().position(|g| g == sg));
                                let next_idx = match current_idx {
                                    Some(i) => (i + 1) % genres.len(),
                                    None => 0,
                                };
                                if let Some(genre) = genres.get(next_idx).cloned() {
                                    self.selected_genre = Some(genre);
                                    self.update_filtered_tracks();
                                }
                            }
                        }
                        ViewMode::NowPlaying => {}
                        ViewMode::Online => {
                            if !self.online_results.is_empty() {
                                let next = self
                                    .online_selected
                                    .map(|i| (i + 1) % self.online_results.len())
                                    .unwrap_or(0);
                                self.online_selected = Some(next);
                            }
                        }
                    }
                }
                Task::none()
            }

            Message::DeletePlaylist(name) => {
                self.show_context_menu = None;
                crate::db::delete_playlist(name.clone());
                if self.selected_playlist.as_ref() == Some(&name) {
                    self.selected_playlist = None;
                }
                self.update_filtered_tracks();
                Task::none()
            }

            Message::RenamePlaylist(old_name, new_name) => {
                crate::db::rename_playlist(old_name.clone(), new_name.clone());
                if self.selected_playlist.as_ref() == Some(&old_name) {
                    self.selected_playlist = Some(new_name);
                }
                self.update_filtered_tracks();
                Task::none()
            }

            Message::GroupByHoverEnter => {
                self.group_by_state.is_cluster_hovered = true;
                self.group_by_state.collapse_deadline = None;
                self.group_by_state.collapse_token =
                    self.group_by_state.collapse_token.wrapping_add(1);
                Task::none()
            }

            Message::GroupByHoverExit => {
                self.group_by_state.is_cluster_hovered = false;
                if self.group_by_state.hover_progress > 0.0 {
                    self.group_by_state.collapse_deadline =
                        Some(std::time::Instant::now() + std::time::Duration::from_millis(1500));
                    self.group_by_state.collapse_token =
                        self.group_by_state.collapse_token.wrapping_add(1);
                    let token = self.group_by_state.collapse_token;
                    Task::perform(
                        async move {
                            tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                        },
                        move |_| Message::GroupByCollapseTimeout(token),
                    )
                } else {
                    Task::none()
                }
            }

            Message::GroupByCollapseTimeout(token) => {
                if token == self.group_by_state.collapse_token
                    && !self.group_by_state.is_cluster_hovered
                {
                    self.group_by_state.collapse_deadline = None;
                }
                Task::none()
            }

            Message::GroupBySelected(grouping) => {
                self.group_by = grouping;
                self.group_by_state.active = grouping;
                crate::db::write(|db| {
                    db.group_by = Some(grouping);
                    db.group_by_album = grouping == crate::db::GroupBy::Album;
                });
                self.group_by_state.force_collapsing = true;
                self.group_by_state.is_cluster_hovered = false;
                self.group_by_state.collapse_deadline = None;
                self.group_by_state.collapse_token =
                    self.group_by_state.collapse_token.wrapping_add(1);
                self.update_filtered_tracks();
                Task::none()
            }

            Message::GroupByCleared => {
                let grouping = crate::db::GroupBy::None;
                self.group_by = grouping;
                self.group_by_state.active = grouping;
                crate::db::write(|db| {
                    db.group_by = Some(grouping);
                    db.group_by_album = false;
                });
                self.group_by_state.force_collapsing = true;
                self.group_by_state.is_cluster_hovered = false;
                self.group_by_state.collapse_deadline = None;
                self.group_by_state.collapse_token =
                    self.group_by_state.collapse_token.wrapping_add(1);
                self.update_filtered_tracks();
                Task::none()
            }

            Message::GroupByAnimationTick(_instant) => {
                let target = self.group_by_state.target();
                let diff = target - self.group_by_state.hover_progress;
                if diff.abs() < 0.01 {
                    self.group_by_state.hover_progress = target;
                    if target == 0.0 {
                        self.group_by_state.force_collapsing = false;
                        self.group_by_state.collapse_deadline = None;
                    }
                } else {
                    self.group_by_state.hover_progress += diff * 0.15;
                }
                Task::none()
            }

            Message::ModifiersChanged(mods) => {
                self.modifiers = mods;
                Task::none()
            }

            Message::SelectTrack(track) => {
                let now = std::time::Instant::now();
                if let Some((prev_id, last_time)) = self.last_click_track {
                    if prev_id == track.id
                        && now.duration_since(last_time) < std::time::Duration::from_millis(350)
                    {
                        self.last_click_track = None;
                        return Task::done(Message::DoubleClickTrack(track));
                    }
                }
                self.last_click_track = Some((track.id, now));
                self.active_focus = Some(ActiveFocus::Tracklist);

                let shift_held = self.modifiers.shift();
                let ctrl_held = self.modifiers.control() || self.modifiers.command();

                if ctrl_held {
                    if self.selected_tracks.iter().any(|t| t.id == track.id) {
                        Arc::make_mut(&mut self.selected_tracks).retain(|t| t.id != track.id);
                    } else {
                        Arc::make_mut(&mut self.selected_tracks).push(track.clone());
                    }
                    self.last_clicked_track = Some(track.clone());
                } else if shift_held {
                    if let Some(ref start_track) = self.last_clicked_track {
                        let start_idx = self.tracks.iter().position(|t| t.id == start_track.id);
                        let end_idx = self.tracks.iter().position(|t| t.id == track.id);
                        if let (Some(s), Some(e)) = (start_idx, end_idx) {
                            let (min, max) = if s < e { (s, e) } else { (e, s) };
                            self.selected_tracks = Arc::new(self.tracks[min..=max].to_vec());
                        }
                    } else {
                        self.selected_tracks = Arc::new(vec![track.clone()]);
                        self.last_clicked_track = Some(track.clone());
                    }
                } else {
                    self.selected_tracks = Arc::new(vec![track.clone()]);
                    self.last_clicked_track = Some(track.clone());
                }

                self.selected_track = Some(track.clone());

                let path = track.path.clone();
                let track_id = track.id;
                Task::batch([
                    blur_focus(),
                    Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                crate::library::scanner::load_cover(&path)
                            })
                            .await
                            .unwrap_or(None)
                        },
                        move |cover| Message::CoverLoaded(track_id, cover),
                    ),
                ])
            }

            Message::CoverLoaded(track_id, cover_data) => {
                if let Some(ref mut track) = self.selected_track {
                    if track.id == track_id {
                        track.cover_data = cover_data.clone();
                    }
                }
                if let Some(ref mut track) = self.current_track {
                    if track.id == track_id {
                        track.cover_data = cover_data;
                    }
                }
                Task::none()
            }

            Message::SidebarSearchChanged(query) => {
                self.sidebar_search = query;
                Task::none()
            }

            Message::OpenShortcuts => {
                let cfg = crate::config::get();
                self.show_settings = Some(SettingsState {
                    music_dir: String::new(),
                    music_dirs: cfg
                        .music_paths()
                        .iter()
                        .map(|p| p.to_string_lossy().to_string())
                        .collect(),
                    watch_library: cfg.watch_library,
                    language: cfg.language.clone(),
                    seek_step: cfg.seek_step.to_string(),
                    volume_step: cfg.volume_step,
                    font_scale: self.font_scale,
                    initial_volume: cfg.volume,
                    playback_defaults: cfg.playback_defaults.clone(),
                    auto_scan: cfg.auto_scan.clone(),
                    theme_source: cfg.theme_source,
                    theme_preset: cfg.theme_preset,
                    custom_theme: cfg.custom_theme.unwrap_or_default(),
                    custom_validation_errors: std::collections::HashMap::new(),
                    confirm_save_anyway: false,
                    selected_tab: SettingsTab::Shortcuts,
                    color_picker_token: None,
                    color_picker_r: 0.0,
                    color_picker_g: 0.0,
                    color_picker_b: 0.0,
                    show_achievements_in_ui: cfg.show_achievements_in_ui,
                    show_toasts: cfg.show_toasts,
                    visualizer_sensitivity: cfg.visualizer_sensitivity,
                    ghost_trail_length: cfg.ghost_trail_length,
                    ghost_decay: cfg.ghost_decay,
                    color_shift_speed: cfg.color_shift_speed,
                    spectrograph_bar_count: cfg.spectrograph_bar_count,
                    selected_visualizer_settings_mode: cfg.visualizer_mode,
                    visualizer_bg_mode: cfg.visualizer_bg_mode,
                    visualizer_bg_color: cfg.visualizer_bg_color.clone(),
                    aurora_preset: cfg.aurora_preset,
                    depth_warp_speed: cfg.depth_warp_speed,
                    kaleidoscope_axes: cfg.kaleidoscope_axes,
                    crossfade_secs: cfg.crossfade_secs,
                    replaygain: cfg.replaygain,
                    ytdlp_path: cfg.ytdlp_path.clone(),
                    online_audio_format: cfg.online_audio_format.clone(),
                    online_search_limit: cfg.online_search_limit.to_string(),
                    online_download_dir: cfg.online_download_dir.clone(),
                    online_cache_files: cfg.online_cache_files.to_string(),
                    online_popular_first: cfg.online_popular_first,
                });
                self.show_shortcuts = false;
                Task::none()
            }

            Message::CloseShortcuts => {
                self.show_shortcuts = false;
                Task::none()
            }

            Message::KeyPressed(key) => {
                use iced::keyboard::key::Named;
                use iced::keyboard::Key;
                let seek = crate::config::get().seek_step as i64;
                let vol = crate::config::get().volume_step;
                let has_tag_editor = self.show_tag_editor.is_some();
                let has_playlist_dialog = self.playlist_dialog.is_some();
                let has_shortcuts = self.show_shortcuts;
                let has_context_menu = self.show_context_menu.is_some();

                match key {
                    Key::Named(Named::Enter) => {
                        if has_tag_editor {
                            return Task::done(Message::SaveTags);
                        } else if has_playlist_dialog {
                            return Task::done(Message::PlaylistDialogSubmit);
                        } else if !has_shortcuts && !has_context_menu {
                            if self.view_mode == ViewMode::Online {
                                if let Some(index) = self.online_selected {
                                    return Task::done(Message::OnlinePlaySelected(index));
                                }
                            } else if self.active_focus == Some(ActiveFocus::Tracklist) {
                                if let Some(ref track) = self.selected_track {
                                    return Task::done(Message::DoubleClickTrack(track.clone()));
                                }
                            }
                        }
                    }
                    // `Escape` never reaches this handler while a text field has
                    // focus: `text_input` captures the key and blurs itself
                    // without telling the app. It is handled at window level by
                    // `Message::EscapePressed` instead.
                    Key::Named(Named::Escape) => {}
                    Key::Named(Named::Tab) => {
                        if has_tag_editor {
                            if let Some(ref mut state) = self.show_tag_editor {
                                // If any genre has ghost suggestion, Tab completes it instead of cycling
                                {
                                    let mut unique_genres: Vec<String> = self
                                        .all_tracks
                                        .iter()
                                        .flat_map(|t| {
                                            if t.genre.contains("; ") {
                                                t.genre
                                                    .split("; ")
                                                    .map(|g| g.trim().to_string())
                                                    .collect::<Vec<_>>()
                                            } else {
                                                vec![t.genre.clone()]
                                            }
                                        })
                                        .filter(|s| !s.trim().is_empty())
                                        .collect();
                                    unique_genres.sort();
                                    unique_genres.dedup();
                                    for i in 0..state.genres.len() {
                                        let val = state.genres[i].trim().to_string();
                                        if val.is_empty() {
                                            continue;
                                        }
                                        let suggestions =
                                            crate::ui::components::autocomplete::get_suggestions(
                                                &val,
                                                &unique_genres,
                                            );
                                        if let Some(first) = suggestions.first() {
                                            if first.to_lowercase().starts_with(&val.to_lowercase())
                                                && first.len() > val.len()
                                            {
                                                state.genres[i] = first.clone();
                                                state.apply_genres[i] = true;
                                                state.is_saved = false;
                                                state.just_saved.remove(&format!("genre{}", i));
                                                state.focused_field = Some(3 + i);
                                                return iced::widget::text_input::focus(
                                                    iced::widget::text_input::Id::new(format!(
                                                        "id3_genre_{}",
                                                        i
                                                    )),
                                                );
                                            }
                                        }
                                    }
                                }
                                let mut fields: Vec<String> = vec![
                                    "id3_title".to_string(),
                                    "id3_artist".to_string(),
                                    "id3_album".to_string(),
                                ];
                                for i in 0..state.genres.len() {
                                    fields.push(format!("id3_genre_{}", i));
                                }
                                fields.extend([
                                    "id3_track".to_string(),
                                    "id3_disc".to_string(),
                                    "id3_year".to_string(),
                                    "id3_cover".to_string(),
                                ]);
                                let current = state.focused_field.unwrap_or(0);
                                let next = if self.modifiers.shift() {
                                    if current == 0 {
                                        fields.len() - 1
                                    } else {
                                        current - 1
                                    }
                                } else {
                                    (current + 1) % fields.len()
                                };
                                state.focused_field = Some(next);
                                return iced::widget::text_input::focus(
                                    iced::widget::text_input::Id::new(fields[next].clone()),
                                );
                            }
                        } else if !has_playlist_dialog && !has_shortcuts && !has_context_menu {
                            if self.active_focus.is_none() {
                                // Nothing has been clicked yet (fresh launch): the
                                // documented cycle starts at the sidebar search.
                                self.active_focus = Some(ActiveFocus::SidebarSearch);
                                return iced::widget::text_input::focus(
                                    iced::widget::text_input::Id::new("sidebar_search_input"),
                                );
                            } else if self.active_focus == Some(ActiveFocus::SidebarSearch) {
                                self.active_focus = Some(ActiveFocus::SidebarList);
                                match self.view_mode {
                                    ViewMode::Artists => {
                                        if self.selected_artist.is_none() {
                                            if let Some(artist) = self.artists().first().cloned() {
                                                self.selected_artist = Some(artist);
                                                self.update_filtered_tracks();
                                            }
                                        }
                                    }
                                    ViewMode::Albums => {
                                        if self.selected_album.is_none() {
                                            if let Some(album) = self.albums().first().cloned() {
                                                self.selected_album = Some(album);
                                                self.update_filtered_tracks();
                                            }
                                        }
                                    }
                                    ViewMode::Genres => {
                                        if self.selected_genre.is_none() {
                                            if let Some(genre) = self.genres().first().cloned() {
                                                self.selected_genre = Some(genre);
                                                self.update_filtered_tracks();
                                            }
                                        }
                                    }
                                    ViewMode::NowPlaying => {}
                                    ViewMode::Online => {
                                        if self.online_selected.is_none()
                                            && !self.online_results.is_empty()
                                        {
                                            self.online_selected = Some(0);
                                        }
                                    }
                                }
                                return Task::none();
                            } else if self.active_focus == Some(ActiveFocus::SidebarList) {
                                self.active_focus = Some(ActiveFocus::Tracklist);
                                if self.selected_track.is_none() {
                                    if let Some(track) = self.tracks.first().cloned() {
                                        let cover_data = load_cover(&track.path);
                                        let track = Track {
                                            cover_data,
                                            ..track
                                        };
                                        self.selected_track = Some(track.clone());
                                        self.selected_tracks = Arc::new(vec![track.clone()]);
                                        self.last_clicked_track = Some(track.clone());
                                    }
                                }
                                return Task::none();
                            } else if self.active_focus == Some(ActiveFocus::SongSearch) {
                                self.active_focus = Some(ActiveFocus::Tracklist);
                                if self.selected_track.is_none() {
                                    if let Some(track) = self.tracks.first().cloned() {
                                        let cover_data = load_cover(&track.path);
                                        let track = Track {
                                            cover_data,
                                            ..track
                                        };
                                        self.selected_track = Some(track.clone());
                                        self.selected_tracks = Arc::new(vec![track.clone()]);
                                        self.last_clicked_track = Some(track.clone());
                                    }
                                }
                                return Task::none();
                            } else if self.active_focus == Some(ActiveFocus::Tracklist) {
                                self.active_focus = Some(ActiveFocus::SongSearch);
                                // Focusing a widget that is not mounted does
                                // nothing; the search row has to be open.
                                self.show_song_search = true;
                                return iced::widget::text_input::focus(
                                    iced::widget::text_input::Id::new("song_search_input"),
                                );
                            }
                        }
                    }
                    Key::Named(Named::Space) => {
                        if !has_playlist_dialog && !has_tag_editor {
                            return Task::done(Message::PlayPause);
                        }
                    }
                    Key::Named(Named::ArrowRight) => {
                        return Task::done(Message::SeekRelative(seek))
                    }
                    Key::Named(Named::ArrowLeft) => {
                        return Task::done(Message::SeekRelative(-seek))
                    }
                    Key::Named(Named::ArrowUp) => return Task::done(Message::KeyboardArrowUp),
                    Key::Named(Named::ArrowDown) => return Task::done(Message::KeyboardArrowDown),
                    Key::Named(Named::F5) => return Task::done(Message::RescanLibrary),
                    Key::Character(ref c) => {
                        if has_tag_editor
                            && (self.modifiers.control() || self.modifiers.command())
                            && c.to_lowercase() == "v"
                        {
                            return Task::done(Message::PasteCoverImage);
                        }
                        // Character shortcuts are plain-key shortcuts. Without
                        // this guard Ctrl+C opens the new-playlist dialog,
                        // Ctrl+E the tag editor, Ctrl+F "liked", and so on.
                        if self.modifiers.control()
                            || self.modifiers.command()
                            || self.modifiers.alt()
                        {
                            return Task::none();
                        }
                        if !has_playlist_dialog && !has_tag_editor {
                            match c.as_str() {
                                "n" | "N" => return Task::done(Message::NextTrack),
                                "p" | "P" => return Task::done(Message::PreviousTrack),
                                "s" | "S" => return Task::done(Message::ToggleShuffle),
                                "r" | "R" => return Task::done(Message::ToggleRepeat),
                                "]" => return Task::done(Message::IncreaseScale),
                                "[" => return Task::done(Message::DecreaseScale),
                                "+" | "=" => return Task::done(Message::VolumeStep(vol)),
                                "-" => return Task::done(Message::VolumeStep(-vol)),
                                "/" => {
                                    // The input only exists while the search row
                                    // is open, so focusing it without opening
                                    // the row did precisely nothing.
                                    self.show_song_search = true;
                                    self.active_focus = Some(ActiveFocus::SongSearch);
                                    self.search_query.clear();
                                    self.update_filtered_tracks();
                                    return iced::widget::text_input::focus(
                                        iced::widget::text_input::Id::new("song_search_input"),
                                    );
                                }
                                "l" | "L" | "f" | "F" => return Task::done(Message::KeyboardLike),
                                "e" | "E" => return Task::done(Message::KeyboardEdit),
                                "c" | "C" => {
                                    return Task::done(Message::OpenPlaylistDialog(
                                        PlaylistDialogMode::Create,
                                    ))
                                }
                                "a" | "A" => return Task::done(Message::KeyboardAdd),
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
                Task::none()
            }

            Message::EscapePressed => {
                // Handled here rather than in `KeyPressed` because a focused
                // `text_input` captures `Escape`, blurs itself and reports
                // nothing at all. Listening at window level means one press
                // always closes whatever is open, and the keyboard is released
                // instead of staying stuck inside an invisible field.
                let close = if self.online_row_menu.is_some() {
                    self.online_row_menu = None;
                    Task::none()
                } else if self.lyrics_expanded {
                    Task::done(Message::ToggleLyricsExpanded)
                } else if self.show_period_breakdown.is_some() {
                    Task::done(Message::ClosePeriodBreakdown)
                } else if self.show_shortcuts {
                    Task::done(Message::CloseShortcuts)
                } else if self.playlist_dialog.is_some() {
                    Task::done(Message::ClosePlaylistDialog)
                } else if self.show_tag_editor.is_some() {
                    Task::done(Message::CloseTagEditor)
                } else if self.show_context_menu.is_some() {
                    Task::done(Message::ToggleContextMenu(None))
                } else if self.show_settings.is_some() {
                    Task::done(Message::CloseSettings)
                } else if self.show_queue_popover {
                    Task::done(Message::CloseQueuePopover)
                } else if self.show_song_search {
                    Task::done(Message::ToggleSongSearch)
                } else {
                    // The sidebar search bar is always mounted, so it can hold
                    // focus without anything visibly open. Escape is meant to
                    // hand the keyboard back to the window.
                    Task::none()
                };
                Task::batch([close, blur_focus()])
            }

            Message::DoubleClickTrack(track) => {
                self.selected_track = Some(track.clone());
                self.queue = (*self.tracks).clone();
                self.maybe_shuffle_queue(Some(track.id));
                self.set_playing_context_from_current_view();
                Task::batch([blur_focus(), self.play_track_internal(track)])
            }

            Message::DoubleClickArtist(artist_name) => {
                self.view_mode = ViewMode::Artists;
                self.selected_artist = Some(artist_name.clone());
                self.selected_playlist = None;
                self.selected_folder = None;
                self.selected_album = None;
                self.search_query.clear();
                self.update_filtered_tracks();
                self.playing_context = Some(PlayingContext::Artist(artist_name.clone()));
                self.shuffle = crate::config::get().playback_defaults.artist.shuffle;
                self.queue = (*self.tracks).clone();
                if self.queue.first().is_some() {
                    self.maybe_shuffle_queue(None);
                    let play_first = self.queue.first().cloned().unwrap();
                    self.play_track_internal(play_first)
                } else {
                    Task::none()
                }
            }

            Message::DoubleClickAlbum(album_name) => {
                self.view_mode = ViewMode::Albums;
                self.selected_album = Some(album_name.clone());
                self.selected_playlist = None;
                self.selected_folder = None;
                self.selected_artist = None;
                self.search_query.clear();
                self.update_filtered_tracks();
                self.playing_context = Some(PlayingContext::Album(album_name.clone()));
                let album_defaults = &crate::config::get().playback_defaults.album;
                self.shuffle = album_defaults.shuffle;
                self.repeat = if album_defaults.repeat {
                    RepeatMode::All
                } else {
                    RepeatMode::Off
                };

                // Sort by track number ascending
                Arc::make_mut(&mut self.tracks).sort_by_key(|t| t.track_number.unwrap_or(u32::MAX));
                self.queue = (*self.tracks).clone();
                if self.queue.first().is_some() {
                    self.maybe_shuffle_queue(None);
                    let play_first = self.queue.first().cloned().unwrap();
                    self.play_track_internal(play_first)
                } else {
                    Task::none()
                }
            }

            Message::DoubleClickPlaylist(playlist_name) => {
                self.selected_playlist = Some(playlist_name.clone());
                self.selected_folder = None;
                self.selected_artist = None;
                self.selected_album = None;
                self.search_query.clear();
                self.update_filtered_tracks();
                let pd = &crate::config::get().playback_defaults;
                if playlist_name == "Liked Songs"
                    || playlist_name == "Recently Played"
                    || playlist_name == "Most Played"
                    || playlist_name == "New Music"
                    || playlist_name == "Duplicates"
                {
                    self.playing_context =
                        Some(PlayingContext::Autoplaylist(playlist_name.clone()));
                    self.shuffle = pd.artist.shuffle;
                    self.repeat = if pd.artist.repeat {
                        RepeatMode::All
                    } else {
                        RepeatMode::Off
                    };
                } else if crate::db::get(|db| db.smart_playlists.contains_key(&playlist_name)) {
                    self.playing_context =
                        Some(PlayingContext::SmartPlaylist(playlist_name.clone()));
                    self.shuffle = pd.smart_playlist.shuffle;
                    self.repeat = if pd.smart_playlist.repeat {
                        RepeatMode::All
                    } else {
                        RepeatMode::Off
                    };
                } else {
                    self.playing_context = Some(PlayingContext::Playlist(playlist_name.clone()));
                    self.shuffle = pd.user_playlist.shuffle;
                    self.repeat = if pd.user_playlist.repeat {
                        RepeatMode::All
                    } else {
                        RepeatMode::Off
                    };
                }
                self.queue = (*self.tracks).clone();
                if !self.queue.is_empty() {
                    self.maybe_shuffle_queue(None);
                    let play_first = self.queue.first().cloned().unwrap();
                    self.play_track_internal(play_first)
                } else {
                    Task::none()
                }
            }

            Message::ReturnToActiveSource => {
                if let Some(current) = self.current_track.clone() {
                    // Try to restore the album or playlist view mode context
                    self.selected_playlist = None;
                    self.selected_folder = None;
                    self.selected_artist = None;
                    self.selected_album = Some(current.album.clone());
                    self.view_mode = ViewMode::Albums;
                    self.search_query.clear();
                    self.update_filtered_tracks();
                    self.selected_track = Some(current.clone());
                    if let Some(y) = self.calculate_scroll_offset(current.id) {
                        let target_y = (y - 120.0).max(0.0);
                        iced::widget::scrollable::scroll_to(
                            iced::widget::scrollable::Id::new("tracklist_scroll"),
                            iced::widget::scrollable::AbsoluteOffset {
                                x: 0.0,
                                y: target_y,
                            },
                        )
                    } else {
                        Task::none()
                    }
                } else {
                    Task::none()
                }
            }

            Message::FocusSongName => {
                if let Some(current) = self.current_track.clone() {
                    self.selected_playlist = None;
                    self.selected_folder = None;
                    self.selected_artist = None;
                    self.selected_album = Some(current.album.clone());
                    self.view_mode = ViewMode::Albums;
                    self.search_query.clear();
                    self.update_filtered_tracks();
                    self.selected_track = Some(current.clone());
                    if let Some(y) = self.calculate_scroll_offset(current.id) {
                        let target_y = (y - 120.0).max(0.0);
                        iced::widget::scrollable::scroll_to(
                            iced::widget::scrollable::Id::new("tracklist_scroll"),
                            iced::widget::scrollable::AbsoluteOffset {
                                x: 0.0,
                                y: target_y,
                            },
                        )
                    } else {
                        Task::none()
                    }
                } else {
                    Task::none()
                }
            }

            Message::FocusArtistName => {
                if let Some(current) = self.current_track.clone() {
                    self.view_mode = ViewMode::Artists;
                    self.selected_artist = Some(current.artist.clone());
                    self.selected_playlist = None;
                    self.selected_folder = None;
                    self.selected_album = None;
                    self.search_query.clear();
                    self.update_filtered_tracks();
                }
                Task::none()
            }

            Message::FocusAlbumName => {
                if let Some(current) = self.current_track.clone() {
                    self.view_mode = ViewMode::Albums;
                    self.selected_album = Some(current.album.clone());
                    self.selected_playlist = None;
                    self.selected_folder = None;
                    self.selected_artist = None;
                    self.search_query.clear();
                    self.update_filtered_tracks();
                }
                Task::none()
            }

            Message::SelectGenre(genre) => {
                let now = std::time::Instant::now();
                if let Some((ref prev_genre, last_time)) = self.last_click_genre {
                    if prev_genre == &genre
                        && now.duration_since(last_time) < std::time::Duration::from_millis(350)
                    {
                        self.last_click_genre = None;
                        return Task::done(Message::DoubleClickGenre(genre));
                    }
                }
                self.last_click_genre = Some((genre.clone(), now));
                self.selected_genre = Some(genre);
                self.view_mode = ViewMode::Genres;
                self.selected_playlist = None;
                self.selected_folder = None;
                self.selected_artist = None;
                self.selected_album = None;
                self.active_focus = Some(ActiveFocus::SidebarList);
                self.search_query.clear();
                self.update_filtered_tracks();
                self.persist_browse_state();
                blur_focus()
            }

            Message::DoubleClickGenre(genre_name) => {
                self.view_mode = ViewMode::Genres;
                self.selected_genre = Some(genre_name.clone());
                self.selected_playlist = None;
                self.selected_folder = None;
                self.selected_artist = None;
                self.selected_album = None;
                self.search_query.clear();
                self.update_filtered_tracks();
                self.playing_context = Some(PlayingContext::Genre(genre_name));
                self.shuffle = crate::config::get().playback_defaults.genre.shuffle;
                self.queue = (*self.tracks).clone();
                if !self.queue.is_empty() {
                    self.maybe_shuffle_queue(None);
                    let play_first = self.queue.first().cloned().unwrap();
                    self.play_track_internal(play_first)
                } else {
                    Task::none()
                }
            }

            Message::HoverPlaylist(name) => {
                self.hovered_playlist = name;
                Task::none()
            }

            Message::ToggleContextMenu(val) => {
                self.show_context_menu = val;
                self.context_dragging_column = None;
                self.context_drag_hover_column = None;
                self.playlist_menu_expanded = false;
                Task::none()
            }

            Message::TogglePlaylistMenuExpanded => {
                self.playlist_menu_expanded = !self.playlist_menu_expanded;
                Task::none()
            }

            Message::ToggleColumnVisibility(col) => {
                crate::db::write(|db| {
                    if db.hidden_columns.contains(&col) {
                        db.hidden_columns.retain(|&c| c != col);
                    } else {
                        db.hidden_columns.push(col);
                    }
                });
                Task::none()
            }

            Message::MoveColumnLeft(col) => {
                crate::db::write(|db| {
                    if let Some(pos) = db.table_columns.iter().position(|&c| c == col) {
                        if pos > 0 {
                            db.table_columns.swap(pos, pos - 1);
                        }
                    }
                });
                Task::none()
            }

            Message::MoveColumnRight(col) => {
                crate::db::write(|db| {
                    if let Some(pos) = db.table_columns.iter().position(|&c| c == col) {
                        if pos < db.table_columns.len() - 1 {
                            db.table_columns.swap(pos, pos + 1);
                        }
                    }
                });
                Task::none()
            }

            Message::ContextColumnDragStart(col) => {
                self.context_dragging_column = Some(col);
                Task::none()
            }

            Message::ContextColumnDragOver(target_col) => {
                self.context_drag_hover_column = self.context_dragging_column;
                if let Some(src_col) = self.context_dragging_column {
                    if src_col != target_col {
                        crate::db::write(|db| {
                            if let (Some(src_pos), Some(dst_pos)) = (
                                db.table_columns.iter().position(|&c| c == src_col),
                                db.table_columns.iter().position(|&c| c == target_col),
                            ) {
                                let col = db.table_columns.remove(src_pos);
                                let adjusted_dst = if src_pos < dst_pos {
                                    dst_pos - 1
                                } else {
                                    dst_pos
                                };
                                db.table_columns.insert(adjusted_dst, col);
                            }
                        });
                    }
                }
                Task::none()
            }

            Message::ContextColumnDragEnd => {
                self.context_dragging_column = None;
                self.context_drag_hover_column = None;
                Task::none()
            }

            Message::HideAlbumOrArtist(name, is_artist) => {
                self.hidden_artists_albums.push((name.clone(), is_artist));
                crate::db::write(|db| {
                    db.hidden_artists_albums.push((name, is_artist));
                });
                self.show_context_menu = None;
                self.selected_artist = None;
                self.selected_album = None;
                self.selected_genre = None;
                self.update_filtered_tracks();
                Task::none()
            }

            Message::RestoreHiddenItems => {
                self.hidden_artists_albums.clear();
                crate::db::write(|db| {
                    db.hidden_artists_albums.clear();
                });
                self.update_filtered_tracks();
                Task::none()
            }

            Message::CreatePlaylistFromContext(target_name, is_artist) => {
                crate::db::create_playlist(target_name.clone());
                let matched_tracks: Vec<Track> = self
                    .all_tracks
                    .iter()
                    .filter(|t| {
                        if is_artist {
                            let a = if t.artist.trim().is_empty() {
                                "Unknown Artist"
                            } else {
                                &t.artist
                            };
                            a == target_name
                        } else {
                            let al = if t.album.trim().is_empty() {
                                "Unknown Album"
                            } else {
                                &t.album
                            };
                            al == target_name
                        }
                    })
                    .cloned()
                    .collect();
                for t in matched_tracks {
                    crate::db::add_to_playlist(target_name.clone(), t.path);
                }
                self.show_context_menu = None;
                self.update_filtered_tracks();
                Task::none()
            }

            Message::AddAlbumToPlaylist(album_name, playlist_name) => {
                let album_tracks: Vec<Track> = self
                    .all_tracks
                    .iter()
                    .filter(|t| t.album == album_name)
                    .cloned()
                    .collect();
                for t in album_tracks {
                    crate::db::add_to_playlist(playlist_name.clone(), t.path);
                }
                self.show_context_menu = None;
                self.update_filtered_tracks();
                Task::none()
            }

            Message::AddTracksToPlaylist(playlist_name, tracks) => {
                for t in tracks {
                    crate::db::add_to_playlist(playlist_name.clone(), t.path);
                }
                self.show_context_menu = None;
                self.update_filtered_tracks();
                Task::none()
            }

            Message::RemoveTrackFromPlaylist(playlist_name, track) => {
                crate::db::remove_from_playlist(playlist_name, track.path);
                self.show_context_menu = None;
                self.update_filtered_tracks();
                Task::none()
            }

            Message::CreatePlaylistWithTracks(playlist_name, tracks) => {
                crate::db::create_playlist(playlist_name.clone());
                for t in tracks {
                    crate::db::add_to_playlist(playlist_name.clone(), t.path);
                }
                self.show_context_menu = None;
                self.update_filtered_tracks();
                Task::none()
            }

            Message::ToggleRightPanelTab(tab) => {
                if self.right_panel_tab == Some(tab) {
                    self.right_panel_tab = None;
                } else {
                    self.right_panel_tab = Some(tab);
                }
                self.reset_lyrics_animation();
                crate::db::write(|db| db.right_panel_tab = self.right_panel_tab);
                Task::none()
            }

            Message::ToggleLyricsExpanded => {
                if self.lyrics_expanded {
                    self.lyrics_expanded = false;
                    self.dragging_lyrics_popup = false;
                } else {
                    self.right_panel_tab = Some(RightPanelTab::Lyrics);
                    self.lyrics_expanded = true;
                    self.lyrics_popup_width = (self.window_width - 80.0).max(640.0);
                    self.lyrics_popup_height = (self.window_height - 80.0).max(480.0);
                }
                self.reset_lyrics_animation();
                Task::none()
            }

            Message::LyricsPopupDragStart => {
                self.dragging_lyrics_popup = true;
                Task::none()
            }

            Message::LyricsPopupDragEnd => {
                self.dragging_lyrics_popup = false;
                Task::none()
            }

            Message::LyricsPopupResize(position) => {
                if self.dragging_lyrics_popup {
                    let center_x = self.window_width / 2.0;
                    let center_y = self.window_height / 2.0;
                    let max_width = (self.window_width - 80.0).max(420.0);
                    let max_height = (self.window_height - 80.0).max(320.0);
                    self.lyrics_popup_width =
                        ((position.x - center_x) * 2.0).clamp(420.0, max_width);
                    self.lyrics_popup_height =
                        ((position.y - center_y) * 2.0).clamp(320.0, max_height);
                }
                Task::none()
            }

            Message::OnlineQueryChanged(value) => {
                self.online_query = value;
                Task::none()
            }
            Message::OnlineImportChanged(value) => {
                self.online_import_query = value;
                Task::none()
            }
            Message::OnlineKindNext => {
                self.online_kind = self.online_kind.next();
                self.online_results.clear();
                self.online_collections.clear();
                self.online_selected = None;
                self.online_continuation = None;
                self.online_last_click = None;
                self.online_row_menu = None;
                self.online_mode = online::OnlineMode::Search;
                self.online_active_collection = None;
                self.online_status = format!("Searching {}.", self.online_kind.label());
                Task::none()
            }
            Message::OnlineSearch => self.online_search(),
            Message::OnlineSearchFirst {
                token,
                kind,
                query,
                page,
            } => {
                if !online::is_current_token(token, self.online_token) {
                    return Task::none();
                }
                self.online_mode = online::OnlineMode::Search;
                self.online_active_collection = None;
                self.online_results = page.tracks.clone();
                self.online_collections = page.collections.clone();
                self.online_continuation = page.continuation.clone();
                self.online_last_click = None;
                self.online_row_menu = None;
                self.show_webby_panel();
                self.online_selected = if self.online_results.is_empty() {
                    None
                } else {
                    Some(0)
                };
                self.online_status =
                    if self.online_results.is_empty() && self.online_collections.is_empty() {
                        "Searching…".into()
                    } else {
                        format!(
                            "{} · {} found, filling…",
                            kind.label(),
                            self.online_results.len().max(self.online_collections.len())
                        )
                    };
                self.online_search_deep(token, kind, query, page)
            }
            Message::OnlineSearchLoaded { token, page } => {
                if !online::is_current_token(token, self.online_token) {
                    return Task::none();
                }
                self.online_busy = false;
                self.online_mode = online::OnlineMode::Search;
                self.online_active_collection = None;
                self.online_results = page.tracks;
                self.online_collections = page.collections;
                self.online_continuation = page.continuation;
                self.online_last_click = None;
                self.online_row_menu = None;
                self.show_webby_panel();
                self.online_selected = match self.online_selected {
                    Some(index) if index < self.online_results.len() => Some(index),
                    _ if self.online_results.is_empty() => None,
                    _ => Some(0),
                };
                self.online_status =
                    if self.online_results.is_empty() && self.online_collections.is_empty() {
                        "No results. Try another query or search mode.".into()
                    } else {
                        format!(
                            "{} · {} result(s)",
                            self.online_kind.label(),
                            self.online_results.len().max(self.online_collections.len())
                        )
                    };
                Task::none()
            }
            Message::OnlineMore => self.online_more(),
            Message::OnlineMoreLoaded { token, page } => {
                if !online::is_current_token(token, self.online_token) {
                    return Task::none();
                }
                self.online_busy = false;
                self.online_last_click = None;
                self.online_row_menu = None;
                let previous_continuation = self.online_continuation.clone();
                let mut known: HashSet<String> = self
                    .online_results
                    .iter()
                    .map(|r| r.video_id.clone())
                    .collect();
                for track in page.tracks {
                    if known.insert(track.video_id.clone()) {
                        self.online_results.push(track);
                    }
                }
                self.online_continuation = page
                    .continuation
                    .filter(|token| Some(token) != previous_continuation.as_ref());
                self.online_status = format!("{} result(s)", self.online_results.len());
                Task::none()
            }
            Message::OnlineFailed { token, error } => {
                if !online::is_current_token(token, self.online_token) {
                    return Task::none();
                }
                self.online_busy = false;
                self.online_status = error.clone();
                self.push_toast("Webby failed", error.as_str(), ToastKind::Info);
                Task::none()
            }
            Message::OnlineSelect(index) => {
                let now = std::time::Instant::now();
                let double_click = matches!(
                    self.online_last_click,
                    Some((last_index, at))
                        if last_index == index && now.duration_since(at) < Duration::from_millis(350)
                );
                self.online_last_click = Some((index, now));
                self.online_row_menu = None;
                self.online_selected = self
                    .online_results
                    .get(index)
                    .map(|_| Some(index))
                    .unwrap_or(None);
                if double_click && self.online_selected == Some(index) {
                    self.online_prepare(online::OnlinePrepareIntent::Play, index)
                } else {
                    Task::none()
                }
            }
            Message::OnlineRowMenu(index) => {
                let next_menu = toggle_online_row_menu(self.online_row_menu, index);
                self.online_row_menu = next_menu;
                if next_menu == Some(index) {
                    self.online_selected = self.online_results.get(index).map(|_| index);
                }
                Task::none()
            }
            Message::OnlinePlaySelected(index) => {
                self.online_row_menu = None;
                self.online_selected = self.online_results.get(index).map(|_| index);
                self.online_prepare(online::OnlinePrepareIntent::Play, index)
            }
            Message::OnlinePlayNextSelected(index) => {
                self.online_row_menu = None;
                self.online_selected = self.online_results.get(index).map(|_| index);
                self.online_prepare(online::OnlinePrepareIntent::PlayNext, index)
            }
            Message::OnlineQueueSelected(index) => {
                self.online_row_menu = None;
                self.online_selected = self.online_results.get(index).map(|_| index);
                self.online_prepare(online::OnlinePrepareIntent::Queue, index)
            }
            Message::OnlineSaveSelected(index) => {
                self.online_row_menu = None;
                self.online_selected = self.online_results.get(index).map(|_| index);
                self.online_prepare(online::OnlinePrepareIntent::Save, index)
            }
            Message::OnlineDownloadSelected(index) => {
                self.online_row_menu = None;
                self.online_selected = self.online_results.get(index).map(|_| index);
                self.online_download(index)
            }
            Message::OnlineRadioSelected(index) => {
                if let Some(result) = self.online_results.get(index).cloned() {
                    self.online_row_menu = None;
                    self.online_selected = Some(index);
                    self.online_radio(result.video_id)
                } else {
                    Task::none()
                }
            }
            Message::OnlineArtistSelected(index) => {
                if let Some(result) = self.online_results.get(index).cloned() {
                    self.online_row_menu = None;
                    self.online_selected = Some(index);
                    self.online_artist(result.artist.clone())
                } else {
                    Task::none()
                }
            }
            Message::OnlineOpenCollection(collection) => {
                self.online_open_collection(collection.browse_id, collection.title)
            }
            Message::OnlineCollectionLoaded {
                token,
                title,
                tracks,
            } => {
                if !online::is_current_token(token, self.online_token) {
                    return Task::none();
                }
                self.online_busy = false;
                self.online_mode = online::OnlineMode::Collection;
                self.online_active_collection = Some(title.clone());
                self.online_results = tracks;
                self.online_collections.clear();
                self.online_continuation = None;
                self.online_last_click = None;
                self.online_row_menu = None;
                self.online_selected = if self.online_results.is_empty() {
                    None
                } else {
                    Some(0)
                };
                self.online_status = format!("{title} · {} track(s)", self.online_results.len());
                Task::none()
            }
            Message::OnlineImport => self.online_import(),
            Message::OnlineImported { token, tracks } => {
                if !online::is_current_token(token, self.online_token) {
                    return Task::none();
                }
                self.online_busy = false;
                self.online_mode = online::OnlineMode::Collection;
                self.online_active_collection = Some("Imported".into());
                self.online_results = tracks;
                self.online_last_click = None;
                self.online_row_menu = None;
                self.online_selected = if self.online_results.is_empty() {
                    None
                } else {
                    Some(0)
                };
                self.online_status = format!("Imported {} track(s)", self.online_results.len());
                Task::none()
            }
            Message::OnlineHistory => {
                self.online_mode = online::OnlineMode::History;
                self.online_results = self.online_history.clone();
                self.online_collections.clear();
                self.online_last_click = None;
                self.online_row_menu = None;
                self.show_webby_panel();
                self.online_selected = if self.online_results.is_empty() {
                    None
                } else {
                    Some(0)
                };
                self.online_active_collection = Some("History".into());
                self.online_status =
                    format!("{} Webby track(s) in history", self.online_results.len());
                Task::none()
            }
            Message::OnlineClear => {
                self.clear_online_history();
                let cleared_history = self.online_status == "Webby history cleared.";
                self.online_query.clear();
                self.online_import_query.clear();
                self.online_results.clear();
                self.online_collections.clear();
                self.online_continuation = None;
                self.online_last_click = None;
                self.online_row_menu = None;
                self.online_selected = None;
                self.online_active_collection = None;
                self.online_mode = online::OnlineMode::Search;
                self.online_status = if cleared_history {
                    "Webby history cleared.".into()
                } else {
                    "Ready.".into()
                };
                Task::none()
            }
            Message::OnlinePrepareFinished {
                token,
                intent,
                result,
            } => {
                // A newer search may have overtaken this task; clear our own
                // spinner before the token check so it can never stick on.
                if self.online_preparing == Some(token) {
                    self.online_preparing = None;
                }
                if !online::is_current_token(token, self.online_token) {
                    return Task::none();
                }
                self.online_busy = false;
                let (source, first, tracks) = match result {
                    Ok(payload) => payload,
                    Err(error) => {
                        self.online_status = error.clone();
                        self.push_toast(
                            "Could not prepare online audio",
                            error.as_str(),
                            ToastKind::Info,
                        );
                        return Task::none();
                    }
                };
                self.remember_webby_tracks(&tracks);
                match intent {
                    online::OnlinePrepareIntent::Play => {
                        self.queue = tracks;
                        self.set_playing_context_from_current_view();
                        self.online_status = format!("Playing {}", first.title);
                        self.record_online_history(&source);
                        let play = self.play_track_internal(first);
                        let prefetch = self.online_prefetch();
                        return Task::batch([play, prefetch]);
                    }
                    online::OnlinePrepareIntent::PlayNext => {
                        let at = self
                            .current_track
                            .as_ref()
                            .and_then(|ct| self.queue.iter().position(|t| t.id == ct.id))
                            .map(|idx| idx + 1)
                            .unwrap_or(0);
                        for track in tracks.into_iter().rev() {
                            self.queue.insert(at.min(self.queue.len()), track);
                        }
                        self.persist_online_queue();
                        self.push_toast("Playing next", first.title.as_str(), ToastKind::Info);
                    }
                    online::OnlinePrepareIntent::Queue => {
                        self.queue.extend(tracks);
                        self.persist_online_queue();
                        self.push_toast("Added to queue", first.title.as_str(), ToastKind::Info);
                    }
                    online::OnlinePrepareIntent::Save => {
                        crate::db::create_playlist("Webby".into());
                        for track in &tracks {
                            crate::db::add_to_playlist("Webby".into(), track.path.clone());
                        }
                        self.push_toast("Saved to Webby", first.title.as_str(), ToastKind::Info);
                    }
                }
                self.record_online_history(&source);
                Task::none()
            }
            Message::OnlinePrefetchFinished { token, tracks } => {
                if !online::is_current_token(token, self.online_token) {
                    return Task::none();
                }
                self.remember_webby_tracks(&tracks);
                let mut added = false;
                for track in tracks {
                    if let Some(queued) = self.queue.iter_mut().find(|t| t.id == track.id) {
                        if queued.cover_data.is_none() {
                            queued.cover_data = track.cover_data.clone();
                        }
                    } else {
                        self.queue.push(track);
                        added = true;
                    }
                }
                if added {
                    self.persist_online_queue();
                    self.preload_next();
                }
                Task::none()
            }
            Message::OnlineDownloadFinished { token, result } => {
                if self
                    .online_downloading
                    .as_ref()
                    .is_some_and(|(t, _)| *t == token)
                {
                    self.online_downloading = None;
                }
                if !online::is_current_token(token, self.online_token) {
                    return Task::none();
                }
                self.online_busy = false;
                let mut tasks = Vec::new();
                match result {
                    Ok(downloaded) => {
                        self.online_status = format!("Saved to {}", downloaded.path.display());
                        let label = if downloaded.artist.is_empty() {
                            downloaded.title.clone()
                        } else if downloaded.album.is_empty() || downloaded.album == "Webby" {
                            format!("{} — {}", downloaded.artist, downloaded.title)
                        } else {
                            format!(
                                "{} — {} ({})",
                                downloaded.artist, downloaded.title, downloaded.album
                            )
                        };
                        self.push_toast("Download complete", &label, ToastKind::Info);
                        // The file now behaves like any other library track:
                        // scan it so like, shuffle, queue, MPRIS and the tag
                        // editor all see the same audio file.
                        crate::library::watcher::suppress_for(10);
                        tasks.push(Task::done(Message::RescanLibrary));
                    }
                    Err(error) => {
                        self.online_status = error.clone();
                        self.push_toast("Download failed", error.as_str(), ToastKind::ThemeError);
                    }
                }
                Task::batch(tasks)
            }

            Message::EqToggled(enabled) => {
                self.equalizer.enabled = enabled;
                self.commit_equalizer();
                Task::none()
            }

            Message::EqBandChanged(band, gain) => {
                if let Some(slot) = self.equalizer.bands_db.get_mut(band) {
                    *slot = gain.clamp(crate::audio::eq::GAIN_MIN, crate::audio::eq::GAIN_MAX);
                }
                self.commit_equalizer();
                Task::none()
            }

            Message::EqPreampChanged(preamp) => {
                self.equalizer.preamp_db =
                    preamp.clamp(crate::audio::eq::PREAMP_MIN, crate::audio::eq::PREAMP_MAX);
                self.commit_equalizer();
                Task::none()
            }

            Message::EqPresetSelected(name) => {
                crate::audio::eq::apply_preset(&mut self.equalizer, &name);
                self.commit_equalizer();
                Task::none()
            }

            Message::EqReset => {
                self.equalizer.bands_db = [0.0; crate::audio::eq::BAND_COUNT];
                self.equalizer.preamp_db = 0.0;
                self.commit_equalizer();
                Task::none()
            }

            Message::SelectVisualizerMode(mode) => {
                self.visualizer_mode = mode % 9;
                let mut cfg = crate::config::get();
                cfg.visualizer_mode = self.visualizer_mode;
                crate::config::save(cfg);
                Task::none()
            }

            Message::SelectRandomVisualizerMode => {
                use rand::Rng;
                let mut rng = rand::thread_rng();
                let next_mode = loop {
                    let r = rng.gen_range(0..9);
                    if r != self.visualizer_mode {
                        break r;
                    }
                };
                self.visualizer_mode = next_mode;
                let mut cfg = crate::config::get();
                cfg.visualizer_mode = self.visualizer_mode;
                crate::config::save(cfg);
                Task::none()
            }

            Message::ToggleSongSearch => {
                self.show_song_search = !self.show_song_search;
                if !self.show_song_search {
                    self.search_query.clear();
                    self.update_filtered_tracks();
                    Task::none()
                } else {
                    iced::widget::text_input::focus(iced::widget::text_input::Id::new(
                        "song_search_input",
                    ))
                }
            }

            Message::ToggleSidebarSearch => {
                self.show_sidebar_search = !self.show_sidebar_search;
                if !self.show_sidebar_search {
                    self.sidebar_search.clear();
                    self.update_filtered_tracks();
                    Task::none()
                } else {
                    iced::widget::text_input::focus(iced::widget::text_input::Id::new(
                        "sidebar_search_input",
                    ))
                }
            }

            Message::HoverSidebarSearch(hovered) => {
                self.is_hovering_sidebar_search = hovered;
                Task::none()
            }

            Message::GlobalCursorMoved(pos) => {
                self.cursor_position = pos;
                Task::none()
            }

            Message::GlobalClick => {
                if self.show_song_search && self.search_query.is_empty() {
                    let search_left = self.sidebar_width.round() + 64.0;
                    let search_right = search_left + 360.0;
                    let search_bottom = self.window_height - 12.0;
                    let search_top = search_bottom - 44.0;

                    let px = self.cursor_position.x;
                    let py = self.cursor_position.y;
                    let clicked_inside_search = px >= search_left
                        && px <= search_right
                        && py >= search_top
                        && py <= search_bottom;
                    if !clicked_inside_search {
                        self.show_song_search = false;
                        self.search_query.clear();
                        self.update_filtered_tracks();
                    }
                }

                Task::none()
            }

            Message::DismissNotification(id) => {
                self.active_notifications.retain(|n| n.id != id);
                Task::none()
            }

            Message::ToastClicked(id) => {
                let kind = self
                    .active_notifications
                    .iter()
                    .find(|n| n.id == id)
                    .map(|n| n.kind);
                self.active_notifications.retain(|n| n.id != id);
                if let Some(kind) = kind {
                    match kind {
                        ToastKind::LadderClimb | ToastKind::EnteredTop10 => {
                            let breakdown = crate::stats::get_period_breakdown(4, &self.all_tracks);
                            self.show_period_breakdown = Some(breakdown);
                            self.breakdown_period_idx = 4;
                            self.stats_modal_tab = StatsModalTab::Leaderboard;
                            self.recalculate_achievements_items();
                        }
                        ToastKind::Info => {}
                        ToastKind::Achievement => {
                            let breakdown = crate::stats::get_period_breakdown(0, &self.all_tracks);
                            self.show_period_breakdown = Some(breakdown);
                            self.breakdown_period_idx = 0;
                            self.stats_modal_tab = StatsModalTab::Achievements;
                            self.recalculate_achievements_items();
                        }
                        ToastKind::ThemeError => {
                            // Theme errors have no drill-down
                        }
                    }
                }
                Task::none()
            }

            Message::ShowPeriodBreakdown(period_idx) => {
                let breakdown = crate::stats::get_period_breakdown(period_idx, &self.all_tracks);
                self.show_period_breakdown = Some(breakdown);
                self.breakdown_period_idx = period_idx;
                self.recalculate_achievements_items();
                Task::none()
            }

            Message::ClosePeriodBreakdown => {
                self.mark_all_time_changes_viewed();
                self.show_period_breakdown = None;
                self.breakdown_song_view = None;
                self.achievements_cover_cache.lock().unwrap().clear();
                Task::none()
            }

            Message::CloseBreakdownSongView => {
                self.breakdown_song_view = None;
                Task::none()
            }

            Message::SelectStatsModalTab(tab) => {
                self.stats_modal_tab = tab;
                self.achievements_offset = 0;
                self.achievements_search_query.clear();
                if tab == StatsModalTab::Achievements {
                    self.recalculate_achievements_items();
                }
                Task::none()
            }

            Message::SelectAchievementsSubTab(sub_tab) => {
                self.achievements_sub_tab = sub_tab;
                self.achievements_offset = 0;
                self.achievements_search_query.clear();
                self.recalculate_achievements_items();
                Task::none()
            }

            Message::SelectAchievementsSort(sort) => {
                self.achievements_sort = sort;
                self.achievements_offset = 0;
                self.recalculate_achievements_items();
                Task::none()
            }

            Message::ShowMoreAchievements => {
                self.achievements_offset += 5;
                Task::none()
            }

            Message::ShowPreviousAchievements => {
                self.achievements_offset = self.achievements_offset.saturating_sub(5);
                Task::none()
            }

            Message::AchievementsSearchChanged(query) => {
                self.achievements_search_query = query;
                self.achievements_offset = 0;
                self.recalculate_achievements_items();
                Task::none()
            }

            Message::Noop => Task::none(),

            Message::SpinnerTick => {
                self.spinner_frame = self.spinner_frame.wrapping_add(1);
                Task::none()
            }

            Message::SelectArtistFromBreakdown(artist) => {
                self.breakdown_song_view = Some(("Artist".to_string(), artist));
                Task::none()
            }

            Message::SelectAlbumFromBreakdown(album) => {
                self.breakdown_song_view = Some(("Album".to_string(), album));
                Task::none()
            }

            Message::SelectGenreFromBreakdown(genre) => {
                self.breakdown_song_view = Some(("Genre".to_string(), genre));
                Task::none()
            }

            Message::SelectTagEditorTab(tab) => {
                if let Some(ref mut state) = self.show_tag_editor {
                    state.active_tab = tab;
                }
                Task::none()
            }

            Message::UpdateTagFieldLyrics(val) => {
                if let Some(ref mut state) = self.show_tag_editor {
                    state.lyrics_content.perform(val);
                    state.apply_lyrics = true;
                    state.is_saved = false;
                    state.just_saved.remove("lyrics");
                }
                Task::none()
            }

            Message::ToggleTagFieldApplyLyrics(val) => {
                if let Some(ref mut state) = self.show_tag_editor {
                    state.apply_lyrics = val;
                    state.is_saved = false;
                    if !val {
                        state.just_saved.remove("lyrics");
                    }
                }
                Task::none()
            }

            Message::ChangePendingLyricOffset(offset) => {
                if let Some(ref mut state) = self.show_tag_editor {
                    state.pending_offset += offset;
                    state.is_saved = false;
                }
                Task::none()
            }

            Message::ApplyPendingLyricOffset => {
                if let Some(ref mut state) = self.show_tag_editor {
                    let current_text = state.lyrics_content.text();
                    let new_text = crate::ui::lyrics_shift::shift_lrc_timestamps(
                        &current_text,
                        state.pending_offset,
                    );
                    state.lyrics_content = iced::widget::text_editor::Content::with_text(&new_text);
                    state.apply_lyrics = true;
                    state.pending_offset = 0.0;
                }
                Task::none()
            }

            Message::ResetPendingLyricOffset => {
                if let Some(ref mut state) = self.show_tag_editor {
                    state.pending_offset = 0.0;
                }
                Task::none()
            }

            Message::SearchLyricsOnline => {
                if let Some(ref state) = self.show_tag_editor {
                    let artist = state.artist.trim();
                    let album = state.album.trim();
                    let title = state.title.trim();

                    let mut query_parts = Vec::new();
                    if !artist.is_empty() {
                        query_parts.push(artist);
                    }
                    if !album.is_empty() {
                        query_parts.push(album);
                    }
                    if !title.is_empty() {
                        query_parts.push(title);
                    }

                    if !query_parts.is_empty() {
                        let query = query_parts.join(" ");
                        let mut encoded = String::new();
                        for c in query.chars() {
                            match c {
                                ' ' => encoded.push_str("%20"),
                                'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' | '.' | '~' => {
                                    encoded.push(c)
                                }
                                _ => {
                                    encoded.push_str(&format!("%{:02X}", c as u32));
                                }
                            }
                        }
                        let url = format!("https://lrclib.net/search/{}", encoded);
                        open_url(&url);
                    } else {
                        open_url("https://lrclib.net");
                    }
                }
                Task::none()
            }

            Message::OpenSettings => {
                let cfg = crate::config::get();
                self.show_settings = Some(SettingsState {
                    music_dir: String::new(),
                    music_dirs: cfg
                        .music_paths()
                        .iter()
                        .map(|p| p.to_string_lossy().to_string())
                        .collect(),
                    watch_library: cfg.watch_library,
                    language: cfg.language.clone(),
                    seek_step: cfg.seek_step.to_string(),
                    volume_step: cfg.volume_step,
                    font_scale: self.font_scale,
                    initial_volume: cfg.volume,
                    playback_defaults: cfg.playback_defaults.clone(),
                    auto_scan: cfg.auto_scan.clone(),
                    theme_source: cfg.theme_source,
                    theme_preset: cfg.theme_preset,
                    custom_theme: cfg.custom_theme.unwrap_or_default(),
                    custom_validation_errors: std::collections::HashMap::new(),
                    confirm_save_anyway: false,
                    selected_tab: SettingsTab::Library,
                    color_picker_token: None,
                    color_picker_r: 0.0,
                    color_picker_g: 0.0,
                    color_picker_b: 0.0,
                    show_achievements_in_ui: cfg.show_achievements_in_ui,
                    show_toasts: cfg.show_toasts,
                    visualizer_sensitivity: cfg.visualizer_sensitivity,
                    ghost_trail_length: cfg.ghost_trail_length,
                    ghost_decay: cfg.ghost_decay,
                    color_shift_speed: cfg.color_shift_speed,
                    spectrograph_bar_count: cfg.spectrograph_bar_count,
                    selected_visualizer_settings_mode: cfg.visualizer_mode,
                    visualizer_bg_mode: cfg.visualizer_bg_mode,
                    visualizer_bg_color: cfg.visualizer_bg_color.clone(),
                    aurora_preset: cfg.aurora_preset,
                    depth_warp_speed: cfg.depth_warp_speed,
                    kaleidoscope_axes: cfg.kaleidoscope_axes,
                    crossfade_secs: cfg.crossfade_secs,
                    replaygain: cfg.replaygain,
                    ytdlp_path: cfg.ytdlp_path.clone(),
                    online_audio_format: cfg.online_audio_format.clone(),
                    online_search_limit: cfg.online_search_limit.to_string(),
                    online_download_dir: cfg.online_download_dir.clone(),
                    online_cache_files: cfg.online_cache_files.to_string(),
                    online_popular_first: cfg.online_popular_first,
                });
                Task::none()
            }

            Message::CloseSettings => {
                self.show_settings = None;
                let original_palette = crate::ui::theme::load_palette_from_config();
                crate::ui::theme::apply_palette(original_palette);
                self.iced_theme = build_iced_theme();
                Task::none()
            }

            Message::SettingsMusicDirChanged(val) => {
                if let Some(ref mut state) = self.show_settings {
                    state.music_dir = val;
                }
                Task::none()
            }

            Message::SettingsLanguageChanged(val) => {
                if let Some(ref mut state) = self.show_settings {
                    state.language = val;
                }
                Task::none()
            }

            Message::SettingsSeekStepChanged(val) => {
                if let Some(ref mut state) = self.show_settings {
                    state.seek_step = val;
                }
                Task::none()
            }

            Message::SettingsVolumeStepChanged(val) => {
                if let Some(ref mut state) = self.show_settings {
                    state.volume_step = val;
                }
                Task::none()
            }

            Message::SettingsFontScaleChanged(val) => {
                if let Some(ref mut state) = self.show_settings {
                    state.font_scale = val;
                    self.font_scale = val;
                }
                Task::none()
            }

            Message::SettingsShowAchievementsInUiChanged(val) => {
                if let Some(ref mut state) = self.show_settings {
                    state.show_achievements_in_ui = val;
                }
                Task::none()
            }

            Message::SettingsShowToastsChanged(val) => {
                if let Some(ref mut state) = self.show_settings {
                    state.show_toasts = val;
                }
                Task::none()
            }

            Message::SettingsSave => {
                if let Some(ref mut state) = self.show_settings {
                    // Don't save if there are validation errors in hex codes
                    if state.theme_source == "Custom" && !state.custom_validation_errors.is_empty()
                    {
                        return Task::none();
                    }

                    // Contrast warnings
                    if state.theme_source == "Custom" {
                        let warnings =
                            crate::ui::theme::check_custom_contrast_warnings(&state.custom_theme);
                        if !warnings.is_empty() && !state.confirm_save_anyway {
                            state.confirm_save_anyway = true;
                            return Task::none();
                        }
                    }

                    let mut cfg = crate::config::get();
                    let old_roots = cfg.music_paths();

                    cfg.set_music_paths(state.music_dirs.clone());
                    cfg.watch_library = state.watch_library;
                    cfg.language = state.language.clone();
                    if let Ok(seek) = state.seek_step.trim().parse::<u64>() {
                        cfg.seek_step = seek;
                    }
                    cfg.volume_step = state.volume_step;
                    cfg.font_scale = Some(state.font_scale);
                    cfg.volume = state.initial_volume;
                    cfg.playback_defaults = state.playback_defaults.clone();
                    cfg.auto_scan = state.auto_scan.clone();
                    cfg.show_achievements_in_ui = state.show_achievements_in_ui;
                    cfg.show_toasts = state.show_toasts;
                    cfg.visualizer_sensitivity = state.visualizer_sensitivity;
                    cfg.ghost_trail_length = state.ghost_trail_length;
                    cfg.ghost_decay = state.ghost_decay;
                    cfg.color_shift_speed = state.color_shift_speed;
                    cfg.spectrograph_bar_count = state.spectrograph_bar_count;
                    cfg.visualizer_bg_mode = state.visualizer_bg_mode;
                    cfg.visualizer_bg_color = state.visualizer_bg_color.clone();
                    cfg.aurora_preset = state.aurora_preset;
                    cfg.depth_warp_speed = state.depth_warp_speed;
                    cfg.kaleidoscope_axes = state.kaleidoscope_axes;
                    cfg.crossfade_secs = state.crossfade_secs;
                    cfg.replaygain = state.replaygain;
                    cfg.ytdlp_path = state.ytdlp_path.trim().to_string();
                    if cfg.ytdlp_path.is_empty() {
                        cfg.ytdlp_path = "yt-dlp".into();
                    }
                    cfg.online_audio_format = state.online_audio_format.trim().to_string();
                    if cfg.online_audio_format.is_empty() {
                        cfg.online_audio_format = "bestaudio/best".into();
                    }
                    cfg.online_search_limit = state
                        .online_search_limit
                        .trim()
                        .parse()
                        .unwrap_or(200)
                        .clamp(1, 200);
                    cfg.online_download_dir = state.online_download_dir.trim().to_string();
                    if cfg.online_download_dir.is_empty() {
                        cfg.online_download_dir = "~/Music/Online".into();
                    }
                    cfg.online_cache_files = state
                        .online_cache_files
                        .trim()
                        .parse()
                        .unwrap_or(40)
                        .clamp(5, 500);
                    cfg.online_popular_first = state.online_popular_first;

                    self.visualizer_sensitivity = state.visualizer_sensitivity;
                    self.ghost_trail_length = state.ghost_trail_length;
                    self.ghost_decay = state.ghost_decay;
                    self.color_shift_speed = state.color_shift_speed;
                    self.spectrograph_bar_count = state.spectrograph_bar_count;
                    self.visualizer_bg_mode = state.visualizer_bg_mode;
                    self.visualizer_bg_color = state.visualizer_bg_color.clone();
                    self.aurora_preset = state.aurora_preset;
                    self.depth_warp_speed = state.depth_warp_speed;
                    self.kaleidoscope_axes = state.kaleidoscope_axes;

                    cfg.theme_source = state.theme_source.clone();
                    cfg.theme_preset = state.theme_preset.clone();
                    cfg.custom_theme = Some(state.custom_theme.clone());

                    crate::config::save(cfg.clone());

                    // Reload active theme
                    let active_palette = crate::ui::theme::load_palette_from_config();
                    crate::ui::theme::apply_palette(active_palette);
                    self.iced_theme = build_iced_theme();
                    self.loaded_theme_name = if cfg.theme_source == "System" {
                        crate::ui::theme::read_current_theme_name()
                    } else {
                        String::new()
                    };

                    // Reload strings/locale
                    self.strings = crate::locale::get();

                    self.show_settings = None;

                    // Rebuild the watcher so it tracks the new root list.
                    self.watcher = if cfg.watch_library {
                        crate::library::watcher::LibraryWatcher::spawn(
                            cfg.music_paths(),
                            self.watch_tx.clone(),
                        )
                    } else {
                        None
                    };

                    if cfg.music_paths() != old_roots {
                        self.is_scanning = true;
                        self.show_scan_indicator = true;
                        let new_roots = cfg.music_paths();
                        return Task::perform(
                            async move {
                                tokio::task::spawn_blocking(move || scan_roots(&new_roots))
                                    .await
                                    .unwrap_or_default()
                            },
                            Message::LibraryScanned,
                        );
                    }
                }
                Task::none()
            }

            Message::SettingsThemeSourceChanged(val) => {
                if let Some(ref mut state) = self.show_settings {
                    state.theme_source = val.clone();
                    state.confirm_save_anyway = false;

                    let preview_palette = match val.as_str() {
                        "Preset" => crate::ui::theme::get_preset_palette(&state.theme_preset)
                            .unwrap_or_else(|| crate::ui::theme::Palette::default_lavender()),
                        "Custom" => {
                            let current_palette = crate::ui::theme::load_palette_from_config();
                            crate::ui::theme::Palette {
                                base: crate::ui::theme::hex_to_color(&state.custom_theme.base)
                                    .unwrap_or(current_palette.base),
                                mantle: crate::ui::theme::hex_to_color(&state.custom_theme.mantle)
                                    .unwrap_or(current_palette.mantle),
                                surface0: crate::ui::theme::hex_to_color(
                                    &state.custom_theme.surface0,
                                )
                                .unwrap_or(current_palette.surface0),
                                overlay0: crate::ui::theme::hex_to_color(
                                    &state.custom_theme.overlay0,
                                )
                                .unwrap_or(current_palette.overlay0),
                                text: crate::ui::theme::hex_to_color(&state.custom_theme.text)
                                    .unwrap_or(current_palette.text),
                                subtext: crate::ui::theme::hex_to_color(
                                    &state.custom_theme.subtext,
                                )
                                .unwrap_or(current_palette.subtext),
                                accent: crate::ui::theme::hex_to_color(&state.custom_theme.accent)
                                    .unwrap_or(current_palette.accent),
                                green: crate::ui::theme::hex_to_color(&state.custom_theme.green)
                                    .unwrap_or(current_palette.green),
                                red: crate::ui::theme::hex_to_color(&state.custom_theme.red)
                                    .unwrap_or(current_palette.red),
                                yellow: crate::ui::theme::hex_to_color(&state.custom_theme.yellow)
                                    .unwrap_or(current_palette.yellow),
                                blue: crate::ui::theme::hex_to_color(&state.custom_theme.blue)
                                    .unwrap_or(current_palette.blue),
                            }
                        }
                        _ => crate::ui::theme::load_palette_from_config(),
                    };
                    crate::ui::theme::apply_palette(preview_palette);
                    self.iced_theme = build_iced_theme();
                }
                Task::none()
            }

            Message::SettingsThemePresetChanged(val) => {
                if let Some(ref mut state) = self.show_settings {
                    state.theme_preset = val.clone();
                    state.confirm_save_anyway = false;

                    if let Some(preset) = crate::ui::theme::get_preset_palette(&val) {
                        crate::ui::theme::apply_palette(preset);
                        self.iced_theme = build_iced_theme();
                    }
                }
                Task::none()
            }

            Message::SettingsCustomColorChanged(token, val) => {
                if let Some(ref mut state) = self.show_settings {
                    match token.as_str() {
                        "base" => state.custom_theme.base = val.clone(),
                        "text" => state.custom_theme.text = val.clone(),
                        "accent" => state.custom_theme.accent = val.clone(),
                        "green" => state.custom_theme.green = val.clone(),
                        "red" => state.custom_theme.red = val.clone(),
                        "yellow" => state.custom_theme.yellow = val.clone(),
                        "blue" => state.custom_theme.blue = val.clone(),
                        _ => {}
                    }
                    state.confirm_save_anyway = false;

                    let is_valid = crate::ui::theme::hex_to_color(&val).is_some();
                    if is_valid {
                        state.custom_validation_errors.remove(&token);
                    } else {
                        state
                            .custom_validation_errors
                            .insert(token.clone(), "Invalid hex (format: #RRGGBB)".to_string());
                    }

                    if is_valid && (token == "base" || token == "text") {
                        if let (Some(base_col), Some(text_col)) = (
                            crate::ui::theme::hex_to_color(&state.custom_theme.base),
                            crate::ui::theme::hex_to_color(&state.custom_theme.text),
                        ) {
                            let is_dark = crate::ui::theme::luminance(base_col) < 0.5;
                            let mantle_col = crate::ui::theme::derive_mantle(base_col, is_dark);
                            let surface0_col = crate::ui::theme::derive_surface0(base_col, is_dark);
                            let overlay0_col = crate::ui::theme::derive_overlay0(base_col, is_dark);
                            let subtext_col = crate::ui::theme::derive_subtext(text_col, is_dark);

                            state.custom_theme.mantle = format!(
                                "#{:02x}{:02x}{:02x}",
                                (mantle_col.r * 255.0) as u8,
                                (mantle_col.g * 255.0) as u8,
                                (mantle_col.b * 255.0) as u8
                            );
                            state.custom_theme.surface0 = format!(
                                "#{:02x}{:02x}{:02x}",
                                (surface0_col.r * 255.0) as u8,
                                (surface0_col.g * 255.0) as u8,
                                (surface0_col.b * 255.0) as u8
                            );
                            state.custom_theme.overlay0 = format!(
                                "#{:02x}{:02x}{:02x}",
                                (overlay0_col.r * 255.0) as u8,
                                (overlay0_col.g * 255.0) as u8,
                                (overlay0_col.b * 255.0) as u8
                            );
                            state.custom_theme.subtext = format!(
                                "#{:02x}{:02x}{:02x}",
                                (subtext_col.r * 255.0) as u8,
                                (subtext_col.g * 255.0) as u8,
                                (subtext_col.b * 255.0) as u8
                            );
                        }
                    }

                    if state.custom_validation_errors.is_empty() {
                        let current_palette = crate::ui::theme::load_palette_from_config();
                        let preview_palette = crate::ui::theme::Palette {
                            base: crate::ui::theme::hex_to_color(&state.custom_theme.base)
                                .unwrap_or(current_palette.base),
                            mantle: crate::ui::theme::hex_to_color(&state.custom_theme.mantle)
                                .unwrap_or(current_palette.mantle),
                            surface0: crate::ui::theme::hex_to_color(&state.custom_theme.surface0)
                                .unwrap_or(current_palette.surface0),
                            overlay0: crate::ui::theme::hex_to_color(&state.custom_theme.overlay0)
                                .unwrap_or(current_palette.overlay0),
                            text: crate::ui::theme::hex_to_color(&state.custom_theme.text)
                                .unwrap_or(current_palette.text),
                            subtext: crate::ui::theme::hex_to_color(&state.custom_theme.subtext)
                                .unwrap_or(current_palette.subtext),
                            accent: crate::ui::theme::hex_to_color(&state.custom_theme.accent)
                                .unwrap_or(current_palette.accent),
                            green: crate::ui::theme::hex_to_color(&state.custom_theme.green)
                                .unwrap_or(current_palette.green),
                            red: crate::ui::theme::hex_to_color(&state.custom_theme.red)
                                .unwrap_or(current_palette.red),
                            yellow: crate::ui::theme::hex_to_color(&state.custom_theme.yellow)
                                .unwrap_or(current_palette.yellow),
                            blue: crate::ui::theme::hex_to_color(&state.custom_theme.blue)
                                .unwrap_or(current_palette.blue),
                        };
                        crate::ui::theme::apply_palette(preview_palette);
                        self.iced_theme = build_iced_theme();
                    }
                }
                Task::none()
            }

            Message::SettingsColorPickerToggle(token) => {
                if let Some(ref mut state) = self.show_settings {
                    if state.color_picker_token.as_deref() == Some(&token) {
                        state.color_picker_token = None;
                    } else {
                        let hex = match token.as_str() {
                            "base" => &state.custom_theme.base,
                            "text" => &state.custom_theme.text,
                            "accent" => &state.custom_theme.accent,
                            "green" => &state.custom_theme.green,
                            "red" => &state.custom_theme.red,
                            "yellow" => &state.custom_theme.yellow,
                            "blue" => &state.custom_theme.blue,
                            "visualizer_bg" => &state.visualizer_bg_color,
                            _ => "#000000",
                        };
                        let clean = hex.trim_start_matches('#');
                        if clean.len() >= 6 {
                            state.color_picker_r =
                                u8::from_str_radix(&clean[0..2], 16).unwrap_or(0) as f32;
                            state.color_picker_g =
                                u8::from_str_radix(&clean[2..4], 16).unwrap_or(0) as f32;
                            state.color_picker_b =
                                u8::from_str_radix(&clean[4..6], 16).unwrap_or(0) as f32;
                        }
                        state.color_picker_token = Some(token);
                    }
                }
                Task::none()
            }

            Message::SettingsCustomColorChanged(token, val) => {
                if let Some(ref mut state) = self.show_settings {
                    if token == "visualizer_bg" {
                        state.visualizer_bg_color = val;
                    } else {
                        state.confirm_save_anyway = false;
                        match token.as_str() {
                            "base" => state.custom_theme.base = val,
                            "text" => state.custom_theme.text = val,
                            "accent" => state.custom_theme.accent = val,
                            "green" => state.custom_theme.green = val,
                            "red" => state.custom_theme.red = val,
                            "yellow" => state.custom_theme.yellow = val,
                            "blue" => state.custom_theme.blue = val,
                            _ => {}
                        }
                    }
                }
                Task::none()
            }

            Message::SettingsColorPickerRChanged(val) => {
                let result = self
                    .show_settings
                    .as_mut()
                    .map(|state| {
                        state.color_picker_r = val;
                        state.color_picker_token.clone().map(|t| {
                            let hex = format!(
                                "#{:02x}{:02x}{:02x}",
                                state.color_picker_r.round() as u8,
                                state.color_picker_g.round() as u8,
                                state.color_picker_b.round() as u8
                            );
                            (t, hex)
                        })
                    })
                    .flatten();
                if let Some((token, hex)) = result {
                    Task::perform(async move { (token, hex) }, |(t, h)| {
                        Message::SettingsCustomColorChanged(t, h)
                    })
                } else {
                    Task::none()
                }
            }

            Message::SettingsColorPickerGChanged(val) => {
                let result = self
                    .show_settings
                    .as_mut()
                    .map(|state| {
                        state.color_picker_g = val;
                        state.color_picker_token.clone().map(|t| {
                            let hex = format!(
                                "#{:02x}{:02x}{:02x}",
                                state.color_picker_r.round() as u8,
                                state.color_picker_g.round() as u8,
                                state.color_picker_b.round() as u8
                            );
                            (t, hex)
                        })
                    })
                    .flatten();
                if let Some((token, hex)) = result {
                    Task::perform(async move { (token, hex) }, |(t, h)| {
                        Message::SettingsCustomColorChanged(t, h)
                    })
                } else {
                    Task::none()
                }
            }

            Message::SettingsColorPickerBChanged(val) => {
                let result = self
                    .show_settings
                    .as_mut()
                    .map(|state| {
                        state.color_picker_b = val;
                        state.color_picker_token.clone().map(|t| {
                            let hex = format!(
                                "#{:02x}{:02x}{:02x}",
                                state.color_picker_r.round() as u8,
                                state.color_picker_g.round() as u8,
                                state.color_picker_b.round() as u8
                            );
                            (t, hex)
                        })
                    })
                    .flatten();
                if let Some((token, hex)) = result {
                    Task::perform(async move { (token, hex) }, |(t, h)| {
                        Message::SettingsCustomColorChanged(t, h)
                    })
                } else {
                    Task::none()
                }
            }

            Message::SettingsTabChanged(tab) => {
                if let Some(ref mut state) = self.show_settings {
                    state.selected_tab = tab;
                }
                Task::none()
            }

            Message::SettingsInitialVolumeChanged(val) => {
                if let Some(ref mut state) = self.show_settings {
                    state.initial_volume = val.clamp(0.0, 1.0);
                }
                Task::none()
            }

            Message::SettingsVisualizerSensitivityChanged(val) => {
                if let Some(ref mut state) = self.show_settings {
                    state.visualizer_sensitivity = val;
                }
                Task::none()
            }

            Message::SettingsGhostTrailLengthChanged(val) => {
                if let Some(ref mut state) = self.show_settings {
                    state.ghost_trail_length = val;
                }
                Task::none()
            }

            Message::SettingsGhostDecayChanged(val) => {
                if let Some(ref mut state) = self.show_settings {
                    state.ghost_decay = val;
                }
                Task::none()
            }

            Message::SettingsColorShiftSpeedChanged(val) => {
                if let Some(ref mut state) = self.show_settings {
                    state.color_shift_speed = val;
                }
                Task::none()
            }

            Message::SettingsSpectrographBarCountChanged(val) => {
                if let Some(ref mut state) = self.show_settings {
                    state.spectrograph_bar_count = val;
                }
                Task::none()
            }

            Message::SettingsVisualizerSettingsModeSelected(idx) => {
                if let Some(ref mut state) = self.show_settings {
                    state.selected_visualizer_settings_mode = idx;
                }
                Task::none()
            }

            Message::SettingsVisualizerBgModeChanged(val) => {
                if let Some(ref mut state) = self.show_settings {
                    state.visualizer_bg_mode = val;
                }
                Task::none()
            }

            Message::SettingsVisualizerBgColorChanged(val) => {
                if let Some(ref mut state) = self.show_settings {
                    state.visualizer_bg_color = val;
                }
                Task::none()
            }

            Message::SettingsAuroraPresetChanged(val) => {
                if let Some(ref mut state) = self.show_settings {
                    state.aurora_preset = val;
                }
                Task::none()
            }

            Message::SettingsDepthWarpSpeedChanged(val) => {
                if let Some(ref mut state) = self.show_settings {
                    state.depth_warp_speed = val;
                }
                Task::none()
            }

            Message::SettingsKaleidoscopeAxesChanged(val) => {
                if let Some(ref mut state) = self.show_settings {
                    state.kaleidoscope_axes = val;
                }
                Task::none()
            }

            Message::SettingsCrossfadeChanged(val) => {
                let clamped = val.clamp(0.0, 12.0);
                if let Some(ref mut state) = self.show_settings {
                    state.crossfade_secs = clamped;
                }
                self.crossfade_secs = clamped;
                self.audio.send(AudioCommand::SetCrossfade(clamped));
                Task::none()
            }

            Message::SettingsReplayGainChanged(mode) => {
                if let Some(ref mut state) = self.show_settings {
                    state.replaygain = mode;
                }
                self.replaygain = mode;
                self.audio.send(AudioCommand::SetReplayGain(mode));
                Task::none()
            }

            Message::SettingsYtdlpPathChanged(value) => {
                if let Some(ref mut state) = self.show_settings {
                    state.ytdlp_path = value;
                }
                Task::none()
            }
            Message::SettingsOnlineFormatChanged(value) => {
                if let Some(ref mut state) = self.show_settings {
                    state.online_audio_format = value;
                }
                Task::none()
            }
            Message::SettingsOnlineSearchLimitChanged(value) => {
                if let Some(ref mut state) = self.show_settings {
                    state.online_search_limit = value;
                }
                Task::none()
            }
            Message::SettingsOnlineDownloadDirChanged(value) => {
                if let Some(ref mut state) = self.show_settings {
                    state.online_download_dir = value;
                }
                Task::none()
            }
            Message::SettingsOnlineCacheFilesChanged(value) => {
                if let Some(ref mut state) = self.show_settings {
                    state.online_cache_files = value;
                }
                Task::none()
            }
            Message::SettingsOnlinePopularFirstChanged(value) => {
                if let Some(ref mut state) = self.show_settings {
                    state.online_popular_first = value;
                }
                Task::none()
            }

            Message::SettingsPlaybackDefaultChanged(context, field, value) => {
                if let Some(ref mut state) = self.show_settings {
                    let entry = match context.as_str() {
                        "album" => &mut state.playback_defaults.album,
                        "artist" => &mut state.playback_defaults.artist,
                        "genre" => &mut state.playback_defaults.genre,
                        "user_playlist" => &mut state.playback_defaults.user_playlist,
                        "smart_playlist" => &mut state.playback_defaults.smart_playlist,
                        _ => return Task::none(),
                    };
                    match field.as_str() {
                        "shuffle" => entry.shuffle = value,
                        "repeat" => entry.repeat = value,
                        _ => {}
                    }
                }
                Task::none()
            }

            Message::SettingsAutoScanModeChanged(val) => {
                if let Some(ref mut state) = self.show_settings {
                    state.auto_scan.mode = val;
                }
                Task::none()
            }

            Message::SettingsAutoScanIntervalChanged(val) => {
                if let Some(ref mut state) = self.show_settings {
                    if let Ok(interval) = val.trim().parse::<u64>() {
                        state.auto_scan.interval_minutes = interval.max(1);
                    }
                }
                Task::none()
            }

            Message::PickMusicFolder => {
                return Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title("Choose Music Library Folder")
                            .pick_folder()
                            .await
                            .map(|h| h.path().to_path_buf())
                    },
                    Message::MusicFolderPicked,
                );
            }

            Message::MusicFolderPicked(opt) => {
                if let Some(path) = opt {
                    let root = path.to_string_lossy().to_string();
                    if let Some(ref mut state) = self.show_settings {
                        if !state.music_dirs.iter().any(|r| r == &root) {
                            state.music_dirs.push(root);
                        }
                    }
                }
                Task::none()
            }

            Message::SettingsMusicRootAdded => {
                if let Some(ref mut state) = self.show_settings {
                    let root = state.music_dir.trim().to_string();
                    if !root.is_empty() && !state.music_dirs.iter().any(|r| r == &root) {
                        state.music_dirs.push(root);
                        state.music_dir.clear();
                    }
                }
                Task::none()
            }

            Message::SettingsMusicRootRemoved(idx) => {
                if let Some(ref mut state) = self.show_settings {
                    // Never leave an empty list: the app always needs one root.
                    if state.music_dirs.len() > 1 && idx < state.music_dirs.len() {
                        state.music_dirs.remove(idx);
                    }
                }
                Task::none()
            }

            Message::SettingsWatchLibraryChanged(value) => {
                if let Some(ref mut state) = self.show_settings {
                    state.watch_library = value;
                }
                Task::none()
            }

            Message::PickCoverImage => {
                return Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title("Choose Cover Image")
                            .add_filter("Images", &["jpg", "jpeg", "png", "webp"])
                            .pick_file()
                            .await
                            .map(|h| h.path().to_path_buf())
                    },
                    Message::CoverFilePicked,
                );
            }

            Message::CoverFilePicked(opt) => {
                if let Some(path) = opt {
                    if let Some(ref mut state) = self.show_tag_editor {
                        state.cover_path = Some(path.to_string_lossy().to_string());
                        state.apply_cover = true;
                        state.is_saved = false;
                        state.just_saved.remove("cover");
                    }
                }
                Task::none()
            }

            Message::PasteCoverImage => {
                return Task::perform(
                    async {
                        let (bytes, ext) = tokio::task::spawn_blocking(
                            || -> Result<(Vec<u8>, &'static str), String> {
                                // 1) Try arboard (Wayland/X11)
                                if let Ok(mut cb) = arboard::Clipboard::new() {
                                    if let Ok(img) = cb.get_image() {
                                        let mut png_bytes = Vec::new();
                                        let buffer = image::ImageBuffer::<
                                                image::Rgba<u8>,
                                                Vec<u8>,
                                            >::from_raw(
                                                img.width as u32,
                                                img.height as u32,
                                                img.bytes.to_vec(),
                                            )
                                            .ok_or("invalid clipboard image".to_string())?;
                                        image::DynamicImage::ImageRgba8(buffer)
                                            .write_to(
                                                &mut std::io::Cursor::new(&mut png_bytes),
                                                image::ImageFormat::Png,
                                            )
                                            .map_err(|e| e.to_string())?;
                                        return Ok((png_bytes, "png"));
                                    }
                                }
                                // 2) Fallback: wl-paste (Wayland) — browser copies often only visible via wl-paste
                                for (mime, ext) in [
                                    ("image/png", "png"),
                                    ("image/jpeg", "jpg"),
                                    ("image/jpg", "jpg"),
                                    ("image/webp", "webp"),
                                ] {
                                    if let Ok(out) = std::process::Command::new("wl-paste")
                                        .arg("--type")
                                        .arg(mime)
                                        .output()
                                    {
                                        if out.status.success() && !out.stdout.is_empty() {
                                            // Validate magic
                                            let b = &out.stdout;
                                            let is_png = b.starts_with(&[0x89, 0x50, 0x4E, 0x47]);
                                            let is_jpg = b.starts_with(&[0xFF, 0xD8, 0xFF]);
                                            let is_webp = b.starts_with(b"RIFF");
                                            if is_png || is_jpg || is_webp || b.len() > 100 {
                                                return Ok((b.clone(), ext));
                                            }
                                        }
                                    }
                                    // X11 fallback
                                    if let Ok(out) = std::process::Command::new("xclip")
                                        .args(["-selection", "clipboard", "-t", mime, "-o"])
                                        .output()
                                    {
                                        if out.status.success() && !out.stdout.is_empty() {
                                            return Ok((out.stdout, ext));
                                        }
                                    }
                                }
                                // 3) Try text fallback (maybe URL copied)
                                if let Ok(mut cb) = arboard::Clipboard::new() {
                                    if let Ok(txt) = cb.get_text() {
                                        let t = txt.trim();
                                        if t.starts_with("http")
                                            && (t.ends_with(".png")
                                                || t.ends_with(".jpg")
                                                || t.ends_with(".jpeg")
                                                || t.ends_with(".webp"))
                                        {
                                            return Err(format!(
                                                "clipboard contains URL, not image: {}",
                                                t
                                            ));
                                        }
                                    }
                                }
                                Err("clipboard has no image (try Copy image, not Copy link)"
                                    .to_string())
                            },
                        )
                        .await
                        .map_err(|e| e.to_string())??;
                        let tmp = std::env::temp_dir().join(format!(
                            "omatunes_clip_{}.{}",
                            chrono::Utc::now().timestamp_millis(),
                            ext
                        ));
                        std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
                        Ok(tmp) as Result<std::path::PathBuf, String>
                    },
                    Message::CoverImagePasted,
                );
            }

            Message::CoverImagePasted(res) => {
                match res {
                    Ok(path) => {
                        if let Some(ref mut state) = self.show_tag_editor {
                            state.cover_path = Some(path.to_string_lossy().to_string());
                            state.apply_cover = true;
                            state.is_saved = false;
                            state.just_saved.remove("cover");
                        }
                    }
                    Err(e) => {
                        eprintln!("Clipboard paste failed: {}", e);
                    }
                }
                Task::none()
            }

            Message::PlayNext(tracks) => {
                if self.queue.is_empty() {
                    self.queue = tracks;
                    if let Some(first) = self.queue.first().cloned() {
                        return self.play_track_internal(first);
                    }
                } else {
                    let current_idx = self
                        .current_track
                        .as_ref()
                        .and_then(|ct| self.queue.iter().position(|t| t.id == ct.id));
                    if let Some(idx) = current_idx {
                        for (offset, track) in tracks.into_iter().enumerate() {
                            self.queue.insert(idx + 1 + offset, track);
                        }
                    } else {
                        self.queue.extend(tracks);
                    }
                    let queue_paths: Vec<PathBuf> =
                        self.queue.iter().map(|t| t.path.clone()).collect();
                    crate::db::write(|db| {
                        db.last_queue_paths = queue_paths;
                    });
                }
                Task::none()
            }

            Message::AddToQueue(tracks) => {
                let play_first = self.queue.is_empty();
                self.queue.extend(tracks);
                let queue_paths: Vec<PathBuf> = self.queue.iter().map(|t| t.path.clone()).collect();
                crate::db::write(|db| {
                    db.last_queue_paths = queue_paths;
                });
                if play_first {
                    if let Some(first) = self.queue.first().cloned() {
                        return self.play_track_internal(first);
                    }
                }
                self.publish_companion();
                Task::none()
            }

            Message::PlayQueueTrack(index) => {
                if let Some(track) = self.queue.get(index).cloned() {
                    return self.play_track_internal(track);
                }
                Task::none()
            }

            Message::SelectQueueTrack(index, track) => {
                let now = std::time::Instant::now();
                if let Some((prev_id, last_time)) = self.last_click_track {
                    if prev_id == track.id
                        && now.duration_since(last_time) < std::time::Duration::from_millis(350)
                    {
                        self.last_click_track = None;
                        return Task::done(Message::PlayQueueTrack(index));
                    }
                }
                self.last_click_track = Some((track.id, now));
                self.active_focus = Some(ActiveFocus::Tracklist);
                let cover_data = load_cover(&track.path);
                let track = Track {
                    cover_data,
                    ..track
                };

                let shift_held = self.modifiers.shift();
                let ctrl_held = self.modifiers.control() || self.modifiers.command();

                if ctrl_held {
                    if self.selected_tracks.iter().any(|t| t.id == track.id) {
                        Arc::make_mut(&mut self.selected_tracks).retain(|t| t.id != track.id);
                    } else {
                        Arc::make_mut(&mut self.selected_tracks).push(track.clone());
                    }
                    self.last_clicked_track = Some(track.clone());
                } else if shift_held {
                    if let Some(ref start_track) = self.last_clicked_track {
                        let start_idx = self.tracks.iter().position(|t| t.id == start_track.id);
                        let end_idx = self.tracks.iter().position(|t| t.id == track.id);
                        if let (Some(s), Some(e)) = (start_idx, end_idx) {
                            let (min, max) = if s < e { (s, e) } else { (e, s) };
                            self.selected_tracks = Arc::new(self.tracks[min..=max].to_vec());
                        }
                    } else {
                        self.selected_tracks = Arc::new(vec![track.clone()]);
                        self.last_clicked_track = Some(track.clone());
                    }
                } else {
                    self.selected_tracks = Arc::new(vec![track.clone()]);
                    self.last_clicked_track = Some(track.clone());
                }

                self.selected_track = Some(track);
                Task::none()
            }

            Message::RemoveQueueTrack(index) => {
                if index < self.queue.len() {
                    self.queue.remove(index);
                    let queue_paths: Vec<PathBuf> =
                        self.queue.iter().map(|t| t.path.clone()).collect();
                    crate::db::write(|db| {
                        db.last_queue_paths = queue_paths;
                    });
                }
                self.publish_companion();
                Task::none()
            }

            Message::MoveQueueTrackUp(index) => {
                if index > 0 && index < self.queue.len() {
                    self.queue.swap(index, index - 1);
                    let queue_paths: Vec<PathBuf> =
                        self.queue.iter().map(|t| t.path.clone()).collect();
                    crate::db::write(|db| {
                        db.last_queue_paths = queue_paths;
                    });
                }
                self.publish_companion();
                Task::none()
            }

            Message::MoveQueueTrackDown(index) => {
                if index + 1 < self.queue.len() {
                    self.queue.swap(index, index + 1);
                    let queue_paths: Vec<PathBuf> =
                        self.queue.iter().map(|t| t.path.clone()).collect();
                    crate::db::write(|db| {
                        db.last_queue_paths = queue_paths;
                    });
                }
                self.publish_companion();
                Task::none()
            }

            Message::ClearQueue => {
                self.queue.clear();
                let queue_paths: Vec<PathBuf> = self.queue.iter().map(|t| t.path.clone()).collect();
                crate::db::write(|db| {
                    db.last_queue_paths = queue_paths;
                });
                self.publish_companion();
                Task::none()
            }

            Message::QueueDragStart(index) => {
                self.dragging_queue_index = Some(index);
                Task::none()
            }

            Message::QueueDragOver(target_idx) => {
                if let Some(source_idx) = self.dragging_queue_index {
                    if source_idx != target_idx
                        && source_idx < self.queue.len()
                        && target_idx < self.queue.len()
                    {
                        let item = self.queue.remove(source_idx);
                        self.queue.insert(target_idx, item);
                        self.dragging_queue_index = Some(target_idx);
                        let queue_paths: Vec<PathBuf> =
                            self.queue.iter().map(|t| t.path.clone()).collect();
                        crate::db::write(|db| {
                            db.last_queue_paths = queue_paths;
                        });
                    }
                }
                self.publish_companion();
                Task::none()
            }

            Message::QueueDragEnd => {
                self.dragging_queue_index = None;
                Task::none()
            }

            Message::PlaylistSidebarDragStart(tab, idx) => {
                self.dragging_playlist_sidebar = Some((tab, idx));
                Task::none()
            }

            Message::PlaylistSidebarDragOver(tab, target_idx) => {
                if let Some((source_tab, source_idx)) = self.dragging_playlist_sidebar {
                    if source_tab == tab && source_idx != target_idx {
                        crate::db::write(|db| {
                            let order = match tab {
                                PlaylistTab::Playlists => &mut db.playlist_order,
                                PlaylistTab::Smart => &mut db.smart_playlist_order,
                                _ => return,
                            };
                            if source_idx < order.len() && target_idx < order.len() {
                                let item = order.remove(source_idx);
                                order.insert(target_idx, item);
                            }
                        });
                        self.dragging_playlist_sidebar = Some((tab, target_idx));
                    }
                }
                Task::none()
            }

            Message::PlaylistSidebarDragEnd => {
                self.dragging_playlist_sidebar = None;
                Task::none()
            }

            Message::TrackListDragStart(idx) => {
                self.dragging_track_index = Some(idx);
                Task::none()
            }

            Message::TrackListDragOver(target_idx) => {
                if let Some(source_idx) = self.dragging_track_index {
                    if source_idx != target_idx
                        && source_idx < self.tracks.len()
                        && target_idx < self.tracks.len()
                    {
                        let tracks = Arc::make_mut(&mut self.tracks);
                        let track = tracks.remove(source_idx);
                        tracks.insert(target_idx, track);
                        self.dragging_track_index = Some(target_idx);

                        let new_paths: Vec<PathBuf> =
                            self.tracks.iter().map(|t| t.path.clone()).collect();
                        if let Some(name) = &self.selected_playlist.clone() {
                            let name = name.clone();
                            if crate::db::get(|db| db.playlists.contains_key(&name)) {
                                crate::db::write(|db| {
                                    db.playlists.insert(name, new_paths);
                                });
                            } else if crate::db::get(|db| db.smart_playlists.contains_key(&name)) {
                                crate::db::write(|db| {
                                    db.smart_playlist_song_order.insert(name, new_paths);
                                });
                            } else if name == "Liked Songs" || name == "New Music" {
                                crate::db::write(|db| {
                                    db.auto_playlist_song_order.insert(name, new_paths);
                                });
                            }
                        }
                    }
                }
                Task::none()
            }

            Message::TrackListDragEnd => {
                self.dragging_track_index = None;
                Task::none()
            }

            Message::ResetPlaylistSongOrder => {
                if let Some(name) = &self.selected_playlist.clone() {
                    let name = name.clone();
                    crate::db::write(|db| {
                        db.smart_playlist_song_order.remove(&name);
                        db.auto_playlist_song_order.remove(&name);
                    });
                    self.update_filtered_tracks();
                }
                self.show_context_menu = None;
                Task::none()
            }

            Message::ToggleColumnSort(col) => {
                let sort_col = crate::ui::views::library::table_col_to_sort_col(col);
                if self.sort_column == Some(sort_col) {
                    self.sort_ascending = !self.sort_ascending;
                } else {
                    self.sort_column = Some(sort_col);
                    self.sort_ascending = true;
                }
                self.update_filtered_tracks();
                Task::none()
            }

            Message::ResetColumnOrder => {
                crate::db::write(|db| {
                    db.table_columns = crate::db::default_column_order();
                });
                self.show_context_menu = None;
                Task::none()
            }

            Message::ResetDefaultVisibility => {
                crate::db::write(|db| {
                    db.hidden_columns.clear();
                });
                self.show_context_menu = None;
                Task::none()
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let player_controls = views::player::view(self);

        let tab_strip_visible = self.window_width >= (crate::app::MIN_NON_DRAWER_WIDTH + 450.0);

        let main_left_content = container(player_controls)
            .width(Length::Fill)
            .height(iced::Length::Fixed(self.player_height));

        let left_top: Element<'_, Message> = if tab_strip_visible {
            let tab_strip = views::player::tab_strip(self);
            row![main_left_content, tab_strip]
                .spacing(0)
                .width(Length::Fill)
                .height(iced::Length::Fixed(self.player_height))
                .into()
        } else {
            main_left_content.into()
        };

        let mut top_row = row![left_top]
            .width(Length::Fill)
            .height(iced::Length::Fixed(self.player_height));

        if let Some(pane) = views::player::right_panel(self) {
            top_row = top_row.push(pane);
        }

        let player_drag_handle = mouse_area(
            container(
                container(Space::new(Length::Fill, Length::Fixed(1.0))).style(move |_| {
                    iced::widget::container::Style {
                        background: Some(iced::Background::Color(
                            if self.dragging_player_split || self.is_hovering_player_resizer {
                                theme::accent()
                            } else {
                                theme::surface0()
                            },
                        )),
                        ..Default::default()
                    }
                }),
            )
            .width(Length::Fill)
            .height(6.0)
            .center_y(Length::Fixed(6.0))
            .style(|_| iced::widget::container::Style {
                background: Some(iced::Background::Color(theme::base())),
                ..Default::default()
            }),
        )
        .on_press(Message::PlayerDragStart)
        .on_enter(Message::HoverPlayerResizer(true))
        .on_exit(Message::HoverPlayerResizer(false))
        .interaction(iced::mouse::Interaction::ResizingVertically);

        let main = column![top_row, player_drag_handle, views::library::view(self),]
            .spacing(0)
            .width(Length::Fill)
            .height(Length::Fill);

        let app_container = container(main)
            .style(|_: &Theme| iced::widget::container::Style {
                background: Some(iced::Background::Color(theme::base())),
                ..Default::default()
            })
            .width(Length::Fill)
            .height(Length::Fill);

        let mut view_stack = stack![app_container];

        if let Some(ref editor_state) = self.show_tag_editor {
            let mut unique_artists: Vec<String> = self
                .all_tracks
                .iter()
                .map(|t| t.artist.clone())
                .filter(|s| !s.trim().is_empty())
                .collect();
            unique_artists.sort();
            unique_artists.dedup();

            let mut unique_albums: Vec<String> = self
                .all_tracks
                .iter()
                .map(|t| t.album.clone())
                .filter(|s| !s.trim().is_empty())
                .collect();
            unique_albums.sort();
            unique_albums.dedup();

            let mut unique_genres: Vec<String> = self
                .all_tracks
                .iter()
                .flat_map(|t| {
                    if t.genre.contains("; ") {
                        t.genre
                            .split("; ")
                            .map(|g| g.trim().to_string())
                            .collect::<Vec<_>>()
                    } else {
                        vec![t.genre.clone()]
                    }
                })
                .filter(|s| !s.trim().is_empty())
                .collect();
            unique_genres.sort();
            unique_genres.dedup();

            view_stack = view_stack.push(crate::ui::components::tag_editor::view(
                editor_state,
                &unique_artists,
                &unique_albums,
                &unique_genres,
            ));
        } else if let Some(ref playlist_dialog_state) = self.playlist_dialog {
            view_stack = view_stack.push(crate::ui::components::playlist_dialog::view(
                playlist_dialog_state,
            ));
        } else if let Some(ref settings_state) = self.show_settings {
            view_stack =
                view_stack.push(crate::ui::components::settings_dialog::view(settings_state));
        } else if self.show_shortcuts {
            view_stack = view_stack.push(self.shortcuts_modal_view());
        }

        if self.lyrics_expanded {
            view_stack = view_stack.push(crate::ui::views::player::lyrics_expanded_view(self));
        }

        // Period breakdown popup overlay
        if let Some(ref breakdown) = self.show_period_breakdown {
            if let Some(ref song_view) = self.breakdown_song_view {
                view_stack = view_stack.push(crate::ui::views::player::song_breakdown_view(
                    &song_view.0,
                    &song_view.1,
                    self.breakdown_period_idx,
                    &self.all_tracks,
                ));
            } else {
                view_stack = view_stack.push(crate::ui::views::player::period_breakdown_view(self));
            }
        }

        // Queue popover overlay
        if self.show_queue_popover
            && self.show_tag_editor.is_none()
            && self.playlist_dialog.is_none()
            && self.show_settings.is_none()
            && !self.show_shortcuts
            && !self.lyrics_expanded
        {
            view_stack = view_stack.push(self.queue_popover_view());
        }

        if let Some(ref target) = self.show_context_menu {
            let custom_playlists =
                crate::db::get(|db| db.playlists.keys().cloned().collect::<Vec<String>>());

            let item_style = |_theme: &iced::Theme, status: iced::widget::button::Status| {
                let is_hovered = status == iced::widget::button::Status::Hovered
                    || status == iced::widget::button::Status::Pressed;
                iced::widget::button::Style {
                    background: if is_hovered {
                        Some(iced::Background::Color(theme::with_alpha(
                            theme::accent(),
                            0.2,
                        )))
                    } else {
                        None
                    },
                    text_color: if is_hovered {
                        theme::accent()
                    } else {
                        theme::text()
                    },
                    border: iced::Border {
                        radius: 4.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            };

            let accent_item_style = |_theme: &iced::Theme, status: iced::widget::button::Status| {
                let is_hovered = status == iced::widget::button::Status::Hovered
                    || status == iced::widget::button::Status::Pressed;
                iced::widget::button::Style {
                    background: if is_hovered {
                        Some(iced::Background::Color(theme::with_alpha(
                            theme::accent(),
                            0.2,
                        )))
                    } else {
                        None
                    },
                    text_color: theme::accent(),
                    border: iced::Border {
                        radius: 4.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            };

            let is_playlist_target = matches!(
                target,
                ContextMenuTarget::Artist(_)
                    | ContextMenuTarget::Album(_)
                    | ContextMenuTarget::Track(_)
                    | ContextMenuTarget::MultipleTracks(_)
            );

            let mut playlist_select = column![].spacing(4);

            if is_playlist_target {
                let arrow_icon = if self.playlist_menu_expanded {
                    "▼ "
                } else {
                    "▶ "
                };
                let header_btn = button(
                    row![
                        text(arrow_icon)
                            .font(crate::ui::icons::NERD_FONT_MONO)
                            .size(11)
                            .color(theme::subtext()),
                        text("Add to Playlist")
                            .size(14)
                            .color(theme::subtext())
                            .font(crate::ui::icons::UI_FONT_BOLD)
                    ]
                    .spacing(4),
                )
                .on_press(Message::TogglePlaylistMenuExpanded)
                .style(iced::widget::button::text)
                .padding([2, 4])
                .width(Length::Fill);

                playlist_select = playlist_select.push(header_btn);
            }

            let (title, hide_btn, create_btn): (String, Option<Element<'_, Message>>, _) =
                match target {
                    ContextMenuTarget::Artist(artist_name) => {
                        let title = format!("Artist Menu: {artist_name}");
                        let hide = button(text("Hide from UI").size(15))
                            .on_press(Message::HideAlbumOrArtist(artist_name.clone(), true))
                            .style(item_style)
                            .padding([4, 8])
                            .width(Length::Fill);

                        if self.playlist_menu_expanded {
                            let mut pl_col = column![].spacing(4);
                            for pl in &custom_playlists {
                                let artist_tracks: Vec<Track> = self
                                    .all_tracks
                                    .iter()
                                    .filter(|t| {
                                        let a = if t.artist.trim().is_empty() {
                                            "Unknown Artist"
                                        } else {
                                            &t.artist
                                        };
                                        a == artist_name
                                    })
                                    .cloned()
                                    .collect();
                                pl_col = pl_col.push(
                                    button(text(format!("  + {}", pl)).size(15))
                                        .on_press(Message::AddTracksToPlaylist(
                                            pl.clone(),
                                            artist_tracks,
                                        ))
                                        .style(item_style)
                                        .padding([4, 8])
                                        .width(Length::Fill),
                                );
                            }
                            playlist_select = playlist_select.push(pl_col);
                        }

                        let create = button(text("+ Create playlist with this artist").size(15))
                            .on_press(Message::CreatePlaylistFromContext(
                                artist_name.clone(),
                                true,
                            ))
                            .style(accent_item_style)
                            .padding([4, 8])
                            .width(Length::Fill);

                        (title, Some(hide.into()), create)
                    }
                    ContextMenuTarget::Album(album_name) => {
                        let title = format!("Album Menu: {album_name}");
                        let hide = button(text("Hide from UI").size(15))
                            .on_press(Message::HideAlbumOrArtist(album_name.clone(), false))
                            .style(item_style)
                            .padding([4, 8])
                            .width(Length::Fill);

                        if self.playlist_menu_expanded {
                            let mut pl_col = column![].spacing(4);
                            for pl in &custom_playlists {
                                let album_tracks: Vec<Track> = self
                                    .all_tracks
                                    .iter()
                                    .filter(|t| {
                                        let al = if t.album.trim().is_empty() {
                                            "Unknown Album"
                                        } else {
                                            &t.album
                                        };
                                        al == album_name
                                    })
                                    .cloned()
                                    .collect();
                                pl_col = pl_col.push(
                                    button(text(format!("  + {}", pl)).size(15))
                                        .on_press(Message::AddTracksToPlaylist(
                                            pl.clone(),
                                            album_tracks,
                                        ))
                                        .style(item_style)
                                        .padding([4, 8])
                                        .width(Length::Fill),
                                );
                            }
                            playlist_select = playlist_select.push(pl_col);
                        }

                        let create = button(text("+ Create playlist with this album").size(15))
                            .on_press(Message::CreatePlaylistFromContext(
                                album_name.clone(),
                                false,
                            ))
                            .style(accent_item_style)
                            .padding([4, 8])
                            .width(Length::Fill);

                        (title, Some(hide.into()), create)
                    }
                    ContextMenuTarget::Track(track) => {
                        let title = format!("Song Menu: {}", track.title);

                        if self.playlist_menu_expanded {
                            let mut pl_col = column![].spacing(4);
                            for pl in &custom_playlists {
                                pl_col = pl_col.push(
                                    button(text(format!("  + {}", pl)).size(15))
                                        .on_press(Message::AddTracksToPlaylist(
                                            pl.clone(),
                                            vec![track.clone()],
                                        ))
                                        .style(item_style)
                                        .padding([4, 8])
                                        .width(Length::Fill),
                                );
                            }
                            playlist_select = playlist_select.push(pl_col);
                        }

                        let create = button(text("+ Create playlist with this song").size(15))
                            .on_press(Message::CreatePlaylistWithTracks(
                                track.title.clone(),
                                vec![track.clone()],
                            ))
                            .style(accent_item_style)
                            .padding([4, 8])
                            .width(Length::Fill);

                        let play_next_btn = button(text("Play Next").size(15))
                            .on_press(Message::PlayNext(vec![track.clone()]))
                            .style(item_style)
                            .padding([4, 8])
                            .width(Length::Fill);

                        let add_queue_btn = button(text("Add to Queue").size(15))
                            .on_press(Message::AddToQueue(vec![track.clone()]))
                            .style(item_style)
                            .padding([4, 8])
                            .width(Length::Fill);

                        let like_label = if track.liked {
                            "Unlike this song"
                        } else {
                            "Like this song"
                        };
                        let like_btn = button(text(like_label).size(15))
                            .on_press(Message::ToggleLikeTrack(track.clone()))
                            .style(item_style)
                            .padding([4, 8])
                            .width(Length::Fill);

                        let tag_btn = button(text("Edit ID3 tag").size(15))
                            .on_press(Message::OpenTagEditor(vec![track.clone()]))
                            .style(item_style)
                            .padding([4, 8])
                            .width(Length::Fill);

                        let folder_btn = button(text("Open local file folder").size(15))
                            .on_press(Message::OpenLocalFolder(track.path.clone()))
                            .style(item_style)
                            .padding([4, 8])
                            .width(Length::Fill);

                        let extract_cover_btn = button(text("Save cover art to folder").size(15))
                            .on_press(Message::ExtractCover(track.path.clone()))
                            .style(item_style)
                            .padding([4, 8])
                            .width(Length::Fill);

                        let mut track_actions = column![
                            play_next_btn,
                            Space::with_height(4),
                            add_queue_btn,
                            Space::with_height(4),
                            like_btn,
                            Space::with_height(4),
                            tag_btn,
                            Space::with_height(4),
                            folder_btn,
                            Space::with_height(4),
                            extract_cover_btn,
                        ];

                        if crate::library::folder_cover(&track.path).is_some() {
                            let embed_cover_btn = button(text("Embed folder artwork").size(15))
                                .on_press(Message::EmbedFolderCover(track.clone()))
                                .style(item_style)
                                .padding([4, 8])
                                .width(Length::Fill);
                            track_actions = track_actions
                                .push(Space::with_height(4))
                                .push(embed_cover_btn);
                        }

                        if self.playlist_tab == PlaylistTab::Playlists {
                            if let Some(playlist_name) = &self.selected_playlist {
                                let is_member = crate::db::get(|db| {
                                    db.playlists
                                        .get(playlist_name)
                                        .map(|paths| paths.contains(&track.path))
                                        .unwrap_or(false)
                                });

                                if is_member {
                                    let remove_btn =
                                        button(text("Remove from current playlist").size(15))
                                            .on_press(Message::RemoveTrackFromPlaylist(
                                                playlist_name.clone(),
                                                track.clone(),
                                            ))
                                            .style(item_style)
                                            .padding([4, 8])
                                            .width(Length::Fill);
                                    track_actions =
                                        track_actions.push(Space::with_height(4)).push(remove_btn);
                                }
                            }
                        }

                        let mut show_reset_order = false;
                        if let Some(name) = &self.selected_playlist {
                            if name != "Recently Played"
                                && name != "Most Played"
                                && name != "Duplicates"
                            {
                                let has_smart = crate::db::get(|db| {
                                    db.smart_playlist_song_order.contains_key(name)
                                });
                                let has_auto = crate::db::get(|db| {
                                    db.auto_playlist_song_order.contains_key(name)
                                });
                                show_reset_order = has_smart || has_auto;
                            }
                        }

                        if show_reset_order {
                            let reset_order_btn = button(text("Reset to natural order").size(15))
                                .on_press(Message::ResetPlaylistSongOrder)
                                .style(item_style)
                                .padding([4, 8])
                                .width(Length::Fill);

                            track_actions = track_actions
                                .push(Space::with_height(4))
                                .push(reset_order_btn);
                        }

                        (title, Some(track_actions.into()), create)
                    }
                    ContextMenuTarget::MultipleTracks(tracks) => {
                        let title = format!("Selection Menu: {} Songs", tracks.len());

                        if self.playlist_menu_expanded {
                            let mut pl_col = column![].spacing(4);
                            for pl in &custom_playlists {
                                pl_col = pl_col.push(
                                    button(text(format!("  + {}", pl)).size(15))
                                        .on_press(Message::AddTracksToPlaylist(
                                            pl.clone(),
                                            tracks.clone(),
                                        ))
                                        .style(item_style)
                                        .padding([4, 8])
                                        .width(Length::Fill),
                                );
                            }
                            playlist_select = playlist_select.push(pl_col);
                        }

                        let play_next_btn = button(text("Play Next").size(15))
                            .on_press(Message::PlayNext(tracks.clone()))
                            .style(item_style)
                            .padding([4, 8])
                            .width(Length::Fill);

                        let add_queue_btn = button(text("Add to Queue").size(15))
                            .on_press(Message::AddToQueue(tracks.clone()))
                            .style(item_style)
                            .padding([4, 8])
                            .width(Length::Fill);

                        let tag_btn = button(text("Edit ID3 tags").size(15))
                            .on_press(Message::OpenTagEditor(tracks.clone()))
                            .style(item_style)
                            .padding([4, 8])
                            .width(Length::Fill);

                        let create = button(text("+ Create playlist with selection").size(15))
                            .on_press(Message::CreatePlaylistWithTracks(
                                "Selected Tracks Playlist".to_string(),
                                tracks.clone(),
                            ))
                            .style(accent_item_style)
                            .padding([4, 8])
                            .width(Length::Fill);

                        let selection_actions = column![
                            play_next_btn,
                            Space::with_height(4),
                            add_queue_btn,
                            Space::with_height(4),
                            tag_btn,
                        ];

                        (title, Some(selection_actions.into()), create)
                    }
                    ContextMenuTarget::Playlist(name) => {
                        let title = format!("Playlist: {name}");
                        let rename_btn = button(text("Rename Playlist").size(15))
                            .on_press(Message::OpenPlaylistDialog(PlaylistDialogMode::Rename(
                                name.clone(),
                            )))
                            .style(item_style)
                            .padding([4, 8])
                            .width(Length::Fill);
                        let delete_btn = button(text("Delete Playlist").size(15))
                            .on_press(Message::DeletePlaylist(name.clone()))
                            .style(item_style)
                            .padding([4, 8])
                            .width(Length::Fill);
                        let playlist_actions =
                            column![rename_btn, Space::with_height(4), delete_btn,];
                        let dummy_create = button(text(""))
                            .style(iced::widget::button::text)
                            .padding(0);
                        (title, Some(playlist_actions.into()), dummy_create)
                    }
                    ContextMenuTarget::SmartPlaylist(name) => {
                        let title = format!("Smart Playlist: {name}");
                        let edit_btn = button(text("Edit Smart Playlist").size(15))
                            .on_press(Message::EditSmartPlaylist(name.clone()))
                            .style(item_style)
                            .padding([4, 8])
                            .width(Length::Fill);
                        let delete_btn = button(text("Delete Smart Playlist").size(15))
                            .on_press(Message::DeleteSmartPlaylist(name.clone()))
                            .style(item_style)
                            .padding([4, 8])
                            .width(Length::Fill);
                        let playlist_actions =
                            column![edit_btn, Space::with_height(4), delete_btn,];
                        let dummy_create = button(text(""))
                            .style(iced::widget::button::text)
                            .padding(0);
                        (title, Some(playlist_actions.into()), dummy_create)
                    }
                    ContextMenuTarget::Header(_clicked_col) => {
                        let title = "Table Columns".to_string();
                        let active_cols = crate::db::get(|db| db.table_columns.clone());

                        let mut cols_col = column![
                            text("Show / Hide:")
                                .size(13)
                                .color(theme::subtext())
                                .font(crate::ui::icons::UI_FONT_BOLD),
                            Space::with_height(4)
                        ]
                        .spacing(2);

                        // All columns in order (visible and hidden in one list)
                        for &col in &active_cols {
                            let col_label = col.label();
                            let is_visible = crate::db::get(|db| !db.hidden_columns.contains(&col));
                            let is_dragging_this = self.context_dragging_column == Some(col);
                            let is_hover_target = self.context_drag_hover_column == Some(col);

                            let drag_handle_color = if is_dragging_this {
                                theme::accent()
                            } else {
                                theme::subtext()
                            };

                            let label_color = if is_hover_target {
                                theme::accent()
                            } else if is_visible {
                                theme::text()
                            } else {
                                theme::overlay0()
                            };

                            let drag_handle = mouse_area(
                                container(
                                    text("\u{f0c9}")
                                        .font(crate::ui::icons::NERD_FONT_MONO)
                                        .color(drag_handle_color)
                                        .size(14),
                                )
                                .padding([4, 4]),
                            )
                            .on_press(Message::ContextColumnDragStart(col))
                            .on_release(Message::ContextColumnDragEnd)
                            .interaction(iced::mouse::Interaction::Grab);

                            let (checkbox_icon, checkbox_color) = if is_visible {
                                ("\u{f0fe}", theme::accent())
                            } else {
                                ("\u{f096}", theme::overlay0())
                            };

                            let toggle_btn = button(
                                text(checkbox_icon)
                                    .font(crate::ui::icons::NERD_FONT_MONO)
                                    .color(checkbox_color)
                                    .size(14),
                            )
                            .on_press(Message::ToggleColumnVisibility(col))
                            .style(iced::widget::button::text)
                            .padding([4, 4]);

                            let row_content = row![
                                drag_handle,
                                toggle_btn,
                                text(col_label).size(14).color(label_color),
                            ]
                            .spacing(2)
                            .align_y(Alignment::Center);

                            let row_el: Element<'_, Message> =
                                if self.context_dragging_column.is_some() {
                                    let inner: Element<'_, Message> = if is_hover_target {
                                        container(row_content)
                                            .style(|_| iced::widget::container::Style {
                                                background: Some(iced::Background::Color(
                                                    theme::with_alpha(theme::accent(), 0.15),
                                                )),
                                                border: iced::Border {
                                                    radius: 4.0.into(),
                                                    ..Default::default()
                                                },
                                                ..Default::default()
                                            })
                                            .into()
                                    } else {
                                        row_content.into()
                                    };
                                    mouse_area(inner)
                                        .on_enter(Message::ContextColumnDragOver(col))
                                        .into()
                                } else {
                                    row_content.into()
                                };

                            cols_col = cols_col.push(row_el);
                        }

                        // Reset buttons
                        cols_col = cols_col.push(Space::with_height(8));
                        cols_col = cols_col.push(
                            button(
                                text("Reset Default Order")
                                    .size(13)
                                    .font(crate::ui::icons::UI_FONT_BOLD)
                                    .color(theme::accent()),
                            )
                            .on_press(Message::ResetColumnOrder)
                            .style(item_style)
                            .padding([6, 12])
                            .width(Length::Fill),
                        );
                        cols_col = cols_col.push(Space::with_height(4));
                        cols_col = cols_col.push(
                            button(
                                text("Reset Default Columns")
                                    .size(13)
                                    .font(crate::ui::icons::UI_FONT_BOLD)
                                    .color(theme::accent()),
                            )
                            .on_press(Message::ResetDefaultVisibility)
                            .style(item_style)
                            .padding([6, 12])
                            .width(Length::Fill),
                        );

                        playlist_select = cols_col;

                        let dummy_create = button(text(""))
                            .style(iced::widget::button::text)
                            .padding(0);

                        (title, None, dummy_create)
                    }
                };

            if !is_playlist_target || self.playlist_menu_expanded {
                playlist_select = playlist_select.push(Space::with_height(4)).push(create_btn);
            }

            let mut menu_col = column![
                row![
                    text(title)
                        .size(15)
                        .font(crate::ui::icons::UI_FONT_BOLD)
                        .color(theme::accent()),
                    Space::with_width(Length::Fill),
                    button(
                        text("\u{f00d}")
                            .font(crate::ui::icons::NERD_FONT_MONO)
                            .color(theme::red())
                            .size(14)
                    )
                    .on_press(Message::ToggleContextMenu(None))
                    .style(iced::widget::button::text)
                ]
                .align_y(Alignment::Center),
                Space::with_height(8),
            ];

            if let Some(hide) = hide_btn {
                menu_col = menu_col.push(hide).push(Space::with_height(6));
            }

            let menu_content = menu_col.push(playlist_select).spacing(6).padding(16);

            let menu_card =
                container(menu_content)
                    .width(260)
                    .style(|_| iced::widget::container::Style {
                        background: Some(iced::Background::Color(theme::mantle())),
                        border: iced::Border {
                            color: theme::accent(),
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        shadow: iced::Shadow {
                            color: theme::base(),
                            offset: [0.0, 4.0].into(),
                            blur_radius: 8.0,
                        },
                        ..Default::default()
                    });

            let full_overlay = container(menu_card)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .style(|_| iced::widget::container::Style {
                    background: Some(iced::Background::Color(iced::Color::from_rgba(
                        0.0, 0.0, 0.0, 0.5,
                    ))),
                    ..Default::default()
                });

            view_stack = view_stack.push(full_overlay);
        }

        if !self.active_notifications.is_empty() {
            let mut toasts_col = column![].spacing(8);
            for n in &self.active_notifications {
                let close_btn = button(
                    text("\u{f00d}")
                        .size(12)
                        .font(crate::ui::icons::NERD_FONT_MONO)
                        .color(theme::subtext()),
                )
                .on_press(Message::DismissNotification(n.id))
                .padding(4)
                .style(|_, status| {
                    let is_hovered = matches!(status, iced::widget::button::Status::Hovered);
                    iced::widget::button::Style {
                        background: None,
                        text_color: if is_hovered {
                            theme::accent()
                        } else {
                            theme::subtext()
                        },
                        border: iced::Border::default(),
                        ..Default::default()
                    }
                });

                let toast_color = match n.kind {
                    ToastKind::LadderClimb | ToastKind::EnteredTop10 => theme::green(),
                    ToastKind::ThemeError => theme::red(),
                    ToastKind::Info => theme::accent(),
                    ToastKind::Achievement => {
                        let text_to_check = format!("{} {}", n.title, n.message).to_lowercase();
                        if text_to_check.contains("bronze") || text_to_check.contains("ribbon") {
                            iced::Color::from_rgb(0.80, 0.52, 0.25)
                        } else if text_to_check.contains("silver")
                            || text_to_check.contains("medal")
                        {
                            iced::Color::from_rgb(0.70, 0.70, 0.70)
                        } else if text_to_check.contains("gold") {
                            iced::Color::from_rgb(0.95, 0.78, 0.18)
                        } else if text_to_check.contains("platinum")
                            || text_to_check.contains("crown")
                        {
                            iced::Color::from_rgb(0.48, 0.82, 0.88)
                        } else if text_to_check.contains("legendary")
                            || text_to_check.contains("gem")
                            || text_to_check.contains("diamond")
                        {
                            iced::Color::from_rgb(0.78, 0.47, 0.94)
                        } else {
                            theme::accent()
                        }
                    }
                };

                let msg_lines: Vec<&str> = n.message.split('\n').collect();
                let mut msg_col = column![].spacing(2);
                for line in msg_lines {
                    let mut line_color = theme::text();
                    let mut line_font = crate::ui::icons::UI_FONT;

                    if line.contains('\u{f062}') {
                        line_color = theme::green();
                        line_font = crate::ui::icons::NERD_FONT;
                    } else if line.contains('\u{f063}') {
                        line_color = theme::red();
                        line_font = crate::ui::icons::NERD_FONT;
                    } else if n.kind == ToastKind::Achievement {
                        let lower = line.to_lowercase();
                        if lower.contains("bronze") || lower.contains("ribbon") {
                            line_color = iced::Color::from_rgb(0.80, 0.52, 0.25);
                        } else if lower.contains("silver") || lower.contains("medal") {
                            line_color = iced::Color::from_rgb(0.70, 0.70, 0.70);
                        } else if lower.contains("gold") {
                            line_color = iced::Color::from_rgb(0.95, 0.78, 0.18);
                        } else if lower.contains("platinum") || lower.contains("crown") {
                            line_color = iced::Color::from_rgb(0.48, 0.82, 0.88);
                        } else if lower.contains("legendary")
                            || lower.contains("gem")
                            || lower.contains("diamond")
                        {
                            line_color = iced::Color::from_rgb(0.78, 0.47, 0.94);
                        }
                    }

                    let segments: Vec<&str> = line.split("**").collect();
                    if segments.len() > 1 {
                        let mut spans = Vec::new();
                        for (idx, seg) in segments.iter().enumerate() {
                            if seg.is_empty() {
                                continue;
                            }
                            let font = if idx % 2 == 1 {
                                crate::ui::icons::UI_FONT_BOLD
                            } else {
                                line_font
                            };
                            spans.push(iced::widget::span(*seg).font(font).color(line_color));
                        }
                        msg_col = msg_col.push(iced::widget::rich_text(spans).size(13));
                    } else {
                        msg_col =
                            msg_col.push(text(line).size(13).font(line_font).color(line_color));
                    }
                }

                let toast_icon = match n.kind {
                    ToastKind::LadderClimb => {
                        if n.positions_climbed >= 4 {
                            crate::ui::icons::ICON_FIRE
                        } else if n.positions_climbed == 3 {
                            crate::ui::icons::ICON_BOLT
                        } else {
                            crate::ui::icons::ICON_ARROW_UP
                        }
                    }
                    ToastKind::EnteredTop10 => crate::ui::icons::ICON_ARROW_UP,
                    ToastKind::Achievement => crate::ui::icons::ICON_TROPHY,
                    ToastKind::ThemeError => "\u{f071}", // warning triangle
                    ToastKind::Info => crate::ui::icons::ICON_CHECK,
                };

                let toast_card = container(
                    column![
                        row![
                            text(toast_icon)
                                .font(crate::ui::icons::NERD_FONT_MONO)
                                .size(16)
                                .color(toast_color),
                            Space::with_width(8),
                            text(&n.title)
                                .size(14)
                                .font(crate::ui::icons::UI_FONT_BOLD)
                                .color(toast_color)
                                .width(Length::Fill),
                            close_btn,
                        ]
                        .align_y(Alignment::Center),
                        Space::with_height(6),
                        msg_col,
                    ]
                    .spacing(0),
                )
                .width(Length::Fixed(420.0))
                .padding(12)
                .style(move |_| iced::widget::container::Style {
                    background: Some(iced::Background::Color(theme::surface0())),
                    border: iced::Border {
                        color: toast_color,
                        width: 2.0,
                        radius: 8.0.into(),
                    },
                    ..Default::default()
                });
                toasts_col =
                    toasts_col.push(mouse_area(toast_card).on_press(Message::ToastClicked(n.id)));
            }

            let toasts_overlay = container(toasts_col)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(iced::alignment::Horizontal::Right)
                .align_y(iced::alignment::Vertical::Bottom)
                .padding(iced::Padding {
                    top: 0.0,
                    right: 24.0,
                    bottom: 68.0,
                    left: 0.0,
                });

            view_stack = view_stack.push(toasts_overlay);
        }

        if self.is_scanning && self.show_scan_indicator {
            let scanning_card = container(
                row![
                    text(crate::ui::icons::ICON_REPEAT)
                        .font(crate::ui::icons::NERD_FONT_MONO)
                        .size(16)
                        .color(theme::accent()),
                    Space::with_width(10),
                    text("Updating library…")
                        .size(13)
                        .font(crate::ui::icons::UI_FONT_BOLD)
                        .color(theme::text()),
                ]
                .align_y(Alignment::Center),
            )
            .padding([14, 22])
            .width(Length::Fixed(260.0))
            .style(|_| iced::widget::container::Style {
                background: Some(iced::Background::Color(theme::mantle())),
                border: iced::Border {
                    color: theme::accent(),
                    width: 1.0,
                    radius: 8.0.into(),
                },
                shadow: iced::Shadow {
                    color: iced::Color::from_rgba(0.0, 0.0, 0.0, 0.35),
                    offset: [0.0, 4.0].into(),
                    blur_radius: 12.0,
                },
                ..Default::default()
            });

            let scanning_overlay = container(scanning_card)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(iced::alignment::Horizontal::Right)
                .align_y(iced::alignment::Vertical::Bottom)
                .padding(iced::Padding {
                    top: 0.0,
                    right: 24.0,
                    bottom: 68.0,
                    left: 0.0,
                });

            view_stack = view_stack.push(scanning_overlay);
        }

        if let Some(drop_overlay) = self.drop_overlay() {
            view_stack = view_stack.push(drop_overlay);
        }

        view_stack.into()
    }

    /// Push a transient toast into the notification stack.
    pub(crate) fn push_toast(&mut self, title: &str, message: &str, kind: ToastKind) {
        let id = self.next_notification_id;
        self.next_notification_id += 1;
        self.active_notifications.push(StatsNotification {
            id,
            title: title.to_string(),
            message: message.to_string(),
            created_at: std::time::Instant::now(),
            kind,
            artist_name: None,
            positions_climbed: 0,
            overtaken_artists: Vec::new(),
        });
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut base_subs = vec![
            iced::time::every(Duration::from_millis(100)).map(|_| Message::PollAudio),
            iced::time::every(Duration::from_secs(3)).map(|_| Message::CheckTheme),
            iced::time::every(Duration::from_secs(5)).map(|_| Message::FlushBuffers),
            iced::keyboard::on_key_press(|key, _mods| Some(Message::KeyPressed(key))),
            // `on_key_press` only sees events no widget captured, and a focused
            // text_input captures `Escape` for itself. Watch it at window level
            // so the first press always closes the panel the user is looking at.
            iced::event::listen_with(|event, _, _| match event {
                iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                    key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                    ..
                }) => Some(Message::EscapePressed),
                _ => None,
            }),
            iced::event::listen_with(|event, _, _| match event {
                iced::Event::Keyboard(iced::keyboard::Event::ModifiersChanged(mods)) => {
                    Some(Message::ModifiersChanged(mods))
                }
                iced::Event::Window(iced::window::Event::Resized(size)) => Some(
                    Message::WindowResized(size.width as f32, size.height as f32),
                ),
                iced::Event::Window(iced::window::Event::Closed) => Some(Message::WindowClosed),
                iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                    Some(Message::GlobalCursorMoved(position))
                }
                iced::Event::Mouse(iced::mouse::Event::ButtonPressed(
                    iced::mouse::Button::Left,
                )) => Some(Message::GlobalClick),
                _ => None,
            }),
            // Drag & drop. iced reports one event per file, so hovers are
            // accumulated and drops are batched until the next tick.
            iced::event::listen_with(|event, _, _| match event {
                iced::Event::Window(iced::window::Event::FileHovered(path)) => {
                    Some(Message::DragHovered(path))
                }
                iced::Event::Window(iced::window::Event::FilesHoveredLeft) => {
                    Some(Message::DragHoverLeft)
                }
                iced::Event::Window(iced::window::Event::FileDropped(path)) => {
                    Some(Message::DragDropped(path))
                }
                _ => None,
            }),
        ];

        if matches!(self.playback_state, PlaybackState::Playing)
            && self.right_panel_tab == Some(RightPanelTab::Visualizer)
        {
            base_subs
                .push(iced::time::every(Duration::from_millis(33)).map(|_| Message::PollSpectrum));
        }

        if self.right_panel_tab == Some(RightPanelTab::Lyrics) {
            base_subs
                .push(iced::time::every(Duration::from_millis(16)).map(|_| Message::AnimateLyrics));
        }

        let mut subs = vec![Subscription::batch(base_subs)];

        if self.dragging_sidebar {
            subs.push(iced::event::listen_with(|event, _, _| {
                use iced::mouse;
                match event {
                    iced::Event::Mouse(mouse::Event::CursorMoved { position }) => {
                        Some(Message::SidebarDragMove(position.x))
                    }
                    iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                        Some(Message::SidebarDragEnd)
                    }
                    _ => None,
                }
            }));
        }

        if self.dragging_playlist_split {
            subs.push(iced::event::listen_with(|event, _, _| {
                use iced::mouse;
                match event {
                    iced::Event::Mouse(mouse::Event::CursorMoved { position }) => {
                        Some(Message::PlaylistDragMove(position.y))
                    }
                    iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                        Some(Message::PlaylistDragEnd)
                    }
                    _ => None,
                }
            }));
        }

        if self.dragging_right_panel {
            subs.push(iced::event::listen_with(|event, _, _| {
                use iced::mouse;
                match event {
                    iced::Event::Mouse(mouse::Event::CursorMoved { position }) => {
                        Some(Message::RightPanelDragMove(position.x))
                    }
                    iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                        Some(Message::RightPanelDragEnd)
                    }
                    _ => None,
                }
            }));
        }

        if self.dragging_player_split {
            subs.push(iced::event::listen_with(|event, _, _| {
                use iced::mouse;
                match event {
                    iced::Event::Mouse(mouse::Event::CursorMoved { position }) => {
                        Some(Message::PlayerDragMove(position.y))
                    }
                    iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                        Some(Message::PlayerDragEnd)
                    }
                    _ => None,
                }
            }));
        }

        if self.dragging_lyrics_popup {
            subs.push(iced::event::listen_with(|event, _, _| {
                use iced::mouse;
                match event {
                    iced::Event::Mouse(mouse::Event::CursorMoved { position }) => {
                        Some(Message::LyricsPopupResize(position))
                    }
                    iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                        Some(Message::LyricsPopupDragEnd)
                    }
                    _ => None,
                }
            }));
        }

        if self.dragging_queue_index.is_some() {
            subs.push(iced::event::listen_with(|event, _, _| {
                use iced::mouse;
                match event {
                    iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                        Some(Message::QueueDragEnd)
                    }
                    _ => None,
                }
            }));
        }

        struct UdpSubscriptionId;
        subs.push(iced::Subscription::run_with_id(
            std::any::TypeId::of::<UdpSubscriptionId>(),
            iced::futures::stream::unfold(None, |state| async {
                let socket = match state {
                    Some(s) => Some(s),
                    None => match tokio::net::UdpSocket::bind("127.0.0.1:18888").await {
                        Ok(s) => Some(s),
                        Err(_) => {
                            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                            None
                        }
                    },
                };

                if let Some(s) = socket {
                    let mut buf = [0u8; 1024];
                    loop {
                        if let Ok((len, _)) = s.recv_from(&mut buf).await {
                            let msg = String::from_utf8_lossy(&buf[..len]);
                            let msg_str = msg.trim();
                            if msg_str.starts_with("seek ") {
                                // omatunes-ctl sends fractional seconds
                                // ("seek 12.500"); parsing as u64 silently
                                // dropped every seek from the bar's timeline.
                                if let Ok(secs) = msg_str[5..].trim().parse::<f64>() {
                                    if secs.is_finite() && secs >= 0.0 {
                                        return Some((
                                            Message::Seek(std::time::Duration::from_secs_f64(secs)),
                                            Some(s),
                                        ));
                                    }
                                }
                            }
                            // `show` — the companion's album art, or a second
                            // launch, asking the hidden instance to put its
                            // window on screen. Omarchy's launcher cannot do
                            // this: it looks for a mapped window to focus.
                            if msg_str.eq_ignore_ascii_case("show") {
                                return Some((Message::ShowWindow, Some(s)));
                            }
                            // `play <absolute path>` — used by omatunes-open so a file
                            // picked in the file manager plays *that* file rather than
                            // resuming whatever was last playing.
                            if let Some(rest) = msg_str.strip_prefix("play ") {
                                let p = rest.trim();
                                if !p.is_empty() {
                                    return Some((
                                        Message::PlayPath(std::path::PathBuf::from(p)),
                                        Some(s),
                                    ));
                                }
                            }
                            // `repeat off|queue|track` — absolute, so the
                            // companion can re-assert the mode it read without
                            // toggling past it. Bare `repeat` still cycles.
                            if let Some(rest) = msg_str.strip_prefix("repeat ") {
                                let mode = match rest.trim().to_ascii_lowercase().as_str() {
                                    "off" | "none" => Some(RepeatMode::Off),
                                    "queue" | "all" | "playlist" => Some(RepeatMode::All),
                                    "track" | "one" => Some(RepeatMode::One),
                                    _ => None,
                                };
                                if let Some(mode) = mode {
                                    return Some((Message::SetRepeat(mode), Some(s)));
                                }
                            }
                            // `eq on|off` and `eq preset <Name>` drive the real
                            // DSP; unknown names are ignored rather than faked.
                            if let Some(rest) = msg_str.strip_prefix("eq ") {
                                let rest = rest.trim();
                                if rest.eq_ignore_ascii_case("on") {
                                    return Some((Message::EqToggled(true), Some(s)));
                                }
                                if rest.eq_ignore_ascii_case("off") {
                                    return Some((Message::EqToggled(false), Some(s)));
                                }
                                if let Some(name) = rest.strip_prefix("preset ") {
                                    let name = name.trim();
                                    if crate::audio::eq::BUILTIN_PRESETS
                                        .iter()
                                        .any(|preset| preset.name == name)
                                    {
                                        return Some((
                                            Message::EqPresetSelected(name.to_string()),
                                            Some(s),
                                        ));
                                    }
                                }
                            }
                            match msg_str {
                                "like" => return Some((Message::ToggleLikeCurrent, Some(s))),
                                "play-pause" => return Some((Message::PlayPause, Some(s))),
                                "next" => return Some((Message::NextTrack, Some(s))),
                                "prev" => return Some((Message::PreviousTrack, Some(s))),
                                "shuffle" => return Some((Message::ToggleShuffle, Some(s))),
                                "repeat" => return Some((Message::ToggleRepeat, Some(s))),
                                "quit" => return Some((Message::Quit, Some(s))),
                                _ => {}
                            }
                        }
                    }
                } else {
                    Some((Message::PollAudio, None))
                }
            }),
        ));

        let target = self.group_by_state.target();
        let is_animating = (self.group_by_state.hover_progress - target).abs() > 0.001;
        if is_animating {
            subs.push(
                iced::time::every(Duration::from_millis(16))
                    .map(|_| Message::GroupByAnimationTick(std::time::Instant::now())),
            );
        }

        // One shared pulse for every busy surface: Webby search depth, audio
        // preparation and downloads. It stops as soon as all of them are idle.
        if self.online_busy || self.online_preparing.is_some() || self.online_downloading.is_some()
        {
            subs.push(iced::time::every(Duration::from_millis(90)).map(|_| Message::SpinnerTick));
        }

        Subscription::batch(subs)
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

fn open_url(url: &str) {
    // Check default browser first — if Vivaldi, try direct launch to avoid Chromium fallback
    let is_vivaldi_default = std::process::Command::new("xdg-mime")
        .arg("query")
        .arg("default")
        .arg("x-scheme-handler/https")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string() == "vivaldi-stable.desktop")
        .unwrap_or(false);
    if is_vivaldi_default {
        if std::process::Command::new("vivaldi-stable")
            .arg(url)
            .spawn()
            .is_ok()
        {
            return;
        }
        if std::process::Command::new("/usr/bin/vivaldi-stable")
            .arg(url)
            .spawn()
            .is_ok()
        {
            return;
        }
    }
    // gio respects mimeapps.list (we now copy it in test script)
    if std::process::Command::new("gio")
        .arg("open")
        .arg(url)
        .spawn()
        .is_ok()
    {
        return;
    }
    if std::process::Command::new("xdg-open")
        .arg(url)
        .spawn()
        .is_ok()
    {
        return;
    }
    // Final fallback: try Vivaldi directly even if not default
    let _ = std::process::Command::new("vivaldi-stable")
        .arg(url)
        .spawn();
}

fn music_subfolders(music_dir: &PathBuf) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = std::fs::read_dir(music_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            e.file_type().map(|t| t.is_dir()).unwrap_or(false)
                && !e.file_name().to_string_lossy().starts_with('.')
        })
        .map(|e| e.path())
        .collect();
    folders.sort();
    folders
}

fn sidebar_width_path() -> PathBuf {
    let xdg = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| {
        format!(
            "{}/.config",
            std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())
        )
    });
    PathBuf::from(xdg).join("omatunes").join("sidebar_width")
}

fn load_sidebar_width() -> f32 {
    std::fs::read_to_string(sidebar_width_path())
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(200.0f32)
        .clamp(MIN_SIDEBAR_WIDTH, MAX_SIDEBAR_WIDTH)
}

fn save_sidebar_width(width: f32) {
    let path = sidebar_width_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).ok();
    }
    std::fs::write(path, width.to_string()).ok();
}

fn right_panel_width_path() -> PathBuf {
    let xdg = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| {
        format!(
            "{}/.config",
            std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())
        )
    });
    PathBuf::from(xdg)
        .join("omatunes")
        .join("right_panel_width")
}

fn load_right_panel_width() -> Option<f32> {
    std::fs::read_to_string(right_panel_width_path())
        .ok()
        .and_then(|s| s.trim().parse().ok())
}

fn save_right_panel_width(width: f32) {
    let path = right_panel_width_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).ok();
    }
    std::fs::write(path, width.to_string()).ok();
}

fn build_iced_theme() -> Theme {
    Theme::custom(
        "Omarchy".into(),
        iced::theme::Palette {
            background: theme::base(),
            text: theme::text(),
            primary: theme::accent(),
            success: theme::green(),
            danger: theme::red(),
        },
    )
}

fn merge_song_order(manual_order: &[PathBuf], live_set: &[PathBuf]) -> Vec<PathBuf> {
    let live_set_hs: std::collections::HashSet<&PathBuf> = live_set.iter().collect();
    let mut result: Vec<PathBuf> = manual_order
        .iter()
        .filter(|p| live_set_hs.contains(p))
        .cloned()
        .collect();
    for path in live_set {
        if !result.contains(path) {
            result.push(path.clone());
        }
    }
    result
}

// ── Ponto de entrada iced ─────────────────────────────────────────────────────

/// The player's one window: its size, its floor and its Wayland app id.
fn player_window() -> iced::window::Settings {
    iced::window::Settings {
        size: iced::Size::new(960.0, 640.0),
        min_size: Some(iced::Size::new(700.0, 480.0)),
        platform_specific: iced::window::settings::PlatformSpecific {
            application_id: "omatunes".to_string(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Webby arrow navigation wraps at both ends. With nothing selected, either
/// direction starts at the first row, matching the old tracklist behaviour.
fn step_online_selection(current: Option<usize>, len: usize, delta: isize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let next = match current {
        None => 0,
        Some(index) if delta < 0 => (index + len - 1) % len,
        Some(index) => (index + 1) % len,
    };
    Some(next)
}

fn toggle_online_row_menu(current: Option<usize>, index: usize) -> Option<usize> {
    if current == Some(index) {
        None
    } else {
        Some(index)
    }
}

/// Ask for the player window: focus it when it already exists, open it when it
/// does not. The engine outlives the window, so `show` has to be able to build
/// one again after the user closed the last one.
fn show_player_window() -> Task<Message> {
    iced::window::get_latest().then(|latest| match latest {
        Some(id) => iced::window::gain_focus(id),
        None => {
            let (_id, opened) = iced::window::open(player_window());
            opened.then(|id| iced::window::gain_focus(id))
        }
    })
}

/// The daemon asks for a view per window; the player has exactly one shape.
fn view_for_window<'a>(state: &'a AppState, _window: iced::window::Id) -> Element<'a, Message> {
    state.view()
}

pub fn run(background: bool) -> iced::Result {
    // A daemon, not an application: wayland has no way to hide a window
    // (`winit::Window::set_visible` is a no-op there), so the only honest
    // hidden start is a process with *no* window at all. `--background` skips
    // the window; the bar's album art asks for one later over `show`.
    iced::daemon("Omatunes", AppState::update, view_for_window)
        .subscription(AppState::subscription)
        .font(include_bytes!(
            "../../assets/JetBrainsMonoNerdFontMono-Regular.ttf"
        ))
        .font(include_bytes!("../../assets/NotoSansArabic-Regular.ttf"))
        .font(include_bytes!("../../assets/NotoSansArabic-Bold.ttf"))
        .default_font(iced::Font {
            family: iced::font::Family::Name("JetBrainsMono Nerd Font Mono"),
            weight: iced::font::Weight::Normal,
            stretch: iced::font::Stretch::Normal,
            style: iced::font::Style::Normal,
        })
        .theme(|state: &AppState, _window| state.iced_theme.clone())
        .scale_factor(|state: &AppState, _window| state.font_scale as f64)
        .run_with(move || AppState::new(background))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webby_arrow_navigation_wraps_and_starts_at_first_row() {
        assert_eq!(step_online_selection(None, 3, 1), Some(0));
        assert_eq!(step_online_selection(None, 3, -1), Some(0));
        assert_eq!(step_online_selection(Some(0), 3, -1), Some(2));
        assert_eq!(step_online_selection(Some(2), 3, 1), Some(0));
        assert_eq!(step_online_selection(Some(1), 3, 1), Some(2));
        assert_eq!(step_online_selection(Some(0), 0, 1), None);
    }

    #[test]
    fn webby_row_menu_toggles_only_the_matching_row() {
        assert_eq!(toggle_online_row_menu(None, 4), Some(4));
        assert_eq!(toggle_online_row_menu(Some(4), 4), None);
        assert_eq!(toggle_online_row_menu(Some(2), 4), Some(4));
    }
}
