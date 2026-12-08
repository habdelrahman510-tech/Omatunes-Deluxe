package io.github.habdelrahman510.omatunes.ui.previews

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.tooling.preview.Preview
import io.github.habdelrahman510.omatunes.audio.EqMode
import io.github.habdelrahman510.omatunes.audio.EqPreset
import io.github.habdelrahman510.omatunes.audio.EqSettings
import io.github.habdelrahman510.omatunes.audio.FilterType
import io.github.habdelrahman510.omatunes.audio.ParametricBand
import io.github.habdelrahman510.omatunes.data.LibrarySection
import io.github.habdelrahman510.omatunes.data.Track
import io.github.habdelrahman510.omatunes.data.TrackStats
import io.github.habdelrahman510.omatunes.online.WebbyResult
import io.github.habdelrahman510.omatunes.playback.PlayerUiState
import io.github.habdelrahman510.omatunes.playback.QueueEntry
import io.github.habdelrahman510.omatunes.ui.player.PlayerDock
import io.github.habdelrahman510.omatunes.ui.library.LibraryScreen
import io.github.habdelrahman510.omatunes.ui.library.LibraryUiState
import io.github.habdelrahman510.omatunes.ui.player.NowPlayingScreen
import io.github.habdelrahman510.omatunes.ui.settings.EqualizerScreen
import io.github.habdelrahman510.omatunes.ui.settings.InterfaceSettingsScreen
import io.github.habdelrahman510.omatunes.ui.settings.LibrarySettingsScreen
import io.github.habdelrahman510.omatunes.ui.settings.NavigationSettingsScreen
import io.github.habdelrahman510.omatunes.ui.settings.SettingsScreen
import io.github.habdelrahman510.omatunes.ui.webby.WebbyScreen
import io.github.habdelrahman510.omatunes.ui.webby.WebbyUiState
import io.github.habdelrahman510.omatunes.ui.theme.Charcoal
import io.github.habdelrahman510.omatunes.ui.theme.OmatunesTheme
import kotlinx.coroutines.flow.MutableStateFlow

/**
 * Renderable previews used both by Android Studio and by `android preview render`.
 * They are the fastest way to check the layout without a device — and without
 * poking at the operator's desktop.
 */

private fun sampleTrack(
    title: String,
    artist: String,
    album: String,
    seconds: Int,
    index: Int,
) = Track(
    key = "preview-$index",
    uri = "content://preview/$index",
    title = title,
    artist = artist,
    album = album,
    albumId = index.toLong(),
    durationMs = seconds * 1000L,
    trackNumber = index,
    year = 2026,
)

private val sampleTracks = listOf(
    sampleTrack("Midnight Drive", "The Lantern Club", "Night Roads", 214, 1),
    sampleTrack("Paper Planes", "Ada Vale", "Small Hours", 187, 2),
    sampleTrack("Salt and Static", "Harbour Signal", "Tidal", 251, 3),
    sampleTrack("Slow Bloom", "Nia Moreno", "Glasshouse", 198, 4),
    sampleTrack("Copperline", "The Lantern Club", "Night Roads", 232, 5),
)

private val samplePlayerState = PlayerUiState(
    connected = true,
    mediaId = "preview-1",
    title = "Midnight Drive",
    artist = "The Lantern Club",
    album = "Night Roads",
    isPlaying = true,
    durationMs = 214_000,
    hasNext = true,
    hasPrevious = true,
    currentIndex = 0,
    queue = listOf(
        QueueEntry("Midnight Drive", "The Lantern Club"),
        QueueEntry("Paper Planes", "Ada Vale"),
        QueueEntry("Salt and Static", "Harbour Signal"),
        QueueEntry("Slow Bloom", "Nia Moreno"),
    ),
)

private val samplePosition = MutableStateFlow(74_000L)

private val sampleEqSettings = EqSettings(
    enabled = true,
    mode = EqMode.GRAPHIC,
    preampDb = -2f,
    graphicBandsDb = EqSettings.graphicFromLegacy(
        listOf(4f, 3f, 2f, 1f, 0f, -1f, -1f, 0f, 1f, 2f),
    ),
    bassDb = 2f,
    trebleDb = -1f,
    stereoWidth = 1.1f,
)

@Composable
private fun PreviewSurface(content: @Composable () -> Unit) {
    OmatunesTheme {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Charcoal),
        ) {
            content()
        }
    }
}

@Preview(name = "Library", widthDp = 393, heightDp = 852, showBackground = true)
@Composable
private fun LibraryPreview() {
    PreviewSurface {
        LibraryScreen(
            uiState = LibraryUiState(
                tracks = sampleTracks,
                newSongs = sampleTracks,
                mostPlayed = sampleTracks.take(3),
                liked = sampleTracks.take(1),
            ),
            sections = LibrarySection.DEFAULT_ORDER,
            currentMediaId = "preview-1",
            likedKeys = setOf("preview-1"),
            onPlay = { _, _ -> },
            onEnqueue = {},
            onToggleLike = {},
            onOpenSettings = {},
            onOpenWebby = {},
            onRequestPermission = {},
            onAddFolder = {},
            onRefresh = {},
        )
    }
}

