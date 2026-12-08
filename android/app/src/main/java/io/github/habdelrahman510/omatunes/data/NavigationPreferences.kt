package io.github.habdelrahman510.omatunes.data

import android.content.SharedPreferences
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/** One row in Settings → Interface → Navigation: a page, and whether it is on the strip. */
data class NavigationEntry(
    val section: LibrarySection,
    val visible: Boolean,
)

/**
 * The user's navigation strip: which library pages exist, in what order, and which are
 * hidden. Persisted next to the rest of the app's preferences, so a restart is invisible.
 *
 * There is no "empty navigation" state: hiding the last visible page is refused, because
 * an app with no destinations and no way back is a trap rather than a preference.
 */
class NavigationPreferences(private val prefs: SharedPreferences) {

    private val _entries = MutableStateFlow(load())
    val entries: StateFlow<List<NavigationEntry>> = _entries.asStateFlow()

    val visibleSections: List<LibrarySection>
        get() = _entries.value.filter { it.visible }.map { it.section }

    fun setVisible(section: LibrarySection, visible: Boolean) {
        val current = _entries.value
        if (!visible && current.count { it.visible } <= 1) return
        update(current.map { if (it.section == section) it.copy(visible = visible) else it })
    }

    fun toggle(section: LibrarySection) {
        val visible = _entries.value.firstOrNull { it.section == section }?.visible ?: return
        setVisible(section, !visible)
    }

    /** Moves [section] one place earlier (`delta = -1`) or later (`delta = +1`). */
    fun move(section: LibrarySection, delta: Int) {
        val current = _entries.value.toMutableList()
        val from = current.indexOfFirst { it.section == section }
        if (from < 0) return
        val to = (from + delta).coerceIn(0, current.lastIndex)
        if (to == from) return
        val entry = current.removeAt(from)
        current.add(to, entry)
        update(current)
    }

    fun reset() {
        prefs.edit().remove(KEY_ORDER).remove(KEY_HIDDEN).apply()
        _entries.value = defaults()
    }

    private fun update(entries: List<NavigationEntry>) {
        _entries.value = entries
        prefs.edit()
            .putString(KEY_ORDER, entries.joinToString(",") { it.section.id })
            .putString(
                KEY_HIDDEN,
                entries.filterNot { it.visible }.joinToString(",") { it.section.id },
            )
            .apply()
    }

    private fun load(): List<NavigationEntry> {
        val stored = LibrarySection.parse(prefs.getString(KEY_ORDER, null))
        // A section added in a later version must appear rather than be silently absent.
        val base = if (stored.isEmpty()) LibrarySection.DEFAULT_ORDER else stored
        val ordered = (base + LibrarySection.entries.filterNot { it in base }).distinct()
        val hidden = LibrarySection.parse(prefs.getString(KEY_HIDDEN, null)).toSet()
        var entries = ordered.map { NavigationEntry(it, it !in hidden) }
        if (entries.none { it.visible }) entries = entries.map { it.copy(visible = true) }
        return entries
    }

    private fun defaults(): List<NavigationEntry> {
        val ordered = (LibrarySection.DEFAULT_ORDER + LibrarySection.entries)
            .distinct()
        return ordered.map { NavigationEntry(it, visible = true) }
    }

    private companion object {
        const val KEY_ORDER = "nav_order"
        const val KEY_HIDDEN = "nav_hidden"
    }
}
