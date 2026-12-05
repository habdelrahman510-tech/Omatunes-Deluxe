package io.github.habdelrahman510.omatunes.ui.player

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Repeat
import androidx.compose.material.icons.rounded.RepeatOne
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.SkipPrevious
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.SliderState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.media3.common.Player
import io.github.habdelrahman510.omatunes.data.TrackStats
import io.github.habdelrahman510.omatunes.playback.PlayerUiState
import io.github.habdelrahman510.omatunes.ui.components.TrackArtwork
import io.github.habdelrahman510.omatunes.ui.components.formatDuration
import io.github.habdelrahman510.omatunes.ui.components.progressFraction
import io.github.habdelrahman510.omatunes.ui.theme.AccentGold
import io.github.habdelrahman510.omatunes.ui.theme.Charcoal
import io.github.habdelrahman510.omatunes.ui.theme.CharcoalRaised
import io.github.habdelrahman510.omatunes.ui.theme.TextMuted
import io.github.habdelrahman510.omatunes.ui.theme.TextPrimary
import io.github.habdelrahman510.omatunes.ui.theme.TextSecondary
import io.github.habdelrahman510.omatunes.ui.theme.TrackUnplayed

/**
 * §3: top toolbar, centred metadata, dominant artwork, one-row timeline, transport
 * flanked by shuffle and repeat, and the secondary queue/chevron actions at the foot.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NowPlayingScreen(
    state: PlayerUiState,
    stats: Map<String, TrackStats>,
    onClose: () -> Unit,
    onToggleLike: () -> Unit,
    onPlayPause: () -> Unit,
    onNext: () -> Unit,
    onPrevious: () -> Unit,
    onSeek: (Float) -> Unit,
    onToggleShuffle: () -> Unit,
    onCycleRepeat: () -> Unit,
    onSeekToQueueItem: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    var showQueue by remember { mutableStateOf(false) }
    var showInfo by remember { mutableStateOf(false) }
    var menuOpen by remember { mutableStateOf(false) }
    var scrubFraction by remember { mutableStateOf<Float?>(null) }

    val liked = state.mediaId?.let { stats[it]?.liked } == true
    val fraction = scrubFraction ?: state.progressFraction
    val actionTint = AccentGold.copy(alpha = 0.86f)

    Column(
        modifier = modifier
            .fillMaxSize()
            .safeDrawingPadding(),
    ) {
        // §3.2 — one compact row, X at the left, three actions at the right.
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(52.dp)
                .padding(horizontal = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onClose) {
                Icon(Icons.Rounded.Close, contentDescription = "Close", tint = actionTint, modifier = Modifier.size(20.dp))
            }
            Spacer(Modifier.weight(1f))
            IconButton(onClick = onToggleLike) {
                Icon(
                    imageVector = if (liked) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                    contentDescription = if (liked) "Unlike" else "Like",
                    tint = if (liked) AccentGold else actionTint,
                    modifier = Modifier.size(20.dp),
                )
            }
            IconButton(onClick = { showQueue = true }) {
                Icon(
                    Icons.AutoMirrored.Rounded.QueueMusic,
                    contentDescription = "Queue",
                    tint = actionTint,
                    modifier = Modifier.size(20.dp),
                )
            }
            Box {
                IconButton(onClick = { menuOpen = true }) {
                    Icon(Icons.Rounded.MoreVert, contentDescription = "More", tint = actionTint, modifier = Modifier.size(20.dp))
                }
                DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
                    DropdownMenuItem(
                        text = { Text("Track info") },
                        onClick = {
                            menuOpen = false
                            showInfo = true
                        },
                    )
                }
            }
        }

        Spacer(Modifier.height(10.dp))

        // §3.3 — title, album, artist, tightly grouped and centred.
        Text(
            text = state.title.ifBlank { "Nothing playing" },
            color = AccentGold,
            fontSize = 16.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            textAlign = TextAlign.Center,
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp),
        )
        Spacer(Modifier.height(5.dp))
        Text(
            text = state.album.ifBlank { " " },
            color = TextSecondary,
            fontSize = 13.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            textAlign = TextAlign.Center,
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp),
        )
        Text(
            text = state.artist.ifBlank { " " },
            color = TextMuted,
            fontSize = 12.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            textAlign = TextAlign.Center,
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp),
        )

        Spacer(Modifier.weight(1f))

        // §3.4 — the centrepiece, 75–78 % of the content width.
        TrackArtwork(
            artUri = state.artworkUri,
            cornerRadius = 14.dp,
            modifier = Modifier
                .fillMaxWidth(0.76f)
                .aspectRatio(1f)
                .align(Alignment.CenterHorizontally),
        )

        Spacer(Modifier.weight(1f))

        // §3.5 — current time left, slider centre, total duration right.
        val sliderState = remember { SliderState(value = fraction) }
        LaunchedEffect(fraction) {
            if (!sliderState.isDragging) sliderState.value = fraction
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = formatDuration((state.durationMs * fraction).toLong()),
                color = TextMuted,
                fontSize = 10.sp,
                modifier = Modifier.width(38.dp),
            )
            Slider(
                state = sliderState,
                onValueChange = { scrubFraction = it },
                onValueChangeFinished = {
                    onSeek(sliderState.value)
                    scrubFraction = null
                },
                colors = SliderDefaults.colors(
                    thumbColor = AccentGold,
                    activeTrackColor = AccentGold,
                    inactiveTrackColor = TrackUnplayed,
                ),
                thumb = {
                    Box(
                        modifier = Modifier
                            .size(10.dp)
                            .clip(CircleShape)
                            .background(AccentGold),
                    )
                },
                track = { slider ->
                    Canvas(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(2.dp),
                    ) {
                        val h = size.height
                        val radius = androidx.compose.ui.geometry.CornerRadius(h / 2f)
                        drawRoundRect(
                            color = TrackUnplayed,
                            size = size,
                            cornerRadius = radius,
                        )
                        drawRoundRect(
                            color = AccentGold,
                            size = androidx.compose.ui.geometry.Size(size.width * slider.value, h),
                            cornerRadius = radius,
                        )
                    }
                },
                modifier = Modifier
                    .weight(1f)
                    .height(32.dp),
            )
            Text(
                text = formatDuration(state.durationMs),
                color = TextMuted,
                fontSize = 10.sp,
                textAlign = TextAlign.End,
                modifier = Modifier.width(38.dp),
            )
        }

        Spacer(Modifier.height(8.dp))

        // §3.6 — shuffle | previous | play | next | repeat, play slightly more prominent.
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceEvenly,
        ) {
            IconButton(onClick = onToggleShuffle) {
                Icon(
                    Icons.Rounded.Shuffle,
                    contentDescription = "Shuffle",
                    tint = if (state.shuffle) AccentGold else TextMuted,
                    modifier = Modifier.size(20.dp),
                )
            }
            IconButton(onClick = onPrevious, enabled = state.hasPrevious) {
                Icon(
                    Icons.Rounded.SkipPrevious,
                    contentDescription = "Previous",
                    tint = if (state.hasPrevious) TextPrimary else TrackUnplayed,
                    modifier = Modifier.size(28.dp),
                )
            }
            Box(
                modifier = Modifier
                    .size(56.dp)
                    .clip(CircleShape)
                    .background(AccentGold)
                    .clickable(onClick = onPlayPause),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = if (state.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                    contentDescription = if (state.isPlaying) "Pause" else "Play",
                    tint = Charcoal,
                    modifier = Modifier.size(28.dp),
                )
            }
            IconButton(onClick = onNext, enabled = state.hasNext) {
                Icon(
                    Icons.Rounded.SkipNext,
                    contentDescription = "Next",
                    tint = if (state.hasNext) TextPrimary else TrackUnplayed,
                    modifier = Modifier.size(28.dp),
                )
            }
            IconButton(onClick = onCycleRepeat) {
                Icon(
                    imageVector = if (state.repeatMode == Player.REPEAT_MODE_ONE) {
                        Icons.Rounded.RepeatOne
                    } else {
                        Icons.Rounded.Repeat
                    },
                    contentDescription = "Repeat",
                    tint = if (state.repeatMode != Player.REPEAT_MODE_OFF) AccentGold else TextMuted,
                    modifier = Modifier.size(20.dp),
                )
            }
        }

        Spacer(Modifier.height(6.dp))

        // The reference's secondary queue/list and downward-chevron actions.
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp)
                .padding(bottom = 10.dp),
            horizontalArrangement = Arrangement.Center,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = { showQueue = true }) {
                Icon(
                    Icons.AutoMirrored.Rounded.QueueMusic,
                    contentDescription = "Open queue",
                    tint = actionTint,
                    modifier = Modifier.size(20.dp),
                )
            }
            Spacer(Modifier.width(28.dp))
            IconButton(onClick = onClose) {
                Icon(
                    Icons.Rounded.KeyboardArrowDown,
                    contentDescription = "Minimise player",
                    tint = actionTint,
                    modifier = Modifier.size(24.dp),
                )
            }
        }
    }

    if (showQueue) {
        ModalBottomSheet(
            onDismissRequest = { showQueue = false },
            containerColor = CharcoalRaised,
            contentColor = TextPrimary,
        ) {
            Text(
                text = "Queue",
                color = TextPrimary,
                fontSize = 18.sp,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.padding(horizontal = 20.dp, vertical = 12.dp),
            )
            LazyColumn(modifier = Modifier.fillMaxWidth()) {
                itemsIndexed(state.queue) { index, entry ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable {
                                onSeekToQueueItem(index)
                                showQueue = false
                            }
                            .padding(horizontal = 20.dp, vertical = 12.dp),
                    ) {
                        Text(
                            text = "${index + 1}",
                            color = if (index == state.currentIndex) AccentGold else TextMuted,
                            fontSize = 12.sp,
                            modifier = Modifier.width(24.dp),
                        )
                        Column {
                            Text(
                                entry.title,
                                color = if (index == state.currentIndex) AccentGold else TextPrimary,
                                fontSize = 14.sp,
                                maxLines = 1,
                            )
                            Text(entry.artist, color = TextMuted, fontSize = 12.sp, maxLines = 1)
                        }
                    }
                }
            }
            Spacer(Modifier.height(24.dp))
        }
    }

    if (showInfo) {
        AlertDialog(
            onDismissRequest = { showInfo = false },
            containerColor = CharcoalRaised,
            title = { Text("Track info", color = TextPrimary) },
            text = {
                Column {
                    InfoLine("Title", state.title)
                    InfoLine("Artist", state.artist)
                    InfoLine("Album", state.album)
                }
            },
            confirmButton = {
                TextButton(onClick = { showInfo = false }) {
                    Text("Close", color = AccentGold)
                }
            },
        )
    }
}

@Composable
private fun InfoLine(label: String, value: String) {
    Row(modifier = Modifier.padding(vertical = 3.dp)) {
        Text(label, color = TextMuted, fontSize = 12.sp, modifier = Modifier.widthIn(min = 64.dp))
        Text(value.ifBlank { "—" }, color = TextPrimary, fontSize = 13.sp)
    }
}
