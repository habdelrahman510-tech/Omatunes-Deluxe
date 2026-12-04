package io.github.habdelrahman510.omatunes.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import io.github.habdelrahman510.omatunes.OmatunesApplication
import io.github.habdelrahman510.omatunes.playback.PlayerViewModel
import io.github.habdelrahman510.omatunes.ui.components.MiniPlayer
import io.github.habdelrahman510.omatunes.ui.library.LibraryScreen
import io.github.habdelrahman510.omatunes.ui.library.LibraryViewModel
import io.github.habdelrahman510.omatunes.ui.player.NowPlayingScreen
import io.github.habdelrahman510.omatunes.ui.settings.EqualizerScreen
import io.github.habdelrahman510.omatunes.ui.settings.SettingsScreen

private object Routes {
    const val Library = "library"
    const val NowPlaying = "now_playing"
    const val Settings = "settings"
    const val Equalizer = "equalizer"
}

@Composable
fun OmatunesApp(
    libraryViewModel: LibraryViewModel,
    playerViewModel: PlayerViewModel,
    onRequestPermission: () -> Unit,
) {
    val navController = rememberNavController()
    val libraryState by libraryViewModel.uiState.collectAsStateWithLifecycle()
    val playerState by playerViewModel.state.collectAsStateWithLifecycle()
    val stats by playerViewModel.stats.collectAsStateWithLifecycle()

    val graph = (LocalContext.current.applicationContext as OmatunesApplication).graph
    val eqSettings by graph.eqRepository.settings.collectAsStateWithLifecycle()
    val userPresets by graph.eqRepository.presets.collectAsStateWithLifecycle()

    NavHost(
        navController = navController,
        startDestination = Routes.Library,
        modifier = Modifier.fillMaxSize(),
    ) {
        composable(Routes.Library) {
            Box(modifier = Modifier.fillMaxSize()) {
                LibraryScreen(
                    uiState = libraryState,
                    playerState = playerState,
                    onOpenNowPlaying = { navController.navigate(Routes.NowPlaying) },
                    onPlay = { tracks, index -> playerViewModel.play(tracks, index) },
                    onOpenSettings = { navController.navigate(Routes.Settings) },
                    onRequestPermission = onRequestPermission,
                    onRefresh = libraryViewModel::refresh,
                    modifier = Modifier.fillMaxSize(),
                )
                if (playerState.hasItem) {
                    MiniPlayer(
                        state = playerState,
                        onOpen = { navController.navigate(Routes.NowPlaying) },
                        onTogglePlayPause = playerViewModel::togglePlayPause,
                        modifier = Modifier
                            .align(Alignment.BottomCenter)
                            .padding(horizontal = 12.dp)
                            .navigationBarsPadding()
                            .padding(bottom = 12.dp),
                    )
                }
            }
        }

        composable(Routes.NowPlaying) {
            NowPlayingScreen(
                state = playerState,
                stats = stats,
                onClose = { navController.popBackStack() },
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

        composable(Routes.Settings) {
            SettingsScreen(
                onBack = { navController.popBackStack() },
                onOpenEqualizer = { navController.navigate(Routes.Equalizer) },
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
    }
}
