package me.yu7400ki.koton.aozora.reader

import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.aozora.library.Bookmark
import me.yu7400ki.koton.aozora.library.Library
import me.yu7400ki.koton.aozora.ui.percentOf
import me.yu7400ki.koton.compose.DocumentReaderState
import me.yu7400ki.koton.compose.ReaderStop
import me.yu7400ki.koton.pager.MoveCause

/** Keeps the place and the bookmarks of the work that [state] shows in the [library]. */
@Stable
internal class Reading(val state: DocumentReaderState, private val library: Library, private val book: OpenedBook) {
    private val workId = book.work.id
    private var taken: ReaderStop? = null
    private var position = state.position

    /** Whether the last request was only for a look at a place, so that its stops leave the saved place. */
    private var isLooking = false

    /** Brings back the bookmarks that the button removed, or null after a move to another place. */
    private var restore: (() -> Unit)? = null

    /** The places to highlight, in the order of the text. They stay until the user reads on. */
    var found: List<PositionRange> by mutableStateOf(emptyList())
        private set

    /** The height of the reader above the line at its foot, in pixels. */
    var viewHeight by mutableFloatStateOf(0f)

    val bookmarks: List<Bookmark> get() = library.bookmarksOf(workId)

    /** The bookmarks on the page, or on the lines of scrolled text that are on the screen. */
    val shownBookmarks: List<Bookmark> by derivedStateOf {
        val layout = state.layout ?: return@derivedStateOf emptyList()
        if (isScrolled) {
            val top = -(state.layoutOrigin?.y ?: return@derivedStateOf emptyList())
            val lines = layout.linesBetween(top, top + viewHeight)
            bookmarks.filter { layout.lineOf(it.place.position)?.let(lines::contains) == true }
        } else {
            val page = layout.pageOf(state.position)
            bookmarks.filter { layout.pageOf(it.place.position) == page }
        }
    }

    /** Whether the text on the screen is scrolled text. */
    val isScrolled: Boolean get() = state.layout?.frame?.isContinuous == true

    /** The read part of the work, as the other screens show it for the place that is saved here. */
    val readPart: String by derivedStateOf { readPartAt(state.position, state.progress?.percent) }

    /** Returns [readPart] as it is after a move to [stop]. */
    fun readPartAt(stop: Int): String {
        val progress = state.progress
        if (progress == null || stop == progress.stop) return readPart
        return readPartAt(progress.positionAt(stop), progress.percentAt(stop))
    }

    /** The other screens show no part of a work whose last line was reached. */
    private fun readPartAt(position: TextPosition, percent: Int?) =
        if (percent == 100) "100%" else percentOf(book.text.placeAt(position))

    /** Takes over where the text rests, unless this was done already. */
    fun takeStop() {
        val stop = state.settled ?: return
        if (stop === taken) return
        taken = stop
        val isMoved = stop.position != position
        position = stop.position
        if (stop.cause == MoveCause.User || stop.cause == MoveCause.Jump) restore = null
        val isFinished = library.records[workId]?.isFinished == true
        when (stop.cause) {
            // The user has read a work that is shown at once.
            MoveCause.Restore -> if (state.progress?.stopCount == 1 && !isFinished) library.finish(workId)

            // The new layout can come before a scroll of the user has ended.
            MoveCause.Relayout -> if (isMoved) savePlace()

            MoveCause.Jump -> if (!isLooking) savePlace()

            MoveCause.User -> {
                found = emptyList()
                when {
                    !stop.isTextEndShown -> savePlace()
                    isFinished -> Unit
                    stop.isForward -> library.finish(workId)
                    else -> savePlace()
                }
            }
        }
    }

    /** Ends a turn, and takes over where the text rests. */
    fun rest() {
        state.settleNow()
        takeStop()
    }

    /** Goes to [position], which becomes the saved place. */
    fun goTo(position: TextPosition) = move(isLook = false) { state.requestScrollTo(position) }

    /** Goes to a stop of [DocumentReaderState.progress], which becomes the saved place. */
    fun goToStop(stop: Int) = move(isLook = false) { state.requestScrollToStop(stop) }

    /** Shows [bookmark]. The saved place stays until the user goes on from there. */
    fun show(bookmark: Bookmark) = move(isLook = true) { state.requestScrollTo(bookmark.place.position) }

    /** Shows one of the [found] places. The saved place stays until the user goes on from there. */
    fun show(place: PositionRange, found: List<PositionRange>) {
        move(isLook = true) { state.requestScrollTo(place.start) }
        this.found = found
    }

    /** Calls [request]. Its stop can come later, and more than once when the document changes together with it. */
    private inline fun move(isLook: Boolean, request: () -> Unit) {
        rest()
        isLooking = isLook
        request()
    }

    /** Adds a bookmark, or removes those that are shown. Without a move in between, a further call brings these back. */
    fun toggleBookmark() {
        val shown = shownBookmarks
        val restore = restore
        this.restore = null
        when {
            shown.isNotEmpty() -> this.restore = library.removeBookmarks(shown)
            restore != null -> restore()
            else -> addBookmark()
        }
    }

    private fun addBookmark() {
        val position = state.position
        library.addBookmark(workId, book.text.placeAt(position), book.book.document.excerptAt(position))
    }

    private fun savePlace() = library.saveProgress(workId, book.text.placeAt(position), book.text.length)
}
