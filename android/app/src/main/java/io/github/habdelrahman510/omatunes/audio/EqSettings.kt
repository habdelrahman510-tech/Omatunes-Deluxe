package io.github.habdelrahman510.omatunes.audio

import kotlin.math.ln
import kotlin.math.max

/** Which configuration is currently driving the DSP. Both are stored; one is live. */
enum class EqMode { GRAPHIC, PARAMETRIC }

/** Filter shape for a parametric band. */
enum class FilterType { PEAK, LOW_SHELF, HIGH_SHELF }

/** Which channel a parametric band processes. */
enum class BandChannel { STEREO, LEFT, RIGHT }

/**
 * One parametric band: an independently adjustable frequency, gain, Q, shape and channel.
 *
 * The desktop ten-band model is still the baseline for preset interchange; this is the
 * extension the parametric UI needs, and it is written to the preset file as an optional
 * array so a ten-band reader can ignore it.
 */
data class ParametricBand(
    val freqHz: Float = 1_000f,
    val gainDb: Float = 0f,
    val q: Float = 1f,
    val type: FilterType = FilterType.PEAK,
    val channel: BandChannel = BandChannel.STEREO,
    val enabled: Boolean = true,
) {
    fun normalized(): ParametricBand = copy(
        freqHz = freqHz.coerceIn(EqSettings.MIN_FREQ_HZ, EqSettings.MAX_FREQ_HZ),
        gainDb = gainDb.coerceIn(EqSettings.MIN_BAND_DB, EqSettings.MAX_BAND_DB),
        q = q.coerceIn(EqSettings.MIN_Q, EqSettings.MAX_Q),
    )
}

/**
 * The shared EQ model.
 *
 * Two configurations live side by side and never erase each other:
 *
 *  - **Graphic**: sixteen fixed bands, the frequencies and layout of the reference.
 *  - **Parametric**: up to [MAX_PARAMETRIC] bands, each with its own frequency, gain, Q,
 *    shape and channel.
 *
 * `mode` says which one is audible. `bandsDb` projects the live curve onto the desktop's
 * ten ISO bands so the shared preset format keeps working; `graphic_bands` and
 * `parametric` carry the richer model.
 */
