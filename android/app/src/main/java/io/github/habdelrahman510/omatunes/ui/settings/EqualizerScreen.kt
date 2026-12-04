package io.github.habdelrahman510.omatunes.ui.settings

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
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
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.habdelrahman510.omatunes.audio.BandChannel
import io.github.habdelrahman510.omatunes.audio.EqMode
import io.github.habdelrahman510.omatunes.audio.EqPreset
import io.github.habdelrahman510.omatunes.audio.EqResponse
import io.github.habdelrahman510.omatunes.audio.EqSettings
import io.github.habdelrahman510.omatunes.audio.FilterType
import io.github.habdelrahman510.omatunes.audio.HeadphonePreset
import io.github.habdelrahman510.omatunes.audio.HeadphonePresets
import io.github.habdelrahman510.omatunes.audio.ParametricBand
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.ln
import kotlin.math.sin

// Palette from the visual specification §12. This screen deliberately keeps its own
// aubergine identity instead of borrowing the app's charcoal-and-gold shell: the
// reference is the source of truth for this component.
private val EqBg = Color(0xFF201927)
private val EqOuter = Color(0xFF28212D)
private val EqPanel = Color(0xFF21191D)
private val EqBorder = Color(0xFF403545)
private val EqTextPrimary = Color(0xFFE9E1E8)
private val EqTextSecondary = Color(0xFFAAA0B3)
private val EqTextMuted = Color(0xFF847B91)
private val EqTrack = Color(0xFF665D69)
private val EqThumb = Color(0xFF413841)
private val EqGraph = Color(0xFF665451)
private val EqCyan = Color(0xFF22BCEB)
private val EqNeonGreen = Color(0xFF27E55A)
private val EqNeonYellow = Color(0xFFE6E51D)
private val EqNeonAmber = Color(0xFFFFB32C)
private val EqNeonRed = Color(0xFFFF5129)
private val EqCardRed = Color(0xFF712521)
private val EqCardGreen = Color(0xFF43572A)
private val EqCardOlive = Color(0xFF5B5129)

private fun cardBackground(index: Int): Color = when (index % 5) {
    0 -> EqCardRed
    1 -> EqCardGreen
    2 -> EqCardOlive
    3 -> Color(0xFF2B4A55)
    else -> Color(0xFF55372B)
}

private fun cardAccent(index: Int): Color = when (index % 5) {
    0 -> EqNeonRed
    1 -> EqNeonGreen
    2 -> EqNeonYellow
    3 -> EqCyan
    else -> EqNeonAmber
}

// A single frequency-oriented accent for graphic sliders and graph traces.
private fun frequencyAccent(index: Int, count: Int): Color {
    val t = if (count <= 1) 0f else index.toFloat() / (count - 1)
    return when {
        t < 0.20f -> EqNeonAmber
        t < 0.40f -> EqNeonYellow
        t < 0.62f -> EqNeonGreen
        t < 0.82f -> Color(0xFF35E0B0)
        else -> EqCyan
    }
}

