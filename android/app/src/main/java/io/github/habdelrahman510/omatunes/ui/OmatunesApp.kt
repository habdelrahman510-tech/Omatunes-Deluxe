package io.github.habdelrahman510.omatunes.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import io.github.habdelrahman510.omatunes.OmatunesApplication
import io.github.habdelrahman510.omatunes.data.LibrarySection
import io.github.habdelrahman510.omatunes.playback.PlayerViewModel
import io.github.habdelrahman510.omatunes.ui.library.LibraryScreen
import io.github.habdelrahman510.omatunes.ui.library.LibraryViewModel
import io.github.habdelrahman510.omatunes.ui.player.NowPlayingScreen
import io.github.habdelrahman510.omatunes.ui.player.PlayerDock
import io.github.habdelrahman510.omatunes.ui.settings.EqualizerScreen
import io.github.habdelrahman510.omatunes.ui.settings.InterfaceSettingsScreen
import io.github.habdelrahman510.omatunes.ui.settings.LibrarySettingsScreen
import io.github.habdelrahman510.omatunes.ui.settings.NavigationSettingsScreen
import io.github.habdelrahman510.omatunes.ui.settings.SettingsScreen
import io.github.habdelrahman510.omatunes.ui.webby.WebbyScreen
import io.github.habdelrahman510.omatunes.ui.webby.WebbyViewModel

private object Routes {
    const val Library = "library"
    const val Settings = "settings"
    const val LibrarySettings = "settings/library"
    const val InterfaceSettings = "settings/interface"
    const val NavigationSettings = "settings/interface/navigation"
    const val Equalizer = "equalizer"
    const val Webby = "webby"
}

/** Height reserved under a scrolling page so the floating dock never hides the last row. */
private val DockClearance = 84.dp

