package io.github.habdelrahman510.omatunes.ui.library

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.Menu
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.TravelExplore
import androidx.compose.material.icons.automirrored.rounded.QueueMusic
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.habdelrahman510.omatunes.data.LibrarySection
import io.github.habdelrahman510.omatunes.data.Track
import io.github.habdelrahman510.omatunes.ui.components.CompactTrackRow
import io.github.habdelrahman510.omatunes.ui.components.SectionHeader
import io.github.habdelrahman510.omatunes.ui.components.icon
import io.github.habdelrahman510.omatunes.ui.theme.AccentGold
import io.github.habdelrahman510.omatunes.ui.theme.Charcoal
import io.github.habdelrahman510.omatunes.ui.theme.CharcoalRaised
import io.github.habdelrahman510.omatunes.ui.theme.TextMuted
import io.github.habdelrahman510.omatunes.ui.theme.TextPrimary
import io.github.habdelrahman510.omatunes.ui.theme.TextSecondary
import io.github.habdelrahman510.omatunes.ui.theme.TrackUnplayed
import kotlinx.coroutines.launch

/**
 * The library pager.
 *
 * Every visible [LibrarySection] is a page, swiped horizontally and selectable from the
 * strip. The strip and the pager share one source of truth — [pagerState] — so a swipe
 * moves the highlighted icon and a tap on an icon moves the page. Each page owns its own
 * [LazyListState], which is why flipping between Songs and Albums comes back to the same
 * scroll offset instead of the top.
 *
 * Rows receive only the current media id rather than the whole player state: the position
 * ticker fires four times a second, and a list that recomposes on every tick is exactly
 * how a library starts to feel heavy.
 */
@Composable
fun LibraryScreen(
    uiState: LibraryUiState,
    sections: List<LibrarySection>,
    currentMediaId: String?,
    likedKeys: Set<String>,
    onPlay: (List<Track>, Int) -> Unit,
    onEnqueue: (List<Track>) -> Unit,
    onToggleLike: (String) -> Unit,
    onOpenSettings: () -> Unit,
    onOpenWebby: () -> Unit,
    onRequestPermission: () -> Unit,
    onAddFolder: () -> Unit,
    onRefresh: () -> Unit,
    modifier: Modifier = Modifier,
    bottomInset: Dp = 0.dp,
) {
    var query by remember { mutableStateOf("") }
    var searching by remember { mutableStateOf(false) }
    var expanded by remember { mutableStateOf(false) }
    var actionsTrack by remember { mutableStateOf<Track?>(null) }

    val pages = sections.ifEmpty { listOf(LibrarySection.NEW) }
    val pagerState = rememberPagerState(
        initialPage = 0,
        pageCount = { pages.size },
    )
    val scope = rememberCoroutineScope()
    val listStates = remember(pages) { pages.associateWith { LazyListState() } }

    // Coming back from Navigation settings with fewer pages must not leave the pager
    // pointing at a page that no longer exists.
    LaunchedEffect(pages.size) {
        if (pagerState.currentPage > pages.lastIndex) {
            pagerState.scrollToPage(pages.lastIndex.coerceAtLeast(0))
        }
    }

    val filtered = remember(query, uiState.tracks) {
        val q = query.trim()
        if (q.isEmpty()) {
            emptyList()
        } else {
            uiState.tracks.filter { track ->
                track.title.contains(q, ignoreCase = true) ||
                    track.artist.contains(q, ignoreCase = true) ||
                    track.album.contains(q, ignoreCase = true)
            }
        }
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .safeDrawingPadding(),
    ) {
        if (searching) {
            SearchBar(
                query = query,
                onQueryChange = { query = it },
                onClose = {
                    searching = false
                    query = ""
                },
            )
        } else {
            LibraryNavigationStrip(
                pages = pages,
                selectedIndex = pagerState.currentPage,
                onSelect = { index ->
                    scope.launch { pagerState.animateScrollToPage(index) }
                },
                onSearch = { searching = true },
                onRefresh = onRefresh,
                onOpenSettings = onOpenSettings,
                onOpenWebby = onOpenWebby,
            )
        }

        when {
            uiState.needsPermission -> PermissionPrompt(
                onRequestPermission = onRequestPermission,
                onAddFolder = onAddFolder,
            )

            uiState.loading && uiState.tracks.isEmpty() -> LoadingState()
            uiState.tracks.isEmpty() -> EmptyState(
                onRefresh = onRefresh,
                onAddFolder = onAddFolder,
            )

            searching -> SearchResults(
                results = filtered,
                query = query,
                currentMediaId = currentMediaId,
                onPlay = onPlay,
                onOverflow = { actionsTrack = it },
                bottomPadding = bottomInset,
            )

            else -> HorizontalPager(
                state = pagerState,
                key = { pages[it].id },
                modifier = Modifier.fillMaxSize(),
                beyondViewportPageCount = 0,
            ) { page ->
                LibraryPage(
                    section = pages[page],
                    uiState = uiState,
                    currentMediaId = currentMediaId,
                    expanded = expanded,
                    onToggleExpanded = { expanded = !expanded },
                    onPlay = onPlay,
                    onOverflow = { actionsTrack = it },
                    listState = listStates.getValue(pages[page]),
                    bottomPadding = bottomInset,
                )
            }
        }
    }

    actionsTrack?.let { track ->
        TrackActionsSheet(
            track = track,
            liked = track.key in likedKeys,
            onPlay = {
                onPlay(uiState.tracks, uiState.tracks.indexOf(track))
                actionsTrack = null
            },
            onEnqueue = {
                onEnqueue(listOf(track))
                actionsTrack = null
            },
            onToggleLike = {
                onToggleLike(track.key)
                actionsTrack = null
            },
            onDismiss = { actionsTrack = null },
        )
    }
}

