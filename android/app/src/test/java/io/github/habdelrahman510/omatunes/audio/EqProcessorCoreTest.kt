package io.github.habdelrahman510.omatunes.audio

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.log10
import kotlin.math.sin

class EqProcessorCoreTest {

    private val sampleRate = 48_000

    @Test
    fun `disabled equaliser is bit exact`() {
        val core = EqProcessorCore(sampleRate)
        core.setSettings(EqSettings(enabled = false, graphicBandsDb = boostedGraphic(1, 12f)))
        val input = randomStereo(2048)
        val expected = input.copyOf()
        core.process(input, input.size / 2, 2)
        assertArrayEquals(expected, input, 0f)
    }

    @Test
    fun `enabled but flat equaliser is bit exact`() {
        val core = EqProcessorCore(sampleRate)
        core.setSettings(EqSettings(enabled = true))
        val input = randomStereo(2048)
        val expected = input.copyOf()
        core.process(input, input.size / 2, 2)
        assertArrayEquals(expected, input, 0f)
    }

    @Test
    fun `graphic boost measures its gain at the band centre`() {
        // Graphic band 9 is 1.2 kHz; measure there.
        val core = EqProcessorCore(sampleRate)
        core.setSettings(
            EqSettings(
                enabled = true,
                mode = EqMode.GRAPHIC,
                graphicBandsDb = boostedGraphic(9, 12f),
                autoPreamp = false,
                limiter = false,
            ),
        )
        assertEquals(12.0, measuredGainDb(core, 1_200f), 0.8)
    }

    @Test
    fun `parametric band gain and frequency are honoured`() {
        val core = EqProcessorCore(sampleRate)
        core.setSettings(
            EqSettings(
                enabled = true,
                mode = EqMode.PARAMETRIC,
                parametricBands = listOf(
                    ParametricBand(freqHz = 4_000f, gainDb = 12f, q = 1.414f),
                ),
                autoPreamp = false,
                limiter = false,
            ),
        )
        assertEquals(12.0, measuredGainDb(core, 4_000f), 1.0)
        assertTrue("boost must not follow the probe tone", measuredGainDb(core, 400f) < 4.0)
    }

    @Test
    fun `parametric Q controls the width of the boost`() {
        fun gainAt(q: Float, probe: Float): Double {
            val core = EqProcessorCore(sampleRate)
            core.setSettings(
                EqSettings(
                    enabled = true,
                    mode = EqMode.PARAMETRIC,
                    parametricBands = listOf(ParametricBand(freqHz = 1_000f, gainDb = 12f, q = q)),
                    autoPreamp = false,
                    limiter = false,
                ),
            )
            return measuredGainDb(core, probe)
        }
        // A high-Q band should have fallen further away from its centre than a low-Q one.
        val narrowOffCentre = gainAt(q = 8f, probe = 1_600f)
        val wideOffCentre = gainAt(q = 0.5f, probe = 1_600f)
        assertTrue("narrow Q leaked $narrowOffCentre dB", narrowOffCentre < wideOffCentre)
    }

    @Test
    fun `left only parametric band leaves the right channel alone`() {
        val core = EqProcessorCore(sampleRate)
        core.setSettings(
            EqSettings(
                enabled = true,
                mode = EqMode.PARAMETRIC,
                parametricBands = listOf(
                    ParametricBand(freqHz = 1_000f, gainDb = 12f, channel = BandChannel.LEFT),
                ),
                autoPreamp = false,
                limiter = false,
            ),
        )
        val frames = 4_800
        val samples = FloatArray(frames * 2)
        for (frame in 0 until frames) {
            val value = 0.2f * sin(2.0 * PI * 1_000.0 * frame / sampleRate).toFloat()
            samples[frame * 2] = value
            samples[frame * 2 + 1] = value
        }
        core.process(samples, frames, 2)
        val leftPeak = (0 until frames).maxOf { abs(samples[it * 2]) }
        val rightPeak = (0 until frames).maxOf { abs(samples[it * 2 + 1]) }
        assertEquals(0.2f, rightPeak, 0.002f)
        assertTrue("left $leftPeak should be boosted above right $rightPeak", leftPeak > rightPeak * 2f)
    }

    @Test
    fun `preamp changes ramp instead of stepping`() {
        val ramp = measureRamp(sampleRate)
        assertTrue("max sample step was ${ramp.maxStep}", ramp.maxStep < 0.01f)
        assertEquals(0.5f * 0.2512f, ramp.finalValue, 0.002f)
    }

    @Test
    fun `disabling mid stream returns to bit exact dry`() {
        val core = EqProcessorCore(sampleRate)
        core.setSettings(EqSettings(enabled = true, graphicBandsDb = boostedGraphic(0, 9f)))
        val frames = 9_600
        val samples = FloatArray(frames * 2) { 0.25f }
        core.process(samples, 128, 2)
        core.setSettings(core.currentSettings().copy(enabled = false))
        val tail = FloatArray((frames - 128) * 2) { 0.25f }
        core.process(tail, frames - 128, 2)
        // After the 5 ms wet fade the output must be the untouched input again.
        val last = tail.takeLast(64)
        assertTrue(last.all { it == 0.25f })
    }

