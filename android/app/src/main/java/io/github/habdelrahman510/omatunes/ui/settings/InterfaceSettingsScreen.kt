package io.github.habdelrahman510.omatunes.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import io.github.habdelrahman510.omatunes.ui.components.SettingRow
import io.github.habdelrahman510.omatunes.ui.theme.TextMuted

/** Settings → Interface. Holds the navigation editor and the coming layout preferences. */
@Composable
fun InterfaceSettingsScreen(
    onBack: () -> Unit,
    onOpenNavigation: () -> Unit,
    onOpenEqualizer: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .fillMaxSize()
            .safeDrawingPadding(),
    ) {
        SettingsTopBar(title = "Interface", onBack = onBack)

        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 12.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            SettingsGroup {
                SettingRow(
                    title = "Navigation",
                    subtitle = "Show, hide and reorder the library pages",
                    onClick = onOpenNavigation,
                    trailing = {
                        Icon(
                            Icons.Rounded.ChevronRight,
                            contentDescription = null,
                            tint = TextMuted,
                            modifier = Modifier.size(18.dp),
                        )
                    },
                )
                SettingRow(
                    title = "Equalizer",
                    subtitle = "Same engine as the desktop app",
                    onClick = onOpenEqualizer,
                    trailing = {
                        Icon(
                            Icons.Rounded.ChevronRight,
                            contentDescription = null,
                            tint = TextMuted,
                            modifier = Modifier.size(18.dp),
                        )
                    },
                )
                SettingRow(
                    title = "Theme",
                    subtitle = "Charcoal and gold",
                    trailing = { Soon() },
                )
                SettingRow(
                    title = "Gestures",
                    subtitle = "Swipe between pages, swipe the player to change song",
                    trailing = { Soon() },
                )
            }

            Spacer(Modifier.height(96.dp))
        }
    }
}
