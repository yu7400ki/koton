package me.yu7400ki.koton.compose

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.KotonException
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextHit
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.WritingMode
import me.yu7400ki.koton.pager.MoveCause

/**
 * Remembers a state that is restored with the activity. A change of [key] starts again at [initialPosition].
 * Changes of [initialPosition] alone have no effect.
 *
 * A state that was saved with another [key] is not restored.
 *
 * @param key what tells the document from other documents, such as the id of the chapter.
 * @param initialPosition the place to show first. The default is the start of the text.
 * @param isInitiallyAtEnd whether to show the content after the text first instead. The default is false.
 */
@Composable
public fun rememberDocumentReaderState(
    key: String,
    initialPosition: TextPosition = TextPosition.Start,
    isInitiallyAtEnd: Boolean = false
): DocumentReaderState = rememberSaveable(key, saver = DocumentReaderState.saver { it == key }) {
    DocumentReaderState(key, initialPosition, isInitiallyAtEnd)
}

/**
 * The place in a document that a reader shows, and the functions that move it.
 *
 * One state belongs to the document of one [key] and to one reader at a time. Call its functions on the main thread.
 *
 * @param key what tells the document from other documents, such as the id of the chapter.
 * @param initialPosition the place to show first. The default is the start of the text.
 * @param isInitiallyAtEnd whether to show the content after the text first instead. The default is false.
 */
