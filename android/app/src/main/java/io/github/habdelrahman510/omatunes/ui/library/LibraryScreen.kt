package io.github.habdelrahman510.omatunes.ui.library

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.habdelrahman510.omatunes.data.Track
import io.github.habdelrahman510.omatunes.playback.PlayerUiState
import io.github.habdelrahman510.omatunes.ui.components.CompactTrackRow
import io.github.habdelrahman510.omatunes.ui.components.SectionHeader
import io.github.habdelrahman510.omatunes.ui.theme.AccentGold
import io.github.habdelrahman510.omatunes.ui.theme.CharcoalRaised
import io.github.habdelrahman510.omatunes.ui.theme.TextMuted
import io.github.habdelrahman510.omatunes.ui.theme.TextPrimary
import io.github.habdelrahman510.omatunes.ui.theme.TextSecondary
import io.github.habdelrahman510.omatunes.ui.theme.TrackUnplayed

@Composable
fun LibraryScreen(
    uiState: LibraryUiState,
    playerState: PlayerUiState,
    onOpenNowPlaying: () -> Unit,
    onPlay: (List<Track>, Int) -> Unit,
    onOpenSettings: () -> Unit,
    onRequestPermission: () -> Unit,
    onRefresh: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var query by remember { mutableStateOf("") }
    var searching by remember { mutableStateOf(false) }
    var expanded by remember { mutableStateOf(false) }

    val filtered = remember(query, uiState.tracks) {
        val q = query.trim()
        if (q.isEmpty()) emptyList() else uiState.tracks.filter { track ->
            track.title.contains(q, ignoreCase = true) ||
                track.artist.contains(q, ignoreCase = true) ||
                track.album.contains(q, ignoreCase = true)
        }
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .safeDrawingPadding(),
    ) {
        LibraryToolbar(
            searching = searching,
            query = query,
            onQueryChange = { query = it },
            onToggleSearch = {
                searching = !searching
                if (!searching) query = ""
            },
            onOpenSettings = onOpenSettings,
            onRefresh = onRefresh,
        )

        when {
            uiState.needsPermission -> PermissionPrompt(onRequestPermission = onRequestPermission)
            uiState.loading && uiState.tracks.isEmpty() -> LoadingState()
            uiState.tracks.isEmpty() -> EmptyState(onRefresh = onRefresh)
            searching && query.isNotBlank() -> SearchResults(
                results = filtered,
                playerState = playerState,
                onPlay = onPlay,
            )
            else -> LibraryContent(
                uiState = uiState,
                playerState = playerState,
                expanded = expanded,
                onToggleExpanded = { expanded = !expanded },
                onPlay = onPlay,
            )
        }
    }
}

@Composable
private fun LibraryToolbar(
    searching: Boolean,
    query: String,
    onQueryChange: (String) -> Unit,
    onToggleSearch: () -> Unit,
    onOpenSettings: () -> Unit,
    onRefresh: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(56.dp)
            .padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (searching) {
            val textState = rememberTextFieldState(query)
            LaunchedEffect(query) {
                if (textState.text.toString() != query) {
                    textState.edit { replace(0, length, query) }
                }
            }
            LaunchedEffect(textState) {
                snapshotFlow { textState.text.toString() }.collect(onQueryChange)
            }
            BasicTextField(
                state = textState,
                textStyle = androidx.compose.ui.text.TextStyle(
                    color = TextPrimary,
                    fontSize = 15.sp,
                ),
                cursorBrush = androidx.compose.ui.graphics.SolidColor(AccentGold),
                lineLimits = TextFieldLineLimits.SingleLine,
                modifier = Modifier
                    .weight(1f)
                    .clip(RoundedCornerShape(10.dp))
                    .padding(horizontal = 8.dp, vertical = 10.dp),
                decorator = { innerTextField ->
                    Box(contentAlignment = Alignment.CenterStart) {
                        if (textState.text.isEmpty()) {
                            Text("Search songs, artists, albums", color = TextMuted, fontSize = 15.sp)
                        }
                        innerTextField()
                    }
                },
            )
            IconButton(onClick = onToggleSearch) {
                Icon(Icons.Rounded.Close, contentDescription = "Close search", tint = TextSecondary)
            }
        } else {
            Text(
                text = "Omatunes",
                color = TextPrimary,
                fontSize = 20.sp,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier
                    .weight(1f)
                    .padding(start = 8.dp),
            )
            IconButton(onClick = onRefresh) {
                Icon(Icons.Rounded.Refresh, contentDescription = "Rescan library", tint = TextSecondary)
            }
            IconButton(onClick = onToggleSearch) {
                Icon(Icons.Rounded.Search, contentDescription = "Search", tint = TextSecondary)
            }
            IconButton(onClick = onOpenSettings) {
                Icon(Icons.Rounded.Settings, contentDescription = "Settings", tint = TextSecondary)
            }
        }
    }
}

