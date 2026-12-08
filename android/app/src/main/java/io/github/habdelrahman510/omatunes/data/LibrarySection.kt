package io.github.habdelrahman510.omatunes.data

/**
 * A top-level library destination.
 *
 * These are the pages of the library pager and the icons of the navigation strip. Their
 * order and visibility are user-editable in Settings → Interface → Navigation, so this
 * enum is the single source of truth for what a destination *is*. Now Playing and the
 * Equalizer are deliberately not here: Now Playing is a dock/sheet, and the Equalizer is
 * reached from inside it, not from the main navigation.
 */
enum class LibrarySection(val id: String, val title: String) {
    NEW("new", "New songs"),
    SONGS("songs", "Songs"),
    ARTISTS("artists", "Artists"),
    ALBUMS("albums", "Albums"),
    LIKED("liked", "Liked");

    companion object {
        /** The strip's original layout, used until the user rearranges it. */
        val DEFAULT_ORDER: List<LibrarySection> = listOf(ARTISTS, ALBUMS, SONGS, NEW, LIKED)

        fun fromId(id: String?): LibrarySection? = entries.firstOrNull { it.id == id?.trim() }

        fun parse(csv: String?): List<LibrarySection> =
            csv.orEmpty().split(',').mapNotNull { fromId(it) }.distinct()
    }
}
