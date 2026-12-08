package io.github.habdelrahman510.omatunes

import android.app.Application
import android.content.ComponentName
import android.content.Context
import android.content.SharedPreferences
import androidx.media3.session.SessionToken
import io.github.habdelrahman510.omatunes.audio.EqAudioProcessor
import io.github.habdelrahman510.omatunes.audio.EqRepository
import io.github.habdelrahman510.omatunes.data.LibraryRepository
import io.github.habdelrahman510.omatunes.data.NavigationPreferences
import io.github.habdelrahman510.omatunes.data.StatsRepository
import io.github.habdelrahman510.omatunes.data.WebbyDownloader
import io.github.habdelrahman510.omatunes.online.NewPipeDownloader
import io.github.habdelrahman510.omatunes.online.WebbyService
import io.github.habdelrahman510.omatunes.playback.PlaybackService
import okhttp3.OkHttpClient
import org.schabi.newpipe.extractor.NewPipe

/**
 * The whole object graph, hand-wired.
 *
 * V1 has few enough collaborators that a DI framework would be more ceremony than value.
 * Every entry point (application, service, view model) takes the graph from the
 * application instance, so there is exactly one player and one set of settings.
 */
class AppGraph(context: Context) {

    private val prefs: SharedPreferences =
        context.getSharedPreferences("omatunes", Context.MODE_PRIVATE)

    val eqRepository = EqRepository(prefs)

    /** The single equaliser instance that lives in the audio pipeline. */
    val eqAudioProcessor = EqAudioProcessor()

    val library = LibraryRepository(context.applicationContext)

    /** Which library pages exist on the navigation strip, and in what order. */
    val navigation = NavigationPreferences(prefs)

    val stats = StatsRepository(context.applicationContext)

    private val httpClient = OkHttpClient.Builder()
        .connectTimeout(20, java.util.concurrent.TimeUnit.SECONDS)
        .readTimeout(30, java.util.concurrent.TimeUnit.SECONDS)
        .callTimeout(5, java.util.concurrent.TimeUnit.MINUTES)
        .build()

    /** Anonymous YouTube Music access. One client, shared by search, stream and artwork. */
    val webby = WebbyService(httpClient)

    val webbyDownloader = WebbyDownloader(
        context = context.applicationContext,
        safRoots = library.safRoots,
        client = httpClient,
    )

    init {
        NewPipe.init(NewPipeDownloader(httpClient))
    }

    val sessionToken: SessionToken = SessionToken(
        context.applicationContext,
        ComponentName(context.applicationContext, PlaybackService::class.java),
    )
}

class OmatunesApplication : Application() {

    lateinit var graph: AppGraph
        private set

    override fun onCreate() {
        super.onCreate()
        graph = AppGraph(this)
    }
}