@Composable
private fun LibraryContent(
    uiState: LibraryUiState,
    playerState: PlayerUiState,
    expanded: Boolean,
    onToggleExpanded: () -> Unit,
    onPlay: (List<Track>, Int) -> Unit,
) {
    val newSongs = if (expanded) uiState.tracks.take(EXPANDED_LIMIT) else uiState.newSongs

    LazyColumn(
        contentPadding = PaddingValues(bottom = 96.dp),
        verticalArrangement = Arrangement.spacedBy(0.dp),
    ) {
        item {
            SectionHeader(
                title = "New Songs",
                actionLabel = if (expanded) "Show less" else "View more",
                onAction = onToggleExpanded,
            )
        }
        items(newSongs, key = { "new-${it.key}" }) { track ->
            CompactTrackRow(
                track = track,
                isCurrent = track.key == playerState.mediaId,
                onClick = { onPlay(newSongs, newSongs.indexOf(track)) },
            )
        }

        if (uiState.mostPlayed.isNotEmpty()) {
            item {
                Spacer(Modifier.height(12.dp))
                SectionHeader(title = "Most Played")
            }
            items(uiState.mostPlayed, key = { "top-${it.key}" }) { track ->
                CompactTrackRow(
                    track = track,
                    isCurrent = track.key == playerState.mediaId,
                    onClick = { onPlay(uiState.mostPlayed, uiState.mostPlayed.indexOf(track)) },
                )
            }
        }

        if (uiState.liked.isNotEmpty()) {
            item {
                Spacer(Modifier.height(12.dp))
                SectionHeader(title = "Liked")
            }
            items(uiState.liked, key = { "liked-${it.key}" }) { track ->
                CompactTrackRow(
                    track = track,
                    isCurrent = track.key == playerState.mediaId,
                    onClick = { onPlay(uiState.liked, uiState.liked.indexOf(track)) },
                )
            }
        }
    }
}

@Composable
private fun SearchResults(
    results: List<Track>,
    playerState: PlayerUiState,
    onPlay: (List<Track>, Int) -> Unit,
) {
    if (results.isEmpty()) {
        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Text("No matches", color = TextMuted, fontSize = 14.sp)
        }
        return
    }
    LazyColumn(contentPadding = PaddingValues(bottom = 96.dp)) {
        items(results, key = { "search-${it.key}" }) { track ->
            CompactTrackRow(
                track = track,
                isCurrent = track.key == playerState.mediaId,
                onClick = { onPlay(results, results.indexOf(track)) },
            )
        }
    }
}

@Composable
private fun PermissionPrompt(onRequestPermission: () -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 32.dp),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            text = "Your music, on your terms",
            color = TextPrimary,
            fontSize = 20.sp,
            fontWeight = FontWeight.SemiBold,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(10.dp))
        Text(
            text = "Omatunes needs permission to read the audio files on this device. Nothing leaves the phone.",
            color = TextSecondary,
            fontSize = 14.sp,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(20.dp))
        Button(
            onClick = onRequestPermission,
            colors = ButtonDefaults.buttonColors(
                containerColor = AccentGold,
                contentColor = io.github.habdelrahman510.omatunes.ui.theme.Charcoal,
            ),
            shape = RoundedCornerShape(12.dp),
        ) {
            Text("Allow access", fontWeight = FontWeight.SemiBold)
        }
    }
}

@Composable
private fun LoadingState() {
    Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        CircularProgressIndicator(color = AccentGold, strokeWidth = 2.dp)
    }
}

@Composable
private fun EmptyState(onRefresh: () -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 32.dp),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(
            modifier = Modifier
                .width(64.dp)
                .height(64.dp)
                .clip(RoundedCornerShape(18.dp))
                .background(CharcoalRaised),
            contentAlignment = Alignment.Center,
        ) {
            Icon(Icons.Rounded.Refresh, contentDescription = null, tint = TrackUnplayed)
        }
        Spacer(Modifier.height(16.dp))
        Text("No music found", color = TextPrimary, fontSize = 17.sp, fontWeight = FontWeight.Medium)
        Spacer(Modifier.height(6.dp))
        Text(
            text = "Copy some audio into your Music folder, then rescan.",
            color = TextMuted,
            fontSize = 13.sp,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(16.dp))
        Button(
            onClick = onRefresh,
            colors = ButtonDefaults.buttonColors(containerColor = CharcoalRaised, contentColor = TextPrimary),
            shape = RoundedCornerShape(12.dp),
        ) {
            Text("Rescan")
        }
    }
}

private const val EXPANDED_LIMIT = 100
