package io.github.habdelrahman510.omatunes.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

// Palette taken from the visual reconstruction specification (§4.1).
val Charcoal = Color(0xFF242326)
val CharcoalRaised = Color(0xFF2C292B)
val TextPrimary = Color(0xFFEAE5DF)
val TextSecondary = Color(0xFFAAA39C)
val TextMuted = Color(0xFF827C78)
val AccentGold = Color(0xFFD7B46C)
val AccentSubtle = Color(0xFFB9A766)
val TrackUnplayed = Color(0xFF514A45)

private val OmatunesDarkScheme = darkColorScheme(
    primary = AccentGold,
    onPrimary = Charcoal,
    secondary = AccentSubtle,
    onSecondary = Charcoal,
    background = Charcoal,
    onBackground = TextPrimary,
    surface = Charcoal,
    onSurface = TextPrimary,
    surfaceVariant = CharcoalRaised,
    onSurfaceVariant = TextSecondary,
    outline = TrackUnplayed,
    error = Color(0xFFCF6679),
)

@Composable
fun OmatunesTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = OmatunesDarkScheme,
        content = content,
    )
}

/** Spacing scale from §4.4 so screens do not invent their own numbers. */
object Spacing {
    val xxs = 4
    val xs = 8
    val sm = 12
    val md = 16
    val lg = 20
    val section = 24
    val major = 32
}
