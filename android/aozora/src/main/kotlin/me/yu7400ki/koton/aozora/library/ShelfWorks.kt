package me.yu7400ki.koton.aozora.library

/** The parts of the screen with the shelf. A work is in one of them at most. */
class ShelfWorks(
    /** The work to go on with, which does not have to be on the shelf, or null if there is none. */
    val current: Record?,
    /** The works that were opened, with the last opened one first. */
    val started: List<Record>,
    /** The works that were not opened yet, with the last added one first. */
    val unread: List<Record>,
    /** The works that were read to their ends, with the last finished one first. */
    val finished: List<Record>
)

/** Returns the works for the screen with the shelf. [nextOf] returns the work that follows the one with an ID. */
fun Library.shelfWorks(nextOf: (workId: String) -> WorkInfo?): ShelfWorks {
    val opened =
        records.values
            .filter { it.openedAt != null && (it.isInHistory || it.shelvedAt != null) }
            .sortedByDescending { it.openedAt }
    val last = opened.firstOrNull()
    val next = if (last?.isFinished == true) nextOf(last.work.id) else null
    val current = if (next != null) records[next.id] ?: Record(next) else opened.firstOrNull { !it.isFinished }
    val (finished, others) = shelf.filter { it.work.id != current?.work?.id }.partition { it.isFinished }
    val (unread, started) = others.partition { it.openedAt == null }
    return ShelfWorks(
        current,
        started.sortedByDescending { it.openedAt },
        unread,
        finished.sortedByDescending { it.finishedAt }
    )
}
