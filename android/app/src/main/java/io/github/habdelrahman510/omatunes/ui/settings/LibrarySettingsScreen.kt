package io.github.habdelrahman510.omatunes.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.habdelrahman510.omatunes.data.ExcludedFolder
import io.github.habdelrahman510.omatunes.ui.theme.TextMuted
import io.github.habdelrahman510.omatunes.ui.theme.TextSecondary

/**
 * Settings → Library.
 *
 * Included folders are read; excluded folders are skipped. Neither list deletes anything,
 * and the copy says so, because "excluded" sounding like "deleted" is the one confusion
 * that would cost the operator a library.
 */
@Composable
fun LibrarySettingsScreen(
    safRoots: List<String>,
    excludedFolders: List<ExcludedFolder>,
    onBack: () -> Unit,
    onAddIncludedFolder: () -> Unit,
    onRemoveIncludedFolder: (String) -> Unit,
    onAddExcludedFolder: () -> Unit,
    onRemoveExcludedFolder: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .fillMaxSize()
            .safeDrawingPadding(),
    ) {
        SettingsTopBar(title = "Library", onBack = onBack)

        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 12.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            SettingsGroup {
                Heading(
                    title = "Included folders",
                    subtitle = "Folders Omatunes reads in addition to the device library.",
                )
                safRoots.forEach { root ->
                    FolderSettingRow(
                        label = folderLabel(root),
                        onRemove = { onRemoveIncludedFolder(root) },
                    )
                }
                if (safRoots.isEmpty()) {
                    Hint("No folders added. The device library is used as-is.")
                }
                ActionSettingRow("Add a folder", onAddIncludedFolder)
            }

            SettingsGroup {
                Heading(
                    title = "Excluded folders",
                    subtitle = "Skipped when scanning, including every folder beneath them. " +
                        "Nothing is deleted, and the files stay on the device.",
                )
                excludedFolders.forEach { folder ->
                    FolderSettingRow(
                        label = folder.label,
                        onRemove = { onRemoveExcludedFolder(folder.uri) },
                    )
                }
                if (excludedFolders.isEmpty()) {
                    Hint("Nothing excluded.")
                }
                ActionSettingRow("Exclude a folder", onAddExcludedFolder)
            }

            Spacer(Modifier.height(96.dp))
        }
    }
}

@Composable
internal fun Heading(title: String, subtitle: String? = null) {
    Column(modifier = Modifier.padding(start = 16.dp, end = 16.dp, top = 14.dp, bottom = 4.dp)) {
        Text(title, color = TextSecondary, fontSize = 14.sp)
        if (!subtitle.isNullOrBlank()) {
            Text(subtitle, color = TextMuted, fontSize = 11.sp)
        }
    }
}

@Composable
internal fun Hint(text: String) {
    Text(
        text = text,
        color = TextMuted,
        fontSize = 12.sp,
        modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
    )
}