/**
 * The Equalizer tab: one component, two modes.
 *
 * Graphic mode is sixteen illuminated vertical faders with frequency and gain readouts.
 * Parametric mode is coloured band cards, each with its own gain fader, Q rotary,
 * frequency rotary, channel pill and filter-shape selector. Both share the header,
 * segmented control, working panel, live response graph and footer copy from the
 * reference; switching modes keeps both configurations intact and only changes which one
 * the engine is running.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EqualizerScreen(
    settings: EqSettings,
    presets: List<EqPreset>,
    builtInPresets: List<EqPreset>,
    onBack: () -> Unit,
    onModeChange: (EqMode) -> Unit,
    onEnabledChange: (Boolean) -> Unit,
    onGraphicBandChange: (Int, Float) -> Unit,
    onParametricChange: (Int, ParametricBand) -> Unit,
    onAddParametricBand: () -> Unit,
    onRemoveParametricBand: (Int) -> Unit,
    onPreampChange: (Float) -> Unit,
    onBassChange: (Float) -> Unit,
    onTrebleChange: (Float) -> Unit,
    onBalanceChange: (Float) -> Unit,
    onWidthChange: (Float) -> Unit,
    onAutoPreampChange: (Boolean) -> Unit,
    onLimiterChange: (Boolean) -> Unit,
    onApplyPreset: (EqPreset) -> Unit,
    onApplyHeadphonePreset: (HeadphonePreset) -> Unit,
    onSavePreset: (String) -> Unit,
    onDeletePreset: (String) -> Unit,
    onReset: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var showPresets by remember { mutableStateOf(false) }
    var showTone by remember { mutableStateOf(false) }
    var showSaveDialog by remember { mutableStateOf(false) }
    var presetToDelete by remember { mutableStateOf<EqPreset?>(null) }

    Box(
        modifier = modifier
            .fillMaxSize()
            .background(EqBg)
            .safeDrawingPadding()
            .padding(8.dp),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .clip(RoundedCornerShape(28.dp))
                .background(EqOuter)
                .border(1.dp, EqBorder, RoundedCornerShape(28.dp))
                .padding(horizontal = 10.dp, vertical = 8.dp),
        ) {
            EqualizerHeader(
                mode = settings.mode,
                enabled = settings.enabled,
                onBack = onBack,
                onModeChange = onModeChange,
                onEnabledChange = onEnabledChange,
            )

            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(18.dp))
                    .background(EqPanel)
                    .border(1.dp, EqBorder.copy(alpha = 0.6f), RoundedCornerShape(18.dp)),
            ) {
                when (settings.mode) {
                    EqMode.GRAPHIC -> GraphicPanel(
                        settings = settings,
                        onPreampChange = onPreampChange,
                        onBandChange = onGraphicBandChange,
                    )

                    EqMode.PARAMETRIC -> ParametricPanel(
                        settings = settings,
                        onPreampChange = onPreampChange,
                        onBandChange = onParametricChange,
                        onAddBand = onAddParametricBand,
                        onRemoveBand = onRemoveParametricBand,
                    )
                }
            }

            FooterRow(
                onPresets = { showPresets = true },
                onTone = { showTone = true },
            )
        }
    }

    if (showPresets) {
        PresetSheet(
            presets = presets,
            builtInPresets = builtInPresets,
            current = settings,
            onDismiss = { showPresets = false },
            onApply = { preset ->
                onApplyPreset(preset)
                showPresets = false
            },
            onApplyHeadphone = { preset ->
                onApplyHeadphonePreset(preset)
                showPresets = false
            },
            onSave = {
                showPresets = false
                showSaveDialog = true
            },
            onDelete = { presetToDelete = it },
        )
    }

    if (showTone) {
        ToneSheet(
            settings = settings,
            onDismiss = { showTone = false },
            onBassChange = onBassChange,
            onTrebleChange = onTrebleChange,
            onBalanceChange = onBalanceChange,
            onWidthChange = onWidthChange,
            onAutoPreampChange = onAutoPreampChange,
            onLimiterChange = onLimiterChange,
            onReset = onReset,
        )
    }

    if (showSaveDialog) {
        SavePresetDialog(
            onDismiss = { showSaveDialog = false },
            onSave = { name ->
                onSavePreset(name)
                showSaveDialog = false
            },
        )
    }

    presetToDelete?.let { preset ->
        AlertDialog(
            onDismissRequest = { presetToDelete = null },
            containerColor = EqOuter,
            title = { Text("Delete preset", color = EqTextPrimary) },
            text = { Text("Remove “${preset.name}” from your presets?", color = EqTextSecondary) },
            confirmButton = {
                TextButton(onClick = {
                    onDeletePreset(preset.name)
                    presetToDelete = null
                }) { Text("Delete", color = EqNeonRed) }
            },
            dismissButton = {
                TextButton(onClick = { presetToDelete = null }) { Text("Cancel", color = EqTextMuted) }
            },
        )
    }
}

@Composable
private fun EqualizerHeader(
    mode: EqMode,
    enabled: Boolean,
    onBack: () -> Unit,
    onModeChange: (EqMode) -> Unit,
    onEnabledChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(48.dp)
            .padding(horizontal = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconButton(onClick = onBack, modifier = Modifier.size(32.dp)) {
            Icon(
                Icons.AutoMirrored.Rounded.ArrowBack,
                contentDescription = "Back",
                tint = EqTextMuted,
                modifier = Modifier.size(18.dp),
            )
        }
        Text(
            text = "Equalizer",
            color = EqTextMuted,
            fontSize = 14.sp,
            modifier = Modifier.padding(start = 6.dp),
        )
        Spacer(Modifier.width(10.dp))
        EnablePill(enabled = enabled, onToggle = { onEnabledChange(!enabled) })
        Spacer(Modifier.weight(1f))
        SegmentedMode(mode = mode, onModeChange = onModeChange)
    }
}

@Composable
private fun EnablePill(enabled: Boolean, onToggle: () -> Unit) {
    Text(
        text = if (enabled) "On" else "Off",
        color = if (enabled) Color(0xFF10202A) else EqTextMuted,
        fontSize = 10.sp,
        fontWeight = FontWeight.SemiBold,
        modifier = Modifier
            .clip(RoundedCornerShape(50))
            .background(if (enabled) EqCyan else Color.Transparent)
            .border(1.dp, if (enabled) EqCyan else EqBorder, RoundedCornerShape(50))
            .combinedClickable(onClick = onToggle, onLongClick = null)
            .padding(horizontal = 9.dp, vertical = 3.dp),
    )
}

@Composable
private fun SegmentedMode(mode: EqMode, onModeChange: (EqMode) -> Unit) {
    Row(
        modifier = Modifier
            .height(28.dp)
            .clip(RoundedCornerShape(50))
            .background(Color(0xFF2A2130))
            .border(1.dp, EqBorder, RoundedCornerShape(50))
            .padding(2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        ModeOption("Parametric", selected = mode == EqMode.PARAMETRIC) {
            onModeChange(EqMode.PARAMETRIC)
        }
        ModeOption("Graphic", selected = mode == EqMode.GRAPHIC) {
            onModeChange(EqMode.GRAPHIC)
        }
    }
}

@Composable
private fun ModeOption(label: String, selected: Boolean, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .fillMaxHeight()
            .clip(RoundedCornerShape(50))
            .background(
                if (selected) {
                    Brush.horizontalGradient(listOf(EqCyan, Color(0xFF4A7DFF)))
                } else {
                    Brush.horizontalGradient(listOf(Color.Transparent, Color.Transparent))
                },
            )
            .combinedClickable(onClick = onClick, onLongClick = null)
            .padding(horizontal = 11.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            color = if (selected) Color(0xFF08222E) else EqTextSecondary,
            fontSize = 10.sp,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
            maxLines = 1,
        )
    }
}

@Composable
private fun GraphicPanel(
    settings: EqSettings,
    onPreampChange: (Float) -> Unit,
    onBandChange: (Int, Float) -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 12.dp, vertical = 10.dp),
    ) {
        Row(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            verticalAlignment = Alignment.Top,
            horizontalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            GraphicFader(
                caption = "Preamp",
                value = settings.preampDb,
                range = EqSettings.MIN_PREAMP_DB..EqSettings.MAX_PREAMP_DB,
                accent = EqTrack,
                onChange = onPreampChange,
            )
            Spacer(Modifier.width(6.dp))
            for (index in 0 until EqSettings.GRAPHIC_BAND_COUNT) {
                GraphicFader(
                    caption = EqSettings.bandLabel(EqSettings.GRAPHIC_FREQS[index]),
                    value = settings.graphicBandsDb.getOrElse(index) { 0f },
                    range = EqSettings.MIN_BAND_DB..EqSettings.MAX_BAND_DB,
                    accent = frequencyAccent(index, EqSettings.GRAPHIC_BAND_COUNT),
                    onChange = { onBandChange(index, it) },
                )
            }
        }

        Spacer(Modifier.height(6.dp))
        ResponseGraph(settings = settings, modifier = Modifier.fillMaxWidth())
    }
}

@Composable
private fun GraphicFader(
    caption: String,
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    accent: Color,
    onChange: (Float) -> Unit,
) {
    Column(
        modifier = Modifier.width(34.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        VerticalFader(
            value = value,
            range = range,
            accent = accent,
            onChange = onChange,
            modifier = Modifier
                .width(28.dp)
                .height(226.dp),
        )
        Spacer(Modifier.height(6.dp))
        Text(
            text = caption,
            color = EqTextPrimary,
            fontSize = 10.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1,
        )
        Text(
            text = formatDb(value),
            color = EqTextMuted,
            fontSize = 9.sp,
            maxLines = 1,
        )
    }
}

/**
 * A physical-looking vertical fader: thin rail, illuminated active section from the
 * neutral point to the thumb, and a capsule thumb with a centre indicator.
 */
