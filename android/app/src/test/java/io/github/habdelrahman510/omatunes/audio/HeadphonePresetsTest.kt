package io.github.habdelrahman510.omatunes.audio

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class HeadphonePresetsTest {

    @Test
    fun `every headphone preset is a legal ten band curve`() {
        for (preset in HeadphonePresets.all) {
            assertEquals(
                "${preset.name} has the wrong band count",
                EqSettings.LEGACY_FREQS.size,
                preset.bandsDb.size,
            )
            assertTrue(
                "${preset.name} leaves the legal range",
                preset.bandsDb.all { it in EqSettings.MIN_BAND_DB..EqSettings.MAX_BAND_DB },
            )
        }
    }

    @Test
    fun `preset names are unique`() {
        val names = HeadphonePresets.all.map { it.name }
        assertEquals(names.size, names.distinct().size)
    }

    @Test
    fun `applying one produces an enabled preset that survives serialisation`() {
        val curve = HeadphonePresets.all.first()
        val preset = curve.toEqPreset()
        assertTrue(preset.settings.enabled)

        val text = EqPresetFormat.serialize(listOf(preset))
        val parsed = EqPresetFormat.parse(text)!!.single()
        assertEquals(preset.name, parsed.name)
        assertEquals(preset.settings.graphicBandsDb, parsed.settings.graphicBandsDb)
        assertEquals(preset.settings.bassDb, parsed.settings.bassDb, 0f)
        assertEquals(preset.settings.trebleDb, parsed.settings.trebleDb, 0f)
    }

    @Test
    fun `family filtering returns only that family`() {
        val sony = HeadphonePresets.inFamily("Sony")
        assertTrue(sony.isNotEmpty())
        assertTrue(sony.all { it.family == "Sony" })
        assertEquals(HeadphonePresets.all.size, HeadphonePresets.inFamily(null).size)
    }
}
