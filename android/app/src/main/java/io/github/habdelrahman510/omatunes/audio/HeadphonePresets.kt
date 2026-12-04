package io.github.habdelrahman510.omatunes.audio

/**
 * Headphone and earbud presets.
 *
 * These are **our own approximate correction curves**, written by ear and by published
 * tonal descriptions — not measurements, not copied from any other player, and not an
 * endorsement by the manufacturers named. They exist because the phone is usually
 * listening through one of these, and a curve that suits the device is a better starting
 * point than a genre preset.
 *
 * Named devices are trademarks of their owners. If you want a measured correction, import
 * your own curve — the preset format is shared with the desktop build.
 */
data class HeadphonePreset(
    val name: String,
    val family: String,
    val bandsDb: List<Float>,
    val bassDb: Float = 0f,
    val trebleDb: Float = 0f,
) {
    /** Presets are curves to be heard: applying one enables the equalizer. */
    fun toEqPreset(): EqPreset = EqPreset(
        name = name,
        settings = EqSettings(
            enabled = true,
            mode = EqMode.GRAPHIC,
            graphicBandsDb = EqSettings.graphicFromLegacy(bandsDb),
            bassDb = bassDb,
            trebleDb = trebleDb,
        ).normalized(),
    )
}

object HeadphonePresets {

    private fun curve(vararg gains: Float): List<Float> = gains.toList()

    /**
     * Curves follow the ten shared bands:
     * 31.5, 63, 125, 250, 500, 1k, 2k, 4k, 8k, 16k Hz.
     */
    val all: List<HeadphonePreset> = listOf(
        // Apple — consumer tuning with a little upper-bass warmth and a soft top.
        HeadphonePreset("AirPods Pro (1st gen)", "Apple", curve(-2f, -1f, 0.5f, 1.5f, 1f, -0.5f, 1f, 0.5f, -1f, -2f)),
        HeadphonePreset("AirPods Pro (2nd gen)", "Apple", curve(-1.5f, -0.5f, 0f, 0.5f, 0.5f, -0.5f, 0.5f, 0.5f, 0f, -1f)),
        HeadphonePreset("AirPods (3rd gen)", "Apple", curve(-3f, -1.5f, 0f, 1f, 1.5f, 0.5f, 1f, 1f, 0f, -1.5f)),
        HeadphonePreset("AirPods Max", "Apple", curve(-1f, 0f, 0f, 0.5f, 0f, -0.5f, 0f, 0.5f, 0.5f, 0f)),

        // Sony — the noise-cancelling house sound is bass-led; these pull it back.
        HeadphonePreset("Sony WH-1000XM4", "Sony", curve(-4f, -3f, -1f, 0f, 0.5f, 1f, 1.5f, 1f, 0f, 0.5f)),
        HeadphonePreset("Sony WH-1000XM5", "Sony", curve(-2.5f, -2f, -0.5f, 0f, 0.5f, 0.5f, 1f, 1f, 0.5f, 0f)),
        HeadphonePreset("Sony WF-1000XM5", "Sony", curve(-3f, -2f, 0f, 0.5f, 0f, 0f, 1f, 1.5f, 0.5f, -0.5f)),
        HeadphonePreset("Sony WH-CH720N", "Sony", curve(-3f, -2.5f, -1f, 0f, 0f, 0f, 1f, 1.5f, 1f, 0.5f)),

        // Bose — smooth, bass-forward, gentle treble.
        HeadphonePreset("Bose QC45", "Bose", curve(-4f, -3f, -1f, 0f, 0.5f, 1f, 0.5f, -0.5f, -1f, -1f)),
        HeadphonePreset("Bose QC Ultra", "Bose", curve(-3f, -2f, -0.5f, 0f, 0.5f, 1f, 0.5f, -0.5f, -1.5f, -1.5f)),
        HeadphonePreset("Bose QuietComfort Earbuds II", "Bose", curve(-3.5f, -2.5f, -0.5f, 0.5f, 1f, 0.5f, 0.5f, 0f, -1f, -1.5f)),

        // Sennheiser — closer to neutral; small presence lift.
        HeadphonePreset("Sennheiser Momentum 4", "Sennheiser", curve(-2f, -1f, 0f, 0f, 0.5f, 1f, 1f, 0.5f, 0f, -0.5f)),
        HeadphonePreset("Sennheiser HD 600", "Sennheiser", curve(-1f, 0f, 0f, 0f, 0f, 0.5f, 1f, 0.5f, -0.5f, -1f)),

        // Samsung — mild upper-mid push, soft treble.
        HeadphonePreset("Galaxy Buds2 Pro", "Samsung", curve(-2f, -1f, 0.5f, 1.5f, 1f, 0f, 0.5f, 0.5f, -0.5f, -1.5f)),
        HeadphonePreset("Galaxy Buds3 Pro", "Samsung", curve(-2f, -1f, 0f, 1f, 1f, 0.5f, 1f, 0.5f, -0.5f, -1f)),

        // Google — clean mids, a touch of bass.
        HeadphonePreset("Pixel Buds Pro", "Google", curve(-2.5f, -1.5f, 0f, 1f, 1f, 0f, 1f, 1f, -0.5f, -1f)),
        HeadphonePreset("Pixel Buds Pro 2", "Google", curve(-2f, -1f, 0f, 0.5f, 0.5f, 0f, 1f, 1f, -0.5f, -1f)),

        // Others worth having on the list.
        HeadphonePreset("Nothing Ear (2)", "Nothing", curve(-2f, -1f, 0f, 0.5f, 0.5f, 0f, 1f, 1.5f, 0f, -1f)),
        HeadphonePreset("Nothing Ear (a)", "Nothing", curve(-2.5f, -1.5f, 0f, 1f, 0.5f, 0f, 1f, 1f, 0f, -1f)),
        HeadphonePreset("Beats Studio Pro", "Beats", curve(-5f, -4f, -2f, 0f, 0f, 0.5f, 1f, 1f, 0.5f, 0f)),
        HeadphonePreset("Beats Fit Pro", "Beats", curve(-4f, -3f, -1f, 0.5f, 1f, 0.5f, 1f, 1f, 0f, -1f)),
    )

    val families: List<String> = all.map { it.family }.distinct()

    fun inFamily(family: String?): List<HeadphonePreset> =
        if (family == null) all else all.filter { it.family == family }
}
