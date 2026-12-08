package io.github.habdelrahman510.omatunes.data

import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaFormat
import android.media.MediaMuxer
import java.io.File

/**
 * Rewrites a downloaded M4A as a regular, unfragmented MP4.
 *
 * YouTube's progressive M4A is fragmented (`moov` followed by a stream of `moof`/`mdat`
 * pairs). Media3 plays that fine, but jaudiotagger cannot rewrite a fragmented file once
 * the embedded cover grows, so tagging fails and the saved track loses its metadata.
 * Remuxing first produces one `moov` with a plain sample table, which tags cleanly.
 *
 * Remuxing is best-effort: a file that cannot be remuxed is still valid audio, so the
 * caller falls back to the original.
 */
internal object M4aRemuxer {

    /** Returns true when [target] holds a complete unfragmented copy of [source]. */
    fun remux(source: File, target: File): Boolean {
        val extractor = MediaExtractor()
        var muxer: MediaMuxer? = null
        return try {
            extractor.setDataSource(source.absolutePath)
            val trackIndex = (0 until extractor.trackCount).firstOrNull { index ->
                extractor.getTrackFormat(index)
                    .getString(MediaFormat.KEY_MIME)
                    ?.startsWith("audio/") == true
            } ?: return false

            extractor.selectTrack(trackIndex)
            val format = extractor.getTrackFormat(trackIndex)
            val bufferSize = format.getInteger(MediaFormat.KEY_MAX_INPUT_SIZE)
                .takeIf { it > 0 } ?: DEFAULT_BUFFER_SIZE

            muxer = MediaMuxer(target.absolutePath, MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4)
            val outputTrack = muxer.addTrack(format)
            muxer.start()

            val buffer = java.nio.ByteBuffer.allocateDirect(bufferSize)
            val info = MediaCodec.BufferInfo()
            while (true) {
                val size = extractor.readSampleData(buffer, 0)
                if (size < 0) break
                info.set(
                    0,
                    size,
                    extractor.sampleTime.coerceAtLeast(0L),
                    extractor.sampleFlags,
                )
                muxer.writeSampleData(outputTrack, buffer, info)
                extractor.advance()
            }
            muxer.stop()
            true
        } catch (_: Throwable) {
            runCatching { target.delete() }
            false
        } finally {
            runCatching { muxer?.release() }
            runCatching { extractor.release() }
        }
    }

    private const val DEFAULT_BUFFER_SIZE = 512 * 1024
}
