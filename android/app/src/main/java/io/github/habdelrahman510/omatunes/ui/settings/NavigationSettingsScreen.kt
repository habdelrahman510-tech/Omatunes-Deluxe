package io.github.habdelrahman510.omatunes.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.KeyboardArrowUp
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.habdelrahman510.omatunes.data.LibrarySection
import io.github.habdelrahman510.omatunes.data.NavigationEntry
import io.github.habdelrahman510.omatunes.ui.components.icon
import io.github.habdelrahman510.omatunes.ui.theme.AccentGold
import io.github.habdelrahman510.omatunes.ui.theme.Charcoal
import io.github.habdelrahman510.omatunes.ui.theme.TextMuted
import io.github.habdelrahman510.omatunes.ui.theme.TextPrimary
import io.github.habdelrahman510.omatunes.ui.theme.TrackUnplayed

/**
 * Settings → Interface → Navigation.
 *
 * Order and visibility are the same preferences the strip reads, so every change is
 * visible the moment the user goes back — there is no save button and no restart. Hiding
 * the last visible page is refused: an app with no destinations is not a preference.
 */
@Composable
fun NavigationSettingsScreen(
    entries: List<NavigationEntry>,
    onBack: () -> Unit,
    onSetVisible: (LibrarySection, Boolean) -> Unit,
    onMove: (LibrarySection, Int) -> Unit,
    onReset: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val visibleCount = entries.count { it.visible }

    Column(
        modifier = modifier
            .fillMaxSize()
            .safeDrawingPadding(),
    ) {
        SettingsTopBar(title = "Navigation", onBack = onBack)

        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 12.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            SettingsGroup {
                Heading(
                    title = "Library pages",
                    subtitle = "Tap the switch to show or hide a page; the arrows move it along " +
                        "the strip. Now Playing is the dock above the strip, and the equaliser " +
                        "lives inside the player, so neither appears here.",
                )
                entries.forEachIndexed { index, entry ->
                    NavigationRow(
                        entry = entry,
                        canMoveUp = index > 0,
                        canMoveDown = index < entries.lastIndex,
                        canHide = !(entry.visible && visibleCount <= 1),
                        onMoveUp = { onMove(entry.section, -1) },
                        onMoveDown = { onMove(entry.section, 1) },
                        onVisibleChange = { onSetVisible(entry.section, it) },
                    )
                }
            }

            SettingsGroup {
                ActionSettingRow("Restore the default layout", onReset)
            }

            Spacer(Modifier.height(96.dp))
        }
    }
}

@Composable
private fun NavigationRow(
    entry: NavigationEntry,
    canMoveUp: Boolean,
    canMoveDown: Boolean,
    canHide: Boolean,
    onMoveUp: () -> Unit,
    onMoveDown: () -> Unit,
    onVisibleChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 14.dp, end = 6.dp, top = 2.dp, bottom = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = entry.section.icon,
            contentDescription = null,
            tint = if (entry.visible) AccentGold else TrackUnplayed,
            modifier = Modifier.size(19.dp),
        )
        Spacer(Modifier.width(12.dp))
        Text(
            text = entry.section.title,
            color = if (entry.visible) TextPrimary else TextMuted,
            fontSize = 14.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        IconButton(onClick = onMoveUp, enabled = canMoveUp, modifier = Modifier.size(30.dp)) {
            Icon(
                Icons.Rounded.KeyboardArrowUp,
                contentDescription = "Move ${entry.section.title} up",
                tint = if (canMoveUp) TextMuted else TrackUnplayed,
                modifier = Modifier.size(18.dp),
            )
        }
        IconButton(onClick = onMoveDown, enabled = canMoveDown, modifier = Modifier.size(30.dp)) {
            Icon(
                Icons.Rounded.KeyboardArrowDown,
                contentDescription = "Move ${entry.section.title} down",
                tint = if (canMoveDown) TextMuted else TrackUnplayed,
                modifier = Modifier.size(18.dp),
            )
        }
        Switch(
            checked = entry.visible,
            onCheckedChange = onVisibleChange,
            enabled = entry.visible && canHide || !entry.visible,
            colors = SwitchDefaults.colors(
                checkedThumbColor = Charcoal,
                checkedTrackColor = AccentGold,
                uncheckedThumbColor = TextMuted,
                uncheckedTrackColor = TrackUnplayed,
                uncheckedBorderColor = TrackUnplayed,
            ),
            modifier = Modifier.padding(start = 4.dp),
        )
    }
}
