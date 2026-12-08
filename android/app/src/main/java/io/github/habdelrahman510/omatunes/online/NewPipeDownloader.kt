package io.github.habdelrahman510.omatunes.online

import okhttp3.MediaType.Companion.toMediaTypeOrNull
import okhttp3.OkHttpClient
import okhttp3.RequestBody.Companion.toRequestBody
import org.schabi.newpipe.extractor.downloader.Downloader
import org.schabi.newpipe.extractor.downloader.Request
import org.schabi.newpipe.extractor.downloader.Response

/**
 * NewPipe Extractor's network seam, backed by the same OkHttp client the rest of the
 * app uses. Extractor does the public-page parsing; this only moves bytes.
 */
internal class NewPipeDownloader(private val client: OkHttpClient) : Downloader() {

    override fun execute(request: Request): Response {
        val method = request.httpMethod().uppercase()
        val body = if (method == "POST" || method == "PUT" || method == "PATCH") {
            (request.dataToSend() ?: ByteArray(0)).toRequestBody(JSON)
        } else {
            null
        }

        val builder = okhttp3.Request.Builder()
            .url(request.url())
            .method(method, body)
        request.headers().forEach { (name, values) ->
            values.forEach { value -> builder.addHeader(name, value) }
        }

        client.newCall(builder.build()).execute().use { response ->
            return Response(
                response.code,
                response.message,
                response.headers.toMultimap(),
                response.body.string(),
                response.request.url.toString(),
            )
        }
    }

    private companion object {
        val JSON = "application/json; charset=utf-8".toMediaTypeOrNull()
    }
}