@Composable
private fun VerticalFader(
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    accent: Color,
    onChange: (Float) -> Unit,
    modifier: Modifier = Modifier,
    thumbWidth: Dp = 24.dp,
    thumbHeight: Dp = 48.dp,
) {
    var boxHeight by remember { mutableFloatStateOf(0f) }
    var thumbPx by remember { mutableFloatStateOf(0f) }
    val density = androidx.compose.ui.platform.LocalDensity.current

    fun update(rawY: Float) {
        val usable = (boxHeight - thumbPx).coerceAtLeast(1f)
        val t = (1f - ((rawY - thumbPx / 2f) / usable)).coerceIn(0f, 1f)
        onChange(range.start + (range.endInclusive - range.start) * t)
    }

    val fraction = ((value - range.start) / (range.endInclusive - range.start)).coerceIn(0f, 1f)
    val zeroFraction = ((0f - range.start) / (range.endInclusive - range.start)).coerceIn(0f, 1f)

    Box(
        modifier = modifier
            .onSizeChanged {
                boxHeight = it.height.toFloat()
                thumbPx = with(density) { thumbHeight.toPx() }
            }
            .pointerInput(range) {
                detectDragGestures(
                    onDragStart = { update(it.y) },
                    onDrag = { change, _ -> update(change.position.y) },
                )
            }
            .pointerInput(range) {
                detectTapGestures { update(it.y) }
            },
    ) {
        Canvas(Modifier.fillMaxSize()) {
            val thumbW = thumbWidth.toPx()
            val thumbH = thumbHeight.toPx()
            val usable = (size.height - thumbH).coerceAtLeast(1f)
            val cx = size.width / 2f
            val top = thumbH / 2f
            val y = top + (1f - fraction) * usable
            val zeroY = top + (1f - zeroFraction) * usable

            // Rail.
            drawLine(
                color = EqTrack.copy(alpha = 0.75f),
                start = Offset(cx, top),
                end = Offset(cx, top + usable),
                strokeWidth = 2.dp.toPx(),
                cap = StrokeCap.Round,
            )
            // Illuminated section between neutral and the thumb.
            if (abs(y - zeroY) > 1f) {
                drawLine(
                    color = accent.copy(alpha = 0.28f),
                    start = Offset(cx, zeroY),
                    end = Offset(cx, y),
                    strokeWidth = 6.dp.toPx(),
                    cap = StrokeCap.Round,
                )
                drawLine(
                    color = accent,
                    start = Offset(cx, zeroY),
                    end = Offset(cx, y),
                    strokeWidth = 2.5.dp.toPx(),
                    cap = StrokeCap.Round,
                )
            }

            // Thumb.
            val left = cx - thumbW / 2f
            val topLeft = Offset(left, y - thumbH / 2f)
            drawRoundRect(
                color = EqThumb,
                topLeft = topLeft,
                size = Size(thumbW, thumbH),
                cornerRadius = androidx.compose.ui.geometry.CornerRadius(thumbW / 2f),
            )
            drawRoundRect(
                color = EqTrack.copy(alpha = 0.8f),
                topLeft = topLeft,
                size = Size(thumbW, thumbH),
                cornerRadius = androidx.compose.ui.geometry.CornerRadius(thumbW / 2f),
                style = Stroke(width = 1.dp.toPx()),
            )
            drawLine(
                color = EqTextSecondary,
                start = Offset(cx - 5.dp.toPx(), y),
                end = Offset(cx + 5.dp.toPx(), y),
                strokeWidth = 1.5.dp.toPx(),
                cap = StrokeCap.Round,
            )
        }
    }
}

@Composable
private fun ParametricPanel(
    settings: EqSettings,
    onPreampChange: (Float) -> Unit,
    onBandChange: (Int, ParametricBand) -> Unit,
    onAddBand: () -> Unit,
    onRemoveBand: (Int) -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 12.dp, vertical = 10.dp),
    ) {
        Row(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            PreampColumn(value = settings.preampDb, onChange = onPreampChange)

            settings.parametricBands.forEachIndexed { index, band ->
                ParametricCard(
                    index = index,
                    band = band,
                    accent = cardAccent(index),
                    background = cardBackground(index),
                    canRemove = settings.parametricBands.size > 1,
                    onChange = { onBandChange(index, it) },
                    onRemove = { onRemoveBand(index) },
                )
            }

            AddBandButton(enabled = settings.parametricBands.size < EqSettings.MAX_PARAMETRIC, onClick = onAddBand)
        }

        Spacer(Modifier.height(6.dp))
        ResponseGraph(settings = settings, modifier = Modifier.fillMaxWidth())
    }
}

