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

class MainActivity : ComponentActivity() {

    private val libraryViewModel: LibraryViewModel by viewModels()
    private val playerViewModel: PlayerViewModel by viewModels()

    private val permissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions(),
    ) { results ->
        val audioGranted = results[audioPermission()] == true || hasAudioPermission()
        libraryViewModel.onPermissionResult(audioGranted)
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
                    onRequestPermission = ::requestMissingPermissions,
                )
            }
        }
    }

    override fun onResume() {
        super.onResume()
        // Downloads finish while the app is in the background; re-scan when we come back.
        if (hasAudioPermission()) libraryViewModel.refresh()
    }

    private fun requestMissingPermissions() {
        val missing = buildList {
            if (!hasAudioPermission()) add(audioPermission())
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