    @Test
    fun `switching mode mid stream stays finite and settles`() {
        val core = EqProcessorCore(sampleRate)
        core.setSettings(EqSettings(enabled = true, graphicBandsDb = boostedGraphic(5, 6f)))
        val first = FloatArray(512) { 0.1f }
        core.process(first, 256, 2)

        core.setSettings(
            core.currentSettings().copy(
                mode = EqMode.PARAMETRIC,
                parametricBands = listOf(
                    ParametricBand(freqHz = 500f, gainDb = -6f, type = FilterType.LOW_SHELF),
                ),
            ),
        )
        val second = FloatArray(9_600 * 2) { 0.1f }
        core.process(second, 9_600, 2)
        assertTrue(second.all { it.isFinite() && abs(it) <= 1.01f })
        assertTrue(
            "the parametric curve should have pulled the level down",
            second.last() < 0.1f - 0.01f,
        )
    }

    @Test
    fun `stereo width zero collapses to mono`() {
        val core = EqProcessorCore(sampleRate)
        core.setSettings(
            EqSettings(
                enabled = true,
                stereoWidth = 0f,
                autoPreamp = false,
                limiter = false,
            ),
        )
        val frames = sampleRate / 2
        val samples = FloatArray(frames * 2)
        for (frame in 0 until frames) {
            samples[frame * 2] = 0.6f
            samples[frame * 2 + 1] = 0.2f
        }
        core.process(samples, frames, 2)

        val last = (frames - 1) * 2
        assertEquals(0.4f, samples[last], 0.001f)
        assertEquals(0.4f, samples[last + 1], 0.001f)
    }

    @Test
    fun `hard panned balance silences the opposite channel`() {
        val core = EqProcessorCore(sampleRate)
        core.setSettings(
            EqSettings(
                enabled = true,
                balance = 1f,
                autoPreamp = false,
                limiter = false,
            ),
        )
        val frames = 4_800
        val samples = FloatArray(frames * 2) { 0.5f }
        core.process(samples, frames, 2)

        assertEquals(0f, samples[(frames - 1) * 2], 0.001f)
        assertEquals(0.5f, samples[(frames - 1) * 2 + 1], 0.001f)
    }

    @Test
    fun `tone shelves shape the ends of the spectrum`() {
        val core = EqProcessorCore(sampleRate)
        core.setSettings(
            EqSettings(
                enabled = true,
                bassDb = 6f,
                trebleDb = -6f,
                autoPreamp = false,
                limiter = false,
            ),
        )
        assertEquals(6.0, measuredGainDb(core, 60f), 1.5)
        assertTrue(measuredGainDb(core, 12_000f) < -2.0)
    }

    @Test
    fun `limiter keeps a hot signal inside full scale`() {
        val core = EqProcessorCore(sampleRate)
        core.setSettings(
            EqSettings(
                enabled = true,
                preampDb = 12f,
                autoPreamp = false,
                limiter = true,
            ),
        )
        val frames = 4_800
        val samples = FloatArray(frames * 2) { 2.5f }
        core.process(samples, frames, 2)
        for (value in samples) {
            assertTrue("sample $value exceeded full scale", abs(value) <= 1.001f)
        }
    }

    @Test
    fun `mono and other channel counts are passed through untouched`() {
        val core = EqProcessorCore(sampleRate)
        core.setSettings(EqSettings(enabled = true, graphicBandsDb = boostedGraphic(0, 9f)))
        val input = FloatArray(512) { 0.25f }
        val expected = input.copyOf()
        core.process(input, 512, 1)
        assertArrayEquals(expected, input, 0f)
    }

    private data class RampResult(val maxStep: Float, val finalValue: Float)

    private fun measureRamp(rate: Int): RampResult {
        val core = EqProcessorCore(rate)
        core.setSettings(
            EqSettings(enabled = true, preampDb = 0f, autoPreamp = false, limiter = false),
        )
        val frames = rate
        val samples = FloatArray(frames * 2) { 0.5f }
        core.process(samples, 128, 2)

        core.setSettings(core.currentSettings().copy(preampDb = -12f))

        var offset = 128
        var previous = samples[(offset - 1) * 2]
        var maxStep = 0f
        while (offset < frames) {
            val chunk = minOf(256, frames - offset)
            val slice = FloatArray(chunk * 2) { 0.5f }
            core.process(slice, chunk, 2)
            for (i in 0 until chunk) {
                maxStep = maxOf(maxStep, abs(slice[i * 2] - previous))
                previous = slice[i * 2]
            }
            offset += chunk
        }
        return RampResult(maxStep, previous)
    }

    private fun measuredGainDb(core: EqProcessorCore, probeHz: Float): Double {
        val amplitude = 0.2f
        val totalFrames = sampleRate
        val samples = FloatArray(totalFrames * 2)
        for (frame in 0 until totalFrames) {
            val value = amplitude * sin(2.0 * PI * probeHz * frame / sampleRate).toFloat()
            samples[frame * 2] = value
            samples[frame * 2 + 1] = value
        }
        core.process(samples, totalFrames, 2)

        // Skip the 20 ms gain ramp, then measure the steady-state peak.
        val from = sampleRate / 2
        var peak = 0f
        for (frame in from until totalFrames) {
            peak = maxOf(peak, abs(samples[frame * 2]))
        }
        return 20.0 * log10((peak / amplitude).toDouble())
    }

    private fun boostedGraphic(index: Int, gainDb: Float): List<Float> {
        val bands = MutableList(EqSettings.GRAPHIC_BAND_COUNT) { 0f }
        bands[index] = gainDb
        return bands
    }

    private fun randomStereo(size: Int): FloatArray {
        var seed = 0x12345678
        return FloatArray(size) {
            // Deterministic xorshift noise keeps the test reproducible.
            seed = seed xor (seed shl 13)
            seed = seed xor (seed ushr 17)
            seed = seed xor (seed shl 5)
            ((seed % 2000) - 1000) / 1000f * 0.5f
        }
    }
}
