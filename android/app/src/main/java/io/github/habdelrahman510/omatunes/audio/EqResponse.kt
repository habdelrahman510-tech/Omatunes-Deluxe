package io.github.habdelrahman510.omatunes.audio

import kotlin.math.exp
import kotlin.math.ln

/**
 * The magnitude response of a configuration, computed from the same coefficient maths the
 * audio path uses. The graph can therefore never flatter or contradict what is heard.
 *
 * The result is the sum of every active filter plus the tone shelves and the preamp — the
 * graph shows the signal *before* the limiter, because a limiter is a safety net, not a shape.
 */
object EqResponse {

    fun magnitudeDb(
        settings: EqSettings,
        freqHz: Float,
        sampleRate: Float = EqSettings.PROJECTION_RATE,
    ): Float {
        var db = settings.effectivePreampDb
        for (filter in settings.activeFilters()) {
            db += BiquadCoefficients
                .compute(sampleRate, filter.freqHz, filter.q, filter.gainDb, filter.type)
                .magnitudeDb(freqHz, sampleRate)
        }
        if (settings.bassDb != 0f) {
            db += BiquadCoefficients
                .compute(sampleRate, EqSettings.BASS_SHELF_HZ, 0.707f, settings.bassDb, FilterType.LOW_SHELF)
                .magnitudeDb(freqHz, sampleRate)
        }
        if (settings.trebleDb != 0f) {
            db += BiquadCoefficients
                .compute(sampleRate, EqSettings.TREBLE_SHELF_HZ, 0.707f, settings.trebleDb, FilterType.HIGH_SHELF)
                .magnitudeDb(freqHz, sampleRate)
        }
        return db
    }

    /** A log-spaced curve between [minHz] and [maxHz], for drawing. */
    fun curve(
        settings: EqSettings,
        points: Int = 160,
        minHz: Float = 20f,
        maxHz: Float = 20_000f,
        sampleRate: Float = EqSettings.PROJECTION_RATE,
    ): List<Float> {
        if (points <= 1) return listOf(magnitudeDb(settings, minHz, sampleRate))
        val logMin = ln(minHz)
        val logMax = ln(maxHz)
        return (0 until points).map { index ->
            val t = index.toFloat() / (points - 1)
            magnitudeDb(settings, exp(logMin + (logMax - logMin) * t), sampleRate)
        }
    }

    /** Normalised 0..1 positions for a curve, mapped around [floorDb]..[ceilingDb]. */
    fun normalised(
        settings: EqSettings,
        points: Int = 160,
        floorDb: Float = -15f,
        ceilingDb: Float = 15f,
    ): List<Float> = curve(settings, points).map { db ->
        ((db - floorDb) / (ceilingDb - floorDb)).coerceIn(0f, 1f)
    }
}
