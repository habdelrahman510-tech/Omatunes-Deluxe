package io.github.habdelrahman510.omatunes.playback

import android.app.Application
import androidx.core.content.ContextCompat
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.session.MediaController
import com.google.common.util.concurrent.ListenableFuture
import io.github.habdelrahman510.omatunes.OmatunesApplication
import io.github.habdelrahman510.omatunes.data.Track
import io.github.habdelrahman510.omatunes.data.TrackStats
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

data class QueueEntry(val title: String, val artist: String)

data class PlayerUiState(
    val connected: Boolean = false,
    val mediaId: String? = null,
    val title: String = "",
    val artist: String = "",
    val album: String = "",
    val artworkUri: String? = null,
    val isPlaying: Boolean = false,
    val isBuffering: Boolean = false,
    val positionMs: Long = 0L,
    val durationMs: Long = 0L,
    val shuffle: Boolean = false,
    val repeatMode: Int = Player.REPEAT_MODE_OFF,
    val hasNext: Boolean = false,
    val hasPrevious: Boolean = false,
    val currentIndex: Int = -1,
    val queue: List<QueueEntry> = emptyList(),
) {
    val hasItem: Boolean get() = mediaId != null
}

/**
 * UI-side handle on the media session.
 *
 * The activity and every screen talk to this; the actual ExoPlayer instance stays inside
 * [PlaybackService], which is what makes background playback and the media notification
 * work without a second player.
 */
class PlayerViewModel(application: Application) : AndroidViewModel(application) {

    private val graph = (application as OmatunesApplication).graph

    private var controller: MediaController? = null
    private val future: ListenableFuture<MediaController> =
        MediaController.Builder(application, graph.sessionToken).buildAsync()

    private val _state = MutableStateFlow(PlayerUiState())
    val state: StateFlow<PlayerUiState> = _state.asStateFlow()

    /** Likes and play counts, exposed for the Now Playing screen. */
    val stats: StateFlow<Map<String, TrackStats>> get() = graph.stats.stats

    private val listener = object : Player.Listener {
        override fun onEvents(player: Player, events: Player.Events) {
            publish(player)
        }

        override fun onMediaItemTransition(mediaItem: MediaItem?, reason: Int) {
            mediaItem?.mediaId?.let { graph.stats.recordPlay(it) }
        }
    }

    init {
        future.addListener(
            {
                val result = runCatching { future.get() }
                result.onSuccess { mediaController ->
                    controller = mediaController
                    mediaController.addListener(listener)
                    publish(mediaController)
                }
            },
            ContextCompat.getMainExecutor(application),
        )

        // A position ticker is cheaper and more predictable than relying on playback
        // events, which only fire at state boundaries.
        viewModelScope.launch {
            while (isActive) {
                delay(500)
                controller?.let { publish(it) }
            }
        }
    }

    /** Replaces the queue with [tracks] and starts at [startIndex]. */
    fun play(tracks: List<Track>, startIndex: Int = 0) {
        if (tracks.isEmpty()) return
        val index = startIndex.coerceIn(0, tracks.lastIndex)
        controller?.run {
            setMediaItems(tracks.map { it.toMediaItem() }, index, 0L)
            prepare()
            playWhenReady = true
        }
    }

    fun enqueue(tracks: List<Track>) {
        if (tracks.isEmpty()) return
        controller?.run {
            val alreadyPrepared = mediaItemCount > 0
            addMediaItems(tracks.map { it.toMediaItem() })
            if (!alreadyPrepared) {
                prepare()
                playWhenReady = true
            }
        }
    }

    fun togglePlayPause() {
        controller?.let { player ->
            if (player.isPlaying) player.pause() else {
                if (player.playbackState == Player.STATE_IDLE && player.mediaItemCount > 0) player.prepare()
                player.play()
            }
        }
    }

    fun next() {
        controller?.seekToNextMediaItem()
    }

    fun previous() {
        val player = controller ?: return
        if (player.currentPosition > 3_000) {
            player.seekTo(0)
        } else {
            player.seekToPreviousMediaItem()
        }
    }

    fun seekToFraction(fraction: Float) {
        val player = controller ?: return
        val duration = player.duration
        if (duration > 0) player.seekTo((duration * fraction.coerceIn(0f, 1f)).toLong())
    }

    fun toggleShuffle() {
        controller?.let { it.shuffleModeEnabled = !it.shuffleModeEnabled }
    }

    fun cycleRepeat() {
        val player = controller ?: return
        player.repeatMode = when (player.repeatMode) {
            Player.REPEAT_MODE_OFF -> Player.REPEAT_MODE_ALL
            Player.REPEAT_MODE_ALL -> Player.REPEAT_MODE_ONE
            else -> Player.REPEAT_MODE_OFF
        }
    }

    fun toggleLikeForCurrent() {
        val id = _state.value.mediaId ?: return
        graph.stats.toggleLike(id)
    }

    /** Jumps to a queue entry; the queue shown in the UI is a snapshot, not an index map. */
    fun seekToQueueIndex(index: Int) {
        val player = controller ?: return
        if (index !in 0 until player.mediaItemCount) return
        player.seekToDefaultPosition(index)
        player.play()
    }

    private fun publish(player: Player) {
        val metadata = player.currentMediaItem?.mediaMetadata
        val count = player.mediaItemCount
        val queue = if (count in 1..MAX_QUEUE_SNAPSHOT) {
            (0 until count).map { index ->
                val itemMetadata = player.getMediaItemAt(index).mediaMetadata
                QueueEntry(
                    title = itemMetadata.title?.toString().orEmpty(),
                    artist = itemMetadata.artist?.toString().orEmpty(),
                )
            }
        } else {
            emptyList()
        }
        _state.value = PlayerUiState(
            connected = true,
            mediaId = player.currentMediaItem?.mediaId,
            title = metadata?.title?.toString().orEmpty(),
            artist = metadata?.artist?.toString().orEmpty(),
            album = metadata?.albumTitle?.toString().orEmpty(),
            artworkUri = metadata?.artworkUri?.toString(),
            isPlaying = player.isPlaying,
            isBuffering = player.playbackState == Player.STATE_BUFFERING,
            positionMs = player.currentPosition.coerceAtLeast(0L),
            durationMs = player.duration.takeIf { it > 0 } ?: 0L,
            shuffle = player.shuffleModeEnabled,
            repeatMode = player.repeatMode,
            hasNext = player.hasNextMediaItem(),
            hasPrevious = player.hasPreviousMediaItem() || player.currentPosition > 3_000,
            currentIndex = player.currentMediaItemIndex,
            queue = queue,
        )
    }

    override fun onCleared() {
        controller?.removeListener(listener)
        controller = null
        MediaController.releaseFuture(future)
        super.onCleared()
    }

    private companion object {
        const val MAX_QUEUE_SNAPSHOT = 500
    }
}
