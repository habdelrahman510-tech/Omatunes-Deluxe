package io.github.habdelrahman510.omatunes.data

import java.util.Locale

/**
 * Scan rules shared by the MediaStore reader, the SAF walker and the merge step.
 *
 * Deliberately Android-free: every rule here is unit tested on the JVM, so a provider
 * returning "3/12" as a track number or an SD-card document id cannot quietly corrupt
 * the library on a device we cannot inspect.
 */
object LibraryScan {

    /** Stop before a pathological tree can exhaust memory or patience. */
    const val MAX_SAF_FILES = 20_000
    const val MAX_SAF_DEPTH = 24

    private val AUDIO_EXTENSIONS = setOf(
        "mp3", "m4a", "m4b", "aac", "flac", "ogg", "oga", "opus",
        "wav", "wave", "wma", "aiff", "aif", "alac", "mp4", "3gp",
    )

    private val UNKNOWN_VALUES = setOf("", "<unknown>", "unknown", "(unknown)", "null")
    private val FOUR_DIGITS = Regex("\\d{4}")

    fun isAudio(name: String?, mimeType: String?): Boolean {
        val mime = mimeType?.trim()?.lowercase(Locale.ROOT).orEmpty()
        if (mime.startsWith("audio/")) return true
        val extension = name?.substringAfterLast('.', "")?.trim()?.lowercase(Locale.ROOT).orEmpty()
        return extension in AUDIO_EXTENSIONS
    }

    fun title(raw: String?, fileName: String?): String {
        val tagged = raw?.trim().orEmpty()
        if (tagged.isNotBlank() && !isUnknown(tagged)) return tagged
        val fromName = fileName?.substringBeforeLast('.')?.trim().orEmpty()
        return fromName.ifBlank { "Unknown title" }
    }

    fun artist(raw: String?): String = raw?.trim().orEmpty().takeUnless(::isUnknown).orEmpty()

    fun album(raw: String?): String = raw?.trim().orEmpty().takeUnless(::isUnknown).orEmpty()

    /** MediaStore stores an int; tags sometimes carry "3/12". Both become 3. */
    fun trackNumber(raw: String?): Int {
        val token = raw?.trim()?.substringBefore('/')?.trim().orEmpty()
        return token.takeWhile(Char::isDigit).toIntOrNull()?.takeIf { it > 0 } ?: 0
    }

    fun trackNumber(raw: Int?): Int = raw?.takeIf { it > 0 } ?: 0

    /** Years arrive as "2024", "2024-01-01" or nonsense. Only 1000–9999 survives. */
    fun year(raw: String?): Int =
        FOUR_DIGITS.find(raw.orEmpty())?.value?.toIntOrNull()?.takeIf { it in 1000..9999 } ?: 0

    fun year(raw: Int?): Int = raw?.takeIf { it in 1000..9999 } ?: 0

    fun durationMillis(raw: Long?): Long = raw?.coerceAtLeast(0L) ?: 0L

    fun durationMillis(raw: String?): Long = raw?.trim()?.toLongOrNull()?.coerceAtLeast(0L) ?: 0L

    /**
     * Turns a SAF document id into the absolute path Android would use for the same file.
     *
     * This is what lets a folder the user added with SAF collapse into the MediaStore row
     * instead of appearing twice. Only external-storage ids have a known path shape.
     */
    fun documentIdToPath(documentId: String?): String? {
        val id = documentId?.trim().orEmpty()
        val colon = id.indexOf(':')
        if (colon <= 0 || colon == id.lastIndex) return null
        val volume = id.substring(0, colon).trim()
        val path = id.substring(colon + 1).trim().trim('/')
        if (volume.isEmpty() || path.isEmpty() || volume.contains('/')) return null
        val root = when {
            volume.equals("primary", ignoreCase = true) -> "/storage/emulated/0"
            volume.equals("home", ignoreCase = true) -> "/storage/emulated/0"
            else -> "/storage/$volume"
        }
        return "$root/$path"
    }