@Composable
private fun PreampColumn(value: Float, onChange: (Float) -> Unit) {
    Column(
        modifier = Modifier
            .width(46.dp)
            .fillMaxHeight()
            .clip(RoundedCornerShape(16.dp))
            .background(Color(0xFF2A2028))
            .padding(vertical = 10.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        VerticalFader(
            value = value,
            range = EqSettings.MIN_PREAMP_DB..EqSettings.MAX_PREAMP_DB,
            accent = EqTrack,
            onChange = onChange,
            modifier = Modifier
                .weight(1f)
                .width(30.dp),
        )
        Spacer(Modifier.height(6.dp))
        Text("Preamp", color = EqTextPrimary, fontSize = 10.sp, maxLines = 1)
        Text(formatDb(value), color = EqTextMuted, fontSize = 9.sp)
    }
}

@Composable
private fun ParametricCard(
    index: Int,
    band: ParametricBand,
    accent: Color,
    background: Color,
    canRemove: Boolean,
    onChange: (ParametricBand) -> Unit,
    onRemove: () -> Unit,
) {
    Column(
        modifier = Modifier
            .width(166.dp)
            .fillMaxHeight()
            .clip(RoundedCornerShape(22.dp))
            .background(background)
            .padding(horizontal = 10.dp, vertical = 10.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = "Band ${index + 1}",
                color = EqTextPrimary.copy(alpha = 0.75f),
                fontSize = 9.sp,
                fontWeight = FontWeight.Medium,
                modifier = Modifier.weight(1f),
            )
            ChannelPill(channel = band.channel) {
                onChange(band.copy(channel = band.channel.next()))
            }
        }

        Spacer(Modifier.height(6.dp))
        FilterPill(type = band.type, accent = accent) {
            onChange(band.copy(type = band.type.next()))
        }

        Spacer(Modifier.height(10.dp))
        Row(
            modifier = Modifier.weight(1f),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(
                modifier = Modifier.width(44.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                VerticalFader(
                    value = band.gainDb,
                    range = EqSettings.MIN_BAND_DB..EqSettings.MAX_BAND_DB,
                    accent = accent,
                    onChange = { onChange(band.copy(gainDb = it)) },
                    modifier = Modifier
                        .weight(1f)
                        .width(34.dp),
                )
                Spacer(Modifier.height(4.dp))
                Text("Gain", color = EqTextPrimary, fontSize = 9.sp)
                Text(formatDb(band.gainDb), color = EqTextSecondary, fontSize = 9.sp)
            }

            Spacer(Modifier.width(6.dp))
            Column(
                modifier = Modifier.weight(1f),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                RotaryKnob(
                    label = "Q",
                    valueText = "%.2f".format(band.q),
                    normalized = qToNormalised(band.q),
                    accent = accent,
                    onNormalized = { onChange(band.copy(q = normalisedToQ(it))) },
                )
                Spacer(Modifier.height(10.dp))
                RotaryKnob(
                    label = "Freq",
                    valueText = compactFrequency(band.freqHz),
                    normalized = frequencyToNormalised(band.freqHz),
                    accent = accent,
                    onNormalized = { onChange(band.copy(freqHz = normalisedToFrequency(it))) },
                )
            }
        }

        Spacer(Modifier.height(4.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = if (band.enabled) "On" else "Off",
                color = if (band.enabled) EqTextPrimary.copy(alpha = 0.8f) else EqTextMuted,
                fontSize = 9.sp,
                modifier = Modifier
                    .combinedClickable(
                        onClick = { onChange(band.copy(enabled = !band.enabled)) },
                        onLongClick = null,
                    )
                    .padding(end = 8.dp, top = 2.dp, bottom = 2.dp),
            )
            Spacer(Modifier.weight(1f))
            if (canRemove) {
                Text(
                    text = "Remove",
                    color = EqTextMuted,
                    fontSize = 9.sp,
                    modifier = Modifier
                        .combinedClickable(onClick = onRemove, onLongClick = null)
                        .padding(2.dp),
                )
            }
        }
    }
}

@Composable
private fun ChannelPill(channel: BandChannel, onClick: () -> Unit) {
    Text(
        text = when (channel) {
            BandChannel.STEREO -> "L+R"
            BandChannel.LEFT -> "L"
            BandChannel.RIGHT -> "R"
        },
        color = EqTextPrimary.copy(alpha = 0.85f),
        fontSize = 9.sp,
        fontWeight = FontWeight.SemiBold,
        modifier = Modifier
            .clip(RoundedCornerShape(50))
            .background(Color(0x66000000))
            .border(1.dp, EqTextMuted.copy(alpha = 0.35f), RoundedCornerShape(50))
            .combinedClickable(onClick = onClick, onLongClick = null)
            .padding(horizontal = 9.dp, vertical = 3.dp),
    )
}

@Composable
private fun FilterPill(type: FilterType, accent: Color, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .width(46.dp)
            .height(22.dp)
            .clip(RoundedCornerShape(50))
            .background(Color(0x66000000))
            .border(1.dp, EqTextMuted.copy(alpha = 0.35f), RoundedCornerShape(50))
            .combinedClickable(onClick = onClick, onLongClick = null),
        contentAlignment = Alignment.Center,
    ) {
        FilterGlyph(type = type, color = EqTextPrimary.copy(alpha = 0.9f), accent = accent)
    }
}

