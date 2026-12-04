package io.github.habdelrahman510.omatunes.audio

import kotlin.math.abs
import kotlin.math.exp
import kotlin.math.sign
import kotlin.math.tanh

/**
 * The platform-independent equaliser.
 *
 * Deliberately free of Android types so it can be tested on the JVM and compared against
 * `docs/equalizer-spec.md` §8.2.
 *
 * The engine runs an arbitrary list of biquad slots: sixteen peaking filters in Graphic
 * mode, or up to [EqSettings.MAX_PARAMETRIC] fully parametric bands — each with its own
 * frequency, gain, Q, shape and channel. A shared low/high shelf pair, balance, stereo
 * width, preamp and limiter sit around them, exactly as the desktop build does.
 *
 * Guarantees:
 *  - bypass (disabled or flat) leaves the buffer completely untouched — bit-exact;
 *  - parameter changes follow the spec's per-sample exponential ramp
 *    (`current += (target - current) / (0.020 * fs)`), so no zipper noise;
 *  - a filter's coefficients are only recomputed when its gain moved by more than
 *    0.01 dB, so a ramp does not turn into a coefficient storm;
 *  - leaving or entering bypass crossfades dry/wet over 5 ms, so toggling never clicks;
 *  - changing filter topology (Graphic ↔ Parametric, Add Band) also fades to dry first
 *    and swaps at zero, so a mode change is silent as well;
 *  - everything is allocation-free while processing.
 */
class EqProcessorCore(private var sampleRate: Int = 48_000) {

    private val slots = Array(EqSettings.MAX_FILTERS) { BiquadSection() }
    private val slotSpecs = arrayOfNulls<FilterSpec>(EqSettings.MAX_FILTERS)
    private val slotChannel = IntArray(EqSettings.MAX_FILTERS)
    private var slotCount = 0

    private val currentGain = FloatArray(EqSettings.MAX_FILTERS)
    private val targetGain = FloatArray(EqSettings.MAX_FILTERS)
    private val builtGain = FloatArray(EqSettings.MAX_FILTERS) { Float.NaN }
    private val dirty = BooleanArray(EqSettings.MAX_FILTERS) { true }

    private val bassShelf = BiquadSection()
    private val trebleShelf = BiquadSection()

    private var currentBass = 0f
    private var currentTreble = 0f
    private var currentPreampDb = 0f
    private var currentBalance = 0f
    private var currentWidth = 1f

    private var targetBass = 0f
    private var targetTreble = 0f
    private var targetPreampDb = 0f
    private var targetBalance = 0f
    private var targetWidth = 1f

    private var builtBass = Float.NaN
    private var builtTreble = Float.NaN
    private var bassDirty = true
    private var trebleDirty = true

    /** 0 = pure dry (bypassed), 1 = pure wet (equalised). */
    private var currentWet = 0f
    private var targetWet = 0f

    /** A filter list waiting for the wet signal to reach dry so it can be installed. */
    private var pendingSpecs: List<FilterSpec>? = null

    /** Filters already parked in the dry state; avoids re-settling every sample. */
    private var parked = true

    /** True once a configuration has been applied, so starting playback does not fade in. */
    private var primed = false

    @Volatile
    private var settings: EqSettings = EqSettings()

    fun currentSettings(): EqSettings = settings

    /** Clears filter history without changing the curve — used on flush and seek. */
    fun reset() {
        resetFilters()
        markAllDirty()
    }

    /** The audio output can change sample rate between tracks; re-tune when it does. */
    fun setSampleRate(rate: Int) {
        if (rate == sampleRate || rate <= 0) return
        sampleRate = rate
        resetFilters()
        markAllDirty()
    }

    fun setSettings(newSettings: EqSettings) {
        val next = newSettings.normalized()
        settings = next
        val filters = next.activeFilters()

        targetPreampDb = next.effectivePreampDb
        targetBass = next.bassDb
        targetTreble = next.trebleDb
        targetBalance = next.balance
        targetWidth = next.stereoWidth

        val sameTopology = slotCount == filters.size && filters.indices.all { i ->
            val spec = slotSpecs[i]
            spec != null &&
                spec.freqHz == filters[i].freqHz &&
                spec.q == filters[i].q &&
                spec.type == filters[i].type &&
                spec.channel == filters[i].channel
        }

        if (!primed) {
            // The first configuration is applied outright: starting a track must not
            // fade the equaliser in. Mirrors the desktop processor's constructor.
            primed = true
            installTopology(filters)
            settleToTargets(filters)
            currentWet = if (next.isBypass) 0f else 1f
            targetWet = currentWet
            parked = next.isBypass
            return
        }

        if (sameTopology) {
            pendingSpecs = null
            applyGainTargets(filters)
            targetWet = if (next.isBypass) 0f else 1f
            if (currentWet <= 0f) settleToTargets(filters)
            return
        }

        // Topology changed. If we are already dry, swap in place; otherwise fade out
        // first and let the per-sample ramp finish the job at zero.
        if (currentWet <= 0f) {
            installTopology(filters)
            settleToTargets(filters)
            pendingSpecs = null
            targetWet = if (next.isBypass) 0f else 1f
        } else {
            pendingSpecs = filters
            targetWet = 0f
        }
    }

