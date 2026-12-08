package io.github.habdelrahman510.omatunes.data

import android.media.MediaExtractor
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.jaudiotagger.audio.AudioFileIO
import org.jaudiotagger.tag.FieldKey
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.Base64

/**
 * The download pipeline, on a real device, without YouTube in the loop.
 *
 * YouTube's progressive M4A is fragmented. This proves that our remux turns that into a
 * plain MP4 whose tags (including artwork) can be rewritten, and that Android can still
 * decode the result. A synthetic silent clip is used so the test is deterministic and
 * independent of the network.
 */
@RunWith(AndroidJUnit4::class)
class WebbyPipelineTest {

    private val instrumentation = InstrumentationRegistry.getInstrumentation()

    @Test
    fun remuxesFragmentedM4aAndThenTagsIt() {
        val cache = instrumentation.targetContext.cacheDir
        val fragmented = File(cache, "fragmented.m4a")
        instrumentation.context.assets.open("fragmented.m4a").use { input ->
            fragmented.outputStream().use { input.copyTo(it) }
        }
        assertTrue("test asset should be fragmented", "moof" in topLevelBoxes(fragmented))

        val plain = File(cache, "plain.m4a")
        assertTrue("remux should succeed", M4aRemuxer.remux(fragmented, plain))
        assertTrue("remuxed file should not be empty", plain.length() > 0L)
        assertFalse("remuxed file must not stay fragmented", "moof" in topLevelBoxes(plain))

        val result = io.github.habdelrahman510.omatunes.online.WebbyResult(
            videoId = "testVideo01",
            pageUrl = "https://music.youtube.com/watch?v=testVideo01",
            title = "Test Song",
            uploader = "Test Artist",
            durationMs = 3_000,
            thumbnail = null,
        )
        M4aTagger.tag(plain, result, COVER)

        val tag = AudioFileIO.read(plain).tag
        assertNotNull("a tag should exist after tagging", tag)
        assertEquals("Test Song", tag.getFirst(FieldKey.TITLE))
        assertEquals("Test Artist", tag.getFirst(FieldKey.ARTIST))
        assertEquals("Webby", tag.getFirst(FieldKey.ALBUM))
        assertNotNull("artwork should be embedded", tag.firstArtwork)
        assertEquals(COVER.size, tag.firstArtwork.binaryData.size)

        val extractor = MediaExtractor()
        try {
            extractor.setDataSource(plain.absolutePath)
            assertTrue("the tagged file must still have an audio track", extractor.trackCount > 0)
        } finally {
            extractor.release()
        }
    }

    private fun topLevelBoxes(file: File): List<String> {
        val bytes = file.readBytes()
        val boxes = mutableListOf<String>()
        var offset = 0
        while (offset + 8 <= bytes.size) {
            val buffer = ByteBuffer.wrap(bytes, offset, 8).order(ByteOrder.BIG_ENDIAN)
            var size = buffer.int.toLong() and 0xFFFFFFFFL
            val type = String(bytes, offset + 4, 4, Charsets.ISO_8859_1)
            boxes += type
            if (size == 0L) break
            if (size == 1L) {
                if (offset + 16 > bytes.size) break
                size = ByteBuffer.wrap(bytes, offset + 8, 8).order(ByteOrder.BIG_ENDIAN).long
            }
            if (size < 8) break
            offset += size.toInt()
        }
        return boxes
    }

    private companion object {
        /** A 1x1 JPEG; jaudiotagger stores the bytes without decoding them. */
        val COVER: ByteArray = Base64.getDecoder().decode(
            "/9j/4AAQSkZJRgABAQEAYABgAAD/2wBDAAgGBgcGBQgHBwcJCQgKDBQNDAsLDBkSEw8UHRofHh0a" +
                "HBwgJC4nICIsIxwcKDcpLDAxNDQ0Hyc5PTgyPC4zNDL/wAALCAABAAEBAREA/8QAFAABAAAAAAAA" +
                "AAAAAAAAAAAACf/EABQQAQAAAAAAAAAAAAAAAAAAAAD/2gAIAQEAAD8AKp//2Q==",
        )
    }
}
