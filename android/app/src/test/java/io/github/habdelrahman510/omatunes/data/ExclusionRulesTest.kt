package io.github.habdelrahman510.omatunes.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Excluded folders are the one part of the library that can hide the operator's music, so
 * the matching rules are pinned down here: exact folder and descendants only, never a
 * sibling that merely shares a prefix.
 */
class ExclusionRulesTest {

    private val music = ExcludedFolder(
        uri = "content://com.android.externalstorage.documents/tree/primary%3AMusic",
        docId = "primary:Music",
    )

    @Test
    fun treeDocumentIdDecodesTreeAndDocumentUris() {
        assertEquals(
            "primary:Music/Radio",
            LibraryScan.treeDocumentId(
                "content://com.android.externalstorage.documents/tree/primary%3AMusic%2FRadio",
            ),
        )
        assertEquals(
            "primary:Music/Radio",
            LibraryScan.treeDocumentId(
                "content://com.android.externalstorage.documents/tree/primary%3AMusic%2FRadio" +
                    "/document/primary%3AMusic%2FRadio%2Fsong.mp3",
            ),
        )
        assertEquals(
            "primary:Music/My Folder",
            LibraryScan.treeDocumentId(
                "content://com.android.externalstorage.documents/tree/primary%3AMusic%2FMy%20Folder",
            ),
        )
        // A provider that does not expose a volume-qualified id cannot be reasoned about.
        assertNull(LibraryScan.treeDocumentId("content://media/external/audio/media/42"))
        assertNull(LibraryScan.treeDocumentId(null))
    }

    @Test
    fun plainPlusIsNotDecodedAsSpace() {
        assertEquals(
            "primary:Music/A+B",
            LibraryScan.treeDocumentId(
                "content://com.android.externalstorage.documents/tree/primary%3AMusic%2FA+B",
            ),
        )
    }

    @Test
    fun pathMatchingIncludesFolderAndDescendantsOnly() {
        val folder = "/storage/emulated/0/Music/Radio"

        assertTrue(LibraryScan.isPathUnder(folder, folder))
        assertTrue(LibraryScan.isPathUnder("$folder/Episode 1.mp3", folder))
        assertTrue(LibraryScan.isPathUnder("$folder/1999/track.flac", folder))
        assertTrue(LibraryScan.isPathUnder("/storage/emulated/0/Music/radio/x.mp3", folder))

        assertFalse(LibraryScan.isPathUnder("/storage/emulated/0/Music/Radiohead/x.mp3", folder))
        assertFalse(LibraryScan.isPathUnder("/storage/emulated/0/Music", folder))
        assertFalse(LibraryScan.isPathUnder(null, folder))
    }

    @Test
    fun documentIdMatchingIsVolumeAware() {
        assertTrue(LibraryScan.isDocumentIdUnder("primary:Music/Radio", "primary:Music"))
        assertTrue(LibraryScan.isDocumentIdUnder("primary:Music/Radio/x.mp3", "primary:Music"))
        assertFalse(LibraryScan.isDocumentIdUnder("primary:Music/Radiohead", "primary:Music/Radio"))
        assertFalse(LibraryScan.isDocumentIdUnder("1A2B-3C4D:Music/Radio", "primary:Music"))
    }

    @Test
    fun excludedFolderDerivesItsAbsolutePathAndLabel() {
        assertEquals("/storage/emulated/0/Music", music.absolutePath)
        assertEquals("Internal / Music", music.label)

        val sdCard = ExcludedFolder(
            uri = "content://com.android.externalstorage.documents/tree/1A2B-3C4D%3AMusic%2FDemos",
            docId = "1A2B-3C4D:Music/Demos",
        )
        assertEquals("/storage/1A2B-3C4D/Music/Demos", sdCard.absolutePath)
        assertEquals("1A2B-3C4D / Music/Demos", sdCard.label)

        assertEquals("Internal storage", ExcludedFolder("u", "primary:").label)
        assertEquals("SD card", ExcludedFolder("u", "1A2B-3C4D:").label)
    }

    @Test
    fun excludedFolderParseRejectsNonSafUris() {
        assertNull(ExcludedFolder.parse("content://media/external/audio/media/42"))
        assertNull(ExcludedFolder.parse(""))
        assertNull(ExcludedFolder.parse(null))
        assertEquals("primary:Music", ExcludedFolder.parse(music.uri)?.docId)
    }

    @Test
    fun sectionOrderRoundTripsThroughIds() {
        assertEquals(
            listOf(LibrarySection.NEW, LibrarySection.LIKED),
            LibrarySection.parse("new,liked,bogus"),
        )
        assertEquals(LibrarySection.ARTISTS, LibrarySection.fromId("artists"))
        assertNull(LibrarySection.fromId("now_playing"))
    }
}
