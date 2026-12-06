package io.github.habdelrahman510.omatunes.data

import android.net.Uri

/**
 * A single playable audio item.
 *
 * [uri] is always the canonical playable location. For MediaStore entries that is a
 * content:// URI; for files under a SAF tree it is a documents URI.
 */
data class Track(
    val key: String,
    val uri: String,
    val title: String,
    val artist: String,
    val album: String,
    val albumId: Long,
    val durationMs: Long,
    val trackNumber: Int,
    val year: Int,
    val relativePath: String? = null,
    val absolutePath: String? = null,
    val artUri: String? = null,
    /** Epoch millis when the file was added or last modified; drives "New Songs". */
    val addedAtMs: Long = 0L,
) {
    val subtitle: String
        get() = when {
            artist.isNotBlank() && artist != "<unknown>" -> artist
            album.isNotBlank() -> album
            else -> ""
        }

    companion object {
        fun albumArtUri(albumId: Long): String? =
            if (albumId > 0) Uri.parse("content://media/external/audio/albumart/$albumId").toString() else null
    }
}