@Composable
fun OmatunesApp(
    libraryViewModel: LibraryViewModel,
    playerViewModel: PlayerViewModel,
    webbyViewModel: WebbyViewModel,
    onRequestPermission: () -> Unit,
    onPickFolder: () -> Unit,
    onPickExcludedFolder: () -> Unit,
) {
    val navController = rememberNavController()
    val libraryState by libraryViewModel.uiState.collectAsStateWithLifecycle()
    val safRoots by libraryViewModel.safRoots.collectAsStateWithLifecycle()
    val excludedFolders by libraryViewModel.excludedFolders.collectAsStateWithLifecycle()
    val navigationEntries by libraryViewModel.navigationEntries.collectAsStateWithLifecycle()
    val playerState by playerViewModel.state.collectAsStateWithLifecycle()
    val webbyState by webbyViewModel.state.collectAsStateWithLifecycle()
    val stats by playerViewModel.stats.collectAsStateWithLifecycle()

    val graph = (LocalContext.current.applicationContext as OmatunesApplication).graph
    val eqSettings by graph.eqRepository.settings.collectAsStateWithLifecycle()
    val userPresets by graph.eqRepository.presets.collectAsStateWithLifecycle()

    val sections: List<LibrarySection> = remember(navigationEntries) {
        navigationEntries.filter { it.visible }.map { it.section }
    }
    val likedKeys: Set<String> = remember(stats) {
        stats.filterValues { it.liked }.keys.toSet()
    }
    val currentMediaId = playerState.mediaId
    val likedCurrent = currentMediaId?.let { stats[it]?.liked } == true

    // The player is an overlay, not a destination: the dock sits above every page, and
    // the expanded sheet is the same player grown to fill the screen.
    var expanded by rememberSaveable { mutableStateOf(false) }
    val showDock = playerState.hasItem && !expanded

    BackHandler(enabled = expanded) { expanded = false }

    Box(modifier = Modifier.fillMaxSize()) {
        NavHost(
            navController = navController,
            startDestination = Routes.Library,
            modifier = Modifier.fillMaxSize(),
        ) {
            composable(Routes.Library) {
                LibraryScreen(
                    uiState = libraryState,
                    sections = sections,
                    currentMediaId = currentMediaId,
                    likedKeys = likedKeys,
                    onPlay = { tracks, index ->
                        playerViewModel.play(tracks, index)
                        expanded = false
                    },
                    onEnqueue = playerViewModel::enqueue,
                    onToggleLike = graph.stats::toggleLike,
                    onOpenSettings = { navController.navigate(Routes.Settings) },
                    onOpenWebby = { navController.navigate(Routes.Webby) },
                    onRequestPermission = onRequestPermission,
                    onAddFolder = onPickFolder,
                    onRefresh = libraryViewModel::refresh,
                    bottomInset = if (playerState.hasItem) DockClearance else 0.dp,
                    modifier = Modifier.fillMaxSize(),
                )
            }

            composable(Routes.Settings) {
                SettingsScreen(
                    safRoots = safRoots,
                    onBack = { navController.popBackStack() },
                    onOpenEqualizer = { navController.navigate(Routes.Equalizer) },
                    onOpenLibrary = { navController.navigate(Routes.LibrarySettings) },
                    onOpenInterface = { navController.navigate(Routes.InterfaceSettings) },
                    onAddFolder = onPickFolder,
                    onRemoveFolder = libraryViewModel::removeFolder,
                    modifier = Modifier.fillMaxSize(),
                )
            }

            composable(Routes.LibrarySettings) {
                LibrarySettingsScreen(
                    safRoots = safRoots,
                    excludedFolders = excludedFolders,
                    onBack = { navController.popBackStack() },
                    onAddIncludedFolder = onPickFolder,
                    onRemoveIncludedFolder = libraryViewModel::removeFolder,
                    onAddExcludedFolder = onPickExcludedFolder,
                    onRemoveExcludedFolder = libraryViewModel::removeExcludedFolder,
                    modifier = Modifier.fillMaxSize(),
                )
            }

            composable(Routes.InterfaceSettings) {
                InterfaceSettingsScreen(
                    onBack = { navController.popBackStack() },
                    onOpenNavigation = { navController.navigate(Routes.NavigationSettings) },
                    onOpenEqualizer = { navController.navigate(Routes.Equalizer) },
                    modifier = Modifier.fillMaxSize(),
                )
            }

            composable(Routes.NavigationSettings) {
                NavigationSettingsScreen(
                    entries = navigationEntries,
                    onBack = { navController.popBackStack() },
                    onSetVisible = libraryViewModel::setSectionVisible,
                    onMove = libraryViewModel::moveSection,
                    onReset = libraryViewModel::resetNavigation,
                    modifier = Modifier.fillMaxSize(),
                )
            }

            composable(Routes.Equalizer) {
                EqualizerScreen(
                    settings = eqSettings,
                    presets = userPresets,
                    builtInPresets = graph.eqRepository.builtInPresets,
                    onBack = { navController.popBackStack() },
                    onModeChange = graph.eqRepository::setMode,
                    onEnabledChange = graph.eqRepository::setEnabled,
                    onGraphicBandChange = graph.eqRepository::setGraphicBand,
                    onParametricChange = { index, band ->
                        graph.eqRepository.setParametricBand(index) { band }
                    },
                    onAddParametricBand = { graph.eqRepository.addParametricBand() },
                    onRemoveParametricBand = graph.eqRepository::removeParametricBand,
                    onPreampChange = graph.eqRepository::setPreamp,
                    onBassChange = graph.eqRepository::setBass,
                    onTrebleChange = graph.eqRepository::setTreble,
                    onBalanceChange = graph.eqRepository::setBalance,
                    onWidthChange = graph.eqRepository::setStereoWidth,
                    onAutoPreampChange = graph.eqRepository::setAutoPreamp,
                    onLimiterChange = graph.eqRepository::setLimiter,
                    onApplyPreset = graph.eqRepository::applyPreset,
                    onApplyHeadphonePreset = { graph.eqRepository.applyPreset(it.toEqPreset()) },
                    onSavePreset = { graph.eqRepository.savePreset(it) },
                    onDeletePreset = graph.eqRepository::deletePreset,
                    onReset = graph.eqRepository::resetFlat,
                    modifier = Modifier.fillMaxSize(),
                )
            }

            composable(Routes.Webby) {
                WebbyScreen(
                    state = webbyState,
                    nowPlayingKey = currentMediaId,
                    onQueryChange = webbyViewModel::onQueryChange,
                    onSearch = webbyViewModel::search,
                    onPlay = webbyViewModel::play,
                    onDownload = webbyViewModel::download,
                    onDismissNotice = webbyViewModel::dismissNotice,
                    onBack = { navController.popBackStack() },
                    modifier = Modifier.fillMaxSize(),
                )
            }
        }

        if (showDock) {
            PlayerDock(
                state = playerState,
                positionFlow = playerViewModel.positionMs,
                liked = likedCurrent,
                onToggleLike = playerViewModel::toggleLikeForCurrent,
                onPlayPause = playerViewModel::togglePlayPause,
                onNext = playerViewModel::next,
                onPrevious = playerViewModel::previous,
                onExpand = { expanded = true },
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .navigationBarsPadding()
                    .padding(bottom = 10.dp),
            )
        }

        AnimatedVisibility(
            visible = expanded && playerState.hasItem,
            enter = slideInVertically(initialOffsetY = { full -> full }) + fadeIn(),
            exit = slideOutVertically(targetOffsetY = { full -> full }) + fadeOut(),
            modifier = Modifier.fillMaxSize(),
        ) {
            NowPlayingScreen(
                state = playerState,
                positionFlow = playerViewModel.positionMs,
                stats = stats,
                onClose = { expanded = false },
                onToggleLike = playerViewModel::toggleLikeForCurrent,
                onPlayPause = playerViewModel::togglePlayPause,
                onNext = playerViewModel::next,
                onPrevious = playerViewModel::previous,
                onSeek = playerViewModel::seekToFraction,
                onToggleShuffle = playerViewModel::toggleShuffle,
                onCycleRepeat = playerViewModel::cycleRepeat,
                onSeekToQueueItem = playerViewModel::seekToQueueIndex,
                modifier = Modifier.fillMaxSize(),
            )
        }
    }
}
