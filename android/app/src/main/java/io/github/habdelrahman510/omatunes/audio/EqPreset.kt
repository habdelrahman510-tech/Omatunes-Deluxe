package io.github.habdelrahman510.omatunes.audio

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.floatOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

/**
 * A named equaliser preset. The on-disk shape is the shared desktop format from
 * `docs/equalizer-spec.md` §8.1, extended without breaking it:
 *
 * ```json
 * { "version": 1,
 *   "presets": [ { "name": "Bass boost", "preamp_db": -6.0,
 *                  "bands_db": [6,5,4,2,0,0,0,0,0,0],
 *                  "graphic_bands": [ ... 16 floats ... ],
 *                  "mode": "GRAPHIC",
 *                  "parametric": [ { "freq_hz": 120, "gain_db": 2, "q": 1.25,
 *                                    "type": "LOW_SHELF", "channel": "STEREO" } ] } ] }
 * ```
 *
 * `bands_db` is always the ten-band projection the desktop build reads. `graphic_bands`
 * carries all sixteen, and `parametric` is written only when it differs from the default
 * three bands. Unknown keys are ignored in both directions.
 */
data class EqPreset(
    val name: String,
    val settings: EqSettings,
) {
    /** The ten-band desktop projection. */
    val bandsDb: List<Float> get() = settings.bandsDb
    val preampDb: Float get() = settings.preampDb
}

object EqPresetFormat {

    private const val VERSION = 1

    private val json = Json {
        ignoreUnknownKeys = true
        isLenient = true
        prettyPrint = true
    }

    /** Parses a preset file, returning null when it is not a valid preset document. */
    fun parse(text: String): List<EqPreset>? {
        val root = runCatching { json.parseToJsonElement(text).jsonObject }.getOrNull() ?: return null
        val array = root["presets"] as? JsonArray ?: return null
        return array.mapNotNull { element ->
            val obj = element as? JsonObject ?: return@mapNotNull null
            val name = obj.stringField("name")?.takeIf { it.isNotBlank() } ?: return@mapNotNull null
            val settings = obj.toSettings() ?: return@mapNotNull null
            EqPreset(name, settings)
        }
    }

    fun serialize(presets: List<EqPreset>): String = buildJsonObject {
        put("version", VERSION)
        putJsonArray("presets") {
            presets.forEach { preset ->
                addJsonObject {
                    put("name", preset.name)
                    putSettings(preset.settings)
                }
            }
        }
    }.toString()

    /** The settings blob stored in app preferences. Field names mirror the desktop db.json. */
    fun settingsToJson(settings: EqSettings): String = buildJsonObject {
        put("enabled", settings.enabled)
        putSettings(settings)
    }.toString()

    fun settingsFromJson(text: String): EqSettings? {
        val obj = runCatching { json.parseToJsonElement(text).jsonObject }.getOrNull() ?: return null
        val settings = obj.toSettings() ?: return null
        return settings.copy(enabled = obj.boolField("enabled") ?: false)
    }

    private fun kotlinx.serialization.json.JsonObjectBuilder.putSettings(settings: EqSettings) {
        put("preamp_db", settings.preampDb)
        put("auto_preamp", settings.autoPreamp)
        put("mode", settings.mode.name)
        // The desktop contract's ten bands.
        putJsonArray("bands_db") { settings.bandsDb.forEach { add(JsonPrimitive(it)) } }
        // The richer phone-side model.
        putJsonArray("graphic_bands") { settings.graphicBandsDb.forEach { add(JsonPrimitive(it)) } }
        if (settings.parametricBands != EqSettings.DEFAULT_PARAMETRIC) {
            putJsonArray("parametric") {
                settings.parametricBands.forEach { band ->
                    addJsonObject {
                        put("freq_hz", band.freqHz)
                        put("gain_db", band.gainDb)
                        put("q", band.q)
                        put("type", band.type.name)
                        put("channel", band.channel.name)
                        put("enabled", band.enabled)
                    }
                }
            }
        }
        if (settings.bassDb != 0f) put("bass_db", settings.bassDb)
        if (settings.trebleDb != 0f) put("treble_db", settings.trebleDb)
        if (settings.balance != 0f) put("balance", settings.balance)
        if (settings.stereoWidth != 1f) put("stereo_width", settings.stereoWidth)
        if (!settings.limiter) put("limiter", false)
        if (!settings.autoPreamp) put("auto_preamp", false)
        if (!settings.enabled) put("enabled", false)
    }

    private fun JsonObject.toSettings(): EqSettings? {
        val graphic = (this["graphic_bands"] as? JsonArray)?.floatList()
        val legacy = (this["bands_db"] as? JsonArray)?.floatList()

        val bands: List<Float> = when {
            graphic != null && graphic.size == EqSettings.GRAPHIC_BAND_COUNT -> graphic
            legacy != null && legacy.size == EqSettings.GRAPHIC_BAND_COUNT -> legacy
            legacy != null && legacy.size == 10 -> EqSettings.graphicFromLegacy(legacy)
            legacy != null && legacy.isNotEmpty() -> EqSettings.graphicFromLegacy(padToTen(legacy))
            else -> return null
        }

        val parametric = (this["parametric"] as? JsonArray)
            ?.mapNotNull { (it as? JsonObject)?.toBand() }
            ?.takeIf { it.isNotEmpty() }
            ?: EqSettings.DEFAULT_PARAMETRIC

        val mode = runCatching { EqMode.valueOf(stringField("mode") ?: "GRAPHIC") }
            .getOrDefault(EqMode.GRAPHIC)

        return EqSettings(
            enabled = boolField("enabled") ?: true,
            mode = mode,
            preampDb = floatField("preamp_db") ?: 0f,
            autoPreamp = boolField("auto_preamp") ?: true,
            graphicBandsDb = bands,
            parametricBands = parametric,
            bassDb = floatField("bass_db") ?: 0f,
            trebleDb = floatField("treble_db") ?: 0f,
            balance = floatField("balance") ?: 0f,
            stereoWidth = floatField("stereo_width") ?: 1f,
            limiter = boolField("limiter") ?: true,
        ).normalized()
    }

    private fun JsonObject.toBand(): ParametricBand? {
        val freq = floatField("freq_hz") ?: return null
        return ParametricBand(
            freqHz = freq,
            gainDb = floatField("gain_db") ?: 0f,
            q = floatField("q") ?: 1f,
            type = runCatching { FilterType.valueOf(stringField("type") ?: "PEAK") }
                .getOrDefault(FilterType.PEAK),
            channel = runCatching { BandChannel.valueOf(stringField("channel") ?: "STEREO") }
                .getOrDefault(BandChannel.STEREO),
            enabled = boolField("enabled") ?: true,
        ).normalized()
    }

    private fun JsonArray.floatList(): List<Float> =
        mapNotNull { (it as? JsonPrimitive)?.floatOrNull }

    private fun padToTen(values: List<Float>): List<Float> =
        List(10) { index -> values.getOrElse(index) { 0f } }

    private fun JsonObject.stringField(key: String): String? =
        (this[key] as? JsonPrimitive)?.takeIf { it.isString }?.content

    private fun JsonObject.floatField(key: String): Float? =
        (this[key] as? JsonPrimitive)?.floatOrNull

    private fun JsonObject.boolField(key: String): Boolean? =
        (this[key] as? JsonPrimitive)?.booleanOrNull
}