    /**
     * Processes interleaved stereo float samples in place. Any other channel count is
     * left untouched so the caller can treat this as a stereo-only effect.
     */
    fun process(interleaved: FloatArray, frames: Int, channels: Int) {
        if (channels != 2 || frames <= 0) return

        val live = !settings.isBypass
        val limiter = settings.limiter
        if (!live && currentWet <= 0f && pendingSpecs == null) return

        val gainAlpha = rampAlpha(GAIN_RAMP_SECONDS)
        val wetAlpha = rampAlpha(WET_RAMP_SECONDS)

        var index = 0
        repeat(frames) {
            advanceRamp(gainAlpha, wetAlpha)
            applyDirtyCoefficients()

            val wet = currentWet
            val dry = 1f - wet
            val preampGain = exp(currentPreampDb * DB_TO_NATURAL)
            val leftGain = balanceLeft() * preampGain
            val rightGain = balanceRight() * preampGain
            val width = currentWidth

            val dryLeft = interleaved[index]
            val dryRight = interleaved[index + 1]

            var left = dryLeft
            var right = dryRight
            for (i in 0 until slotCount) {
                when (slotChannel[i]) {
                    CHANNEL_STEREO -> {
                        left = slots[i].process(0, left)
                        right = slots[i].process(1, right)
                    }

                    CHANNEL_LEFT -> left = slots[i].process(0, left)
                    CHANNEL_RIGHT -> right = slots[i].process(1, right)
                }
            }
            left = bassShelf.process(0, left)
            right = bassShelf.process(1, right)
            left = trebleShelf.process(0, left)
            right = trebleShelf.process(1, right)

            if (width != 1f) {
                val mid = (left + right) * 0.5f
                val side = (left - right) * 0.5f * width
                left = mid + side
                right = mid - side
            }

            left *= leftGain
            right *= rightGain

            if (limiter) {
                left = softClip(left)
                right = softClip(right)
            }

            interleaved[index] = left * wet + dryLeft * dry
            interleaved[index + 1] = right * wet + dryRight * dry
            index += 2
        }
    }

    /** Fraction of the remaining distance covered per sample. */
    private fun rampAlpha(seconds: Float): Float = 1f / (seconds * sampleRate)

    private fun advanceRamp(gainAlpha: Float, wetAlpha: Float) {
        for (i in 0 until slotCount) {
            val delta = targetGain[i] - currentGain[i]
            if (abs(delta) <= RAMP_EPSILON_DB) {
                currentGain[i] = targetGain[i]
            } else {
                currentGain[i] += delta * gainAlpha
                if (abs(targetGain[i] - currentGain[i]) < COEFFICIENT_THRESHOLD_DB) {
                    currentGain[i] = targetGain[i]
                }
            }
            if (builtGain[i].isNaN() || abs(currentGain[i] - builtGain[i]) > COEFFICIENT_THRESHOLD_DB) {
                dirty[i] = true
            }
        }

        currentBass = ramp(currentBass, targetBass, gainAlpha)
        currentTreble = ramp(currentTreble, targetTreble, gainAlpha)
        if (builtBass.isNaN() || abs(currentBass - builtBass) > COEFFICIENT_THRESHOLD_DB) bassDirty = true
        if (builtTreble.isNaN() || abs(currentTreble - builtTreble) > COEFFICIENT_THRESHOLD_DB) trebleDirty = true

        currentPreampDb = ramp(currentPreampDb, targetPreampDb, gainAlpha)
        currentBalance = ramp(currentBalance, targetBalance, gainAlpha)
        currentWidth = ramp(currentWidth, targetWidth, gainAlpha)

        // A pending topology forces the wet signal to zero, whatever the settings want.
        val nextTarget = if (pendingSpecs != null) 0f else if (settings.isBypass) 0f else 1f
        if (abs(nextTarget - currentWet) <= RAMP_EPSILON) {
            currentWet = nextTarget
        } else {
            currentWet += (nextTarget - currentWet) * wetAlpha
            if (abs(nextTarget - currentWet) < RAMP_EPSILON) currentWet = nextTarget
        }
        targetWet = nextTarget

        if (nextTarget == 0f && currentWet <= 0f) {
            val pending = pendingSpecs
            if (pending != null) {
                installTopology(pending)
                settleToTargets(pending)
                pendingSpecs = null
                // Keep wet at zero this sample; the next one ramps the new curve in.
                parked = false
            } else if (!parked) {
                parkDry()
                parked = true
            }
        } else {
            parked = false
        }
    }

