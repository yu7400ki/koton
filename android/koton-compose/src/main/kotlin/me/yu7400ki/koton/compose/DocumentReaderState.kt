package me.yu7400ki.koton.compose

import android.util.Log
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withContext
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.KotonException
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextHit
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.pager.MoveCause

/**
 * Remembers a state that is restored with the activity. A change of [key] starts again at [initialPosition].
 * Changes of [initialPosition] alone have no effect.
 *
 * A state that was saved with another [key] is not restored.
 *
 * The text can come later. While the document of the reader has no blocks, the state waits with [initialPosition] and
 * reports no stop. Take [key] and the document from the same value, because a [key] that changes before the document
 * makes [initialPosition] a place in the document before:
 *
 * ```
 * // The chapter has an id, a document, and the position that the app saved for it.
 * val state = rememberDocumentReaderState(chapter.id, chapter.position)
 * DocumentReader(chapter.document, font, state = state)
 * ```
 *
 * [DocumentReaderState.settled] gives the position to save for the next start of the app. An app that keeps a position
 * itself, such as the one to go back to after a jump, can put it into `rememberSaveable`. With the id of the chapter as
 * an input, it belongs to that chapter:
 *
 * ```
 * var before by rememberSaveable(chapter.id) { mutableStateOf<TextPosition?>(null) }
 * ```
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
 * A document without blocks stands for a text that is not there yet. While the reader shows it, [position] and [isAtEnd]
 * are the place to show in the text, and [settled] does not change.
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
    private class Shown(val request: LayoutRequest, val layout: DocumentLayout?, val text: MovableText) {
        val hasText: Boolean get() = request.conditions.hasText
    }

    /**
     * The place that was known last. The user can have moved the text since. While the document has no blocks, it is the
     * place to show in the one with the text, which nothing on the reader changes.
     */
    private var lastPlace by mutableStateOf(Place(initialPosition, isInitiallyAtEnd))

    /** The message of the failure that was logged last, which is not logged again before a layout succeeds. */
    private var logged: String? = null

    /** The place that was last asked for, as it was before the shown document corrected it, for a short time. */
    private var requested: Place? by mutableStateOf(null)

    /** Whether the place that was last asked for has had no stop in the document that the reader shows or waits for. */
    private var isRequestOpen = false

    /** The document of [settled]. */
    private var documentOfStop: Document? = null

    /** What the app and the screen ask for. One that shows the same as the one before it is no change. */
    private var input: ReaderInput? by mutableStateOf(null)

    /** The [input] with the latest policy. */
    private var latestInput: ReaderInput? = null
    private var shown: Shown? by mutableStateOf(null)

    private val place: Place
        get() = shown?.takeIf { it.hasText }?.text?.placeAfter(lastPlace) ?: lastPlace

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
     * was last requested. A turn changes it when its target is decided, a scroll while it moves, and a new layout keeps
     * it.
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
        get() = shown?.text?.isEndVisible == true

    /**
     * Where the text rests, or null before it is shown. It changes once after each move, also when the move leads to
     * the same place.
     *
     * The first stop after [requestScrollTo], [requestScrollToStop], or [requestScrollToEnd] is a [MoveCause.Jump]. When
     * the text is on the screen, it is there before the function returns. At other times, it can come as late as the text
     * is shown, which can be a frame after [status] has become [ReaderStatus.Ready].
     *
     * A [requestScrollTo] or [requestScrollToEnd] can have two stops with that cause, when another document comes together
     * with it, or after it while the reader is not on the screen. If the document before was shown, the first stop is at
     * the nearest place in it. The other one is in the other document.
     */
    public var settled: ReaderStop? by mutableStateOf(null)
        private set

    /** Whether a decided turn is moving, or the text scrolls. */
    public val isMoving: Boolean
        get() = shown?.text?.isMoving == true

    /** The stops of a slider through the text, or null until the text is laid out. */
    public val progress: ReadingProgress?
        get() = shown?.text?.progress

    /** What to lay the text out for, or null while the text on the reader has the latest conditions. */
    private val wanted: LayoutRequest?
        get() = input?.takeUnless { it.isSubstituted || failure != null }
            ?.request
            ?.takeIf { it.conditions != shown?.request?.conditions }

    /**
     * Shows [position] without a motion. Before the text is laid out, the request waits for the layout. Together with
     * another document for the reader, it is a position in that document.
     *
     * It ends a turn or a scroll. The stop of the request in [settled] is a [MoveCause.Jump].
     */
    public fun requestScrollTo(position: TextPosition) {
        moveTo(Place(position))
    }

    /**
     * Shows [stop] of [progress] without a motion. The stop that is shown keeps the position. A number outside of the
     * stops becomes the nearest one. Before the text is laid out, it does nothing.
     */
    public fun requestScrollToStop(stop: Int) {
        val text = shown?.takeIf { it.hasText }?.text ?: return
        follow()
        requested = null
        isRequestOpen = true
        // The pages report a move while they make it.
        lastPlace = text.placeOfStop(stop, lastPlace)
        text.showStop(stop, lastPlace)
        follow()
    }

    /**
     * Shows the content after the text without a motion. With [fillsScreen], the content covers the whole
     * viewport until the user moves away. On pages, it always does.
     *
     * Before the text is laid out, the request waits for the layout. In a reader without content after the text, it
     * shows the last page or the last lines.
     */
    public fun requestScrollToEnd(fillsScreen: Boolean = false) {
        moveTo(Place(position, isAtEnd = true, endFillsScreen = fillsScreen))
    }

    /**
     * Moves by a page or by a screen of whole lines. Returns false when there is nothing to move to.
     *
     * It returns when the motion has ended. A cancellation of the caller leaves the text moving.
     */
    public suspend fun moveForward(): Boolean = move(forward = true)

    /**
     * Moves back by a page or by a screen of whole lines. Returns false when there is nothing to move to.
     *
     * It returns when the motion has ended. A cancellation of the caller leaves the text moving.
     */
    public suspend fun moveBackward(): Boolean = move(forward = false)

    /**
     * Ends a moving turn, or a motion of [moveForward] or [moveBackward], at its target.
     *
     * After the reader has left the screen, it brings [settled] to the place that the reader showed last.
     */
    public fun settleNow() {
        shown?.text?.settleNow()
        follow()
    }

    /** Gives the keyboard focus to the text. */
    public fun requestFocus() {
        shown?.text?.requestFocus()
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
        val text = shown?.text?.visibleText() ?: return null
        val inPage = point - text.origin
        return text.layout.hitTest(text.layout.lines[text.lines.first].page, inPage.x, inPage.y)
    }

    /**
     * Returns the rectangles on the reader of the characters of [range] that are shown, in the order of the text.
     *
     * They are in pixels from the top left corner of the reader. During a turn, they are those on the page that the
     * turn moves to.
     */
    public fun rects(range: PositionRange): List<Rect> = shown?.text?.visibleText()?.rects(range).orEmpty()

    /**
     * Where the origin of [layout] is on the reader in pixels, or null when no text is shown. During a turn, it is that
     * of the page that the turn moves to.
     *
     * It changes in every frame of a scroll. Read it while drawing or placing, as in `Modifier.drawBehind`, which then
     * runs again by itself. A composition that reads it runs again in every frame as well.
     */
    public val layoutOrigin: Offset?
        get() = shown?.text?.layoutOrigin

    /** The text on the reader, or null before it is shown. */
    internal val shownText: MovableText?
        get() = shown?.text

    /** The page of [layout] on the reader, or null when no line is shown. */
    internal val shownPage: Int?
        get() = shown?.text?.visibleText()?.run { layout.lines[lines.first].page }

    /** The distance between the starts of two columns of a page of [layout], or 0 without columns. */
    internal val columnDistance: Float
        get() = shown?.request?.columnDistance ?: 0f

    /** The part of the reader that nothing covers at rest, or null before the text is shown. */
    internal val clearArea: Rect?
        get() = shown?.text?.clearArea

    /** What plain text stands in for, or null when it does not. */
    internal val substituted: LayoutRequest?
        get() = shown?.takeIf { it.layout == null }?.request

    /** The size of the reader and its content insets. It is empty before the reader is on the screen. */
    internal val area: ReaderArea
        get() = input?.area ?: ReaderArea(0, 0)

    private suspend fun move(forward: Boolean): Boolean {
        val text = shown?.text ?: return false
        return try {
            text.move(forward)
        } finally {
            follow()
        }
    }

    /** Turns to the next page or to the one before, as the user does. */
    internal suspend fun turn(forward: Boolean) {
        move(forward)
    }

    /** Moves as far as [line] of [layout] needs to be on the reader, as the user does. */
    internal suspend fun bringIntoView(line: Int) {
        try {
            shown?.text?.bringIntoView(line)
        } finally {
            follow()
        }
    }

    private fun moveTo(place: Place) {
        follow()
        // A caller that waits for a turn can go on while the text moves, and ask for another place.
        requested = place
        isRequestOpen = true
        lastPlace = shown?.run { place.within(request.conditions) } ?: place
        shown?.run { text.show(lastPlace.within(request.conditions.document)) }
        follow()
    }

    /** Takes over the moves of the user, and reports where the text rests. */
    private fun follow() {
        val shown = shown?.takeIf { it.hasText } ?: return
        val place = shown.text.placeAfter(lastPlace)
        if (place != lastPlace) requested = null
        lastPlace = place
        val document = shown.request.conditions.document
        val causeOfShowing =
            when {
                isRequestOpen -> MoveCause.Jump
                settled == null -> MoveCause.Restore
                else -> MoveCause.Relayout
            }
        val before = settled?.takeIf { documentOfStop?.hasSameContentAs(document) == true }
        settled = shown.text.takeStop(place, before, causeOfShowing) ?: return
        documentOfStop = document
        isRequestOpen = false
    }

    /** Follows the text on the reader until it is cancelled. */
    internal suspend fun followText() {
        snapshotFlow { shown?.text?.run { listOf(this, lastRest, placeAfter(lastPlace)) } }.collect { follow() }
    }

    /** Forgets each [requested] place when a document can no longer come together with it, until it is cancelled. */
    internal suspend fun forgetRequests() {
        forgetAfterNextFrame({ requested }) { requested = null }
    }

    /** Returns the text to show for [document], or null when it is not ready or belongs to another one. */
    internal fun textOf(document: Document): MovableText? =
        shown?.takeIf { it.request.conditions.document.hasSameContentAs(document) }?.text

    /** Follows a change of what the app and the screen ask for. */
    internal fun update(input: ReaderInput) {
        val before = this.input
        latestInput = input
        if (before?.showsTheSameAs(input) == true) return
        this.input = input
        val conditions = input.request.conditions
        val hasSameContent = before?.document?.hasSameContentAs(input.document) ?: true
        if (!hasSameContent) {
            settleNow()
            isRequestOpen = isRequestOpen || requested != null
            lastPlace = (requested ?: lastPlace).within(conditions)
        }
        when (changeOf(before?.request?.conditions, conditions, hasSameContent, hasFailed = failure != null)) {
            Change.StartOver -> {
                shown = null
                failure = null
            }

            Change.KeepText, Change.None -> {
                // The same layout can have another place on the reader.
                shown = shown?.let {
                    val request = if (it.request.conditions == conditions) input.request else it.request
                    it.text.placeOn(request.on(input))
                    if (request == it.request) it else Shown(request, it.layout, it.text)
                }
            }
        }
        if (input.isSubstituted) {
            lastPlace = lastPlace.within(conditions)
            val text =
                shown?.text ?: PagedText(key, null, lastPlace.within(input.document), input.request.on(input))
            shown = Shown(input.request, null, text)
        }
    }

    private fun LayoutRequest.on(input: ReaderInput) = TextScreen(left, top, input.area, input.density)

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
            // The composition of a test can go on in the thread of the layout.
            withContext(Dispatchers.Main.immediate) { finish(request, result) }
        }
    }

    /** Shows the [result] of the layout for [finished], unless it is of no more use. */
    private fun finish(finished: LayoutRequest, result: Result<DocumentLayout>) {
        val input = latestInput ?: return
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
                logged = null
                lastPlace = lastPlace.within(finished.conditions)
                shown = Shown(latestInFinishedSize, it, textOf(it, latestInFinishedSize, input))
            }.onFailure {
                shown = null
                failure = (it as KotonException).also(::log)
            }
    }

    private fun log(failure: KotonException) {
        // The message of an internal error can have a part of the text.
        val detail = failure.message.takeUnless { failure.reason == KotonException.Reason.Internal }
        val message = listOfNotNull("The text has no layout: ${failure.reason}", detail).joinToString(". ")
        if (message != logged) Log.e("koton", message)
        logged = message
    }

    /** Returns the text that shows [layout]. Scrolled text stays the same one, so that a scroll goes on. */
    private fun textOf(layout: DocumentLayout, request: LayoutRequest, input: ReaderInput): MovableText {
        val screen = request.on(input)
        val place = lastPlace.within(request.conditions.document)
        if (request.conditions.mode != ReaderMode.HorizontalScroll) return PagedText(key, layout, place, screen)
        val before = shown?.text as? ScrolledText ?: return ScrolledText(layout, place, screen)
        before.placeOn(screen)
        before.replaceLayout(layout)
        return before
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
                listOf(state.key, place.position.toSaved(), place.isAtEnd, place.endFillsScreen)
            },
            restore = { (key, savedPosition, isAtEnd, endFillsScreen) ->
                if (acceptsKey(key as String)) {
                    val position = positionOf(savedPosition)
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

/**
 * Calls [forget] after the frame that shows what the app has set together with each new [request], until it is
 * cancelled. Another document comes to the reader only in that frame.
 */
internal suspend fun forgetAfterNextFrame(request: () -> Any?, forget: () -> Unit) {
    snapshotFlow(request).filterNotNull().collectLatest {
        repeat(2) { withFrameNanos {} }
        forget()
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

private fun Document.hasSameContentAs(other: Document): Boolean = this === other || contentKey == other.contentKey

/** Returns this place with a position that the document of [conditions] has, or this place while that has no text. */
private fun Place.within(conditions: Conditions): Place = if (conditions.hasText) within(conditions.document) else this

/** Returns this place with a position that [document] has. */
private fun Place.within(document: Document): Place = copy(position = document.nearest(position))

/** Returns the position in this document that [position] stands for. */
internal fun Document.nearest(position: TextPosition): TextPosition {
    val note = position.note
    val blocks = blocksIn(note) ?: return end
    val isInBlock = position.block in blocks.indices
    val block = if (isInBlock) position.block else maxOf(blocks.lastIndex, 0)
    val offset = if (isInBlock) position.offset else Int.MAX_VALUE
    val before = PositionRange(TextPosition(block, 0, note), TextPosition(block, offset, note))
    return TextPosition(block, text(before).length, note)
}

/** Returns the blocks of the body, or those of [note]. Returns null for a note that this document lacks. */
internal fun Document.blocksIn(note: Int?): List<Block>? = if (note == null) blocks else notes.getOrNull(note)?.blocks

/** Returns this position as a value that can be saved, which [positionOf] turns back. */
internal fun TextPosition.toSaved(): List<Int?> = arrayListOf(block, offset, note)

internal fun positionOf(saved: Any?): TextPosition {
    val (block, offset, note) = (saved as List<*>).map { it as Int? }
    return TextPosition(checkNotNull(block), checkNotNull(offset), note)
}
