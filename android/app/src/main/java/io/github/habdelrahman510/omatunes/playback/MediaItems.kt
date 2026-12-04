package io.github.habdelrahman510.omatunes.playback

import android.net.Uri
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import io.github.habdelrahman510.omatunes.data.Track

/** Track → MediaItem. The track key becomes the media id so stats survive queue rebuilds. */
fun Track.toMediaItem(): MediaItem = MediaItem.Builder()
    .setMediaId(key)
    .setUri(uri)
    .setMediaMetadata(
        MediaMetadata.Builder()
            .setTitle(title.ifBlank { "Unknown title" })
            .setArtist(artist)
            .setAlbumTitle(album)
            .setArtworkUri(artUri?.let(Uri::parse))
            .setIsBrowsable(false)
            .setIsPlayable(true)
            .build(),
    )
    .build()