@Stable
public class DocumentReaderState(
    key: String,
    initialPosition: TextPosition = TextPosition.Start,
    isInitiallyAtEnd: Boolean = false
) {
    /** A layout on the reader, or the text without a layout, at the place of [request]. */
    private class Shown(val request: LayoutRequest, val layout: DocumentLayout?, val pages: PagedText?)

    /** The place that was known last. The user can have turned pages since. */
    private var lastPlace by mutableStateOf(Place(initialPosition, isInitiallyAtEnd))
    private var input: ReaderInput? by mutableStateOf(null)
    private var shown: Shown? by mutableStateOf(null)

    private val place: Place
        get() = shown?.pages?.placeAfter(lastPlace) ?: lastPlace

    /** What tells the document of this state from other documents. It is saved with the state. */
    public val key: String = key

    /** Whether the text can be read, or why not. */
    public val status: ReaderStatus
        get() {
            val shown = shown
            return when {
                failure != null -> ReaderStatus.Failed
                shown == null -> ReaderStatus.Loading
                shown.layout == null -> ReaderStatus.Substituted
                shown.layout.isBlank -> ReaderStatus.Blank
                else -> ReaderStatus.Ready
            }
        }

    /** Why the text cannot be shown. It is not null while the status is [ReaderStatus.Failed]. */
    public var failure: KotonException? by mutableStateOf(null)
        private set

    /** The layout that is shown, or null when there is none. */
    public val layout: DocumentLayout?
        get() = shown?.layout

    /**
     * The place that is read. It is the start of the page or line that the user last moved to, or the place that
     * was last requested. A turn changes it when its target is decided, and a new layout keeps it.
     *
     * The content after the text has no position, and a move to it leaves this one as it is.
     */
    public val position: TextPosition
        get() = place.position

    /** Whether the user is in the content after the text, or a decided turn moves to it. */
    public val isAtEnd: Boolean
        get() = place.isAtEnd

    /** Whether a part of the content after the text is on the screen. */
    public val isEndVisible: Boolean
        get() = shown?.pages?.isEndVisible == true

    /**
     * Where the text rests, or null before it is shown. It changes once after each move, also when the move leads to
     * the same place.
     */
    public var settled: ReaderStop? by mutableStateOf(null)
        private set

    /** Whether a decided turn is moving, or the user scrolls the text. */
    public val isMoving: Boolean
        get() = shown?.pages?.pager?.isTurning == true

    /** The stops of a slider through the text, or null until the text is laid out. */
    public val progress: ReadingProgress?
        get() = shown?.pages?.progress

    /** What to lay the text out for, or null while the text on the reader has the latest conditions. */
    private val wanted: LayoutRequest?
        get() = input?.takeUnless { it.isSubstituted || failure != null }
            ?.request
            ?.takeIf { it.conditions != shown?.request?.conditions }

    /**
     * Shows [position] without a motion. Before the text is laid out, the request waits for the layout.
     *
     * It ends a turn, and [settled] becomes a [MoveCause.Jump].
     */
    public fun requestScrollTo(position: TextPosition) {
        moveTo(Place(position))
    }

    /**
     * Shows [stop] of [progress] without a motion. The stop that is shown keeps the position. A number outside of the
     * stops becomes the nearest one. Before the text is laid out, it does nothing.
     */
    public fun requestScrollToStop(stop: Int) {
        val pages = shown?.pages ?: return
        moveTo(Place(pages.positionOn(pages.progress.nearest(stop), position)))
    }

    /**
     * Shows the content after the text without a motion. With [fillsScreen], the content covers the whole
     * viewport until the user moves away. On pages, it always does.
     *
     * Before the text is laid out, the request waits for the layout. In a reader without content after the text, it
     * shows the last page.
     */
    public fun requestScrollToEnd(fillsScreen: Boolean = false) {
        moveTo(Place(position, isAtEnd = true, endFillsScreen = fillsScreen))
    }

    /**
     * Moves by a page or by a screen of whole lines. Returns false when there is nothing to move to.
     *
     * It returns when the motion has ended. A cancellation of the caller leaves the text moving.
     */
    public suspend fun moveForward(): Boolean = turn(forward = true)

    /**
     * Moves back by a page or by a screen of whole lines. Returns false when there is nothing to move to.
     *
     * It returns when the motion has ended. A cancellation of the caller leaves the text moving.
     */
    public suspend fun moveBackward(): Boolean = turn(forward = false)

    /** Ends a moving turn at its target. */
    public fun settleNow() {
        shown?.pages?.pager?.settleNow()
        follow()
    }

    /** Gives the keyboard focus to the text. */
    public fun requestFocus() {
        shown?.pages?.pager?.requestFocus()
    }

    /** Loads the font and lays the text out again after a failure. */
    public fun retry() {
        failure = null
    }

    /**
     * Returns the position nearest to [point] of the reader, or null when no line is shown.
     *
     * [point] is in pixels from the top left corner of the reader. During a turn, it is a point of the page that the
     * turn moves to.
     */
    public fun hitTest(point: Offset): TextHit? {
        val page = shownPage() ?: return null
        val inPage = point - page.origin
        return page.layout.hitTest(page.index, inPage.x, inPage.y)
    }

    /**
     * Returns the rectangles on the reader of the characters of [range] that are shown, in the order of the text.
     *
     * They are in pixels from the top left corner of the reader. During a turn, they are those on the page that the
     * turn moves to.
     */
    public fun rects(range: PositionRange): List<Rect> {
        val page = shownPage() ?: return emptyList()
        return page.layout.rects(range).filter { it.page == page.index }.map {
            Rect(it.rect.left, it.rect.top, it.rect.right, it.rect.bottom).translate(page.origin)
        }
    }

    /** A page of [layout], whose origin is at [origin] on the reader. */
    private class ShownPage(val layout: DocumentLayout, val index: Int, val origin: Offset)

    private fun shownPage(): ShownPage? {
        val shown = shown ?: return null
        val layout = shown.layout?.takeUnless { it.isBlank } ?: return null
        val pager = shown.pages?.pager?.takeUnless { it.isAtEnd } ?: return null
        val request = shown.request
        val isVertical = layout.frame.writingMode == WritingMode.VerticalRl
        // The annotations of the first horizontal line are above the characters, and inside of the page.
        val top = if (isVertical) request.top else request.top - layout.metrics.annotationBand
        return ShownPage(layout, pager.currentPage, Offset(request.left, top))
    }

    private suspend fun turn(forward: Boolean): Boolean {
        val pager = shown?.pages?.pager ?: return false
        return try {
            if (forward) pager.turnForward() else pager.turnBackward()
        } finally {
            follow()
        }
    }

    private fun moveTo(place: Place) {
        follow()
        lastPlace = shown?.request?.run { place.within(conditions.document) } ?: place
        shown?.pages?.show(lastPlace)
        follow()
    }

    /** Takes over the turns of the user, and reports where the pages rest. */
    private fun follow() {
        val pages = shown?.pages ?: return
        val place = pages.placeAfter(lastPlace)
        lastPlace = place
        val stop = pages.pager.settled ?: return
        if (stop === pages.lastStop) return
        pages.lastStop = stop
        val before = settled
        val cause =
            when (stop.cause) {
                MoveCause.User, MoveCause.Jump -> stop.cause
                MoveCause.Relayout, MoveCause.Restore -> if (before == null) MoveCause.Restore else MoveCause.Relayout
            }
        val isMove = cause == MoveCause.User || cause == MoveCause.Jump
        val position = if (stop.isAtEnd) place.position else pages.positionOn(stop.page, place.position)
        settled =
            ReaderStop(
                position = position,
                cause = cause,
                isForward =
                    isMove && before != null && Place(position, stop.isAtEnd).isAfter(before.position, before.isAtEnd),
                percent = pages.percentAt(stop),
                isTextEndShown = pages.isTextEndShownAt(stop),
                isAtEnd = stop.isAtEnd
            )
    }

    /** Follows the pages on the reader until it is cancelled. */
    internal suspend fun followPages() {
        snapshotFlow { shown?.pages?.pager?.run { listOf(this, settled, currentPage, isAtEnd) } }.collect { follow() }
    }

    /** Returns the pages to show for [document], or null when they are not ready or belong to another text. */
    internal fun pagesOf(document: Document): PagedText? =
        shown?.takeIf { it.request.conditions.document.hasSameContentAs(document) }?.pages

    /** Follows a change of what the app and the screen ask for. */
    internal fun update(input: ReaderInput) {
        val before = this.input
        if (before === input) return
        this.input = input
        val conditions = input.request.conditions
        val hasSameContent = before?.document?.hasSameContentAs(input.document) ?: true
        if (!hasSameContent) {
            settleNow()
            lastPlace = lastPlace.within(input.document)
        }
        when (changeOf(before?.request?.conditions, conditions, hasSameContent, hasFailed = failure != null)) {
            Change.StartOver -> {
                shown = null
                failure = null
            }

            Change.KeepText, Change.None -> {
                // The same layout can have another place on the reader.
                shown = shown?.let { if (it.request.conditions == conditions) it.at(input.request) else it }
            }
        }
        if (input.isSubstituted) {
            lastPlace = lastPlace.within(input.document)
            shown = Shown(input.request, null, shown?.pages ?: PagedText(key, null, lastPlace))
        }
    }

    private fun Shown.at(request: LayoutRequest) = Shown(request, layout, pages)

    /** Lays the text out with [typesetter] whenever the conditions change, until it is cancelled. */
    internal suspend fun layOut(typesetter: Typesetter) {
        while (true) {
            snapshotFlow { wanted }.filterNotNull().first()
            val request = wanted ?: continue
            val result =
                try {
                    Result.success(typesetter.layOut(request.conditions))
                } catch (e: KotonException) {
                    Result.failure(e)
                }
            finish(request, result)
        }
    }

    /** Shows the [result] of the layout for [finished], unless it is of no more use. */
    private fun finish(finished: LayoutRequest, result: Result<DocumentLayout>) {
        val input = input ?: return
        val latestInFinishedSize = input.requestWith(finished.fontSize)
        val outcome =
            outcomeOf(
                shown = shown?.request?.conditions,
                finished = finished.conditions,
                latest = input.request.conditions,
                latestInFinishedSize = latestInFinishedSize.conditions,
                succeeded = result.isSuccess
            )
        if (outcome == Outcome.Discard) return
        // A turn that is moving has decided its target, which the new layout shows.
        settleNow()
        result
            .onSuccess {
                lastPlace = lastPlace.within(finished.conditions.document)
                val pages = if (finished.conditions.mode.hasPages) PagedText(key, it, lastPlace) else null
                shown = Shown(latestInFinishedSize, it, pages)
            }.onFailure {
                shown = null
                failure = it as KotonException
            }
    }

    /** Functions that make a [DocumentReaderState]. */
    public companion object {
        /**
         * Saves the key and the place of a [DocumentReaderState]. During a turn, the place is the target of the turn.
         *
         * Compare the [DocumentReaderState.key] of the restored state with the key of the document, as
         * [rememberDocumentReaderState] does.
         */
        public val Saver: Saver<DocumentReaderState, Any> = saver { true }

        /** Restores nothing when the saved key does not pass [acceptsKey]. */
        internal fun saver(acceptsKey: (String) -> Boolean): Saver<DocumentReaderState, Any> = listSaver(
            save = { state ->
                val place = state.place
                listOf(
                    state.key,
                    place.position.block,
                    place.position.offset,
                    place.isAtEnd,
                    place.endFillsScreen
                )
            },
            restore = { (key, block, offset, isAtEnd, endFillsScreen) ->
                if (acceptsKey(key as String)) {
                    val position = TextPosition(block as Int, offset as Int)
                    DocumentReaderState(key, position).apply {
                        lastPlace = Place(position, isAtEnd as Boolean, endFillsScreen as Boolean)
                    }
                } else {
                    null
                }
            }
        )
    }
}

/** What a reader can show of its document. */
public enum class ReaderStatus {
    /** No layout of the document is ready. */
    Loading,

    /** The text is shown. */
    Ready,

    /** The document has nothing to draw. */
    Blank,

    /** The font or the layout failed. */
    Failed,

    /** Plain text stands in for the layout, in a preview or a test without the native library. */
    Substituted
}

private val ReaderMode.hasPages: Boolean get() = this != ReaderMode.HorizontalScroll

private fun Document.hasSameContentAs(other: Document): Boolean = this === other || contentKey == other.contentKey

/** Returns this place with a position that [document] has. */
private fun Place.within(document: Document): Place = copy(position = document.nearest(position))

/** Returns the position in this document that [position] stands for. */
private fun Document.nearest(position: TextPosition): TextPosition {
    if (position.block !in blocks.indices) return end
    val start = TextPosition(position.block, 0)
    return TextPosition(position.block, text(PositionRange(start, position)).length)
}
