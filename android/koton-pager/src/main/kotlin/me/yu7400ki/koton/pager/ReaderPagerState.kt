package me.yu7400ki.koton.pager

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CompletableDeferred

/**
 * Remembers a state that is restored with the activity. A change of [key] starts again at [initialPage].
 *
 * A state that was saved with another [key] is not restored. A change of [initialPage] or [isInitiallyAtEnd] alone
 * moves nothing.
 *
 * @param key what tells the pages from other pages, such as the id of the chapter.
 * @param initialPage the page to show first. The default is the first page. It can be given before the pages are
 * known: while there are none, it waits for them. A page outside of them becomes the nearest one.
 * @param isInitiallyAtEnd whether to show the content after the last page first instead. The default is false.
 * @param pageCount returns the number of pages. The pager follows the snapshot state that it reads.
 */
@Composable
public fun rememberReaderPagerState(
    key: String,
    initialPage: Int = 0,
    isInitiallyAtEnd: Boolean = false,
    pageCount: () -> Int
): ReaderPagerState {
    // The state of an earlier key keeps the number of pages of that key.
    val currentPageCount = remember(key) { mutableStateOf(pageCount) }
    currentPageCount.value = pageCount
    val count = { currentPageCount.value() }
    return rememberSaveable(key, saver = ReaderPagerState.saver(count) { it == key }) {
        ReaderPagerState(key, initialPage, isInitiallyAtEnd, count)
    }
}

/**
 * The place in the pages of a [ReaderPager], and the functions that move it.
 *
 * One state belongs to the pages of one [key] and to one [ReaderPager] at a time. Its functions work before the
 * pages are shown too: they choose the place that is shown first. Call them on the main thread.
 *
 * @param key what tells the pages from other pages, such as the id of the chapter.
 * @param initialPage the page to show first. The default is the first page. It can be given before the pages are
 * known: while there are none, it waits for them. A page outside of them becomes the nearest one.
 * @param isInitiallyAtEnd whether to show the content after the last page first instead. The default is false.
 * @param pageCount returns the number of pages. The pager follows the snapshot state that it reads.
 */