@Composable
private fun FilterGlyph(type: FilterType, color: Color, accent: Color) {
    Canvas(Modifier.size(width = 26.dp, height = 14.dp)) {
        val mid = size.height / 2f
        val path = Path()
        when (type) {
            FilterType.PEAK -> {
                path.moveTo(0f, mid + 4.dp.toPx())
                path.cubicTo(
                    size.width * 0.25f, mid + 4.dp.toPx(),
                    size.width * 0.30f, mid - 5.dp.toPx(),
                    size.width * 0.5f, mid - 5.dp.toPx(),
                )
                path.cubicTo(
                    size.width * 0.70f, mid - 5.dp.toPx(),
                    size.width * 0.75f, mid + 4.dp.toPx(),
                    size.width, mid + 4.dp.toPx(),
                )
            }

            FilterType.LOW_SHELF -> {
                path.moveTo(0f, mid - 4.dp.toPx())
                path.lineTo(size.width * 0.45f, mid - 4.dp.toPx())
                path.cubicTo(
                    size.width * 0.65f, mid - 4.dp.toPx(),
                    size.width * 0.70f, mid + 4.dp.toPx(),
                    size.width, mid + 4.dp.toPx(),
                )
            }

            FilterType.HIGH_SHELF -> {
                path.moveTo(0f, mid + 4.dp.toPx())
                path.cubicTo(
                    size.width * 0.30f, mid + 4.dp.toPx(),
                    size.width * 0.35f, mid - 4.dp.toPx(),
                    size.width * 0.55f, mid - 4.dp.toPx(),
                )
                path.lineTo(size.width, mid - 4.dp.toPx())
            }
        }
        drawPath(path, color = color, style = Stroke(width = 1.5.dp.toPx(), cap = StrokeCap.Round))
        drawCircle(color = accent, radius = 1.6.dp.toPx(), center = Offset(size.width - 2.dp.toPx(), if (type == FilterType.LOW_SHELF) mid + 4.dp.toPx() else mid - 4.dp.toPx()))
    }
}

