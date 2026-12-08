package io.github.habdelrahman510.omatunes

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.core.content.ContextCompat
import io.github.habdelrahman510.omatunes.playback.PlayerViewModel
import io.github.habdelrahman510.omatunes.ui.OmatunesApp
import io.github.habdelrahman510.omatunes.ui.library.LibraryViewModel
import io.github.habdelrahman510.omatunes.ui.theme.OmatunesTheme
import io.github.habdelrahman510.omatunes.ui.webby.WebbyViewModel

class MainActivity : ComponentActivity() {

    private val libraryViewModel: LibraryViewModel by viewModels()
    private val playerViewModel: PlayerViewModel by viewModels()
    private val webbyViewModel: WebbyViewModel by viewModels {
        WebbyViewModel.factory(application, playerViewModel)
    }

    private val permissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions(),
    ) { results ->
        val audioGranted = results[audioPermission()] == true || hasAudioPermission()
        libraryViewModel.onPermissionResult(audioGranted)
    }

    private val folderPickerLauncher = registerForActivityResult(
        ActivityResultContracts.OpenDocumentTree(),
    ) { uri ->
        if (uri != null) {
            libraryViewModel.addFolder(uri)
        }
    }

    // Excluding a folder never reads it, so no persistable grant is taken here.
    private val excludedFolderPickerLauncher = registerForActivityResult(
        ActivityResultContracts.OpenDocumentTree(),
    ) { uri ->
        if (uri != null) {
            libraryViewModel.addExcludedFolder(uri)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        requestMissingPermissions()
        setContent {
            OmatunesTheme {
                OmatunesApp(
                    libraryViewModel = libraryViewModel,
                    playerViewModel = playerViewModel,
                    webbyViewModel = webbyViewModel,
                    onRequestPermission = ::requestMissingPermissions,
                    onPickFolder = { folderPickerLauncher.launch(null) },
                    onPickExcludedFolder = { excludedFolderPickerLauncher.launch(null) },
                )
            }
        }
    }

    override fun onResume() {
        super.onResume()
        // Downloads finish while the app is in the background; re-scan when we come back.
        // SAF folders must be rescanned even when the broad audio permission is absent.
        libraryViewModel.refresh()
    }

    private fun requestMissingPermissions() {
        val missing = buildList {
            // A folder grant is enough on its own; do not nag for the broad audio
            // permission when the user has already chosen exactly what we may read.
            if (!hasAudioPermission() && libraryViewModel.safRoots.value.isEmpty()) {
                add(audioPermission())
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
                ContextCompat.checkSelfPermission(
                    this@MainActivity,
                    Manifest.permission.POST_NOTIFICATIONS,
                ) != PackageManager.PERMISSION_GRANTED
            ) {
                add(Manifest.permission.POST_NOTIFICATIONS)
            }
        }
        if (missing.isNotEmpty()) permissionLauncher.launch(missing.toTypedArray())
    }

    private fun audioPermission(): String =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            Manifest.permission.READ_MEDIA_AUDIO
        } else {
            Manifest.permission.READ_EXTERNAL_STORAGE
        }

    private fun hasAudioPermission(): Boolean =
        ContextCompat.checkSelfPermission(this, audioPermission()) == PackageManager.PERMISSION_GRANTED
}
