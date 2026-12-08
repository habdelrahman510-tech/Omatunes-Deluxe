package io.github.habdelrahman510.omatunes.online

import okhttp3.OkHttpClient
import org.schabi.newpipe.extractor.Image
import org.schabi.newpipe.extractor.MediaFormat
import org.schabi.newpipe.extractor.ServiceList
import org.schabi.newpipe.extractor.services.youtube.extractors.YoutubeMusicSearchExtractor
import org.schabi.newpipe.extractor.services.youtube.linkHandler.YoutubeSearchQueryHandlerFactory
import org.schabi.newpipe.extractor.stream.DeliveryMethod
import org.schabi.newpipe.extractor.stream.StreamInfo
import org.schabi.newpipe.extractor.stream.StreamInfoItem

/** One public YouTube Music result, before it becomes a track. */
data class WebbyResult(
    val videoId: String,
    val pageUrl: String,
    val title: String,
    val uploader: String,
    val durationMs: Long,
    val thumbnail: String?,
) {
    val subtitle: String
        get() = when {
            uploader.isBlank() -> ""
            durationMs > 0 -> "$uploader · ${durationLabel(durationMs)}"
            else -> uploader
        }
}

private fun durationLabel(ms: Long): String {
    val total = ms / 1000
    val minutes = total / 60
    val seconds = total % 60
    return if (minutes >= 60) {
        "%d:%02d:%02d".format(minutes / 60, minutes % 60, seconds)
    } else {
        "%d:%02d".format(minutes, seconds)
    }
}

/**
 * Anonymous YouTube Music search and stream resolution through NewPipe Extractor.
 *
 * There is no account here: only public pages, the same ones a logged-out browser can
 * open. A sign-in or bot check from YouTube is reported as a failure, never worked
 * around.
 */
class WebbyService(private val client: OkHttpClient) {

    fun search(query: String): List<WebbyResult> {
        val service = ServiceList.YouTube
        // The Music extractor reads its content filter unconditionally, so the songs
        // filter has to be explicit; a bare fromQuery(query) crashes it.
        val handler = service.searchQHFactory.fromQuery(
            query,
            listOf(YoutubeSearchQueryHandlerFactory.MUSIC_SONGS),
            "",
        )
        val extractor = YoutubeMusicSearchExtractor(service, handler)
        extractor.fetchPage()

        return extractor.initialPage.items
            .filterIsInstance<StreamInfoItem>()
            .mapNotNull { item ->
                val id = runCatching { service.streamLHFactory.getId(item.url) }.getOrNull()
                    ?: return@mapNotNull null
                WebbyResult(
                    videoId = id,
                    pageUrl = item.url,
                    title = item.name.orEmpty().ifBlank { "Unknown title" },
                    uploader = item.uploaderName.orEmpty(),
                    durationMs = item.duration.coerceAtLeast(0L) * 1000L,
                    thumbnail = item.thumbnails.bestUrl(),
                )
            }
            .distinctBy { it.videoId }
    }

    /**
     * Resolves the progressive M4A stream. DASH/OTF entries have no direct URL, so they
     * are deliberately skipped: v1 downloads and streams one file, not segments.
     */
    fun resolveM4aUrl(result: WebbyResult): String? =
        streamInfo(result).audioStreams.firstOrNull {
            it.deliveryMethod == DeliveryMethod.PROGRESSIVE_HTTP &&
                it.format == MediaFormat.M4A &&
                it.isUrl
        }?.content

    /** Playback can accept any progressive audio; downloads insist on M4A. */
    fun resolvePlaybackUrl(result: WebbyResult): String? {
        val streams = streamInfo(result).audioStreams
        return streams.firstOrNull {
            it.deliveryMethod == DeliveryMethod.PROGRESSIVE_HTTP &&
                it.format == MediaFormat.M4A &&
                it.isUrl
        }?.content ?: streams.firstOrNull {
            it.deliveryMethod == DeliveryMethod.PROGRESSIVE_HTTP && it.isUrl
        }?.content
    }

    private fun streamInfo(result: WebbyResult): StreamInfo =
        StreamInfo.getInfo(ServiceList.YouTube, result.pageUrl)

    /** Downloads the artwork so it can be embedded in the saved file. */
    fun fetchArtwork(url: String?): ByteArray? {
        if (url.isNullOrBlank()) return null
        return runCatching {
            client.newCall(
                okhttp3.Request.Builder()
                    .url(url)
                    .header("User-Agent", WEB_USER_AGENT)
                    .build(),
            ).execute().use { response ->
                if (!response.isSuccessful) return@use null
                val bytes = response.body.bytes()
                if (bytes.size > MAX_ARTWORK_BYTES) null else bytes
            }
        }.getOrNull()
    }

    private fun List<Image>.bestUrl(): String? =
        maxByOrNull { it.width.toLong() * it.height }?.url

    companion object {
        const val WEB_USER_AGENT =
            "Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 " +
                "(KHTML, like Gecko) Chrome/124.0.0.0 Mobile Safari/537.36"
        private const val MAX_ARTWORK_BYTES = 4 * 1024 * 1024
    }
}