@Composable
private fun RotaryKnob(
    label: String,
    valueText: String,
    normalized: Float,
    accent: Color,
    onNormalized: (Float) -> Unit,
    modifier: Modifier = Modifier,
) {
    var boxHeight by remember { mutableFloatStateOf(0f) }

    fun update(rawY: Float) {
        if (boxHeight <= 0f) return
        onNormalized((1f - rawY / boxHeight).coerceIn(0f, 1f))
    }

    Column(modifier = modifier, horizontalAlignment = Alignment.CenterHorizontally) {
        Box(
            modifier = Modifier
                .size(62.dp)
                .onSizeChanged { boxHeight = it.height.toFloat() }
                .pointerInput(Unit) {
                    detectDragGestures(
                        onDragStart = { update(it.y) },
                        onDrag = { change, _ -> update(change.position.y) },
                    )
                }
                .pointerInput(Unit) {
                    detectTapGestures { update(it.y) }
                },
        ) {
            Canvas(Modifier.fillMaxSize()) {
                val radius = size.minDimension / 2f - 3.dp.toPx()
                val centre = Offset(size.width / 2f, size.height / 2f)
                val startAngle = 135f
                val sweep = 270f

                // Background arc.
                drawArc(
                    color = EqTrack.copy(alpha = 0.4f),
                    startAngle = startAngle,
                    sweepAngle = sweep,
                    useCenter = false,
                    topLeft = Offset(centre.x - radius, centre.y - radius),
                    size = Size(radius * 2f, radius * 2f),
                    style = Stroke(width = 3.dp.toPx(), cap = StrokeCap.Round),
                )
                // Illuminated arc.
                if (normalized > 0.001f) {
                    drawArc(
                        color = accent.copy(alpha = 0.25f),
                        startAngle = startAngle,
                        sweepAngle = sweep * normalized,
                        useCenter = false,
                        topLeft = Offset(centre.x - radius, centre.y - radius),
                        size = Size(radius * 2f, radius * 2f),
                        style = Stroke(width = 7.dp.toPx(), cap = StrokeCap.Round),
                    )
                    drawArc(
                        color = accent,
                        startAngle = startAngle,
                        sweepAngle = sweep * normalized,
                        useCenter = false,
                        topLeft = Offset(centre.x - radius, centre.y - radius),
                        size = Size(radius * 2f, radius * 2f),
                        style = Stroke(width = 3.dp.toPx(), cap = StrokeCap.Round),
                    )
                }

                // Knob body.
                val bodyRadius = radius - 8.dp.toPx()
                drawCircle(
                    color = Color(0xFF2A2129),
                    radius = bodyRadius,
                    center = centre,
                )
                drawCircle(
                    color = EqTrack.copy(alpha = 0.5f),
                    radius = bodyRadius,
                    center = centre,
                    style = Stroke(width = 1.dp.toPx()),
                )

                // Pointer.
                val angle = (startAngle + sweep * normalized) * PI.toFloat() / 180f
                val inner = bodyRadius * 0.35f
                val outer = bodyRadius * 0.82f
                drawLine(
                    color = EqTextPrimary,
                    start = Offset(centre.x + cos(angle) * inner, centre.y + sin(angle) * inner),
                    end = Offset(centre.x + cos(angle) * outer, centre.y + sin(angle) * outer),
                    strokeWidth = 2.dp.toPx(),
                    cap = StrokeCap.Round,
                )
            }
        }

        Spacer(Modifier.height(3.dp))
        Column(
            modifier = Modifier
                .clip(RoundedCornerShape(50))
                .background(Color(0x99000000))
                .padding(horizontal = 8.dp, vertical = 2.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(label, color = EqTextMuted, fontSize = 8.sp, maxLines = 1)
            Text(valueText, color = EqTextPrimary, fontSize = 9.sp, maxLines = 1)
        }
    }
}

@Composable
private fun AddBandButton(enabled: Boolean, onClick: () -> Unit) {
    Row(
        modifier = Modifier
            .height(30.dp)
            .clip(RoundedCornerShape(50))
            .background(Color(0x33000000))
            .border(
                1.dp,
                if (enabled) EqTextMuted.copy(alpha = 0.5f) else EqTextMuted.copy(alpha = 0.2f),
                RoundedCornerShape(50),
            )
            .combinedClickable(onClick = { if (enabled) onClick() }, onLongClick = null)
            .padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text("+", color = if (enabled) EqTextPrimary else EqTextMuted, fontSize = 13.sp)
        Spacer(Modifier.width(6.dp))
        Text(
            "Add Band",
            color = if (enabled) EqTextSecondary else EqTextMuted,
            fontSize = 11.sp,
            maxLines = 1,
        )
    }
}

@Composable
private fun ResponseGraph(settings: EqSettings, modifier: Modifier = Modifier) {
    val curve = remember(settings) { EqResponse.curve(settings, points = 180) }
    val brush = remember {
        Brush.horizontalGradient(
            listOf(EqNeonAmber, EqNeonYellow, EqNeonGreen, Color(0xFF35E0B0), EqCyan, EqNeonAmber),
        )
    }
    Canvas(
        modifier = modifier
            .height(54.dp)
            .clip(RoundedCornerShape(14.dp))
            .background(EqGraph),
    ) {
        val mid = size.height / 2f
        drawLine(
            color = Color(0x33000000),
            start = Offset(0f, mid),
            end = Offset(size.width, mid),
            strokeWidth = 1.dp.toPx(),
        )
        if (curve.isEmpty()) return@Canvas
        val path = Path()
        curve.forEachIndexed { index, db ->
            val x = size.width * index / (curve.size - 1).toFloat()
            val normalised = ((db + 15f) / 30f).coerceIn(0f, 1f)
            val y = size.height * (1f - normalised) * 0.86f + size.height * 0.07f
            if (index == 0) path.moveTo(x, y) else path.lineTo(x, y)
        }
        drawPath(
            path = path,
            brush = brush,
            style = Stroke(width = 2.2.dp.toPx(), cap = StrokeCap.Round),
        )
    }
}

@Composable
private fun FooterRow(onPresets: () -> Unit, onTone: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 22.dp, end = 8.dp, top = 6.dp, bottom = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = "Use parametric EQ for surgical control or graphic EQ for quick tweaks. " +
                "Save presets per device, output, or headphone.",
            color = EqTextMuted,
            fontSize = 10.sp,
            lineHeight = 13.sp,
            modifier = Modifier.weight(1f),
        )
        // On a phone the sentence needs the full width, so the two actions stack at the
        // trailing edge rather than interrupting the copy mid-line.
        Column(
            horizontalAlignment = Alignment.End,
            modifier = Modifier.padding(start = 8.dp),
        ) {
            Text(
                text = "Tone",
                color = EqTextSecondary,
                fontSize = 10.sp,
                modifier = Modifier
                    .combinedClickable(onClick = onTone, onLongClick = null)
                    .padding(horizontal = 6.dp, vertical = 3.dp),
            )
            Text(
                text = "Presets",
                color = EqCyan,
                fontSize = 10.sp,
                fontWeight = FontWeight.Medium,
                modifier = Modifier
                    .combinedClickable(onClick = onPresets, onLongClick = null)
                    .padding(horizontal = 6.dp, vertical = 3.dp),
            )
        }
    }
}