@Preview(name = "Library empty", widthDp = 393, heightDp = 852, showBackground = true)
@Composable
private fun LibraryEmptyPreview() {
    PreviewSurface {
        LibraryScreen(
            uiState = LibraryUiState(needsPermission = true),
            sections = LibrarySection.DEFAULT_ORDER,
            currentMediaId = null,
            likedKeys = emptySet(),
            onPlay = { _, _ -> },
            onEnqueue = {},
            onToggleLike = {},
            onOpenSettings = {},
            onOpenWebby = {},
            onRequestPermission = {},
            onAddFolder = {},
            onRefresh = {},
        )
    }
}

@Preview(name = "Now Playing", widthDp = 393, heightDp = 852, showBackground = true)
@Composable
private fun NowPlayingPreview() {
    PreviewSurface {
        NowPlayingScreen(
            state = samplePlayerState,
            positionFlow = samplePosition,
            stats = mapOf("preview-1" to TrackStats(plays = 12, liked = true)),
            onClose = {},
            onToggleLike = {},
            onPlayPause = {},
            onNext = {},
            onPrevious = {},
            onSeek = {},
            onToggleShuffle = {},
            onCycleRepeat = {},
            onSeekToQueueItem = {},
        )
    }
}


@Preview(name = "Player dock", widthDp = 393, heightDp = 140, showBackground = true)
@Composable
private fun PlayerDockPreview() {
    PreviewSurface {
        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.BottomCenter) {
            PlayerDock(
                state = samplePlayerState,
                positionFlow = samplePosition,
                liked = true,
                onToggleLike = {},
                onPlayPause = {},
                onNext = {},
                onPrevious = {},
                onExpand = {},
                modifier = Modifier.padding(bottom = 16.dp),
            )
        }
    }
}

@Preview(name = "Navigation settings", widthDp = 393, heightDp = 852, showBackground = true)
@Composable
private fun NavigationSettingsPreview() {
    PreviewSurface {
        NavigationSettingsScreen(
            entries = LibrarySection.DEFAULT_ORDER.map {
                io.github.habdelrahman510.omatunes.data.NavigationEntry(it, visible = true)
            },
            onBack = {},
            onSetVisible = { _, _ -> },
            onMove = { _, _ -> },
            onReset = {},
        )
    }
}

@Preview(name = "Library settings", widthDp = 393, heightDp = 852, showBackground = true)
@Composable
private fun LibrarySettingsPreview() {
    PreviewSurface {
        LibrarySettingsScreen(
            safRoots = listOf("content://com.android.externalstorage.documents/tree/primary%3AMusic"),
            excludedFolders = listOf(
                io.github.habdelrahman510.omatunes.data.ExcludedFolder(
                    uri = "content://com.android.externalstorage.documents/tree/primary%3AMusic%2FRadio",
                    docId = "primary:Music/Radio",
                ),
            ),
            onBack = {},
            onAddIncludedFolder = {},
            onRemoveIncludedFolder = {},
            onAddExcludedFolder = {},
            onRemoveExcludedFolder = {},
        )
    }
}

@Preview(name = "Interface settings", widthDp = 393, heightDp = 852, showBackground = true)
@Composable
private fun InterfaceSettingsPreview() {
    PreviewSurface {
        InterfaceSettingsScreen(
            onBack = {},
            onOpenNavigation = {},
            onOpenEqualizer = {},
        )
    }
}

@Preview(name = "Equalizer", widthDp = 393, heightDp = 852, showBackground = true)
@Composable
private fun EqualizerPreview() {
    PreviewSurface {
        EqualizerScreen(
            settings = sampleEqSettings,
            presets = listOf(
                EqPreset(
                    name = "Late night",
                    settings = EqSettings(
                        graphicBandsDb = EqSettings.graphicFromLegacy(
                            listOf(2f, 1f, 0f, -1f, -2f, -2f, -1f, 0f, 1f, 2f),
                        ),
                    ),
                ),
            ),
            builtInPresets = EqSettings.builtInPresets.map { (name, bands) ->
                EqPreset(name, EqSettings(enabled = true, graphicBandsDb = bands).normalized())
            },
            onBack = {},
            onModeChange = {},
            onEnabledChange = {},
            onGraphicBandChange = { _, _ -> },
            onParametricChange = { _, _ -> },
            onAddParametricBand = {},
            onRemoveParametricBand = {},
            onPreampChange = {},
            onBassChange = {},
            onTrebleChange = {},
            onBalanceChange = {},
            onWidthChange = {},
            onAutoPreampChange = {},
            onLimiterChange = {},
            onApplyPreset = {},
            onApplyHeadphonePreset = {},
            onSavePreset = {},
            onDeletePreset = {},
            onReset = {},
        )
    }
}