    private fun applyDirtyCoefficients() {
        val fs = sampleRate.toFloat()
        for (i in 0 until slotCount) {
            if (!dirty[i]) continue
            val spec = slotSpecs[i] ?: continue
            slots[i].setCoefficients(
                BiquadCoefficients.compute(fs, spec.freqHz, spec.q, currentGain[i], spec.type),
            )
            builtGain[i] = currentGain[i]
            dirty[i] = false
        }
        if (bassDirty) {
            bassShelf.setCoefficients(
                BiquadCoefficients.compute(fs, EqSettings.BASS_SHELF_HZ, 0.707f, currentBass, FilterType.LOW_SHELF),
            )
            builtBass = currentBass
            bassDirty = false
        }
        if (trebleDirty) {
            trebleShelf.setCoefficients(
                BiquadCoefficients.compute(fs, EqSettings.TREBLE_SHELF_HZ, 0.707f, currentTreble, FilterType.HIGH_SHELF),
            )
            builtTreble = currentTreble
            trebleDirty = false
        }
    }

    private fun installTopology(filters: List<FilterSpec>) {
        slotCount = filters.size
        for (i in 0 until slotCount) {
            slotSpecs[i] = filters[i]
            slotChannel[i] = when (filters[i].channel) {
                BandChannel.STEREO -> CHANNEL_STEREO
                BandChannel.LEFT -> CHANNEL_LEFT
                BandChannel.RIGHT -> CHANNEL_RIGHT
            }
            dirty[i] = true
            builtGain[i] = Float.NaN
        }
        for (i in slotCount until EqSettings.MAX_FILTERS) slotSpecs[i] = null
        slots.forEach { it.reset() }
    }

    private fun applyGainTargets(filters: List<FilterSpec>) {
        for (i in filters.indices) targetGain[i] = filters[i].gainDb
    }

    /** Fully bypassed: park state so a later enable starts from a clean, settled curve. */
    private fun parkDry() {
        settleToTargets(settings.activeFilters())
        resetFilters()
    }

    private fun settleToTargets(filters: List<FilterSpec>) {
        for (i in filters.indices) {
            targetGain[i] = filters[i].gainDb
            currentGain[i] = filters[i].gainDb
        }
        currentBass = targetBass
        currentTreble = targetTreble
        currentPreampDb = targetPreampDb
        currentBalance = targetBalance
        currentWidth = targetWidth
        markAllDirty()
    }

    private fun markAllDirty() {
        dirty.fill(true)
        for (i in 0 until EqSettings.MAX_FILTERS) builtGain[i] = Float.NaN
        bassDirty = true
        trebleDirty = true
        builtBass = Float.NaN
        builtTreble = Float.NaN
    }

    private fun resetFilters() {
        slots.forEach { it.reset() }
        bassShelf.reset()
        trebleShelf.reset()
    }

    /** −1 is hard left, so the left channel is the one that fades away on a right pan. */
    private fun balanceLeft(): Float = if (currentBalance > 0f) 1f - currentBalance else 1f

    private fun balanceRight(): Float = if (currentBalance < 0f) 1f + currentBalance else 1f

    /** Soft knee above 0.9, transparent below it — the spec's limiter. */
    private fun softClip(x: Float): Float {
        val ax = abs(x)
        if (ax <= SOFT_KNEE) return x
        return (SOFT_KNEE + (1f - SOFT_KNEE) * tanh((ax - SOFT_KNEE) / (1f - SOFT_KNEE))) * sign(x)
    }

    private fun ramp(current: Float, target: Float, alpha: Float): Float {
        val delta = target - current
        if (abs(delta) <= RAMP_EPSILON) return target
        val next = current + delta * alpha
        return if (abs(target - next) < RAMP_EPSILON) target else next
    }

    private companion object {
        const val GAIN_RAMP_SECONDS = 0.020f
        const val WET_RAMP_SECONDS = 0.005f
        const val COEFFICIENT_THRESHOLD_DB = 0.01f
        const val RAMP_EPSILON_DB = 1e-4f
        const val RAMP_EPSILON = 1e-5f
        const val SOFT_KNEE = 0.9f

        const val CHANNEL_STEREO = 0
        const val CHANNEL_LEFT = 1
        const val CHANNEL_RIGHT = 2

        /** ln(10) / 20 — converts dB to a natural-log gain. */
        const val DB_TO_NATURAL = 0.115129254f
    }
}