@OptIn(ExperimentalFoundationApi::class, ExperimentalMaterial3Api::class)
@Composable
private fun PresetSheet(
    presets: List<EqPreset>,
    builtInPresets: List<EqPreset>,
    current: EqSettings,
    onDismiss: () -> Unit,
    onApply: (EqPreset) -> Unit,
    onApplyHeadphone: (HeadphonePreset) -> Unit,
    onSave: () -> Unit,
    onDelete: (EqPreset) -> Unit,
) {
    var family by remember { mutableStateOf<String?>(null) }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = EqOuter,
        contentColor = EqTextPrimary,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = "Presets",
                    color = EqTextPrimary,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.weight(1f),
                )
                Text(
                    text = "Save current",
                    color = EqCyan,
                    fontSize = 12.sp,
                    modifier = Modifier
                        .combinedClickable(onClick = onSave, onLongClick = null)
                        .padding(6.dp),
                )
            }

            Spacer(Modifier.height(14.dp))
            SectionLabel("Headphones and earbuds")
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Chip("All", selected = family == null) { family = null }
                HeadphonePresets.families.forEach { name ->
                    Chip(name, selected = family == name) { family = name }
                }
            }
            Spacer(Modifier.height(8.dp))
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                HeadphonePresets.inFamily(family).forEach { preset ->
                    Chip(preset.name, selected = false) { onApplyHeadphone(preset) }
                }
            }
            Text(
                text = "Approximate corrections we tuned ourselves — not measurements.",
                color = EqTextMuted,
                fontSize = 11.sp,
                modifier = Modifier.padding(top = 6.dp),
            )

            Spacer(Modifier.height(18.dp))
            SectionLabel("Your presets")
            if (presets.isEmpty()) {
                Text("None yet. Tune a curve, then Save current.", color = EqTextMuted, fontSize = 12.sp)
            } else {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    presets.forEach { preset ->
                        Chip(
                            text = preset.name,
                            selected = matches(preset, current),
                            onLongClick = { onDelete(preset) },
                            onClick = { onApply(preset) },
                        )
                    }
                }
            }

            Spacer(Modifier.height(18.dp))
            SectionLabel("Built in")
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                builtInPresets.forEach { preset ->
                    Chip(preset.name, selected = matches(preset, current)) { onApply(preset) }
                }
            }

            Spacer(Modifier.height(28.dp))
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalFoundationApi::class)
@Composable
private fun ToneSheet(
    settings: EqSettings,
    onDismiss: () -> Unit,
    onBassChange: (Float) -> Unit,
    onTrebleChange: (Float) -> Unit,
    onBalanceChange: (Float) -> Unit,
    onWidthChange: (Float) -> Unit,
    onAutoPreampChange: (Boolean) -> Unit,
    onLimiterChange: (Boolean) -> Unit,
    onReset: () -> Unit,
) {
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = EqOuter,
        contentColor = EqTextPrimary,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    "Tone and output",
                    color = EqTextPrimary,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.weight(1f),
                )
                Text(
                    "Reset",
                    color = EqTextSecondary,
                    fontSize = 12.sp,
                    modifier = Modifier
                        .combinedClickable(onClick = onReset, onLongClick = null)
                        .padding(6.dp),
                )
            }
            Spacer(Modifier.height(12.dp))

            BarSlider(
                label = "Bass",
                valueText = formatDb(settings.bassDb),
                value = settings.bassDb,
                range = EqSettings.MIN_BAND_DB..EqSettings.MAX_BAND_DB,
                onChange = onBassChange,
            )
            BarSlider(
                label = "Treble",
                valueText = formatDb(settings.trebleDb),
                value = settings.trebleDb,
                range = EqSettings.MIN_BAND_DB..EqSettings.MAX_BAND_DB,
                onChange = onTrebleChange,
            )
            BarSlider(
                label = "Balance",
                valueText = balanceLabel(settings.balance),
                value = settings.balance,
                range = -1f..1f,
                onChange = onBalanceChange,
            )
            BarSlider(
                label = "Width",
                valueText = "%.1f×".format(settings.stereoWidth),
                value = settings.stereoWidth,
                range = 0f..2f,
                onChange = onWidthChange,
            )

            Spacer(Modifier.height(10.dp))
            ToggleRow(
                title = "Auto preamp",
                subtitle = "Pull the curve down by its peak so boosts cannot clip",
                checked = settings.autoPreamp,
                onCheckedChange = onAutoPreampChange,
            )
            ToggleRow(
                title = "Limiter",
                subtitle = "Soft knee above −0.9 dBFS",
                checked = settings.limiter,
                onCheckedChange = onLimiterChange,
            )
            Spacer(Modifier.height(24.dp))
        }
    }
}

@Composable
private fun BarSlider(
    label: String,
    valueText: String,
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    onChange: (Float) -> Unit,
) {
    var widthPx by remember { mutableFloatStateOf(0f) }
    fun update(x: Float) {
        if (widthPx <= 0f) return
        val t = (x / widthPx).coerceIn(0f, 1f)
        onChange(range.start + (range.endInclusive - range.start) * t)
    }
    val fraction = ((value - range.start) / (range.endInclusive - range.start)).coerceIn(0f, 1f)

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = EqTextSecondary, fontSize = 12.sp, modifier = Modifier.width(64.dp))
        Box(
            modifier = Modifier
                .weight(1f)
                .height(28.dp)
                .onSizeChanged { widthPx = it.width.toFloat() }
                .pointerInput(range) {
                    detectDragGestures(
                        onDragStart = { update(it.x) },
                        onDrag = { change, _ -> update(change.position.x) },
                    )
                }
                .pointerInput(range) {
                    detectTapGestures { update(it.x) }
                },
        ) {
            Canvas(Modifier.fillMaxSize()) {
                val mid = size.height / 2f
                val padding = 8.dp.toPx()
                val usable = (size.width - padding * 2f).coerceAtLeast(1f)
                drawLine(
                    color = EqTrack.copy(alpha = 0.7f),
                    start = Offset(padding, mid),
                    end = Offset(padding + usable, mid),
                    strokeWidth = 2.dp.toPx(),
                    cap = StrokeCap.Round,
                )
                drawLine(
                    color = EqCyan,
                    start = Offset(padding, mid),
                    end = Offset(padding + usable * fraction, mid),
                    strokeWidth = 2.dp.toPx(),
                    cap = StrokeCap.Round,
                )
                drawCircle(
                    color = EqThumb,
                    radius = 8.dp.toPx(),
                    center = Offset(padding + usable * fraction, mid),
                )
                drawCircle(
                    color = EqTrack,
                    radius = 8.dp.toPx(),
                    center = Offset(padding + usable * fraction, mid),
                    style = Stroke(width = 1.dp.toPx()),
                )
            }
        }
        Text(
            valueText,
            color = EqTextPrimary,
            fontSize = 11.sp,
            modifier = Modifier.width(64.dp),
            textAlign = TextAlign.End,
        )
    }
}