data class EqSettings(
    val enabled: Boolean = false,
    val mode: EqMode = EqMode.GRAPHIC,
    val preampDb: Float = 0f,
    val autoPreamp: Boolean = true,
    /** Sixteen graphic gains in dB, in [GRAPHIC_FREQS] order. */
    val graphicBandsDb: List<Float> = List(GRAPHIC_BAND_COUNT) { 0f },
    /** Parametric bands, applied only when [mode] is [EqMode.PARAMETRIC]. */
    val parametricBands: List<ParametricBand> = DEFAULT_PARAMETRIC,
    /** Low shelf, the desktop engine's tone control. */
    val bassDb: Float = 0f,
    /** High shelf, the desktop engine's tone control. */
    val trebleDb: Float = 0f,
    /** -1 = hard left, 0 = centre, +1 = hard right. */
    val balance: Float = 0f,
    /** 0 = mono, 1 = untouched, 2 = exaggerated. */
    val stereoWidth: Float = 1f,
    val limiter: Boolean = true,
) {

    fun normalized(): EqSettings {
        val graphic = FloatArray(GRAPHIC_BAND_COUNT) { i ->
            graphicBandsDb.getOrElse(i) { 0f }.coerceIn(MIN_BAND_DB, MAX_BAND_DB)
        }
        return copy(
            preampDb = preampDb.coerceIn(MIN_PREAMP_DB, MAX_PREAMP_DB),
            graphicBandsDb = graphic.toList(),
            parametricBands = parametricBands.take(MAX_PARAMETRIC).map { it.normalized() },
            bassDb = bassDb.coerceIn(MIN_BAND_DB, MAX_BAND_DB),
            trebleDb = trebleDb.coerceIn(MIN_BAND_DB, MAX_BAND_DB),
            balance = balance.coerceIn(-1f, 1f),
            stereoWidth = stereoWidth.coerceIn(0f, 2f),
        )
    }

    /**
     * The ten ISO gains the desktop build understands, interpolated from whichever curve
     * is live. A parametric curve is sampled at the legacy frequencies, so a preset saved
     * on Android still means something on the desktop.
     */
    val bandsDb: List<Float>
        get() = when (mode) {
            EqMode.GRAPHIC -> interpolateLogFrequencies(
                target = LEGACY_FREQS,
                sourceFreqs = GRAPHIC_FREQS,
                values = graphicBandsDb,
            )

            EqMode.PARAMETRIC -> LEGACY_FREQS.map { hz ->
                parametricBands
                    .filter { it.enabled && it.channel == BandChannel.STEREO }
                    .sumOf { band ->
                        BiquadCoefficients.compute(
                            sampleRate = PROJECTION_RATE,
                            freqHz = band.freqHz,
                            q = band.q,
                            gainDb = band.gainDb,
                            type = band.type,
                        ).magnitudeDb(hz, PROJECTION_RATE).toDouble()
                    }.toFloat()
            }
        }

    /** The filters the DSP is actually running right now. */
    fun activeFilters(): List<FilterSpec> = when (mode) {
        EqMode.GRAPHIC -> GRAPHIC_FREQS.mapIndexed { index, hz ->
            FilterSpec(
                freqHz = hz,
                gainDb = graphicBandsDb.getOrElse(index) { 0f },
                q = GRAPHIC_Q,
                type = FilterType.PEAK,
                channel = BandChannel.STEREO,
            )
        }

        EqMode.PARAMETRIC -> parametricBands
            .filter { it.enabled }
            .map { FilterSpec(it.freqHz, it.gainDb, it.q, it.type, it.channel) }
    }

    val isFlat: Boolean
        get() = preampDb == 0f &&
            activeFilters().all { it.gainDb == 0f } &&
            bassDb == 0f &&
            trebleDb == 0f &&
            balance == 0f &&
            stereoWidth == 1f

    /** True when this configuration produces no audible change and can be bypassed entirely. */
    val isBypass: Boolean get() = !enabled || isFlat

    /** Auto preamp keeps a boost from clipping: pull the whole curve down by its peak. */
    val effectivePreampDb: Float
        get() {
            if (!autoPreamp) return preampDb
            val peak = activeFilters().maxOfOrNull { it.gainDb } ?: 0f
            return preampDb - max(0f, peak)
        }

    companion object {
        const val GRAPHIC_BAND_COUNT = 16
        const val MAX_PARAMETRIC = 8
        const val MAX_FILTERS = GRAPHIC_BAND_COUNT

        /** The desktop's single-band Q, and the graphic mode's fixed Q. */
        const val GRAPHIC_Q = 1.414f

        /** The sixteenths the reference shows, low to high. */
        val GRAPHIC_FREQS = listOf(
            25f, 38f, 59f, 91f, 140f, 220f, 330f, 510f,
            780f, 1_200f, 1_900f, 2_900f, 4_400f, 6_800f, 10_500f, 16_000f,
        )

        /** The desktop contract's ten ISO bands, used for preset interchange. */
        val LEGACY_FREQS = listOf(
            31.5f, 63f, 125f, 250f, 500f, 1_000f, 2_000f, 4_000f, 8_000f, 16_000f,
        )

        const val BAND_COUNT = GRAPHIC_BAND_COUNT
        const val MIN_BAND_DB = -12f
        const val MAX_BAND_DB = 12f
        const val MIN_PREAMP_DB = -24f
        const val MAX_PREAMP_DB = 12f
        const val MIN_FREQ_HZ = 20f
        const val MAX_FREQ_HZ = 20_000f
        const val MIN_Q = 0.1f
        const val MAX_Q = 10f
        const val BASS_SHELF_HZ = 110f
        const val TREBLE_SHELF_HZ = 10_000f

        /** Sample rate the graph and the ten-band projection are computed at. */
        const val PROJECTION_RATE = 48_000f

        val DEFAULT_PARAMETRIC: List<ParametricBand> = listOf(
            ParametricBand(freqHz = 120f, gainDb = 0f, q = 1.25f, type = FilterType.LOW_SHELF),
            ParametricBand(freqHz = 1_000f, gainDb = 0f, q = 0.70f, type = FilterType.PEAK),
            ParametricBand(freqHz = 7_920f, gainDb = 0f, q = 1.11f, type = FilterType.PEAK),
        )

        /** Compact label style from the reference: `25`, `780`, `1.2K`, `10.5K`. */
        fun bandLabel(hz: Float): String = when {
            hz >= 1_000f -> {
                val k = hz / 1_000f
                if (k == k.toInt().toFloat()) "${k.toInt()}K" else "%.1fK".format(k)
            }

            hz == hz.toInt().toFloat() -> hz.toInt().toString()
            else -> "%.0f".format(hz)
        }

        /** Full label for settings rows: `31.5 Hz`, `7.92 kHz`. */
        fun frequencyLabel(hz: Float): String = when {
            hz >= 1_000f -> {
                val k = hz / 1_000f
                if (k == k.toInt().toFloat()) "${k.toInt()} kHz" else "%.2f kHz".format(k)
            }

            hz == hz.toInt().toFloat() -> "${hz.toInt()} Hz"
            else -> "%.1f Hz".format(hz)
        }

        /** Build a sixteen-band graphic curve from a ten-band desktop preset. */
        fun graphicFromLegacy(ten: List<Float>): List<Float> =
            interpolateLogFrequencies(GRAPHIC_FREQS, LEGACY_FREQS, ten)

        /**
         * Linear interpolation in log-frequency space. Log space matters: an octave is an
         * octave whether it is 25→50 Hz or 8→16 kHz, so a five-band curve does not collapse
         * towards the top of the spectrum.
         */
        fun interpolateLogFrequencies(
            target: List<Float>,
            sourceFreqs: List<Float>,
            values: List<Float>,
        ): List<Float> {
            if (sourceFreqs.isEmpty() || values.isEmpty()) return target.map { 0f }
            val sourceLogs = sourceFreqs.map { ln(it) }
            return target.map { hz ->
                val x = ln(hz)
                when {
                    x <= sourceLogs.first() -> values.first()
                    x >= sourceLogs.last() -> values.last()
                    else -> {
                        val upper = sourceLogs.indexOfFirst { it >= x }
                        val lower = upper - 1
                        val span = sourceLogs[upper] - sourceLogs[lower]
                        val t = if (span == 0f) 0f else (x - sourceLogs[lower]) / span
                        values[lower] + (values[upper] - values[lower]) * t
                    }
                }
            }
        }

        /** Built-in curves, sixteen bands each, matching [GRAPHIC_FREQS]. */
        val builtInPresets: List<Pair<String, List<Float>>> = listOf(
            "Flat" to List(GRAPHIC_BAND_COUNT) { 0f },
            "Bass boost" to listOf(
                6f, 5.5f, 5f, 4f, 2.5f, 1f, 0f, 0f,
                0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f,
            ),
            "Vocal" to listOf(
                -3f, -2f, -1f, 0f, 1.5f, 3f, 4f, 3.5f,
                2f, 0.5f, 0f, 0f, 0f, 0f, 0f, 0f,
            ),
            "Rock" to listOf(
                4f, 3.5f, 2.5f, 1f, -1f, -2f, -1f, 1f,
                2.5f, 3.5f, 4f, 3.5f, 2.5f, 1.5f, 1f, 0.5f,
            ),
            "Jazz" to listOf(
                3f, 2.5f, 2f, 1f, 0f, -1f, -1.5f, -1f,
                0f, 1.5f, 2f, 2.5f, 2.5f, 2f, 1.5f, 1f,
            ),
            "Classical" to listOf(
                2.5f, 2f, 1.5f, 1f, 0f, 0f, 0f, 0f,
                0f, 0f, 0.5f, 1.5f, 2.5f, 3f, 3f, 2.5f,
            ),
            "Podcast" to listOf(
                -6f, -5f, -3f, -1f, 1f, 3f, 4f, 4f,
                3f, 2f, 1f, 0f, -1f, -2f, -3f, -4f,
            ),
        )
    }
}

/** A single filter as the DSP and the response graph see it. */
data class FilterSpec(
    val freqHz: Float,
    val gainDb: Float,
    val q: Float,
    val type: FilterType,
    val channel: BandChannel,
)
