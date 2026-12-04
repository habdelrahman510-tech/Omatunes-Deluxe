package io.github.habdelrahman510.omatunes.playback

import android.content.Context
import android.os.Handler
import androidx.annotation.OptIn
import androidx.media3.common.audio.AudioProcessor
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.Renderer
import androidx.media3.exoplayer.audio.AudioRendererEventListener
import androidx.media3.exoplayer.audio.AudioSink
import androidx.media3.exoplayer.audio.DefaultAudioSink
import androidx.media3.exoplayer.mediacodec.MediaCodecSelector
import io.github.habdelrahman510.omatunes.audio.EqAudioProcessor

/**
 * Builds ExoPlayer's audio renderer with our equaliser in front of the audio sink.
 *
 * Float output is requested so the equaliser works on the full-resolution mix rather than
 * being requantised to 16-bit before processing.
 */
@OptIn(UnstableApi::class)
class EqRenderersFactory(
    context: Context,
    private val eqProcessor: EqAudioProcessor,
) : DefaultRenderersFactory(context) {

    override fun buildAudioRenderers(
        context: Context,
        extensionRendererMode: Int,
        mediaCodecSelector: MediaCodecSelector,
        enableDecoderFallback: Boolean,
        audioSink: AudioSink,
        eventHandler: Handler,
        eventListener: AudioRendererEventListener,
        out: ArrayList<Renderer>,
    ) {
        val eqSink = DefaultAudioSink.Builder(context)
            .setAudioProcessors(arrayOf<AudioProcessor>(eqProcessor))
            .setEnableFloatOutput(true)
            .build()
        super.buildAudioRenderers(
            context,
            extensionRendererMode,
            mediaCodecSelector,
            enableDecoderFallback,
            eqSink,
            eventHandler,
            eventListener,
            out,
        )
    }
}
