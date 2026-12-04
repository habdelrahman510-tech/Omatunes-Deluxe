package io.github.habdelrahman510.omatunes.audio

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class EqSettingsTest {

    @Test
    fun `graphic bands are normalised to sixteen entries`() {
        val settings = EqSettings(graphicBandsDb = listOf(1f, 2f)).normalized()
        assertEquals(EqSettings.GRAPHIC_BAND_COUNT, settings.graphicBandsDb.size)
        assertEquals(1f, settings.graphicBandsDb[0], 0f)
        assertEquals(0f, settings.graphicBandsDb[5], 0f)
    }

    @Test
    fun `values are clamped into their legal ranges`() {
        val settings = EqSettings(
            preampDb = 99f,
            graphicBandsDb = List(EqSettings.GRAPHIC_BAND_COUNT) { 99f },
            bassDb = -99f,
            trebleDb = 99f,
            balance = 5f,
            stereoWidth = 9f,
            parametricBands = listOf(
                ParametricBand(freqHz = 1f, gainDb = 99f, q = 99f),
            ),
        ).normalized()

        assertEquals(EqSettings.MAX_PREAMP_DB, settings.preampDb, 0f)
        assertTrue(settings.graphicBandsDb.all { it == EqSettings.MAX_BAND_DB })
        assertEquals(EqSettings.MIN_BAND_DB, settings.bassDb, 0f)
        assertEquals(EqSettings.MAX_BAND_DB, settings.trebleDb, 0f)
        assertEquals(1f, settings.balance, 0f)
        assertEquals(2f, settings.stereoWidth, 0f)
        assertEquals(EqSettings.MIN_FREQ_HZ, settings.parametricBands.single().freqHz, 0f)
        assertEquals(EqSettings.MAX_Q, settings.parametricBands.single().q, 0f)
    }

    @Test
    fun `parametric bands are capped`() {
        val many = List(20) { ParametricBand(freqHz = 1_000f) }
        val settings = EqSettings(parametricBands = many).normalized()
        assertEquals(EqSettings.MAX_PARAMETRIC, settings.parametricBands.size)
    }

    @Test
    fun `auto preamp pulls the graphic curve down by its peak`() {
        val bands = List(EqSettings.GRAPHIC_BAND_COUNT) { 0f }.toMutableList()
        bands[1] = 9f
        val settings = EqSettings(preampDb = 0f, graphicBandsDb = bands, autoPreamp = true)
        assertEquals(-9f, settings.effectivePreampDb, 0.001f)

        val manual = settings.copy(autoPreamp = false)
        assertEquals(0f, manual.effectivePreampDb, 0.001f)
    }

    @Test
    fun `auto preamp uses the parametric peak when that mode is live`() {
        val settings = EqSettings(
            mode = EqMode.PARAMETRIC,
            parametricBands = listOf(
                ParametricBand(freqHz = 100f, gainDb = 6f),
                ParametricBand(freqHz = 2_000f, gainDb = 3f),
            ),
            autoPreamp = true,
        )
        assertEquals(-6f, settings.effectivePreampDb, 0.001f)
    }

    @Test
    fun `auto preamp never boosts`() {
        val bands = List(EqSettings.GRAPHIC_BAND_COUNT) { -3f }
        val settings = EqSettings(preampDb = 0f, graphicBandsDb = bands, autoPreamp = true)
        assertEquals(0f, settings.effectivePreampDb, 0.001f)
    }

    @Test
    fun `disabled or flat settings are a bypass`() {
        assertTrue(EqSettings(enabled = false).isBypass)
        assertTrue(EqSettings(enabled = true).isBypass)
        assertFalse(EqSettings(enabled = true, bassDb = 3f).isBypass)
        assertFalse(EqSettings(enabled = true, balance = -0.2f).isBypass)
        assertFalse(EqSettings(enabled = true, stereoWidth = 1.5f).isBypass)
    }

    @Test
    fun `bypass is mode aware`() {
        val settings = EqSettings(
            enabled = true,
            mode = EqMode.PARAMETRIC,
            graphicBandsDb = List(EqSettings.GRAPHIC_BAND_COUNT) { 6f },
            parametricBands = listOf(ParametricBand(gainDb = 0f)),
        )
        assertTrue("a graphic curve that is not live must not keep parametric audible", settings.isBypass)
    }

    @Test
    fun `band labels match the reference style`() {
        assertEquals("25", EqSettings.bandLabel(25f))
        assertEquals("780", EqSettings.bandLabel(780f))
        assertEquals("1.2K", EqSettings.bandLabel(1_200f))
        assertEquals("10.5K", EqSettings.bandLabel(10_500f))
        assertEquals("16K", EqSettings.bandLabel(16_000f))
    }

    @Test
    fun `frequency labels keep units for settings rows`() {
        assertEquals("31.5 Hz", EqSettings.frequencyLabel(31.5f))
        assertEquals("1 kHz", EqSettings.frequencyLabel(1_000f))
        assertEquals("7.92 kHz", EqSettings.frequencyLabel(7_920f))
    }

    @Test
    fun `legacy curves interpolate onto the sixteen bands`() {
        val ten = List(10) { 0f }.toMutableList()
        ten[5] = 6f
        val graphic = EqSettings.graphicFromLegacy(ten)
        assertEquals(16, graphic.size)
        // The 1.2 kHz graphic band sits between the legacy 1 kHz and 2 kHz points,
        // so it keeps most — but not all — of the +6 dB.
        assertEquals(4.4f, graphic[9], 0.4f)
        // Extremes follow the legacy ends.
        assertEquals(0f, graphic[0], 0.001f)
        assertEquals(0f, graphic[15], 0.001f)
    }

    @Test
    fun `parametric projection produces ten values`() {
        val settings = EqSettings(
            mode = EqMode.PARAMETRIC,
            parametricBands = listOf(ParametricBand(freqHz = 1_000f, gainDb = 6f, q = 1f)),
        )
        assertEquals(10, settings.bandsDb.size)
        assertTrue(settings.bandsDb.any { it > 1f })
    }
}