@Composable
private fun ToggleRow(
    title: String,
    subtitle: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .combinedClickable(onClick = { onCheckedChange(!checked) }, onLongClick = null)
            .padding(vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(title, color = EqTextPrimary, fontSize = 13.sp)
            Text(subtitle, color = EqTextMuted, fontSize = 11.sp)
        }
        Box(
            modifier = Modifier
                .width(40.dp)
                .height(22.dp)
                .clip(RoundedCornerShape(50))
                .background(if (checked) EqCyan else EqTrack)
                .padding(2.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(18.dp)
                    .clip(RoundedCornerShape(50))
                    .background(if (checked) Color(0xFF10202A) else EqThumb)
                    .align(if (checked) Alignment.CenterEnd else Alignment.CenterStart),
            )
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Chip(
    text: String,
    selected: Boolean,
    onLongClick: (() -> Unit)? = null,
    onClick: () -> Unit,
) {
    Text(
        text = text,
        color = if (selected) Color(0xFF08222E) else EqTextSecondary,
        fontSize = 12.sp,
        fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
        maxLines = 1,
        modifier = Modifier
            .clip(RoundedCornerShape(10.dp))
            .background(if (selected) EqCyan else Color(0xFF2A2130))
            .combinedClickable(onClick = onClick, onLongClick = onLongClick)
            .padding(horizontal = 14.dp, vertical = 8.dp),
    )
}

@Composable
private fun SectionLabel(text: String) {
    Text(
        text = text,
        color = EqTextMuted,
        fontSize = 11.sp,
        fontWeight = FontWeight.Medium,
        modifier = Modifier.padding(start = 2.dp, bottom = 6.dp),
    )
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SavePresetDialog(onDismiss: () -> Unit, onSave: (String) -> Unit) {
    var name by remember { mutableStateOf("") }
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = EqOuter,
        title = { Text("Save preset", color = EqTextPrimary) },
        text = {
            OutlinedTextField(
                value = name,
                onValueChange = { name = it.take(40) },
                singleLine = true,
                placeholder = { Text("Preset name", color = EqTextMuted) },
                colors = OutlinedTextFieldDefaults.colors(
                    focusedTextColor = EqTextPrimary,
                    unfocusedTextColor = EqTextPrimary,
                    focusedBorderColor = EqCyan,
                    unfocusedBorderColor = EqTrack,
                    cursorColor = EqCyan,
                ),
            )
        },
        confirmButton = {
            TextButton(onClick = { onSave(name) }, enabled = name.isNotBlank()) {
                Text("Save", color = if (name.isBlank()) EqTextMuted else EqCyan)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancel", color = EqTextMuted) }
        },
    )
}

private fun matches(preset: EqPreset, settings: EqSettings): Boolean {
    if (preset.settings.mode != settings.mode) return false
    val sameTone = abs(preset.settings.bassDb - settings.bassDb) < 0.05f &&
        abs(preset.settings.trebleDb - settings.trebleDb) < 0.05f &&
        abs(preset.settings.preampDb - settings.preampDb) < 0.05f
    if (!sameTone) return false
    return when (settings.mode) {
        EqMode.GRAPHIC -> preset.settings.graphicBandsDb
            .zip(settings.graphicBandsDb)
            .all { (a, b) -> abs(a - b) < 0.05f }

        EqMode.PARAMETRIC ->
            preset.settings.parametricBands.size == settings.parametricBands.size &&
                preset.settings.parametricBands.zip(settings.parametricBands).all { (a, b) ->
                    abs(a.gainDb - b.gainDb) < 0.05f &&
                        abs(a.freqHz - b.freqHz) < 0.5f &&
                        abs(a.q - b.q) < 0.005f &&
                        a.type == b.type &&
                        a.channel == b.channel
                }
    }
}

private fun FilterType.next(): FilterType = when (this) {
    FilterType.PEAK -> FilterType.LOW_SHELF
    FilterType.LOW_SHELF -> FilterType.HIGH_SHELF
    FilterType.HIGH_SHELF -> FilterType.PEAK
}

private fun BandChannel.next(): BandChannel = when (this) {
    BandChannel.STEREO -> BandChannel.LEFT
    BandChannel.LEFT -> BandChannel.RIGHT
    BandChannel.RIGHT -> BandChannel.STEREO
}

private fun qToNormalised(q: Float): Float {
    val min = EqSettings.MIN_Q.toDouble()
    val max = EqSettings.MAX_Q.toDouble()
    return ((ln(q.coerceIn(EqSettings.MIN_Q, EqSettings.MAX_Q).toDouble()) - ln(min)) / (ln(max) - ln(min)))
        .toFloat().coerceIn(0f, 1f)
}

private fun normalisedToQ(t: Float): Float {
    val min = EqSettings.MIN_Q.toDouble()
    val max = EqSettings.MAX_Q.toDouble()
    return exp(ln(min) + (ln(max) - ln(min)) * t.coerceIn(0f, 1f)).toFloat()
}

private fun frequencyToNormalised(hz: Float): Float {
    val min = ln(EqSettings.MIN_FREQ_HZ.toDouble())
    val max = ln(EqSettings.MAX_FREQ_HZ.toDouble())
    return ((ln(hz.coerceIn(EqSettings.MIN_FREQ_HZ, EqSettings.MAX_FREQ_HZ).toDouble()) - min) / (max - min))
        .toFloat().coerceIn(0f, 1f)
}

private fun normalisedToFrequency(t: Float): Float {
    val min = ln(EqSettings.MIN_FREQ_HZ.toDouble())
    val max = ln(EqSettings.MAX_FREQ_HZ.toDouble())
    return exp(min + (max - min) * t.coerceIn(0f, 1f)).toFloat()
}

private fun compactFrequency(hz: Float): String = when {
    hz >= 10_000f -> "%.1fK".format(hz / 1_000f)
    hz >= 1_000f -> "%.2fK".format(hz / 1_000f)
    else -> "%.0f".format(hz)
}

private fun formatDb(value: Float): String {
    val prefix = if (value > 0f) "+" else ""
    return "$prefix%.1f".format(value)
}

private fun balanceLabel(value: Float): String = when {
    abs(value) < 0.01f -> "centre"
    value < 0f -> "%.0f%% L".format(-value * 100)
    else -> "%.0f%% R".format(value * 100)
}
