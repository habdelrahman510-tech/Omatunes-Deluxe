package io.github.habdelrahman510.omatunes.data

import android.content.Context
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.provider.DocumentsContract
import androidx.documentfile.provider.DocumentFile

internal data class SafScan(
    val tracks: List<Track>,
    val folders: Int = 0,
    val truncated: Boolean = false,
    val errors: Int = 0,
)

/**
 * Walks user-granted SAF trees and reads tags with MediaMetadataRetriever.
 *
 * SAF matters because it works without READ_MEDIA_AUDIO and can reach folders MediaStore
 * never indexed. The walk is bounded, honour `.nomedia`, and degrades to filename-only
 * metadata instead of dropping a file when a tag is malformed.
 */
internal class SafTreeScanner(private val context: Context) {

    fun scan(roots: List<Uri>, excludedDocIds: List<String> = emptyList()): SafScan {
        val tracks = ArrayList<Track>()
        var folders = 0
        var errors = 0
        var truncated = false

        for (root in roots) {
            if (tracks.size >= LibraryScan.MAX_SAF_FILES) {
                truncated = true
                break
            }
            val rootDocId = LibraryScan.treeDocumentId(root.toString())
            if (rootDocId != null && excludedDocIds.any { LibraryScan.isDocumentIdUnder(rootDocId, it) }) {
                continue
            }
            val tree = runCatching { DocumentFile.fromTreeUri(context, root) }.getOrNull()
            if (tree == null || !tree.isDirectory) {
                errors++
                continue
            }
            folders++
            walk(
                directory = tree,
                depth = 0,
                tracks = tracks,
                excludedDocIds = excludedDocIds,
                onError = { errors++ },
                onTruncate = { truncated = true },
            )
        }
        return SafScan(tracks = tracks, folders = folders, truncated = truncated, errors = errors)
    }

    private fun walk(
        directory: DocumentFile,
        depth: Int,
        tracks: MutableList<Track>,
        excludedDocIds: List<String>,
        onError: () -> Unit,
        onTruncate: () -> Unit,
    ) {
        if (depth > LibraryScan.MAX_SAF_DEPTH || tracks.size >= LibraryScan.MAX_SAF_FILES) {
            onTruncate()
            return
        }
        val children = runCatching { directory.listFiles() }.getOrElse {
            onError()
            return
        }
        // The marker means "do not index this subtree"; MediaStore honours it too.
        if (children.any { it.name.equals(".nomedia", ignoreCase = true) }) return

        for (child in children) {
            if (tracks.size >= LibraryScan.MAX_SAF_FILES) {
                onTruncate()
                return
            }
            val name = child.name ?: continue
            if (name.startsWith(".")) continue
            val childDocId = LibraryScan.treeDocumentId(child.uri.toString())
            if (childDocId != null && excludedDocIds.any { LibraryScan.isDocumentIdUnder(childDocId, it) }) {
                continue
            }
            if (child.isDirectory) {
                walk(child, depth + 1, tracks, excludedDocIds, onError, onTruncate)
                continue
            }
            if (!child.isFile || !LibraryScan.isAudio(name, child.type)) continue
            tracks += read(child, name)
        }
    }

    private fun read(file: DocumentFile, name: String): Track {
        var title: String? = null
        var artist: String? = null
        var album: String? = null
        var durationMs = 0L
        var trackNumber = 0
        var year = 0

        val retriever = MediaMetadataRetriever()
        try {
            retriever.setDataSource(context, file.uri)
            title = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_TITLE)
            artist = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_ARTIST)
                ?: retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_ALBUMARTIST)
            album = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_ALBUM)
            durationMs = LibraryScan.durationMillis(
                retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION),
            )
            trackNumber = LibraryScan.trackNumber(
                retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_CD_TRACK_NUMBER),
            )
            year = LibraryScan.year(
                retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_YEAR),
            )
        } catch (_: Exception) {
            // Keep the file: a playable track with a filename is better than a hole.
        } finally {
            runCatching { retriever.release() }
        }

        val absolutePath = pathFor(file.uri)
        return Track(
            key = absolutePath?.let { "file:$it" } ?: "saf:${file.uri}",
            uri = file.uri.toString(),
            title = LibraryScan.title(title, name),
            artist = LibraryScan.artist(artist),
            album = LibraryScan.album(album),
            albumId = 0L,
            durationMs = durationMs,
            trackNumber = trackNumber,
            year = year,
            relativePath = null,
            absolutePath = absolutePath,
            artUri = null,
            addedAtMs = runCatching { file.lastModified() }.getOrDefault(0L),
        )
    }

    /**
     * Maps an external-storage document URI to the same absolute path MediaStore would
     * report, so the merge step can collapse the duplicate instead of showing it twice.
     */
    private fun pathFor(uri: Uri): String? {
        if (uri.authority != EXTERNAL_STORAGE_AUTHORITY) return null
        val documentId = runCatching { DocumentsContract.getDocumentId(uri) }.getOrNull() ?: return null
        return LibraryScan.canonicalPath(LibraryScan.documentIdToPath(documentId))
    }

    private companion object {
        const val EXTERNAL_STORAGE_AUTHORITY = "com.android.externalstorage.documents"
    }
}