/**
 * §2.2: the distinctive horizontal strip. Hamburger at the extreme left, the user's pages
 * in their chosen order, search at the far right. Now Playing is a dock, not a page, so it
 * is deliberately absent.
 */
@Composable
private fun LibraryNavigationStrip(
    pages: List<LibrarySection>,
    selectedIndex: Int,
    onSelect: (Int) -> Unit,
    onSearch: () -> Unit,
    onRefresh: () -> Unit,
    onOpenSettings: () -> Unit,
    onOpenWebby: () -> Unit,
) {
    var menuOpen by remember { mutableStateOf(false) }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(50.dp)
            .padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Box {
            StripIcon(
                contentDescription = "Menu",
                selected = false,
                onClick = { menuOpen = true },
            ) {
                Icon(
                    Icons.Rounded.Menu,
                    contentDescription = null,
                    tint = TextPrimary.copy(alpha = 0.9f),
                    modifier = Modifier.size(18.dp),
                )
            }
            DropdownMenu(
                expanded = menuOpen,
                onDismissRequest = { menuOpen = false },
                containerColor = CharcoalRaised,
            ) {
                DropdownMenuItem(
                    text = { Text("Webby", color = TextPrimary) },
                    onClick = {
                        menuOpen = false
                        onOpenWebby()
                    },
                    leadingIcon = {
                        Icon(Icons.Rounded.TravelExplore, contentDescription = null, tint = TextSecondary)
                    },
                )
                DropdownMenuItem(
                    text = { Text("Rescan library", color = TextPrimary) },
                    onClick = {
                        menuOpen = false
                        onRefresh()
                    },
                    leadingIcon = {
                        Icon(Icons.Rounded.Refresh, contentDescription = null, tint = TextSecondary)
                    },
                )
                DropdownMenuItem(
                    text = { Text("Settings", color = TextPrimary) },
                    onClick = {
                        menuOpen = false
                        onOpenSettings()
                    },
                    leadingIcon = {
                        Icon(Icons.Rounded.Settings, contentDescription = null, tint = TextSecondary)
                    },
                )
            }
        }

        pages.forEachIndexed { index, section ->
            val selected = index == selectedIndex
            StripIcon(section.title, selected, { onSelect(index) }) {
                Icon(
                    imageVector = section.icon,
                    contentDescription = null,
                    tint = stripTint(selected),
                    modifier = Modifier.size(18.dp),
                )
            }
        }

        StripIcon("Search", false, onSearch) {
            Icon(Icons.Rounded.Search, null, tint = stripTint(false), modifier = Modifier.size(18.dp))
        }
    }
}

@Composable
private fun stripTint(selected: Boolean): Color =
    if (selected) AccentGold else TextPrimary.copy(alpha = 0.86f)

@Composable
private fun StripIcon(
    contentDescription: String,
    selected: Boolean,
    onClick: () -> Unit,
    content: @Composable () -> Unit,
) {
    Box(
        modifier = Modifier
            .size(34.dp)
            .clip(RoundedCornerShape(8.dp))
            .clickable(onClickLabel = contentDescription, onClick = onClick)
            .semantics {
                this.contentDescription = contentDescription
                role = Role.Button
            },
        contentAlignment = Alignment.Center,
    ) {
        content()
    }
}

