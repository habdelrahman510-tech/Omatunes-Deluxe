package io.github.habdelrahman510.omatunes.audio

import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.ln
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * Normalised RBJ biquad coefficients, shared by the audio path and the response graph so
 * the picture can never disagree with what is heard.
 *
 * `a1` and `a2` are stored in the difference-equation sign convention:
 * `y = b0·x + b1·x₁ + b2·x₂ − a1·y₁ − a2·y₂`.
 */
internal class BiquadCoefficients(
    val b0: Float,
    val b1: Float,
    val b2: Float,
    val a1: Float,
    val a2: Float,
) {
    /** Magnitude response at [freqHz], in dB. */
    fun magnitudeDb(freqHz: Float, sampleRate: Float): Float {
        if (freqHz <= 0f || freqHz >= sampleRate / 2f) return 0f
        val w = 2.0 * PI * freqHz / sampleRate
        val cosW = cos(w)
        val sinW = sin(w)
        val cos2W = cos(2.0 * w)
        val sin2W = sin(2.0 * w)

        val numRe = b0 + b1 * cosW + b2 * cos2W
        val numIm = -(b1 * sinW + b2 * sin2W)
        val denRe = 1.0 + a1 * cosW + a2 * cos2W
        val denIm = -(a1 * sinW + a2 * sin2W)

        val num = sqrt((numRe * numRe + numIm * numIm).toFloat()).toDouble()
        val den = sqrt((denRe * denRe + denIm * denIm).toFloat()).toDouble()
        if (den < 1e-12) return 0f
        val ratio = (num / den).toFloat()
        return (20.0 * ln(ratio.coerceAtLeast(1e-9f)) / ln(10.0)).toFloat()
    }

    companion object {
        val IDENTITY = BiquadCoefficients(1f, 0f, 0f, 0f, 0f)

        fun compute(
            sampleRate: Float,
            freqHz: Float,
            q: Float,
            gainDb: Float,
            type: FilterType,
        ): BiquadCoefficients {
            if (gainDb == 0f) return IDENTITY
            val safeFreq = freqHz.coerceIn(10f, sampleRate * 0.49f)
            val safeQ = q.coerceAtLeast(0.05f)
            return when (type) {
                FilterType.PEAK -> peaking(sampleRate, safeFreq, safeQ, gainDb)
                FilterType.LOW_SHELF -> lowShelf(sampleRate, safeFreq, gainDb)
                FilterType.HIGH_SHELF -> highShelf(sampleRate, safeFreq, gainDb)
            }
        }

        private fun peaking(fs: Float, f: Float, q: Float, gainDb: Float): BiquadCoefficients {
            val a = Math.pow(10.0, gainDb / 40.0)
            val w0 = 2.0 * PI * f / fs
            val alpha = sin(w0) / (2.0 * q)
            val cosW = cos(w0)
            return normalise(
                b0 = 1.0 + alpha * a,
                b1 = -2.0 * cosW,
                b2 = 1.0 - alpha * a,
                a0 = 1.0 + alpha / a,
                a1 = -2.0 * cosW,
                a2 = 1.0 - alpha / a,
            )
        }

        private fun lowShelf(fs: Float, f: Float, gainDb: Float): BiquadCoefficients {
            val a = Math.pow(10.0, gainDb / 40.0)
            val w0 = 2.0 * PI * f / fs
            val cosW = cos(w0)
            val alpha = sin(w0) / 2.0 * sqrt(2.0)
            val twoSqrtAAlpha = 2.0 * sqrt(a) * alpha
            return normalise(
                b0 = a * ((a + 1.0) - (a - 1.0) * cosW + twoSqrtAAlpha),
                b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cosW),
                b2 = a * ((a + 1.0) - (a - 1.0) * cosW - twoSqrtAAlpha),
                a0 = (a + 1.0) + (a - 1.0) * cosW + twoSqrtAAlpha,
                a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cosW),
                a2 = (a + 1.0) + (a - 1.0) * cosW - twoSqrtAAlpha,
            )
        }

        private fun highShelf(fs: Float, f: Float, gainDb: Float): BiquadCoefficients {
            val a = Math.pow(10.0, gainDb / 40.0)
            val w0 = 2.0 * PI * f / fs
            val cosW = cos(w0)
            val alpha = sin(w0) / 2.0 * sqrt(2.0)
            val twoSqrtAAlpha = 2.0 * sqrt(a) * alpha
            return normalise(
                b0 = a * ((a + 1.0) + (a - 1.0) * cosW + twoSqrtAAlpha),
                b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cosW),
                b2 = a * ((a + 1.0) + (a - 1.0) * cosW - twoSqrtAAlpha),
                a0 = (a + 1.0) - (a - 1.0) * cosW + twoSqrtAAlpha,
                a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cosW),
                a2 = (a + 1.0) - (a - 1.0) * cosW - twoSqrtAAlpha,
            )
        }

        private fun normalise(
            b0: Double,
            b1: Double,
            b2: Double,
            a0: Double,
            a1: Double,
            a2: Double,
        ): BiquadCoefficients = BiquadCoefficients(
            b0 = (b0 / a0).toFloat(),
            b1 = (b1 / a0).toFloat(),
            b2 = (b2 / a0).toFloat(),
            a1 = (a1 / a0).toFloat(),
            a2 = (a2 / a0).toFloat(),
        )
    }
}

/**
 * One Direct-Form-II-transposed biquad with independent state per channel.
 */
internal class BiquadSection {

    private var coefficients = BiquadCoefficients.IDENTITY

    private val z1 = FloatArray(MAX_CHANNELS)
    private val z2 = FloatArray(MAX_CHANNELS)

    fun reset() {
        z1.fill(0f)
        z2.fill(0f)
    }

    fun setCoefficients(next: BiquadCoefficients) {
        coefficients = next
    }

    fun process(channel: Int, x: Float): Float {
        val c = coefficients
        val y = c.b0 * x + z1[channel]
        z1[channel] = flush(c.b1 * x + z2[channel] - c.a1 * y)
        z2[channel] = flush(c.b2 * x - c.a2 * y)
        return y
    }

    /** Denormal guard, identical to the desktop `flush`. */
    private fun flush(v: Float): Float = if (kotlin.math.abs(v) < 1e-20f) 0f else v

    private companion object {
        const val MAX_CHANNELS = 2
    }
}
