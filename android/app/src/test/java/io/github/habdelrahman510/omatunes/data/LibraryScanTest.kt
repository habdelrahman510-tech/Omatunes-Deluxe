package io.github.habdelrahman510.omatunes.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class LibraryScanTest {

    @Test
    fun isAudioFiltersExtensionsAndMime() {
        assertTrue(LibraryScan.isAudio("song.mp3", null))
        assertTrue(LibraryScan.isAudio("track.FLAC", "application/octet-stream"))
        assertTrue(LibraryScan.isAudio("audio_file", "audio/mp4"))
        assertTrue(LibraryScan.isAudio("podcast.m4a", null))
        assertTrue(LibraryScan.isAudio("stream.opus", null))

        assertFalse(LibraryScan.isAudio("cover.jpg", "image/jpeg"))
        assertFalse(LibraryScan.isAudio("notes.txt", "text/plain"))
        assertFalse(LibraryScan.isAudio(".nomedia", null))
        assertFalse(LibraryScan.isAudio(null, null))
    }

    @Test
    fun titleFallbackCleansExtension() {
        assertEquals("Midnight Drive", LibraryScan.title("Midnight Drive", "01-drive.mp3"))
        assertEquals("01-drive", LibraryScan.title("<unknown>", "01-drive.mp3"))
        assertEquals("01-drive", LibraryScan.title(null, "01-drive.mp3"))
        assertEquals("01-drive", LibraryScan.title("   ", "01-drive.m4a"))
        assertEquals("Unknown title", LibraryScan.title(null, null))
    }

    @Test
    fun artistAndAlbumCleanUnknown() {
        assertEquals("The Lantern Club", LibraryScan.artist("The Lantern Club"))
        assertEquals("", LibraryScan.artist("<unknown>"))
        assertEquals("", LibraryScan.artist("unknown"))
        assertEquals("", LibraryScan.artist(null))

        assertEquals("Night Roads", LibraryScan.album("Night Roads"))
        assertEquals("", LibraryScan.album("<unknown>"))
        assertEquals("", LibraryScan.album("null"))
    }

    @Test
    fun trackNumberParsing() {
        assertEquals(3, LibraryScan.trackNumber("3/12"))
        assertEquals(5, LibraryScan.trackNumber("05"))
        assertEquals(1, LibraryScan.trackNumber(1))
        assertEquals(0, LibraryScan.trackNumber(-1))
        assertEquals(0, LibraryScan.trackNumber("A1"))
        assertEquals(0, LibraryScan.trackNumber(null as String?))
    }

    @Test
    fun yearParsing() {
        assertEquals(2024, LibraryScan.year("2024"))
        assertEquals(2024, LibraryScan.year("2024-05-12"))
        assertEquals(2024, LibraryScan.year(2024))
        assertEquals(0, LibraryScan.year(500))
        assertEquals(0, LibraryScan.year("unknown"))
        assertEquals(0, LibraryScan.year(null as String?))
    }

    @Test
    fun documentIdToPathResolvesPrimaryAndExternal() {
        assertEquals(
            "/storage/emulated/0/Music/Album/track.m4a",
            LibraryScan.documentIdToPath("primary:Music/Album/track.m4a"),
        )
        assertEquals(
            "/storage/emulated/0/Music/track.mp3",
            LibraryScan.documentIdToPath("home:Music/track.mp3"),
        )
        assertEquals(
            "/storage/0123-4567/Music/track.flac",
            LibraryScan.documentIdToPath("0123-4567:Music/track.flac"),
        )
        assertNull(LibraryScan.documentIdToPath("invalid_id_without_colon"))
        assertNull(LibraryScan.documentIdToPath(":no_volume"))
        assertNull(LibraryScan.documentIdToPath("primary:"))
    }

    @Test
    fun canonicalPathNormalizesSlashes() {
        assertEquals("/storage/emulated/0/Music", LibraryScan.canonicalPath("///storage//emulated///0/Music///"))
        assertNull(LibraryScan.canonicalPath(""))
        assertNull(LibraryScan.canonicalPath("   "))
        assertNull(LibraryScan.canonicalPath(null))
    }

    @Test
    fun mergeFavorsPrimaryByCanonicalPath() {
        val msTrack = Track(
            key = "content://media/external/audio/media/42",
            uri = "content://media/external/audio/media/42",
            title = "Tagged Title",
            artist = "Tagged Artist",
            album = "Tagged Album",
            albumId = 10L,
            durationMs = 180_000,
            trackNumber = 1,
            year = 2026,
            absolutePath = "/storage/emulated/0/Music/test.m4a",
            artUri = "content://media/external/audio/albumart/10",
        )
        val safDuplicate = Track(
            key = "file:/storage/emulated/0/Music/test.m4a",
            uri = "content://com.android.externalstorage.documents/document/primary%3AMusic%2Ftest.m4a",
            title = "test",
            artist = "",
            album = "",
            albumId = 0L,
            durationMs = 180_000,
            trackNumber = 0,
            year = 0,
            absolutePath = "/storage/emulated/0/Music/test.m4a",
            artUri = null,
        )
        val safUnique = Track(
            key = "saf:content://some.custom.provider/doc/99",
            uri = "content://some.custom.provider/doc/99",
            title = "Unique SAF Song",
            artist = "SAF Artist",
            album = "",
            albumId = 0L,
            durationMs = 120_000,
            trackNumber = 0,
            year = 0,
        )

        val merged = LibraryScan.merge(listOf(msTrack), listOf(safDuplicate, safUnique))
        assertEquals(2, merged.size)
        assertEquals("content://media/external/audio/media/42", merged[0].key)
        assertEquals("Tagged Title", merged[0].title)
        assertEquals("saf:content://some.custom.provider/doc/99", merged[1].key)
    }

    @Test
    fun sortedByNewestOrdersByTimestampThenTitle() {
        val t1 = Track("k1", "u1", "Alpha", "A", "Alb", 0, 1000, 1, 2020, addedAtMs = 500)
        val t2 = Track("k2", "u2", "Beta", "A", "Alb", 0, 1000, 2, 2020, addedAtMs = 1000)
        val t3 = Track("k3", "u3", "Charlie", "A", "Alb", 0, 1000, 3, 2020, addedAtMs = 500)

        val sorted = LibraryScan.sortedByNewest(listOf(t1, t2, t3))
        assertEquals(listOf("Beta", "Alpha", "Charlie"), sorted.map { it.title })
    }
}
