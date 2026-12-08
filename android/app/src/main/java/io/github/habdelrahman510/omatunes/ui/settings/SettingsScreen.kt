package io.github.habdelrahman510.omatunes.ui.settings

import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.habdelrahman510.omatunes.BuildConfig
import io.github.habdelrahman510.omatunes.ui.components.SettingRow
import io.github.habdelrahman510.omatunes.ui.theme.AccentGold
import io.github.habdelrahman510.omatunes.ui.theme.CharcoalRaised
import io.github.habdelrahman510.omatunes.ui.theme.TextMuted
import io.github.habdelrahman510.omatunes.ui.theme.TextPrimary

/**
 * Settings, organised the way Musicolet organises it — the reference for IA, not for
 * visuals. Rows that have no implementation yet say so instead of pretending.
 */
@Composable
fun SettingsScreen(
    safRoots: List<String>,
    onBack: () -> Unit,
    onOpenEqualizer: () -> Unit,
    onOpenLibrary: () -> Unit,
    onOpenInterface: () -> Unit,
    onAddFolder: () -> Unit,
    onRemoveFolder: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .fillMaxSize()
            .safeDrawingPadding(),
    ) {
        SettingsTopBar(title = "Settings", onBack = onBack)

        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 12.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            SettingsGroup {
                SettingRow(
                    title = "Language",
                    subtitle = "English",
                    trailing = { Soon() },
                )
                SettingRow(
                    title = "Interface",
                    subtitle = "Navigation, layout, gestures",
                    onClick = onOpenInterface,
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
                    title = "Library",
                    subtitle = "Included and excluded folders, scan rules",
                    onClick = onOpenLibrary,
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
                    title = "Audio",
                    subtitle = "Equalizer, preamp, limiter",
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
                    title = "Song library and tags",
                    subtitle = when (safRoots.size) {
                        0 -> "Device library; add folders kept outside it"
                        1 -> "1 folder added to the scan"
                        else -> "${safRoots.size} folders added to the scan"
                    },
                    trailing = { AccentValue("Add folder", onClick = onAddFolder) },
                )
                safRoots.forEach { root ->
                    FolderSettingRow(
                        label = folderLabel(root),
                        onRemove = { onRemoveFolder(root) },
                    )
                }
                SettingRow(
                    title = "Headset, Bluetooth and speakers",
                    subtitle = "Pause on disconnect, output profiles",
                    trailing = { Soon() },
                )
                SettingRow(
                    title = "Notifications",
                    subtitle = "Media controls, playback notification",
                    trailing = { Soon() },
                )
                SettingRow(
                    title = "Home Screen widgets",
                    subtitle = "Player and library widgets",
                    trailing = { Soon() },
                )
                SettingRow(
                    title = "Lock screen",
                    subtitle = "Controls and album art",
                    trailing = { Soon() },
                )
                SettingRow(
                    title = "Advanced",
                    subtitle = "Gapless, ReplayGain, resampling",
                    trailing = { Soon() },
                )
                SettingRow(
                    title = "Backup and restore",
                    subtitle = "Import or export your Omatunes data",
                    trailing = { Soon() },
                )
            }

            Spacer(Modifier.height(12.dp))

            SettingsGroup {
                SettingRow(
                    title = "About Omatunes",
                    subtitle = "Version ${BuildConfig.VERSION_NAME}",
                )
                SettingRow(
                    title = "Free software",
                    subtitle = "GPLv3-or-later. Built with Media3 and NewPipe Extractor.",
                )
            }

            Spacer(Modifier.height(96.dp))
        }
    }
}

@Composable
internal fun SettingsTopBar(title: String, onBack: () -> Unit) {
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
        Text(
            text = title,
            color = TextPrimary,
            fontSize = 19.sp,
            fontWeight = FontWeight.SemiBold,
        )
    }
}

@Composable
internal fun SettingsGroup(content: @Composable () -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(CharcoalRaised)
            .clickable(enabled = false) {},
    ) {
        content()
    }
}

@Composable
internal fun Soon() {
    Text(
        text = "Soon",
        color = TextMuted,
        fontSize = 11.sp,
        modifier = Modifier
            .clip(RoundedCornerShape(6.dp))
            .padding(horizontal = 6.dp, vertical = 2.dp),
    )
}

@Composable
internal fun AccentValue(text: String, onClick: (() -> Unit)? = null) {
    Text(
        text = text,
        color = AccentGold,
        fontSize = 13.sp,
        modifier = Modifier
            .clip(RoundedCornerShape(6.dp))
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(horizontal = 6.dp, vertical = 4.dp),
    )
}

/** A full-width row whose only affordance is an accent-gold label, e.g. "Add a folder". */
@Composable
internal fun ActionSettingRow(label: String, onClick: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 13.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = AccentGold, fontSize = 14.sp, fontWeight = FontWeight.Medium)
    }
}

@Composable
internal fun FolderSettingRow(label: String, onRemove: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 18.dp, end = 4.dp, top = 2.dp, bottom = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            Icons.Rounded.Folder,
            contentDescription = null,
            tint = TextMuted,
            modifier = Modifier.size(17.dp),
        )
        Spacer(Modifier.width(12.dp))
        Text(
            text = label,
            color = TextPrimary,
            fontSize = 13.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        IconButton(onClick = onRemove) {
            Icon(
                Icons.Rounded.Close,
                contentDescription = "Remove $label",
                tint = TextMuted,
                modifier = Modifier.size(16.dp),
            )
        }
    }
}

/**
 * SAF tree URIs are unreadable, so turn `primary:Music/Albums` into something a person
 * recognises without inventing a mapped name we cannot verify.
 */
internal fun folderLabel(uri: String): String {
    val encoded = uri.substringAfterLast("/tree/").substringBefore('/')
    val decoded = runCatching { Uri.decode(encoded) }.getOrDefault(encoded)
    val head = decoded.substringBefore(':', missingDelimiterValue = decoded)
    val tail = decoded.substringAfter(':', missingDelimiterValue = "").trim('/')
    return when {
        head == "primary" -> if (tail.isEmpty()) "Internal storage" else "Internal / $tail"
        decoded.contains(':') -> if (tail.isEmpty()) "SD card" else "SD card / $tail"
        else -> decoded
    }
}