@Composable
private fun SearchBar(query: String, onQueryChange: (String) -> Unit, onClose: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(50.dp)
            .padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(Icons.Rounded.Search, contentDescription = null, tint = TextMuted, modifier = Modifier.size(18.dp))
        Spacer(Modifier.width(10.dp))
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
            textStyle = androidx.compose.ui.text.TextStyle(color = TextPrimary, fontSize = 14.sp),
            cursorBrush = androidx.compose.ui.graphics.SolidColor(AccentGold),
            lineLimits = TextFieldLineLimits.SingleLine,
            modifier = Modifier
                .weight(1f)
                .padding(vertical = 10.dp),
            decorator = { innerTextField ->
                Box(contentAlignment = Alignment.CenterStart) {
                    if (textState.text.isEmpty()) {
                        Text("Search songs, artists, albums", color = TextMuted, fontSize = 14.sp)
                    }
                    innerTextField()
                }
            },
        )
        IconButton(onClick = onClose, modifier = Modifier.size(34.dp)) {
            Icon(Icons.Rounded.Close, contentDescription = "Close search", tint = TextSecondary, modifier = Modifier.size(18.dp))
        }
    }
}

@Composable
private fun LibraryPage(
    section: LibrarySection,
    uiState: LibraryUiState,
    currentMediaId: String?,
    expanded: Boolean,
    onToggleExpanded: () -> Unit,
    onPlay: (List<Track>, Int) -> Unit,
    onOverflow: (Track) -> Unit,
    listState: LazyListState,
    bottomPadding: Dp,
) {
    val newSongs = if (expanded) uiState.tracks.take(EXPANDED_LIMIT) else uiState.newSongs
    val byArtist = remember(uiState.tracks) {
        uiState.tracks
            .groupBy { it.artist.ifBlank { "Unknown artist" } }
            .toSortedMap()
    }
    val byAlbum = remember(uiState.tracks) {
        uiState.tracks
            .groupBy { it.album.ifBlank { "Unknown album" } }
            .toSortedMap()
    }

    LazyColumn(
        state = listState,
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(bottom = bottomPadding + 32.dp),
        verticalArrangement = Arrangement.spacedBy(0.dp),
    ) {
        when (section) {
            LibrarySection.NEW -> {
                item {
                    SectionHeader(
                        title = "New Songs",
                        actionLabel = if (expanded) "Show less" else "View more",
                        onAction = onToggleExpanded,
                    )
                }
                rows(newSongs, currentMediaId, onPlay, onOverflow, prefix = "new")
                if (uiState.mostPlayed.isNotEmpty()) {
                    item {
                        Spacer(Modifier.height(12.dp))
                        SectionHeader(title = "Most Played")
                    }
                    rows(uiState.mostPlayed, currentMediaId, onPlay, onOverflow, prefix = "top")
                }
            }

            LibrarySection.SONGS -> {
                item { SectionHeader(title = "Songs") }
                rows(uiState.tracks, currentMediaId, onPlay, onOverflow, prefix = "song")
            }

            LibrarySection.LIKED -> {
                item { SectionHeader(title = "Liked") }
                if (uiState.liked.isEmpty()) {
                    item {
                        EmptyNote("Nothing liked yet. Use a song's menu to add it here.")
                    }
                } else {
                    rows(uiState.liked, currentMediaId, onPlay, onOverflow, prefix = "liked")
                }
            }

            LibrarySection.ARTISTS -> {
                item { SectionHeader(title = "Artists") }
                byArtist.forEach { (artist, tracks) ->
                    item(key = "artist-$artist") {
                        GroupHeader(
                            title = artist,
                            subtitle = if (tracks.size == 1) "1 song" else "${tracks.size} songs",
                        )
                    }
                    rows(tracks, currentMediaId, onPlay, onOverflow, prefix = "artist-$artist")
                }
            }

            LibrarySection.ALBUMS -> {
                item { SectionHeader(title = "Albums") }
                byAlbum.forEach { (album, tracks) ->
                    item(key = "album-$album") {
                        GroupHeader(
                            title = album,
                            subtitle = tracks.first().artist.ifBlank { "" },
                        )
                    }
                    rows(tracks, currentMediaId, onPlay, onOverflow, prefix = "album-$album")
                }
            }
        }
    }
}

private fun LazyListScope.rows(
    tracks: List<Track>,
    currentMediaId: String?,
    onPlay: (List<Track>, Int) -> Unit,
    onOverflow: (Track) -> Unit,
    prefix: String,
) {
    items(tracks, key = { "$prefix-${it.key}" }) { track ->
        CompactTrackRow(
            track = track,
            isCurrent = track.key == currentMediaId,
            onClick = { onPlay(tracks, tracks.indexOf(track)) },
            onOverflow = { onOverflow(track) },
        )
    }
}

