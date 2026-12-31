package me.yu7400ki.koton.aozora.library

import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteException
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.database.sqlite.transaction
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import me.yu7400ki.koton.aozora.catalog.Catalog

/**
 * The shelf, the history, the places, and the bookmarks. All functions are for the main thread.
 *
 * A change is visible at once and written in the background. Works that leave the shelf and the history keep their
 * records and bookmarks. The functions that remove something return a function that brings it back.
 */
class Library private constructor(
    private val database: LibraryDatabase,
    private val scope: CoroutineScope,
    private val writer: CoroutineDispatcher,
    private val now: () -> Long,
    records: List<Record>,
    bookmarks: List<Bookmark>
) {
    /** The records of all works, by the IDs of the works. */
    var records: Map<String, Record> by mutableStateOf(records.associateBy { it.work.id })
        private set

    private var bookmarks: Map<Long, Bookmark> by mutableStateOf(bookmarks.associateBy { it.id })
    private val removedBookmarks = HashMap<Long, Bookmark>()
    private var lastBookmark = bookmarks.maxOfOrNull { it.id } ?: 0

    /** The rows to write, by their names. */
    private val unwritten = LinkedHashMap<String, SQLiteDatabase.() -> Unit>()

    /**
     * Whether changes could not be written, for example because the device has no free space. They are lost when the app
     * ends, unless a later change or [writeAgain] writes them.
     */
    var hasUnwrittenChanges by mutableStateOf(false)
        private set

    /** The works on the shelf, with the last added one first. */
    val shelf: List<Record> get() = records.values.filter { it.shelvedAt != null }.sortedByDescending { it.shelvedAt }

    /** The opened works, with the last opened one first. */
    val history: List<Record> get() = records.values.filter { it.isInHistory }.sortedByDescending { it.openedAt }

    fun addToShelf(work: WorkInfo) = change(recordOf(work).copy(shelvedAt = now()))

    fun removeFromShelf(workId: String): () -> Unit {
        val time = records[workId]?.shelvedAt
        update(workId) { it.copy(shelvedAt = null) }
        return { update(workId) { it.copy(shelvedAt = time) } }
    }

    /**
     * Takes over what [catalog] says of the works, such as the address of a corrected text. The works that are not in it
     * keep what they had.
     */
    fun update(catalog: Catalog) {
        for (record in records.values) {
            val work = catalog.work(record.work.id)?.let { WorkInfo(it, catalog) } ?: continue
            if (work != record.work) change(record.copy(work = work))
        }
    }

    /** Puts a work at the start of the history. */
    fun open(work: WorkInfo) = change(recordOf(work).copy(openedAt = now(), isInHistory = true))

    fun removeFromHistory(workIds: Set<String>): () -> Unit {
        val removed = workIds.filter { records[it]?.isInHistory == true }
        removed.forEach { id -> update(id) { it.copy(isInHistory = false) } }
        return { removed.forEach { id -> update(id) { it.copy(isInHistory = true) } } }
    }

    fun saveProgress(workId: String, place: Place, length: Int) =
        update(workId) { it.copy(place = place, length = length) }

    /** Marks a work as read to its end. The next reading starts at the beginning. */
    fun finish(workId: String) = update(workId) { it.copy(place = null, finishedAt = now()) }

    /** Returns the bookmarks of a work in the order of the text. */
    fun bookmarksOf(workId: String): List<Bookmark> =
        bookmarks.values.filter { it.workId == workId }.sortedBy { it.place.position }

    /** Returns the bookmark with [id], or null when it was removed before the app started. */
    fun bookmark(id: Long): Bookmark? = bookmarks[id] ?: removedBookmarks[id]

    /** Whether the bookmark with [id] is one that is not removed. */
    fun hasBookmark(id: Long): Boolean = id in bookmarks

    fun addBookmark(workId: String, place: Place, excerpt: String): Bookmark =
        Bookmark(++lastBookmark, workId, place, excerpt, now()).also(::change)

    fun removeBookmarks(removed: List<Bookmark>): () -> Unit {
        for (bookmark in removed) {
            bookmarks -= bookmark.id
            removedBookmarks[bookmark.id] = bookmark
            write("bookmark ${bookmark.id}") { deleteBookmark(bookmark.id) }
        }
        return { removed.forEach { restoreBookmark(it.id) } }
    }

    /** Brings back a bookmark that was removed since the app started. */
    fun restoreBookmark(id: Long) {
        removedBookmarks.remove(id)?.let(::change)
    }

    /** Moves the place and the bookmarks of a work to their positions in [text], which is the version now shown. */
    suspend fun moveTo(workId: String, text: BookText) {
        val places = listOfNotNull(records[workId]?.place) + bookmarksOf(workId).map { it.place }
        val found = withContext(Dispatchers.Default) { places.associateWith(text::find) }
        // The user can have changed something in the meantime.
        records[workId]?.let { record ->
            val moved = record.copy(place = record.place?.let { found[it] ?: it }, length = text.length)
            if (moved != record) change(moved)
        }
        for (bookmark in bookmarksOf(workId)) {
            found[bookmark.place]?.takeIf { it != bookmark.place }?.let { change(bookmark.copy(place = it)) }
        }
    }

    private fun recordOf(work: WorkInfo) = records[work.id]?.copy(work = work) ?: Record(work)

    private fun update(workId: String, transform: (Record) -> Record) {
        records[workId]?.let { change(transform(it)) }
    }

    private fun change(record: Record) {
        records += record.work.id to record
        write("record ${record.work.id}") { save(record) }
    }

    private fun change(bookmark: Bookmark) {
        bookmarks += bookmark.id to bookmark
        write("bookmark ${bookmark.id}") { save(bookmark) }
    }

    /** Tries to write the changes that could not be written. */
    fun writeAgain() {
        scope.launch(writer) { writeAll() }
    }

    private fun write(row: String, change: SQLiteDatabase.() -> Unit) {
        scope.launch(writer) {
            unwritten[row] = change
            writeAll()
        }
    }

    private fun writeAll() {
        if (unwritten.isEmpty()) return
        try {
            database.writableDatabase.transaction { unwritten.values.forEach { it() } }
            unwritten.clear()
        } catch (_: SQLiteException) {
            // The rows wait for the next call.
        }
        hasUnwrittenChanges = unwritten.isNotEmpty()
    }

    companion object {
        /**
         * Reads the library. The first change can come only after that, so it cannot replace a record that is not read
         * yet.
         *
         * @param scope writes the changes. It must last as long as the app, because the changes that it has not written
         * are lost when it ends.
         * @param writer runs one change after another.
         */
        suspend fun read(
            database: LibraryDatabase,
            scope: CoroutineScope,
            writer: CoroutineDispatcher = Dispatchers.IO.limitedParallelism(1),
            now: () -> Long = System::currentTimeMillis
        ): Library = withContext(writer) {
            Library(database, scope, writer, now, database.records(), database.bookmarks())
        }
    }
}
