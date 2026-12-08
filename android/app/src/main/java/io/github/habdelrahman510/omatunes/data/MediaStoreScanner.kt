package io.github.habdelrahman510.omatunes.data

import android.content.ContentUris
import android.content.Context
import android.database.Cursor
import android.os.Build
import android.provider.MediaStore

internal data class MediaStoreScan(
    val tracks: List<Track>,
    val error: Exception? = null,
)

/**
 * Reads the device audio index defensively.
 *
 * A provider is allowed to hand back nulls, missing columns, duplicate ids or an outright
 * exception. None of that should take the library down: each row is normalised, and a
 * failed query is reported to the caller instead of thrown into the UI.
 */
internal class MediaStoreScanner(private val context: Context) {

    fun scan(excludedPaths: List<String> = emptyList()): MediaStoreScan = try {
        MediaStoreScan(query(excludedPaths))
    } catch (error: Exception) {
        MediaStoreScan(emptyList(), error)
    }

    private fun query(excludedPaths: List<String>): List<Track> {
        val collection = MediaStore.Audio.Media.EXTERNAL_CONTENT_URI
        val projection = arrayOf(
            MediaStore.Audio.Media._ID,
            MediaStore.Audio.Media.TITLE,
            MediaStore.Audio.Media.ARTIST,
            MediaStore.Audio.Media.ALBUM,
            MediaStore.Audio.Media.ALBUM_ID,
            MediaStore.Audio.Media.DURATION,
            MediaStore.Audio.Media.TRACK,
            MediaStore.Audio.Media.YEAR,
            MediaStore.Audio.Media.RELATIVE_PATH,
            MediaStore.Audio.Media.DATA,
            MediaStore.Audio.Media.DATE_ADDED,
            MediaStore.Audio.Media.DISPLAY_NAME,
        )

        val clauses = mutableListOf("${MediaStore.Audio.Media.IS_MUSIC} != 0")
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            // A file still being written must not enter the library with a zero duration.
            clauses += "${MediaStore.MediaColumns.IS_PENDING} = 0"
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            clauses += "${MediaStore.MediaColumns.IS_TRASHED} = 0"
        }
        val sortOrder = "${MediaStore.Audio.Media.DATE_ADDED} DESC"

        val result = ArrayList<Track>()
        val seenIds = HashSet<Long>()
        context.contentResolver
            .query(collection, projection, clauses.joinToString(" AND "), null, sortOrder)
            ?.use { cursor ->
                val idCol = cursor.getColumnIndex(MediaStore.Audio.Media._ID)
                if (idCol < 0) return emptyList()
                val titleCol = cursor.getColumnIndex(MediaStore.Audio.Media.TITLE)
                val displayCol = cursor.getColumnIndex(MediaStore.Audio.Media.DISPLAY_NAME)
                val artistCol = cursor.getColumnIndex(MediaStore.Audio.Media.ARTIST)
                val albumCol = cursor.getColumnIndex(MediaStore.Audio.Media.ALBUM)
                val albumIdCol = cursor.getColumnIndex(MediaStore.Audio.Media.ALBUM_ID)
                val durationCol = cursor.getColumnIndex(MediaStore.Audio.Media.DURATION)
                val trackCol = cursor.getColumnIndex(MediaStore.Audio.Media.TRACK)
                val yearCol = cursor.getColumnIndex(MediaStore.Audio.Media.YEAR)
                val relCol = cursor.getColumnIndex(MediaStore.Audio.Media.RELATIVE_PATH)
                val dataCol = cursor.getColumnIndex(MediaStore.Audio.Media.DATA)
                val addedCol = cursor.getColumnIndex(MediaStore.Audio.Media.DATE_ADDED)

                while (cursor.moveToNext()) {
                    val id = cursor.longAt(idCol) ?: continue
                    if (id <= 0 || !seenIds.add(id)) continue
                    val albumId = cursor.longAt(albumIdCol) ?: 0L
                    val absolutePath = LibraryScan.canonicalPath(cursor.stringAt(dataCol))
                    if (excludedPaths.any { LibraryScan.isPathUnder(absolutePath, it) }) continue
                    val uri = ContentUris.withAppendedId(collection, id).toString()
                    result += Track(
                        key = uri,
                        uri = uri,
                        title = LibraryScan.title(
                            raw = cursor.stringAt(titleCol),
                            fileName = cursor.stringAt(displayCol),
                        ),
                        artist = LibraryScan.artist(cursor.stringAt(artistCol)),
                        album = LibraryScan.album(cursor.stringAt(albumCol)),
                        albumId = albumId,
                        durationMs = LibraryScan.durationMillis(cursor.longAt(durationCol)),
                        trackNumber = LibraryScan.trackNumber(cursor.intAt(trackCol)),
                        year = LibraryScan.year(cursor.intAt(yearCol)),
                        relativePath = cursor.stringAt(relCol),
                        absolutePath = absolutePath,
                        artUri = Track.albumArtUri(albumId),
                        addedAtMs = (cursor.longAt(addedCol) ?: 0L) * 1000L,
                    )
                }
            }
        return result
    }
}

private fun Cursor.stringAt(index: Int): String? =
    if (index < 0 || isNull(index)) null else runCatching { getString(index) }.getOrNull()

private fun Cursor.longAt(index: Int): Long? =
    if (index < 0 || isNull(index)) null else runCatching { getLong(index) }.getOrNull()

private fun Cursor.intAt(index: Int): Int? =
    if (index < 0 || isNull(index)) null else runCatching { getInt(index) }.getOrNull()
