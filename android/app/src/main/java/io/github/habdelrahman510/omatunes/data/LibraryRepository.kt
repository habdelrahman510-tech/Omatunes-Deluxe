package io.github.habdelrahman510.omatunes.data

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import androidx.core.content.ContextCompat
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/**
 * The library: MediaStore plus any folders the user has granted through SAF.
 *
 * The device library is the default source, but a folder grant is enough on its own, so
 * the app remains usable when the broad audio permission is denied. Both sources are
 * merged by absolute path, with MediaStore winning when they describe the same file.
 */
class LibraryRepository(private val context: Context) {

    private val prefs = context.getSharedPreferences(PREFS_FILE, Context.MODE_PRIVATE)
    private val mediaStore = MediaStoreScanner(context)
    private val safScanner = SafTreeScanner(context)
    private val scanMutex = Mutex()

    private val _tracks = MutableStateFlow<List<Track>>(emptyList())
    val tracks: StateFlow<List<Track>> = _tracks.asStateFlow()

    private val _loading = MutableStateFlow(false)
    val loading: StateFlow<Boolean> = _loading.asStateFlow()

    private val _safRoots = MutableStateFlow(loadSafRoots())
    val safRoots: StateFlow<List<String>> = _safRoots.asStateFlow()

    private val _needsPermission = MutableStateFlow(
        !hasAudioPermission() && _safRoots.value.isEmpty(),
    )
    val needsPermission: StateFlow<Boolean> = _needsPermission.asStateFlow()

    fun hasAudioPermission(): Boolean {
        val permission = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            Manifest.permission.READ_MEDIA_AUDIO
        } else {
            Manifest.permission.READ_EXTERNAL_STORAGE
        }
        return ContextCompat.checkSelfPermission(context, permission) == PackageManager.PERMISSION_GRANTED
    }

    fun refreshPermissionState() {
        _needsPermission.value = !hasAudioPermission() && _safRoots.value.isEmpty()
    }

    /** Adds a SAF tree the user picked, keeping the grant across reboots. */
    fun addSafRoot(uri: Uri) {
        runCatching {
            context.contentResolver.takePersistableUriPermission(
                uri,
                Intent.FLAG_GRANT_READ_URI_PERMISSION,
            )
        }
        val next = (_safRoots.value + uri.toString()).distinct()
        persistRoots(next)
        _safRoots.value = next
        refreshPermissionState()
    }

    fun removeSafRoot(uri: String) {
        runCatching {
            context.contentResolver.releasePersistableUriPermission(
                Uri.parse(uri),
                Intent.FLAG_GRANT_READ_URI_PERMISSION,
            )
        }
        val next = _safRoots.value - uri
        persistRoots(next)
        _safRoots.value = next
        refreshPermissionState()
    }

    /** Rebuilds the library. Overlapping calls serialise instead of racing. */
    suspend fun refresh() = withContext(Dispatchers.IO) {
        scanMutex.withLock {
            val roots = _safRoots.value.map(Uri::parse)
            val canReadMedia = hasAudioPermission()
            _needsPermission.value = !canReadMedia && roots.isEmpty()
            if (!canReadMedia && roots.isEmpty()) {
                _loading.value = false
                return@withLock
            }

            _loading.value = true
            try {
                val media = if (canReadMedia) mediaStore.scan() else MediaStoreScan(emptyList())
                val saf = if (roots.isNotEmpty()) safScanner.scan(roots) else SafScan(emptyList())

                // Replace the library only when a source actually answered; a provider
                // that throws must not erase a perfectly good library.
                val mediaAnswered = media.error == null
                val safAnswered = roots.isEmpty() || saf.folders > 0
                if (mediaAnswered || safAnswered) {
                    _tracks.value = LibraryScan.sortedByNewest(
                        LibraryScan.merge(primary = media.tracks, secondary = saf.tracks),
                    )
                }
            } catch (_: Exception) {
                // Keep the previous scan; the next refresh will try again.
            } finally {
                _loading.value = false
            }
        }
    }

    private fun loadSafRoots(): List<String> {
        val stored = prefs.getStringSet(KEY_SAF_ROOTS, emptySet()).orEmpty()
        if (stored.isEmpty()) return emptyList()
        val granted = context.contentResolver.persistedUriPermissions
            .filter { it.isReadPermission }
            .map { it.uri.toString() }
            .toSet()
        val valid = stored.filter { it in granted }.distinct().sorted()
        if (valid.size != stored.size) persistRoots(valid)
        return valid
    }

    private fun persistRoots(roots: List<String>) {
        prefs.edit().putStringSet(KEY_SAF_ROOTS, roots.toSet()).apply()
    }

    private companion object {
        const val PREFS_FILE = "omatunes"
        const val KEY_SAF_ROOTS = "saf_roots"
    }
}