@Preview(name = "Equalizer parametric", widthDp = 393, heightDp = 852, showBackground = true)
@Composable
private fun EqualizerParametricPreview() {
    PreviewSurface {
        EqualizerScreen(
            settings = sampleEqSettings.copy(
                mode = EqMode.PARAMETRIC,
                parametricBands = listOf(
                    ParametricBand(120f, 4.8f, 1.25f, FilterType.LOW_SHELF),
                    ParametricBand(1_050f, 0.7f, 0.70f, FilterType.PEAK),
                    ParametricBand(7_920f, -0.5f, 1.11f, FilterType.HIGH_SHELF),
                ),
            ),
            presets = emptyList(),
            builtInPresets = EqSettings.builtInPresets.map { (name, bands) ->
                EqPreset(name, EqSettings(enabled = true, graphicBandsDb = bands).normalized())
            },
            onBack = {},
            onModeChange = {},
            onEnabledChange = {},
            onGraphicBandChange = { _, _ -> },
            onParametricChange = { _, _ -> },
            onAddParametricBand = {},
            onRemoveParametricBand = {},
            onPreampChange = {},
            onBassChange = {},
            onTrebleChange = {},
            onBalanceChange = {},
            onWidthChange = {},
            onAutoPreampChange = {},
            onLimiterChange = {},
            onApplyPreset = {},
            onApplyHeadphonePreset = {},
            onSavePreset = {},
            onDeletePreset = {},
            onReset = {},
        )
    }
}

@Preview(name = "Settings", widthDp = 393, heightDp = 852, showBackground = true)
@Composable
private fun SettingsPreview() {
    PreviewSurface {
        SettingsScreen(
            safRoots = emptyList(),
            onBack = {},
            onOpenEqualizer = {},
            onOpenLibrary = {},
            onOpenInterface = {},
            onAddFolder = {},
            onRemoveFolder = {},
        )
    }
}

@Preview(name = "Settings folders", widthDp = 393, heightDp = 852, showBackground = true)
@Composable
private fun SettingsFoldersPreview() {
    PreviewSurface {
        SettingsScreen(
            safRoots = listOf(
                "content://com.android.externalstorage.documents/tree/primary%3AMusic",
                "content://com.android.externalstorage.documents/tree/1A2B-3C4D%3AMusic%2FDemos",
            ),
            onBack = {},
            onOpenEqualizer = {},
            onOpenLibrary = {},
            onOpenInterface = {},
            onAddFolder = {},
            onRemoveFolder = {},
        )
    }
}

private val sampleWebbyResults = listOf(
    WebbyResult(
        videoId = "dQw4w9WgXcQ",
        pageUrl = "https://music.youtube.com/watch?v=dQw4w9WgXcQ",
        title = "Midnight Drive",
        uploader = "The Lantern Club",
        durationMs = 214_000,
        thumbnail = null,
    ),
    WebbyResult(
        videoId = "9bZkp7q19f0",
        pageUrl = "https://music.youtube.com/watch?v=9bZkp7q19f0",
        title = "Salt and Static",
        uploader = "Harbour Signal",
        durationMs = 251_000,
        thumbnail = null,
    ),
    WebbyResult(
        videoId = "kJQP7kiw5Fk",
        pageUrl = "https://music.youtube.com/watch?v=kJQP7kiw5Fk",
        title = "Paper Planes",
        uploader = "Ada Vale",
        durationMs = 187_000,
        thumbnail = null,
    ),
)

@Preview(name = "Webby results", widthDp = 393, heightDp = 852, showBackground = true)
@Composable
private fun WebbyPreview() {
    PreviewSurface {
        WebbyScreen(
            state = WebbyUiState(
                query = "midnight",
                results = sampleWebbyResults,
                busy = setOf("9bZkp7q19f0"),
                saved = setOf("kJQP7kiw5Fk"),
            ),
            nowPlayingKey = "webby:dQw4w9WgXcQ",
            onQueryChange = {},
            onSearch = {},
            onPlay = {},
            onDownload = {},
            onDismissNotice = {},
            onBack = {},
        )
    }
}

@Preview(name = "Webby empty", widthDp = 393, heightDp = 852, showBackground = true)
@Composable
private fun WebbyEmptyPreview() {
    PreviewSurface {
        WebbyScreen(
            state = WebbyUiState(),
            nowPlayingKey = null,
            onQueryChange = {},
            onSearch = {},
            onPlay = {},
            onDownload = {},
            onDismissNotice = {},
            onBack = {},
        )
    }
}
