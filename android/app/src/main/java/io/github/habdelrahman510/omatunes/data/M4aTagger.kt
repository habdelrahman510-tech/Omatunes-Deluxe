package io.github.habdelrahman510.omatunes.data

import android.util.Log
import io.github.habdelrahman510.omatunes.online.WebbyResult
import org.jaudiotagger.audio.AudioFileIO
import org.jaudiotagger.tag.FieldKey
import org.jaudiotagger.tag.images.StandardArtwork
import java.io.File

/**
 * Writes Webby's metadata into the downloaded M4A before it reaches the library.
 *
 * MediaStore can carry a title column, but a SAF-only library reads the file itself, so
 * tagging is what makes a download look right in both scan modes. A malformed file is
 * left untouched rather than failing the download: it is still playable audio.
 */
internal object M4aTagger {

    fun tag(file: File, result: WebbyResult, artwork: ByteArray?) {
        runCatching {
            val audioFile = AudioFileIO.read(file)
            val tag = audioFile.tagOrCreateAndSetDefault
            tag.setField(FieldKey.TITLE, result.title)
            if (result.uploader.isNotBlank()) {
                tag.setField(FieldKey.ARTIST, result.uploader)
            }
            tag.setField(FieldKey.ALBUM, ALBUM)

            if (artwork != null && artwork.isNotEmpty()) {
                val art = StandardArtwork()
                art.binaryData = artwork
                art.mimeType = if (artwork.isPng()) "image/png" else "image/jpeg"
                art.description = "Cover"
                art.pictureType = PICTURE_TYPE_FRONT_COVER
                tag.setField(art)
            }
            audioFile.commit()
        }.onFailure { error ->
            // A file whose tags cannot be written is still playable audio, so this is a
            // warning, not a failed download.
            Log.w("M4aTagger", "could not tag ${file.name}", error)
        }
    }

    private fun ByteArray.isPng(): Boolean =
        size >= 8 &&
            this[0] == 0x89.toByte() &&
            this[1] == 0x50.toByte() &&
            this[2] == 0x4E.toByte() &&
            this[3] == 0x47.toByte()

    private const val ALBUM = "Webby"
    private const val PICTURE_TYPE_FRONT_COVER = 3
}
