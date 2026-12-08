package io.github.habdelrahman510.omatunes.ui.components

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Album
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.Star
import androidx.compose.ui.graphics.vector.ImageVector
import io.github.habdelrahman510.omatunes.data.LibrarySection

/**
 * The one place a library page gets its glyph, shared by the navigation strip and the
 * Settings editor so the two can never disagree.
 */
val LibrarySection.icon: ImageVector
    get() = when (this) {
        LibrarySection.NEW -> Icons.Rounded.AutoAwesome
        LibrarySection.SONGS -> Icons.Rounded.MusicNote
        LibrarySection.ARTISTS -> Icons.Rounded.Person
        LibrarySection.ALBUMS -> Icons.Rounded.Album
        LibrarySection.LIKED -> Icons.Rounded.Star
    }
