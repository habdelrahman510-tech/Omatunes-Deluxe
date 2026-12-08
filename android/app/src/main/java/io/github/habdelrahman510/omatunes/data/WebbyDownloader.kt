package io.github.habdelrahman510.omatunes.data

import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.os.Environment
import android.provider.MediaStore
import android.util.Log
import androidx.documentfile.provider.DocumentFile
import io.github.habdelrahman510.omatunes.online.WebbyResult
import io.github.habdelrahman510.omatunes.online.WebbyService
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import java.io.File

/**
 * Saves a Webby stream as a tagged M4A in a place the scanner actually reads.
 *
 * A granted folder wins, because in SAF-only mode MediaStore is invisible to us. With no
 * folder grant, the file goes through MediaStore into `Music/Omatunes`, which is the
 * public location every Android music app understands.
 */
class WebbyDownloader(
    private val context: Context,
    private val safRoots: StateFlow<List<String>>,
    private val client: OkHttpClient,
) {

    private val webby = WebbyService(client)

    suspend fun download(result: WebbyResult, streamUrl: String): String =
        withContext(Dispatchers.IO) {
            val cacheFile = File.createTempFile("webby-", ".m4a", context.cacheDir)
            val plainFile = File.createTempFile("webby-plain-", ".m4a", context.cacheDir)
            try {
                Log.d("WebbyDownloader", "fetching ${streamUrl.take(80)}")
                fetch(streamUrl, cacheFile)
                Log.d("WebbyDownloader", "fetched ${cacheFile.length()} bytes")
                if (cacheFile.length() <= 0L) error("The download came back empty.")

                // Tag the unfragmented copy when the remux works; otherwise tag the
                // original, which may simply keep its existing metadata.
                val taggable = if (M4aRemuxer.remux(cacheFile, plainFile)) plainFile else cacheFile
                Log.d("WebbyDownloader", "remuxed=${taggable === plainFile}")
                M4aTagger.tag(taggable, result, fetchArtwork(result.thumbnail))
                val saved = save(taggable, displayName(result), result)
                Log.d("WebbyDownloader", "saved to $saved")
                saved
            } finally {
                cacheFile.delete()
                plainFile.delete()
            }
        }

    private fun fetch(url: String, target: File) {
        client.newCall(
            okhttp3.Request.Builder()
                .url(url)
                .header("User-Agent", WebbyService.WEB_USER_AGENT)
                .build(),
        ).execute().use { response ->
            if (!response.isSuccessful) error("The audio server answered ${response.code}.")
            response.body.byteStream().use { input ->
                target.outputStream().use { output -> input.copyTo(output) }
            }
        }
    }

    private fun fetchArtwork(url: String?): ByteArray? = runCatching {
        webby.fetchArtwork(url)
    }.getOrNull()

    private fun save(file: File, name: String, result: WebbyResult): String {
        val root = safRoots.value.firstOrNull()
        if (root != null) {
            val tree = runCatching { DocumentFile.fromTreeUri(context, Uri.parse(root)) }.getOrNull()
            val folder = tree?.let { parent ->
                parent.findFile(FOLDER_NAME) ?: parent.createDirectory(FOLDER_NAME)
            }
            if (folder != null && folder.isDirectory) {
                val target = folder.createFile(MIME_TYPE, name)
                    ?: error("The chosen folder refused the download.")
                context.contentResolver.openOutputStream(target.uri, "wt")?.use { output ->
                    file.inputStream().use { input -> input.copyTo(output) }
                } ?: error("The chosen folder could not be written.")
                return target.uri.toString()
            }
        }
        return saveToMediaStore(file, name, result)
    }

    private fun saveToMediaStore(file: File, name: String, result: WebbyResult): String {
        val resolver = context.contentResolver
        val values = ContentValues().apply {
            put(MediaStore.Audio.Media.DISPLAY_NAME, name)
            put(MediaStore.Audio.Media.MIME_TYPE, MIME_TYPE)
            put(
                MediaStore.Audio.Media.RELATIVE_PATH,
                "${Environment.DIRECTORY_MUSIC}/$FOLDER_NAME",
            )
            put(MediaStore.Audio.Media.IS_PENDING, 1)
            put(MediaStore.Audio.Media.TITLE, result.title)
            put(MediaStore.Audio.Media.ARTIST, result.uploader)
            put(MediaStore.Audio.Media.ALBUM, ALBUM)
            put(MediaStore.Audio.Media.DURATION, result.durationMs)
        }
        val collection = MediaStore.Audio.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        val uri = resolver.insert(collection, values)
            ?: error("Android would not reserve space for the download.")
        try {
            resolver.openOutputStream(uri)?.use { output ->
                file.inputStream().use { input -> input.copyTo(output) }
            } ?: error("Android would not open the download for writing.")
            values.clear()
            values.put(MediaStore.Audio.Media.IS_PENDING, 0)
            resolver.update(uri, values, null, null)
        } catch (error: Throwable) {
            runCatching { resolver.delete(uri, null, null) }
            throw error
        }
        return uri.toString()
    }

    private fun displayName(result: WebbyResult): String {
        val title = "${result.uploader} - ${result.title}"
            .replace(Regex("[\\\\/:*?\"<>|\\p{Cntrl}]"), "_")
            .replace(Regex("\\s+"), " ")
            .trim()
            .take(120)
            .ifBlank { "Webby" }
        return "$title [${result.videoId}].m4a"
    }

    private companion object {
        // "Webby" keeps the download visibly attributable and lands in a folder the
        // library already scans (a granted SAF root, or public Music/Webby).
        const val FOLDER_NAME = "Webby"
        const val ALBUM = "Webby"
        const val MIME_TYPE = "audio/mp4"
    }
}
