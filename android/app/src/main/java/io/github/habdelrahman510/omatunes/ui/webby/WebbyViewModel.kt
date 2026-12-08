package io.github.habdelrahman510.omatunes.ui.webby

import android.app.Application
import android.util.Log
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.viewModelScope
import io.github.habdelrahman510.omatunes.OmatunesApplication
import io.github.habdelrahman510.omatunes.data.Track
import io.github.habdelrahman510.omatunes.online.WebbyResult
import io.github.habdelrahman510.omatunes.playback.PlayerViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.schabi.newpipe.extractor.exceptions.AgeRestrictedContentException
import org.schabi.newpipe.extractor.exceptions.ContentNotAvailableException
import org.schabi.newpipe.extractor.exceptions.GeographicRestrictionException
import org.schabi.newpipe.extractor.exceptions.PaidContentException
import org.schabi.newpipe.extractor.exceptions.PrivateContentException
import org.schabi.newpipe.extractor.exceptions.ReCaptchaException
import org.schabi.newpipe.extractor.exceptions.SignInConfirmNotBotException
import java.io.IOException

data class WebbyUiState(
    val query: String = "",
    val searching: Boolean = false,
    val results: List<WebbyResult> = emptyList(),
    val busy: Set<String> = emptySet(),
    val saved: Set<String> = emptySet(),
    val notice: String? = null,
    val noticeIsError: Boolean = false,
) {
    fun isBusy(result: WebbyResult): Boolean = result.videoId in busy
    fun isSaved(result: WebbyResult): Boolean = result.videoId in saved
}

/**
 * Webby's Android state.
 *
 * Search and preparation happen on IO; the UI only ever sees intent, a spinner and a
 * result. Downloads land in the library and are marked as saved for the session.
 */
class WebbyViewModel(
    application: Application,
    private val player: PlayerViewModel,
) : AndroidViewModel(application) {

    private val graph = (application as OmatunesApplication).graph

    private val _state = MutableStateFlow(WebbyUiState())
    val state: StateFlow<WebbyUiState> = _state.asStateFlow()

    private var searchJob: Job? = null

    fun onQueryChange(value: String) {
        _state.update { it.copy(query = value) }
    }

    fun search() {
        val query = _state.value.query.trim()
        if (query.isEmpty() || _state.value.searching) return
        searchJob?.cancel()
        searchJob = viewModelScope.launch {
            _state.update { it.copy(searching = true, notice = null) }
            Log.d(TAG, "searching for $query")
            runCatching { withContext(Dispatchers.IO) { graph.webby.search(query) } }
                .onSuccess { results ->
                    Log.d(TAG, "search returned ${results.size} results")
                    _state.update {
                        it.copy(
                            searching = false,
                            results = results,
                            notice = if (results.isEmpty()) "No songs matched \"$query\"." else null,
                            noticeIsError = false,
                        )
                    }
                }
                .onFailure { error ->
                    Log.w(TAG, "search failed", error)
                    _state.update {
                        it.copy(
                            searching = false,
                            results = emptyList(),
                            notice = friendly(error),
                            noticeIsError = true,
                        )
                    }
                }
        }
    }

    fun play(result: WebbyResult) {
        if (result.videoId in _state.value.busy) return
        viewModelScope.launch {
            busy(result, true)
            val url = runCatching {
                withContext(Dispatchers.IO) { graph.webby.resolvePlaybackUrl(result) }
            }.getOrNull()
            busy(result, false)
            if (url.isNullOrBlank()) {
                notice("This track can't be streamed without an account.", error = true)
                return@launch
            }
            player.play(listOf(result.toTrack(url)), 0)
        }
    }

    fun download(result: WebbyResult) {
        if (result.videoId in _state.value.busy || result.videoId in _state.value.saved) return
        viewModelScope.launch {
            busy(result, true)
            Log.d(TAG, "download ${result.videoId}: resolving")
            val outcome = runCatching {
                val url = withContext(Dispatchers.IO) { graph.webby.resolveM4aUrl(result) }
                    ?: error("No M4A stream is offered for this track.")
                Log.d(TAG, "download ${result.videoId}: fetching stream")
                withContext(Dispatchers.IO) { graph.webbyDownloader.download(result, url) }
            }
            outcome
                .onSuccess {
                    Log.d(TAG, "download ${result.videoId}: saved")
                    _state.update { it.copy(saved = it.saved + result.videoId) }
                    notice("Saved to your library.", error = false)
                    graph.library.refresh()
                }
                .onFailure { error ->
                    Log.w(TAG, "download ${result.videoId} failed", error)
                    notice(friendly(error), error = true)
                }
            busy(result, false)
        }
    }

    fun dismissNotice() {
        _state.update { it.copy(notice = null) }
    }

    private fun busy(result: WebbyResult, value: Boolean) {
        _state.update {
            it.copy(busy = if (value) it.busy + result.videoId else it.busy - result.videoId)
        }
    }

    private fun notice(text: String, error: Boolean) {
        _state.update { it.copy(notice = text, noticeIsError = error) }
    }

    private fun friendly(error: Throwable): String = when (error) {
        is SignInConfirmNotBotException ->
            "YouTube asked for a sign-in check. Webby is anonymous, so try again later."
        is ReCaptchaException ->
            "YouTube asked for a captcha. Try again in a moment."
        is AgeRestrictedContentException ->
            "That track is age-restricted, which needs an account."
        is GeographicRestrictionException ->
            "That track is not available in this country."
        is PaidContentException ->
            "That track is paid content."
        is PrivateContentException ->
            "That track is private."
        is ContentNotAvailableException ->
            "That track is no longer available."
        is IOException ->
            "No connection to YouTube Music. Check the network and try again."
        else ->
            error.message?.takeIf { it.isNotBlank() } ?: "Webby could not finish that request."
    }

    private fun WebbyResult.toTrack(url: String): Track = Track(
        key = "webby:$videoId",
        uri = url,
        title = title,
        artist = uploader,
        album = "Webby",
        albumId = 0L,
        durationMs = durationMs,
        trackNumber = 0,
        year = 0,
        artUri = thumbnail,
    )

    companion object {
        private const val TAG = "Webby"

        fun factory(application: Application, player: PlayerViewModel): ViewModelProvider.Factory =
            object : ViewModelProvider.Factory {
                @Suppress("UNCHECKED_CAST")
                override fun <T : ViewModel> create(modelClass: Class<T>): T =
                    WebbyViewModel(application, player) as T
            }
    }
}