@Composable
private fun GroupHeader(title: String, subtitle: String) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 16.dp, end = 16.dp, top = 14.dp, bottom = 4.dp),
    ) {
        Text(
            text = title,
            color = TextPrimary,
            fontSize = 14.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        if (subtitle.isNotBlank()) {
            Text(
                text = subtitle,
                color = TextMuted,
                fontSize = 11.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun EmptyNote(text: String) {
    Text(
        text = text,
        color = TextMuted,
        fontSize = 13.sp,
        modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
    )
}

@Composable
private fun SearchResults(
    results: List<Track>,
    query: String,
    currentMediaId: String?,
    onPlay: (List<Track>, Int) -> Unit,
    onOverflow: (Track) -> Unit,
    bottomPadding: Dp,
) {
    if (results.isEmpty()) {
        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Text(
                text = if (query.isBlank()) "Type to search" else "No matches",
                color = TextMuted,
                fontSize = 14.sp,
            )
        }
        return
    }
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(bottom = bottomPadding + 32.dp),
    ) {
        rows(results, currentMediaId, onPlay, onOverflow, prefix = "search")
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun TrackActionsSheet(
    track: Track,
    liked: Boolean,
    onPlay: () -> Unit,
    onEnqueue: () -> Unit,
    onToggleLike: () -> Unit,
    onDismiss: () -> Unit,
) {
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = CharcoalRaised,
        contentColor = TextPrimary,
    ) {
        Text(
            text = track.title,
            color = TextPrimary,
            fontSize = 15.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(horizontal = 20.dp),
        )
        Text(
            text = track.subtitle,
            color = TextMuted,
            fontSize = 12.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(horizontal = 20.dp, vertical = 2.dp),
        )
        Spacer(Modifier.height(8.dp))
        ActionRow(Icons.Rounded.PlayArrow, "Play now", onPlay)
        ActionRow(Icons.AutoMirrored.Rounded.QueueMusic, "Add to queue", onEnqueue)
        ActionRow(
            imageVector = if (liked) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
            label = if (liked) "Remove from liked" else "Add to liked",
            onClick = onToggleLike,
            tint = if (liked) AccentGold else TextSecondary,
        )
        Spacer(Modifier.height(20.dp))
    }
}

@Composable
private fun ActionRow(
    imageVector: ImageVector,
    label: String,
    onClick: () -> Unit,
    tint: Color = TextSecondary,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 20.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(imageVector, contentDescription = null, tint = tint, modifier = Modifier.size(20.dp))
        Spacer(Modifier.width(14.dp))
        Text(label, color = TextPrimary, fontSize = 14.sp)
    }
}

@Composable
private fun PermissionPrompt(
    onRequestPermission: () -> Unit,
    onAddFolder: () -> Unit,
) {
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
            text = "Omatunes can read the audio already on this device, or only the folders you choose. Nothing leaves the phone.",
            color = TextSecondary,
            fontSize = 14.sp,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(20.dp))
        Button(
            onClick = onRequestPermission,
            colors = ButtonDefaults.buttonColors(containerColor = AccentGold, contentColor = Charcoal),
            shape = RoundedCornerShape(12.dp),
        ) {
            Text("Allow access", fontWeight = FontWeight.SemiBold)
        }
        Spacer(Modifier.height(10.dp))
        Button(
            onClick = onAddFolder,
            colors = ButtonDefaults.buttonColors(containerColor = CharcoalRaised, contentColor = TextPrimary),
            shape = RoundedCornerShape(12.dp),
        ) {
            Icon(Icons.Rounded.Folder, contentDescription = null, modifier = Modifier.size(18.dp))
            Spacer(Modifier.width(8.dp))
            Text("Choose a folder", fontWeight = FontWeight.Medium)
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
private fun EmptyState(
    onRefresh: () -> Unit,
    onAddFolder: () -> Unit,
) {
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
            text = "Copy audio into your Music folder, or add the folder you keep it in.",
            color = TextMuted,
            fontSize = 13.sp,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(16.dp))
        Button(
            onClick = onAddFolder,
            colors = ButtonDefaults.buttonColors(containerColor = AccentGold, contentColor = Charcoal),
            shape = RoundedCornerShape(12.dp),
        ) {
            Icon(Icons.Rounded.Folder, contentDescription = null, modifier = Modifier.size(18.dp))
            Spacer(Modifier.width(8.dp))
            Text("Choose a folder", fontWeight = FontWeight.SemiBold)
        }
        Spacer(Modifier.height(10.dp))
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
