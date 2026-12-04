package io.github.habdelrahman510.omatunes.audio

import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.audio.AudioProcessor
import androidx.media3.common.audio.AudioProcessor.AudioFormat
import androidx.media3.common.audio.AudioProcessor.UnhandledAudioFormatException
import androidx.media3.common.audio.BaseAudioProcessor
import androidx.media3.common.util.UnstableApi
import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * Bridges [EqProcessorCore] into ExoPlayer's audio pipeline.
 *
 * Stereo is the only supported layout. Anything else (mono voice notes, 5.1) is passed
 * through untouched rather than being silently downmixed.
 */
@UnstableApi
class EqAudioProcessor : BaseAudioProcessor() {

    private val core = EqProcessorCore()

    private var encoding: Int = C.ENCODING_PCM_16BIT
    private var floatScratch = FloatArray(0)
    private var shortScratch = ShortArray(0)

    /** Called from the UI thread; safe because the core swaps settings atomically. */
    fun updateSettings(settings: EqSettings) {
        core.setSettings(settings)
    }

    override fun onConfigure(inputAudioFormat: AudioFormat): AudioFormat {
        val inputEncoding = inputAudioFormat.encoding
        if (inputEncoding != C.ENCODING_PCM_16BIT && inputEncoding != C.ENCODING_PCM_FLOAT) {
            throw UnhandledAudioFormatException(inputAudioFormat)
        }
        if (inputAudioFormat.channelCount != 2) return AudioFormat.NOT_SET

        encoding = inputEncoding
        core.setSampleRate(inputAudioFormat.sampleRate)
        return inputAudioFormat
    }

    override fun queueInput(inputBuffer: ByteBuffer) {
        val remaining = inputBuffer.remaining()
        if (remaining == 0) return

        val bytesPerSample = if (encoding == C.ENCODING_PCM_FLOAT) 4 else 2
        val bytesPerFrame = bytesPerSample * CHANNELS
        val frames = remaining / bytesPerFrame
        if (frames == 0) {
            inputBuffer.position(inputBuffer.limit())
            return
        }

        val sampleCount = frames * CHANNELS
        if (floatScratch.size < sampleCount) floatScratch = FloatArray(sampleCount)

        if (encoding == C.ENCODING_PCM_FLOAT) {
            inputBuffer.order(ByteOrder.nativeOrder()).asFloatBuffer().get(floatScratch, 0, sampleCount)
        } else {
            if (shortScratch.size < sampleCount) shortScratch = ShortArray(sampleCount)
            inputBuffer.order(ByteOrder.nativeOrder()).asShortBuffer().get(shortScratch, 0, sampleCount)
            for (i in 0 until sampleCount) {
                floatScratch[i] = shortScratch[i] / 32768f
            }
        }
        inputBuffer.position(inputBuffer.limit())

        core.process(floatScratch, frames, CHANNELS)

        val output = replaceOutputBuffer(sampleCount * bytesPerSample)
        output.order(ByteOrder.nativeOrder())
        if (encoding == C.ENCODING_PCM_FLOAT) {
            output.asFloatBuffer().put(floatScratch, 0, sampleCount)
        } else {
            val shorts = output.asShortBuffer()
            for (i in 0 until sampleCount) {
                val clamped = floatScratch[i].coerceIn(-1f, 1f)
                shorts.put((clamped * 32767f).toInt().toShort())
            }
        }
        // Writing through a view does not move the byte buffer's own position.
        output.position(sampleCount * bytesPerSample)
        output.flip()
    }

    @Suppress("OVERRIDE_DEPRECATION")
    override fun onFlush() {
        core.reset()
    }

    override fun onReset() {
        core.reset()
    }

    private companion object {
        const val CHANNELS = 2
    }
}
