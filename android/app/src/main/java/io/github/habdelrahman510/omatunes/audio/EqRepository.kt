package io.github.habdelrahman510.omatunes.audio

import android.content.SharedPreferences
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * Owns the equaliser settings and named presets.
 *
 * All writes are synchronous and small; playlists and statistics use their own repository.
 * A future per-output profile feature layers a key on top of the storage keys without
 * changing this API.
 */
class EqRepository(private val prefs: SharedPreferences) {

    private val _settings = MutableStateFlow(loadSettings())
    val settings: StateFlow<EqSettings> = _settings.asStateFlow()

    private val _presets = MutableStateFlow(loadPresets())
    val presets: StateFlow<List<EqPreset>> = _presets.asStateFlow()

    val builtInPresets: List<EqPreset> = EqSettings.builtInPresets.map { (name, bands) ->
        EqPreset(name, EqSettings(enabled = true, graphicBandsDb = bands).normalized())
    }

    fun update(transform: (EqSettings) -> EqSettings) {
        val next = transform(_settings.value).normalized()
        if (next == _settings.value) return
        _settings.value = next
        prefs.edit().putString(KEY_SETTINGS, EqPresetFormat.settingsToJson(next)).apply()
    }

    fun setEnabled(enabled: Boolean) = update { it.copy(enabled = enabled) }

    fun setMode(mode: EqMode) = update { it.copy(mode = mode) }

    fun setGraphicBand(index: Int, gainDb: Float) {
        if (index !in 0 until EqSettings.GRAPHIC_BAND_COUNT) return
        update { current ->
            val bands = current.graphicBandsDb.toMutableList()
            bands[index] = gainDb
            current.copy(graphicBandsDb = bands)
        }
    }

    fun setParametricBand(index: Int, transform: (ParametricBand) -> ParametricBand) {
        update { current ->
            val bands = current.parametricBands.toMutableList()
            if (index !in bands.indices) return@update current
            bands[index] = transform(bands[index]).normalized()
            current.copy(parametricBands = bands)
        }
    }

    /** Appends a neutral band. Returns false when the maximum is already reached. */
    fun addParametricBand(): Boolean {
        if (_settings.value.parametricBands.size >= EqSettings.MAX_PARAMETRIC) return false
        update { current ->
            current.copy(
                parametricBands = current.parametricBands +
                    ParametricBand(freqHz = 1_000f, gainDb = 0f, q = 1f, type = FilterType.PEAK),
            )
        }
        return true
    }

    fun removeParametricBand(index: Int) {
        update { current ->
            if (index !in current.parametricBands.indices) return@update current
            current.copy(parametricBands = current.parametricBands.filterIndexed { i, _ -> i != index })
        }
    }

    fun setParametricEnabled(index: Int, enabled: Boolean) =
        setParametricBand(index) { it.copy(enabled = enabled) }

    fun setPreamp(db: Float) = update { it.copy(preampDb = db) }

    fun setBass(db: Float) = update { it.copy(bassDb = db) }

    fun setTreble(db: Float) = update { it.copy(trebleDb = db) }

    fun setBalance(value: Float) = update { it.copy(balance = value) }

    fun setStereoWidth(value: Float) = update { it.copy(stereoWidth = value) }

    fun setAutoPreamp(enabled: Boolean) = update { it.copy(autoPreamp = enabled) }

    fun setLimiter(enabled: Boolean) = update { it.copy(limiter = enabled) }

    /** Flatten the live curve without touching the engine-level switches. */
    fun resetFlat() = update { current ->
        current.copy(
            preampDb = 0f,
            graphicBandsDb = List(EqSettings.GRAPHIC_BAND_COUNT) { 0f },
            parametricBands = current.parametricBands.map { it.copy(gainDb = 0f) },
            bassDb = 0f,
            trebleDb = 0f,
            balance = 0f,
            stereoWidth = 1f,
        )
    }

    /**
     * Applies a preset to the live curve.
     *
     * Presets are mode-scoped: a graphic preset carries the sixteen-band curve, a parametric
     * preset carries its bands, and neither clobbers the other mode's work. Tone controls and
     * the user's engine-level switches always survive.
     */
    fun applyPreset(preset: EqPreset) = update { current ->
        val incoming = preset.settings
        current.copy(
            enabled = true,
            mode = incoming.mode,
            preampDb = incoming.preampDb,
            bassDb = incoming.bassDb,
            trebleDb = incoming.trebleDb,
            balance = incoming.balance,
            stereoWidth = incoming.stereoWidth,
            graphicBandsDb = if (incoming.mode == EqMode.GRAPHIC) {
                incoming.graphicBandsDb
            } else {
                current.graphicBandsDb
            },
            parametricBands = if (incoming.mode == EqMode.PARAMETRIC) {
                incoming.parametricBands
            } else {
                current.parametricBands
            },
            // Keep the user's engine-level switches; only the curve comes from the preset.
            autoPreamp = current.autoPreamp,
            limiter = current.limiter,
        )
    }

    fun savePreset(name: String): Boolean {
        val clean = name.trim()
        if (clean.isEmpty()) return false
        val settings = _settings.value.copy(enabled = true)
        val next = _presets.value.filterNot { it.name.equals(clean, ignoreCase = true) } +
            EqPreset(clean, settings)
        _presets.value = next
        prefs.edit().putString(KEY_PRESETS, EqPresetFormat.serialize(next)).apply()
        return true
    }

    fun deletePreset(name: String) {
        val next = _presets.value.filterNot { it.name == name }
        if (next.size == _presets.value.size) return
        _presets.value = next
        prefs.edit().putString(KEY_PRESETS, EqPresetFormat.serialize(next)).apply()
    }

    /** Merge-imports presets from a shared preset document. Returns the number added. */
    fun importPresets(text: String): Int {
        val incoming = EqPresetFormat.parse(text) ?: return 0
        if (incoming.isEmpty()) return 0
        val merged = _presets.value.toMutableList()
        var added = 0
        for (preset in incoming) {
            val existing = merged.indexOfFirst { it.name.equals(preset.name, ignoreCase = true) }
            if (existing >= 0) {
                merged[existing] = preset
            } else {
                merged.add(preset)
                added++
            }
        }
        _presets.value = merged
        prefs.edit().putString(KEY_PRESETS, EqPresetFormat.serialize(merged)).apply()
        return added
    }

    fun exportPresets(): String = EqPresetFormat.serialize(_presets.value)

    private fun loadSettings(): EqSettings {
        val raw = prefs.getString(KEY_SETTINGS, null) ?: return EqSettings()
        return EqPresetFormat.settingsFromJson(raw) ?: EqSettings()
    }

    private fun loadPresets(): List<EqPreset> {
        val raw = prefs.getString(KEY_PRESETS, null) ?: return emptyList()
        return EqPresetFormat.parse(raw) ?: emptyList()
    }

    private companion object {
        const val KEY_SETTINGS = "eq_settings_json"
        const val KEY_PRESETS = "eq_presets_json"
    }
}