    /** Collapses duplicate slashes and trailing slashes; null for blank paths. */
    fun canonicalPath(path: String?): String? {
        val trimmed = path?.trim().orEmpty()
        if (trimmed.isEmpty()) return null
        val normalised = trimmed.replace(Regex("/{2,}"), "/").trimEnd('/')
        return normalised.ifBlank { null }
    }

    /**
     * The SAF document id behind a tree or document URI, decoded.
     *
     * `content://…/tree/primary%3AMusic%2FRadio` → `primary:Music/Radio`. Providers also
     * hand out document URIs; both shapes are accepted. Null when the URI carries no
     * volume-qualified id, which is the only shape exclusion can reason about.
     */
    fun treeDocumentId(uri: String?): String? {
        val text = uri?.trim().orEmpty()
        if (text.isEmpty() || !text.startsWith("content://")) return null
        val marker = when {
            text.contains("/tree/") -> "/tree/"
            text.contains("/document/") -> "/document/"
            else -> return null
        }
        val raw = text.substringAfter(marker)
            .substringBefore("/document/")
            .substringBefore("/children")
            .substringBefore("/tree/")
            .substringBefore('?')
            .substringBefore('#')
        val decoded = percentDecode(raw).trim()
        if (decoded.isEmpty() || decoded.indexOf(':') <= 0) return null
        return decoded
    }

    /** True when [path] is [folder] itself or a descendant of it. */
    fun isPathUnder(path: String?, folder: String?): Boolean {
        val child = normaliseForMatch(path) ?: return false
        val parent = normaliseForMatch(folder) ?: return false
        return child == parent || child.startsWith("$parent/")
    }

    /** True when document id [childDocId] is [folderDocId] itself or inside it. */
    fun isDocumentIdUnder(childDocId: String?, folderDocId: String?): Boolean {
        val child = childDocId?.trim()?.lowercase(Locale.ROOT) ?: return false
        val parent = folderDocId?.trim()?.trimEnd('/')?.lowercase(Locale.ROOT) ?: return false
        if (child.isEmpty() || parent.isEmpty()) return false
        return child == parent || child.startsWith("$parent/")
    }

    private fun normaliseForMatch(path: String?): String? {
        val value = path?.trim()?.replace('\\', '/') ?: return null
        if (value.isEmpty()) return null
        return value.replace(Regex("/{2,}"), "/").trimEnd('/').lowercase(Locale.ROOT)
            .ifBlank { null }
    }

    /** Percent-decodes `%XX` only; a literal `+` stays a `+` (unlike form decoding). */
    private fun percentDecode(value: String): String {
        if (!value.contains('%')) return value
        val bytes = java.io.ByteArrayOutputStream(value.length)
        var index = 0
        while (index < value.length) {
            val char = value[index]
            if (char == '%' && index + 2 < value.length) {
                val hex = value.substring(index + 1, index + 3).toIntOrNull(16)
                if (hex != null) {
                    bytes.write(hex)
                    index += 3
                    continue
                }
            }
            bytes.write(char.toString().toByteArray(Charsets.UTF_8))
            index++
        }
        return bytes.toString("UTF-8")
    }

    /**
     * MediaStore rows win over SAF rows for the same file, because MediaStore carries
     * richer metadata and a real album-art URI. Everything else is preserved.
     */
    fun merge(primary: List<Track>, secondary: List<Track>): List<Track> {
        val seen = HashSet<String>(primary.size + secondary.size)
        val merged = ArrayList<Track>(primary.size + secondary.size)
        for (track in primary + secondary) {
            val identity = canonicalPath(track.absolutePath) ?: track.key
            if (seen.add(identity)) merged.add(track)
        }
        return merged
    }

    /** Newest first, then alphabetical so equal timestamps stay stable across scans. */
    fun sortedByNewest(tracks: List<Track>): List<Track> = tracks.sortedWith(
        compareByDescending<Track> { it.addedAtMs }
            .thenBy { it.title.lowercase(Locale.ROOT) },
    )

    private fun isUnknown(value: String): Boolean =
        value.trim().lowercase(Locale.ROOT) in UNKNOWN_VALUES
}
