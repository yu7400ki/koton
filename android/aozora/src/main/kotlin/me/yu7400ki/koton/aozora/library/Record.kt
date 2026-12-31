package me.yu7400ki.koton.aozora.library

import me.yu7400ki.koton.aozora.catalog.AUTHOR
import me.yu7400ki.koton.aozora.catalog.Catalog
import me.yu7400ki.koton.aozora.catalog.Work

/** What the library keeps of a work, which can leave the catalog. The values are those of the [Work]. */
data class WorkInfo(
    val id: String,
    val title: String,
    val subtitle: String,
    val authors: String,
    val cardUrl: String,
    val textUrl: String?,
    val textUpdated: String
) {
    constructor(work: Work, catalog: Catalog) : this(
        work.id,
        work.title,
        work.subtitle,
        catalog.creditsOf(work).filter { it.role == AUTHOR }.joinToString("、") { it.person.name },
        work.cardUrl,
        work.textUrl,
        work.textUpdated
    )
}

/**
 * A work that was once on the shelf or opened. The times are in milliseconds since 1970, and null when it never came to
 * that.
 *
 * @property place where the reading goes on, or null when it starts at the beginning.
 * @property length the number of the characters of the text, or null before the work was opened.
 */
data class Record(
    val work: WorkInfo,
    val shelvedAt: Long? = null,
    val openedAt: Long? = null,
    val isInHistory: Boolean = false,
    val place: Place? = null,
    val length: Int? = null,
    val finishedAt: Long? = null
) {
    /** Whether the work was read to its end and not opened again since then for another reading. */
    val isFinished get() = finishedAt != null && place == null
}

/** A bookmark in a work. [excerpt] is the text that the lists show for it. */
data class Bookmark(val id: Long, val workId: String, val place: Place, val excerpt: String, val createdAt: Long)
