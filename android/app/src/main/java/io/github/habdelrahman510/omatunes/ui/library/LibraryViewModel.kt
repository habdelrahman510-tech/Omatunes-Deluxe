package io.github.habdelrahman510.omatunes.ui.library

import android.app.Application
import android.net.Uri
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import io.github.habdelrahman510.omatunes.OmatunesApplication
import io.github.habdelrahman510.omatunes.data.ExcludedFolder
import io.github.habdelrahman510.omatunes.data.LibrarySection
import io.github.habdelrahman510.omatunes.data.NavigationEntry
import io.github.habdelrahman510.omatunes.data.Track
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch

data class LibraryUiState(
    val tracks: List<Track> = emptyList(),
    val newSongs: List<Track> = emptyList(),
    val mostPlayed: List<Track> = emptyList(),
    val liked: List<Track> = emptyList(),
    val loading: Boolean = false,
    val needsPermission: Boolean = false,
)

class LibraryViewModel(application: Application) : AndroidViewModel(application) {

    private val graph = (application as OmatunesApplication).graph
    private val library = graph.library

    val safRoots: StateFlow<List<String>> = library.safRoots

    val excludedFolders: StateFlow<List<ExcludedFolder>> = library.excludedFolders

    val navigationEntries: StateFlow<List<NavigationEntry>> = graph.navigation.entries

    val uiState: StateFlow<LibraryUiState> = combine(
        library.tracks,
        graph.stats.stats,
        library.loading,
        library.needsPermission,
    ) { tracks, _, loading, needsPermission ->
        LibraryUiState(
            tracks = tracks,
            newSongs = tracks.take(NEW_SONGS_LIMIT),
            mostPlayed = graph.stats.mostPlayed(tracks, MOST_PLAYED_LIMIT),
            liked = graph.stats.likedTracks(tracks),
            loading = loading,
            needsPermission = needsPermission,
        )
    }.stateIn(
        viewModelScope,
        SharingStarted.WhileSubscribed(5_000),
        LibraryUiState(needsPermission = library.needsPermission.value),
    )

    init {
        refresh()
    }

    fun refresh() {
        viewModelScope.launch { library.refresh() }
    }

    fun onPermissionResult(granted: Boolean) {
        library.refreshPermissionState()
        if (granted) refresh()
    }

    /** Folder grants work without the broad audio permission, so both paths rescan. */
    fun addFolder(uri: Uri) {
        library.addSafRoot(uri)
        refresh()
    }

    fun removeFolder(uri: String) {
        library.removeSafRoot(uri)
        refresh()
    }

    fun addExcludedFolder(uri: Uri) {
        library.addExcludedFolder(uri)
        refresh()
    }

    fun removeExcludedFolder(uri: String) {
        library.removeExcludedFolder(uri)
        refresh()
    }

    fun setSectionVisible(section: LibrarySection, visible: Boolean) {
        graph.navigation.setVisible(section, visible)
    }

    fun moveSection(section: LibrarySection, delta: Int) {
        graph.navigation.move(section, delta)
    }

    fun resetNavigation() {
        graph.navigation.reset()
    }

    fun isLiked(key: String): Boolean = graph.stats.statsFor(key).liked

    fun toggleLike(key: String) = graph.stats.toggleLike(key)

    fun allTracks(): List<Track> = library.tracks.value

    private companion object {
        const val NEW_SONGS_LIMIT = 6
        const val MOST_PLAYED_LIMIT = 6
    }
}
