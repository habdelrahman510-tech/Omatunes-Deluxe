package io.github.habdelrahman510.omatunes.data

import android.content.Context
import android.content.SharedPreferences
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject

/**
 * Play counts and liked flags, keyed by the track's stable key.
 *
 * The store is deliberately a flat map so the desktop `db.json` adapter can import and
 * export it without touching the rest of the app. Statistics buckets and achievements
 * from `src/stats.rs` land in a later phase on top of the same map.
 */
data class TrackStats(
    val plays: Int = 0,
    val liked: Boolean = false,
    val lastPlayedAt: Long = 0L,
)

class StatsRepository(context: Context) {

    private val prefs: SharedPreferences =
        context.getSharedPreferences("omatunes_stats", Context.MODE_PRIVATE)

    private val _stats = MutableStateFlow(load())
    val stats: StateFlow<Map<String, TrackStats>> = _stats.asStateFlow()

    fun statsFor(key: String): TrackStats = _stats.value[key] ?: TrackStats()

    fun recordPlay(key: String) {
        val current = _stats.value[key] ?: TrackStats()
        val next = current.copy(plays = current.plays + 1, lastPlayedAt = System.currentTimeMillis() / 1000L)
        _stats.value = _stats.value + (key to next)
        persist()
    }

    fun toggleLike(key: String) {
        val current = _stats.value[key] ?: TrackStats()
        val next = current.copy(liked = !current.liked)
        _stats.value = _stats.value + (key to next)
        persist()
    }

    /** Most played first; only counts with at least one play qualify. */
    fun mostPlayed(tracks: List<Track>, limit: Int): List<Track> {
        val playCounts = _stats.value
        return tracks
            .filter { (playCounts[it.key]?.plays ?: 0) > 0 }
            .sortedByDescending { playCounts[it.key]?.plays ?: 0 }
            .take(limit)
    }

    fun likedTracks(tracks: List<Track>): List<Track> =
        tracks.filter { _stats.value[it.key]?.liked == true }

    private fun persist() {
        val root = buildJsonObject {
            _stats.value.forEach { (key, value) ->
                putJsonObject(key) {
                    put("plays", value.plays)
                    put("liked", value.liked)
                    put("last_played", value.lastPlayedAt)
                }
            }
        }
        prefs.edit().putString(KEY, root.toString()).apply()
    }

    private fun load(): Map<String, TrackStats> {
        val raw = prefs.getString(KEY, null) ?: return emptyMap()
        val root = runCatching { Json.parseToJsonElement(raw).jsonObject }.getOrNull()
            ?: return emptyMap()
        val result = LinkedHashMap<String, TrackStats>(root.size)
        for ((key, element) in root) {
            val obj = element as? JsonObject ?: continue
            val plays = (obj["plays"] as? JsonPrimitive)?.intOrNull ?: 0
            val liked = (obj["liked"] as? JsonPrimitive)?.booleanOrNull ?: false
            val lastPlayed = (obj["last_played"] as? JsonPrimitive)?.longOrNull ?: 0L
            result[key] = TrackStats(plays = plays, liked = liked, lastPlayedAt = lastPlayed)
        }
        return result
    }

    private companion object {
        const val KEY = "stats_json"
    }
}