@Stable
public class ReaderPagerState(
    key: String,
    initialPage: Int = 0,
    isInitiallyAtEnd: Boolean = false,
    pageCount: () -> Int
) {
    /** A turn that was decided and has not arrived yet. */
    private class Turn {
        val done = CompletableDeferred<Unit>()
    }

    /** A drag that began at [start], after a turn to the index [from]. */
    private class Drag(val from: Int, val start: Float)

    private val countPages = pageCount

    /** The place of [currentPage]. While there are no pages, it waits for them. */
    private var place by mutableStateOf(Place(initialPage.coerceAtLeast(0), isInitiallyAtEnd))
    private var settledPlace by mutableStateOf(place)
    private var turn: Turn? by mutableStateOf(null)

    /** Whether there is content after the last page, or null before the pages are shown. */
    private var hasEnd: Boolean? by mutableStateOf(null)

    private var motion: PageMotion? = null
    private var drag: Drag? = null

    /** Whether the place that was last requested has had no stop. */
    private var isRequestOpen = false

    /** What the pager was last told to show, or null while it has nothing to show, and the index of it there. */
    private var shown: Place? = null
    private var shownIndex = 0

    /** What tells the pages of this state from other pages. It is saved with the state. */
    public val key: String = key

    /** The number of pages, without the content after the last one. */
    public val pageCount: Int
        get() = countPages().coerceAtLeast(0)

    /**
     * The page that is shown or that a decided turn moves to. It is from 0 to [pageCount] - 1, and stays the last page
     * while [isAtEnd]. Without pages, it is the page to show as soon as there are pages: the initial page, or the one
     * that was requested or shown last.
     *
     * It does not change while a finger drags the pages.
     */
    public val currentPage: Int
        get() = place.within(pageCount, hasEnd).page

    /**
     * The page at which the last finished turn rested, in the same range as [currentPage]. A turn that is still
     * moving does not change it. Without pages, it is the same as [currentPage], so an app can save it at any time.
     */
    public val settledPage: Int
        get() = settledPlace.within(pageCount, hasEnd).page

    /**
     * Whether the content after the last page is shown, or a decided turn moves to it. Without pages, it is whether
     * that content is the place to show as soon as there are pages. In a pager without such content, it is false.
     */
    public val isAtEnd: Boolean
        get() = place.within(pageCount, hasEnd).isAtEnd && hasEnd != false

    /**
     * Where the pages rest, or null before they are shown. It changes once after each move, also when the move leads
     * to the same place. A drag that goes back to its page is no move. Without pages, it does not change.
     *
     * The first stop after [requestScrollToPage] or [requestScrollToEnd] is a [MoveCause.Jump]. When the pages are on the
     * screen, it is there before the function returns. At other times, it can come as late as the pages are shown.
     */
    public var settled: PagerStop? by mutableStateOf(null)
        private set

    /** Whether a decided turn is moving. It is false while a finger drags the pages. */
    public val isTurning: Boolean
        get() = turn != null

    /** The number of pages in the pager, in which the content after the last page is a page of its own. */
    internal val indexCount: Int
        get() = pageCount.let { if (it > 0 && hasEnd == true) it + 1 else it }

    /**
     * Shows [page] without a motion. It ends a turn or a drag. The stop of the request in [settled] is a
     * [MoveCause.Jump].
     *
     * A page outside of the pages becomes the nearest one. Without pages, [page] is shown as soon as there are pages.
     */
    public fun requestScrollToPage(page: Int) {
        jump(Place(page.coerceAtLeast(0), isAtEnd = false))
    }

    /**
     * Shows the content after the last page without a motion. It ends a turn or a drag. The stop of the request in
     * [settled] is a [MoveCause.Jump]. Without such content, it shows the last page.
     */
    public fun requestScrollToEnd() {
        jump(Place(currentPage, isAtEnd = true))
    }

    /**
     * Turns to the next page, or from the last page to the content after it. Returns false when there is none.
     *
     * It returns when the turn has ended. A cancellation of the caller leaves the turn moving. During another turn, it
     * goes on from the page of that turn. While the pages are not on the screen, it turns without a motion.
     */
    public suspend fun turnForward(): Boolean = turnAndWait(forward = true)

    /**
     * Turns to the page before, or from the content after the last page to that page. Returns false when there is none.
     *
     * It returns when the turn has ended. A cancellation of the caller leaves the turn moving. During another turn, it
     * goes on from the page of that turn. While the pages are not on the screen, it turns without a motion.
     */
    public suspend fun turnBackward(): Boolean = turnAndWait(forward = false)

    /** Ends a moving turn at its target. It does nothing when no turn is moving. */
    public fun settleNow() {
        if (isTurning) finishTurn { motion?.show(shownIndex) }
    }

    /**
     * Gives the keyboard focus to the pages, so that all of the keys turn pages. Call it after hiding controls that
     * had the focus. It does nothing while the pages are not on the screen, which take the focus when they appear.
     */
    public fun requestFocus() {
        motion?.requestFocus()
    }

    private suspend fun turnAndWait(forward: Boolean): Boolean {
        val turn = startTurn(forward) ?: return false
        turn.done.await()
        return true
    }

    internal fun canTurn(forward: Boolean): Boolean = indexAfterTurn(forward) in 0 until indexCount

    /** Turns by one page from the page of [currentPage], if there is one. */
    internal fun turn(forward: Boolean) {
        startTurn(forward)
    }

    private fun startTurn(forward: Boolean): Turn? {
        if (!canTurn(forward)) return null
        val index = indexAfterTurn(forward)
        drag = null
        val turn = Turn()
        finishTurn { start(turn, index, velocity = 0f) }
        return turn
    }

    private fun indexAfterTurn(forward: Boolean): Int {
        val index = pageCount.let { place.within(it, hasEnd).indexIn(it) }
        return if (forward) index + 1 else index - 1
    }

    /** Records the place where a drag begins. */
    internal fun onDragStarted() {
        val motion = motion ?: return
        finishTurn {}
        // The callers that wait for the turn have gone on by now, and the drag begins where they have moved to.
        drag = Drag(from = shownIndex, start = motion.position)
    }

    /**
     * Turns to the page that a drag chose, given its [velocity] in pixels per second toward later pages. A drag that
     * was not [released] by the finger goes back to its page.
     */
    internal fun onDragStopped(velocity: Float, released: Boolean) {
        val motion = motion ?: return
        val drag = drag ?: return
        this.drag = null
        if (indexCount == 0) return
        val index =
            if (released) {
                pageAfterDrag(drag.from, drag.start, motion.position, velocity, motion.flingVelocity)
                    .coerceIn(0, indexCount - 1)
            } else {
                drag.from
            }
        if (index == shownIndex) {
            motion.move(index, velocity) {}
        } else {
            start(Turn(), index, velocity)
        }
    }

    private fun start(turn: Turn, index: Int, velocity: Float) {
        this.turn = turn
        change(placeAt(index, pageCount))
        val motion = motion
        if (motion == null) arrive(turn) else motion.move(index, velocity) { arrive(turn) }
    }

    /** Reports the place of [turn] as reached, unless the turn has ended already. */
    private fun arrive(turn: Turn) {
        if (this.turn === turn) finishTurn {}
    }

    /** Reports the place of a moving turn as reached, and goes on as [endTurn] does. */
    private inline fun finishTurn(next: () -> Unit) {
        val wasTurning = isTurning
        endTurn {
            if (wasTurning) settle(MoveCause.User)
            next()
        }
    }

    /**
     * Forgets a moving turn without reporting its place, and calls [next]. The callers that wait for the turn go on after
     * that, because they can do so at once, and read the place or move it.
     */
    private inline fun endTurn(next: () -> Unit) {
        val ended = turn
        turn = null
        next()
        ended?.done?.complete(Unit)
    }

    private fun jump(place: Place) {
        endTurn {
            drag = null
            isRequestOpen = true
            change(place)
            settle(MoveCause.Jump)
            if (shown != null) motion?.show(shownIndex)
        }
    }

    /** Changes the place to the nearest one that can be shown. */
    private fun change(place: Place) {
        val count = pageCount
        val nearest = place.within(count, hasEnd)
        this.place = nearest
        shown = nearest.takeIf { count > 0 }
        shownIndex = nearest.indexIn(count)
    }

    private fun settle(cause: MoveCause) {
        settledPlace = place
        val isShown = settled != null || motion != null
        if (!isShown || indexCount == 0) return
        val now = place.within(pageCount, hasEnd)
        isRequestOpen = false
        val before = settled?.let { Place(it.page, it.isAtEnd) }
        settled = PagerStop(now.page, now.isAtEnd, cause, isForward = before != null && now.isAfter(before))
    }

    /** Returns the index to show first in a pager that has content after the last page if [hasEnd]. */
    internal fun firstIndex(hasEnd: Boolean): Int = pageCount.let { place.within(it, hasEnd).indexIn(it) }

    internal fun attach(motion: PageMotion, hasEnd: Boolean) {
        check(this.motion == null) { "The ReaderPagerState of \"$key\" is already used by another ReaderPager" }
        this.motion = motion
        update(hasEnd)
    }

    internal fun detach() {
        finishTurn {
            drag = null
            motion = null
        }
    }

    /** Follows the number of pages and the presence of content after the last one. */
    internal fun update(hasEnd: Boolean) {
        this.hasEnd = hasEnd
        val count = pageCount
        if (count == 0) {
            endTurn {
                drag = null
                shown = null
                settledPlace = place
            }
            return
        }
        val now = place.within(count, hasEnd)
        val before = shown
        val showsSame = settled != null && before != null && before.showsSameAs(now)
        if (showsSame && shownIndex == now.indexIn(count)) return
        val wasTurning = isTurning
        endTurn {
            if (showsSame) {
                // The pages before the content after the last page changed.
                if (wasTurning) settle(MoveCause.User)
                change(place)
            } else {
                change(place)
                settle(
                    when {
                        isRequestOpen -> MoveCause.Jump
                        settled == null -> MoveCause.Restore
                        else -> MoveCause.Relayout
                    }
                )
            }
            drag = null
            motion?.show(shownIndex)
        }
    }

    /** Functions that make a [ReaderPagerState]. */
    public companion object {
        /**
         * Saves the key and the place of a [ReaderPagerState]. During a turn, the place is the target of the turn.
         *
         * Compare the [ReaderPagerState.key] of the restored state with the key of the pages, as
         * [rememberReaderPagerState] does. [pageCount] is that of the restored state.
         */
        public fun Saver(pageCount: () -> Int): Saver<ReaderPagerState, Any> = saver(pageCount) { true }

        /** Restores nothing when the saved key does not pass [acceptsKey]. */
        internal fun saver(pageCount: () -> Int, acceptsKey: (String) -> Boolean): Saver<ReaderPagerState, Any> =
            listSaver(
                save = { state -> listOf(state.key, state.place.page, state.place.isAtEnd) },
                restore = { (key, page, isAtEnd) ->
                    if (acceptsKey(key as String)) {
                        ReaderPagerState(key, page as Int, isAtEnd as Boolean, pageCount)
                    } else {
                        null
                    }
                }
            )
    }
}
