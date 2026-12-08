package io.github.habdelrahman510.omatunes.data

/**
 * A folder the user has told Omatunes to skip.
 *
 * Exclusion never touches the file: it only removes the subtree from the index. The
 * identity used for matching is the SAF document id (`primary:Music/Radio`), because it is
 * what both the SAF walker and the MediaStore rows can be reduced to. The absolute path is
 * derived from it when the volume is one Android mounts at a known place, which is what
 * lets a MediaStore row outside the granted trees be excluded as well.
 */
data class ExcludedFolder(
    val uri: String,
    val docId: String,
) {
    /** `/storage/emulated/0/Music/Radio`, or null for a provider with no known mount. */
    val absolutePath: String? get() = LibraryScan.documentIdToPath(docId)

    /** The part after the volume, e.g. `Music/Radio`; empty means the whole volume. */
    val relativePath: String get() = docId.substringAfter(':').trim('/', ' ')

    /** Friendly label for Settings, without inventing a path we cannot verify. */
    val label: String
        get() {
            val volume = docId.substringBefore(':')
            val tail = relativePath
            return when {
                volume.equals("primary", ignoreCase = true) ->
                    if (tail.isEmpty()) "Internal storage" else "Internal / $tail"

                tail.isEmpty() -> "SD card"
                else -> "$volume / $tail"
            }
        }

    companion object {
        fun parse(uri: String?): ExcludedFolder? {
            val text = uri?.trim().orEmpty()
            if (text.isEmpty()) return null
            val docId = LibraryScan.treeDocumentId(text) ?: return null
            return ExcludedFolder(uri = text, docId = docId)
        }
    }
}
