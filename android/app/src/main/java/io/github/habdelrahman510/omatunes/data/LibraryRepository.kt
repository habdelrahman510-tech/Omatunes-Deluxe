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

    private val _excludedFolders = MutableStateFlow(loadExcludedFolders())
    val excludedFolders: StateFlow<List<ExcludedFolder>> = _excludedFolders.asStateFlow()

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

    /**
     * Adds a folder to the exclusion list.
     *
     * No URI permission is taken: an excluded folder is never read, so asking for access to
     * it would be a lie. Only the folder's identity is kept, which is enough to skip it.
     */
    fun addExcludedFolder(uri: Uri) {
        val folder = ExcludedFolder.parse(uri.toString()) ?: return
        val next = (_excludedFolders.value + folder).distinctBy { it.docId }
        persistExcludedFolders(next)
        _excludedFolders.value = next
    }

    fun removeExcludedFolder(uri: String) {
        val next = _excludedFolders.value.filterNot { it.uri == uri }
        persistExcludedFolders(next)
        _excludedFolders.value = next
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
                val exclusions = _excludedFolders.value
                val excludedPaths = exclusions.mapNotNull { it.absolutePath }
                val excludedDocIds = exclusions.map { it.docId }
                val media = if (canReadMedia) {
                    mediaStore.scan(excludedPaths)
                } else {
                    MediaStoreScan(emptyList())
                }
                val saf = if (roots.isNotEmpty()) {
                    safScanner.scan(roots, excludedDocIds)
                } else {
                    SafScan(emptyList())
                }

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

    private fun loadExcludedFolders(): List<ExcludedFolder> {
        val stored = prefs.getStringSet(KEY_EXCLUDED_FOLDERS, emptySet()).orEmpty()
        return stored.mapNotNull { ExcludedFolder.parse(it) }
            .distinctBy { it.docId }
            .sortedBy { it.docId.lowercase(java.util.Locale.ROOT) }
    }

    private fun persistExcludedFolders(folders: List<ExcludedFolder>) {
        prefs.edit().putStringSet(KEY_EXCLUDED_FOLDERS, folders.map { it.uri }.toSet()).apply()
    }

    private companion object {
        const val PREFS_FILE = "omatunes"
        const val KEY_SAF_ROOTS = "saf_roots"
        const val KEY_EXCLUDED_FOLDERS = "excluded_folders"
    }
}
