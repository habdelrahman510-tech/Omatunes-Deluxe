package io.github.habdelrahman510.omatunes.audio

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class EqPresetFormatTest {

    private val desktopDocument = """
        {
          "version": 1,
          "presets": [
            { "name": "Bass boost", "preamp_db": -6.0,
              "bands_db": [6, 5, 4, 2, 0, 0, 0, 0, 0, 0],
              "some_future_key": true }
          ]
        }
    """.trimIndent()

    @Test
    fun `reads the shared desktop preset format`() {
        val presets = EqPresetFormat.parse(desktopDocument)
        assertNotNull(presets)
        assertEquals(1, presets!!.size)
        val preset = presets.single()
        assertEquals("Bass boost", preset.name)
        assertEquals(-6f, preset.preampDb, 0f)
        assertEquals(6f, preset.settings.graphicBandsDb.first(), 0.6f)
        assertEquals(EqSettings.GRAPHIC_BAND_COUNT, preset.settings.graphicBandsDb.size)
        assertEquals(10, preset.bandsDb.size)
        // Unknown keys are ignored, not rejected.
        assertTrue(preset.settings.enabled)
    }

    @Test
    fun `serialised graphic presets re-read identically`() {
        val original = EqPreset(
            name = "Phone curve",
            settings = EqSettings(
                enabled = true,
                mode = EqMode.GRAPHIC,
                preampDb = -3f,
                graphicBandsDb = List(EqSettings.GRAPHIC_BAND_COUNT) { index -> index - 7f },
                bassDb = 2.5f,
                stereoWidth = 1.4f,
            ),
        )

        val text = EqPresetFormat.serialize(listOf(original))
        val parsed = EqPresetFormat.parse(text)!!.single()

        assertEquals(original.name, parsed.name)
        assertEquals(original.settings.graphicBandsDb, parsed.settings.graphicBandsDb)
        assertEquals(original.settings.preampDb, parsed.settings.preampDb, 0f)
        assertEquals(original.settings.bassDb, parsed.settings.bassDb, 0f)
        assertEquals(original.settings.stereoWidth, parsed.settings.stereoWidth, 0f)
        assertEquals(EqMode.GRAPHIC, parsed.settings.mode)
    }

    @Test
    fun `parametric presets survive a round trip`() {
        val original = EqPreset(
            name = "Surgical",
            settings = EqSettings(
                enabled = true,
                mode = EqMode.PARAMETRIC,
                parametricBands = listOf(
                    ParametricBand(60f, -4f, 0.7f, FilterType.LOW_SHELF, BandChannel.STEREO),
                    ParametricBand(2_500f, 3.5f, 2.5f, FilterType.PEAK, BandChannel.LEFT),
                    ParametricBand(9_000f, 1.5f, 1.1f, FilterType.HIGH_SHELF, BandChannel.RIGHT, enabled = true),
                ),
            ),
        )

        val text = EqPresetFormat.serialize(listOf(original))
        val parsed = EqPresetFormat.parse(text)!!.single()

        assertEquals(EqMode.PARAMETRIC, parsed.settings.mode)
        assertEquals(original.settings.parametricBands, parsed.settings.parametricBands)
    }

    @Test
    fun `settings survive a persistence round trip`() {
        val settings = EqSettings(
            enabled = true,
            mode = EqMode.PARAMETRIC,
            preampDb = -4.5f,
            autoPreamp = false,
            graphicBandsDb = List(EqSettings.GRAPHIC_BAND_COUNT) { -3f + it },
            parametricBands = listOf(
                ParametricBand(120f, 2f, 1.25f, FilterType.LOW_SHELF),
                ParametricBand(4_000f, -2f, 3f, FilterType.PEAK, BandChannel.LEFT),
            ),
            bassDb = 1.5f,
            trebleDb = -1.5f,
            balance = -0.25f,
            stereoWidth = 0.8f,
            limiter = false,
        ).normalized()

        val restored = EqPresetFormat.settingsFromJson(EqPresetFormat.settingsToJson(settings))
        assertEquals(settings, restored)
    }

    @Test
    fun `malformed documents are rejected without throwing`() {
        assertNull(EqPresetFormat.parse("not json"))
        assertNull(EqPresetFormat.parse("""{"version":1}"""))
        // A well-formed document whose only preset is invalid yields an empty list, not a crash.
        assertTrue(
            EqPresetFormat.parse("""{"presets":[{"name":"","bands_db":[0,0,0,0,0,0,0,0,0,0]}]}""").isNullOrEmpty(),
        )
        assertNull(EqPresetFormat.settingsFromJson("[]"))
        assertNull(EqPresetFormat.settingsFromJson("""{"preamp_db":1}"""))
    }

    @Test
    fun `built-in presets all have sixteen bands`() {
        for ((name, bands) in EqSettings.builtInPresets) {
            assertEquals("$name has the wrong band count", EqSettings.GRAPHIC_BAND_COUNT, bands.size)
            assertTrue(
                "$name gain out of range",
                bands.all { it in EqSettings.MIN_BAND_DB..EqSettings.MAX_BAND_DB },
            )
        }
    }
}
