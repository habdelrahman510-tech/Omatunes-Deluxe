package io.github.habdelrahman510.omatunes.ui.webby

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
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.ArrowForward
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.FileDownload
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.habdelrahman510.omatunes.online.WebbyResult
import io.github.habdelrahman510.omatunes.ui.components.TrackArtwork
import io.github.habdelrahman510.omatunes.ui.theme.AccentGold
import io.github.habdelrahman510.omatunes.ui.theme.CharcoalRaised
import io.github.habdelrahman510.omatunes.ui.theme.TextMuted
import io.github.habdelrahman510.omatunes.ui.theme.TextPrimary
import io.github.habdelrahman510.omatunes.ui.theme.TextSecondary

/**
 * Webby: anonymous YouTube Music search in the same quiet language as the library.
 *
 * One tap streams; the small download mark saves the M4A into the scanned library. No
 * account, no profile, no invented chrome.
 */
@Composable
fun WebbyScreen(
    state: WebbyUiState,
    nowPlayingKey: String?,
    onQueryChange: (String) -> Unit,
    onSearch: () -> Unit,
    onPlay: (WebbyResult) -> Unit,
    onDownload: (WebbyResult) -> Unit,
    onDismissNotice: () -> Unit,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val focusManager = LocalFocusManager.current

    Column(
        modifier = modifier
            .fillMaxSize()
            .safeDrawingPadding(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(56.dp)
                .padding(horizontal = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onBack) {
                Icon(
                    Icons.AutoMirrored.Rounded.ArrowBack,
                    contentDescription = "Back",
                    tint = TextPrimary,
                )
            }
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "Webby",
                    color = TextPrimary,
                    fontSize = 19.sp,
                    fontWeight = FontWeight.SemiBold,
                )
                Text(
                    text = "YouTube Music, anonymously",
                    color = TextMuted,
                    fontSize = 11.sp,
                )
            }
        }

        SearchField(
            query = state.query,
            onQueryChange = onQueryChange,
            onSearch = {
                focusManager.clearFocus()
                onSearch()
            },
        )

        state.notice?.let { notice ->
            Text(
                text = notice,
                color = if (state.noticeIsError) MaterialTheme.colorScheme.error else TextSecondary,
                fontSize = 12.sp,
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable(onClick = onDismissNotice)
                    .padding(horizontal = 18.dp, vertical = 8.dp),
            )
        }

        when {
            state.searching && state.results.isEmpty() -> Box(
                modifier = Modifier.fillMaxSize(),
                contentAlignment = Alignment.Center,
            ) {
                CircularProgressIndicator(color = AccentGold, strokeWidth = 2.dp)
            }

            state.results.isEmpty() -> WebbyIntro()

            else -> LazyColumn(
                contentPadding = PaddingValues(top = 4.dp, bottom = 32.dp),
            ) {
                items(state.results, key = { it.videoId }) { result ->
                    WebbyRow(
                        result = result,
                        busy = state.isBusy(result),
                        saved = state.isSaved(result),
                        playing = nowPlayingKey == "webby:${result.videoId}",
                        onPlay = { onPlay(result) },
                        onDownload = { onDownload(result) },
                    )
                }
            }
        }
    }
}

@Composable
private fun SearchField(
    query: String,
    onQueryChange: (String) -> Unit,
    onSearch: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 4.dp)
            .height(46.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(CharcoalRaised)
            .padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            Icons.Rounded.Search,
            contentDescription = null,
            tint = TextMuted,
            modifier = Modifier.size(18.dp),
        )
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
            textStyle = TextStyle(color = TextPrimary, fontSize = 14.sp),
            cursorBrush = androidx.compose.ui.graphics.SolidColor(AccentGold),
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
            onKeyboardAction = { onSearch() },
            lineLimits = TextFieldLineLimits.SingleLine,
            modifier = Modifier.weight(1f),
            decorator = { innerTextField ->
                Box(contentAlignment = Alignment.CenterStart) {
                    if (textState.text.isEmpty()) {
                        Text("Search Webby", color = TextMuted, fontSize = 14.sp)
                    }
                    innerTextField()
                }
            },
        )
        if (query.isNotEmpty()) {
            IconButton(onClick = { onQueryChange("") }, modifier = Modifier.size(30.dp)) {
                Icon(
                    Icons.Rounded.Close,
                    contentDescription = "Clear search",
                    tint = TextSecondary,
                    modifier = Modifier.size(16.dp),
                )
            }
            IconButton(onClick = onSearch, modifier = Modifier.size(34.dp)) {
                Icon(
                    Icons.AutoMirrored.Rounded.ArrowForward,
                    contentDescription = "Search Webby",
                    tint = AccentGold,
                    modifier = Modifier.size(18.dp),
                )
            }
        }
    }
}

@Composable
private fun WebbyIntro() {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 32.dp),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            text = "What are we listening to?",
            color = TextPrimary,
            fontSize = 17.sp,
            fontWeight = FontWeight.Medium,
        )
        Spacer(Modifier.height(8.dp))
        Text(
            text = "Public YouTube Music results. Tap to stream, or use the download mark to keep the track in your library.",
            color = TextMuted,
            fontSize = 13.sp,
            textAlign = androidx.compose.ui.text.style.TextAlign.Center,
        )
    }
}

@Composable
private fun WebbyRow(
    result: WebbyResult,
    busy: Boolean,
    saved: Boolean,
    playing: Boolean,
    onPlay: () -> Unit,
    onDownload: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(58.dp)
            .clickable(onClick = onPlay)
            .padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        TrackArtwork(
            artUri = result.thumbnail,
            cornerRadius = 8.dp,
            modifier = Modifier.size(44.dp),
        )
        Spacer(Modifier.width(12.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = result.title,
                color = if (playing) AccentGold else TextPrimary,
                fontSize = 13.sp,
                fontWeight = FontWeight.Medium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = result.subtitle,
                color = TextSecondary,
                fontSize = 11.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        when {
            busy -> CircularProgressIndicator(
                color = AccentGold,
                strokeWidth = 2.dp,
                modifier = Modifier
                    .size(20.dp)
                    .padding(end = 6.dp),
            )

            saved -> Icon(
                Icons.Rounded.CheckCircle,
                contentDescription = "Saved to library",
                tint = AccentGold,
                modifier = Modifier
                    .size(20.dp)
                    .padding(end = 6.dp),
            )

            else -> IconButton(onClick = onDownload, modifier = Modifier.size(36.dp)) {
                Icon(
                    Icons.Rounded.FileDownload,
                    contentDescription = "Save ${result.title} to the library",
                    tint = TextSecondary,
                    modifier = Modifier.size(19.dp),
                )
            }
        }
    }
}
