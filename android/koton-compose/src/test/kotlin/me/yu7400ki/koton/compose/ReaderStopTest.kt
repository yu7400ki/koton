package me.yu7400ki.koton.compose

import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.WritingMode
import me.yu7400ki.koton.pager.MoveCause
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

/** Tests the places at which a reader stops, and the stops of a slider. */
class ReaderStopTest : ReaderTest() {
    private val middle = TextPosition(12, 50)

    /** Runs the suspending [move], and returns its result after the motion. */
    private fun move(move: suspend () -> Boolean): Boolean? {
        var result: Boolean? = null
        change { scope.launch { result = move() } }
        return result
    }

    @Test
    fun theFirstLayoutRestoresThePlace() {
        val state = show(newState(middle))
        assertEquals(1, stops.size)
        assertStop(middle, MoveCause.Restore)
        assertEquals(state.settled, stops.single())
    }

    @Test
    fun aSwipeStopsAtTheStartOfItsPage() {
        val state = showReady(newState(middle))
        val page = state.pageOfPosition()
        swipeForward()
        assertEquals(state.startOf(page + 1), state.position)
        assertStop(state.startOf(page + 1), MoveCause.User, isForward = true)

        swipeBack()
        assertStop(state.startOf(page), MoveCause.User)
        assertEquals(2, stops.size)
    }

    @Test
    fun theOnlyPageHasNoStopOfTheUser() {
        hasEnd = false
        document = Document.fromPlainText("港の朝は早い。")
        val state = show()
        swipeForward()
        swipeBack()
        assertEquals(false, move(state::moveForward))
        assertEquals(MoveCause.Restore, stops.single().cause)
        assertTrue(stops.single().isTextEndShown)
    }

    @Test
    fun movesStopAtTheStartOfTheirPagesUntilThereAreNoMore() {
        val state = showReady()
        assertEquals(false, move(state::moveBackward))
        for (page in 1..state.lastPage) {
            assertEquals(true, move(state::moveForward))
            assertStop(state.startOf(page), MoveCause.User, isForward = true)
        }
        assertEquals(true, move(state::moveForward))
        assertStop(state.startOf(state.lastPage), MoveCause.User, isForward = true, isAtEnd = true)
        assertTrue(state.isAtEnd)
        assertEquals(false, move(state::moveForward))

        assertEquals(true, move(state::moveBackward))
        assertStop(state.startOf(state.lastPage), MoveCause.User)
        assertFalse(state.isAtEnd)
        assertEquals(state.lastPage + 2, stops.size)
    }

    @Test
    fun aMoveBeforeTheTextIsReadyDoesNothing() {
        typesetter.waits = true
        val state = show(newState(middle))
        assertEquals(false, move(state::moveForward))
        assertEquals(middle, state.position)
    }

    @Test
    fun aRequestedPositionIsKeptAsItIs() {
        val state = showReady()
        change { state.requestScrollTo(middle) }
        assertStop(middle, MoveCause.Jump, isForward = true)
        val first = state.settled

        change { state.requestScrollTo(middle) }
        assertEquals(2, stops.size)
        assertNotSame(first, state.settled)
        assertStop(middle, MoveCause.Jump)

        // Another place on the same page is a move as well.
        val before = TextPosition(middle.block, middle.offset - 1)
        change { state.requestScrollTo(before) }
        assertStop(before, MoveCause.Jump)
        assertEquals(3, stops.size)
    }

    @Test
    fun theStopOfARequestIsThereWhenTheRequestReturns() {
        for (mode in ReaderMode.entries) {
            change { style = ReaderStyle(mode = mode) }
            val state = shown ?: showReady().also { shown = it }
            change { state.requestScrollTo(TextPosition.Start) }
            stops.clear()
            val before = TextPosition(middle.block, middle.offset - 1)
            var last: ReaderStop? = null

            fun assertStopOf(position: TextPosition, isAtEnd: Boolean = false, request: () -> Unit) {
                request()
                val stop = state.settled
                assertNotSame("$mode", last, stop)
                assertEquals("$mode", position, stop?.position)
                assertEquals("$mode", MoveCause.Jump, stop?.cause)
                assertEquals("$mode", isAtEnd, stop?.isAtEnd)
                last = stop
            }
            change {
                last = state.settled
                assertStopOf(before) { state.requestScrollTo(before) }
                // Neither the text nor the place moves for some of these requests.
                assertStopOf(middle) { state.requestScrollTo(middle) }
                assertStopOf(middle) { state.requestScrollTo(middle) }
                assertStopOf(middle) { state.requestScrollToStop(checkNotNull(state.progress).stop) }
                assertStopOf(middle, isAtEnd = true) { state.requestScrollToEnd() }
                assertStopOf(middle) { state.requestScrollTo(middle) }
            }
            assertSame("$mode", last, state.settled)
            assertSame("$mode", last, stops.last())
        }
    }

    @Test
    fun aRequestDuringAMoveOfTheUserHasTheStopThatIsThereWhenItReturns() {
        for (mode in ReaderMode.entries) {
            change { style = ReaderStyle(mode = mode) }
            val state = shown ?: showReady().also { shown = it }
            change { state.requestScrollTo(TextPosition.Start) }
            withPausedClock {
                composeRule.runOnUiThread { scope.launch { state.moveForward() } }
                composeRule.mainClock.advanceTimeBy(100)
                assertTrue("$mode", state.isMoving)
                composeRule.runOnUiThread {
                    state.requestScrollTo(middle)
                    assertEquals("$mode", middle, state.settled?.position)
                    assertEquals("$mode", MoveCause.Jump, state.settled?.cause)
                }
            }
            assertStop(middle, MoveCause.Jump, isForward = true, stop = state.settled)
        }
    }

    @Test
    fun aRequestBeforeTheTextIsOnTheScreenHasAJumpAsItsStop() {
        for (mode in ReaderMode.entries) {
            style = ReaderStyle(mode = mode)
            typesetter.waits = true
            val state = newState()
            shown = state
            if (mode == ReaderMode.entries.first()) composeRule.setContent { shown?.let { key(it) { Reader(it) } } }
            composeRule.waitForIdle()
            typesetter.finish {
                assertEquals("$mode", ReaderStatus.Ready, state.status)
                assertNull("$mode", state.settled)
                state.requestScrollTo(middle)
            }
            assertStop(middle, MoveCause.Jump, stop = state.settled)

            change { style = style.copy(fontSize = 14.sp) }
            typesetter.finish()
            assertStop(middle, MoveCause.Relayout, stop = state.settled)

            val later = TextPosition(20, 5)
            change { style = style.copy(fontSize = 18.sp) }
            typesetter.finish {
                assertEquals("$mode", MoveCause.Relayout, state.settled?.cause)
                state.requestScrollTo(later)
            }
            assertStop(later, MoveCause.Jump, isForward = true, stop = state.settled)
            change { style = style.copy(fontSize = 14.sp) }
            typesetter.finish { state.requestScrollToStop(0) }
            assertStop(TextPosition.Start, MoveCause.Jump, stop = state.settled)
        }
    }

    @Test
    fun aRequestWhileTheReaderIsAwayHasAStopWhenItIsBack() {
        for (mode in ReaderMode.entries) {
            style = ReaderStyle(mode = mode)
            val state = newState()
            shown = state
            if (mode == ReaderMode.entries.first()) composeRule.setContent { shown?.let { key(it) { Reader(it) } } }
            composeRule.waitForIdle()
            change { shown = null }
            val before = state.settled
            change { shown = state }
            assertSame("$mode", before, state.settled)

            change { shown = null }
            change { state.requestScrollTo(middle) }
            change { shown = state }
            assertStop(middle, MoveCause.Jump, isForward = true, stop = state.settled)
        }
    }

    @Test
    fun aMoveWhileTheReaderIsAwayIsAStopOfTheUser() {
        for (mode in ReaderMode.entries) {
            style = ReaderStyle(mode = mode)
            val state = newState(middle)
            shown = state
            if (mode == ReaderMode.entries.first()) composeRule.setContent { shown?.let { key(it) { Reader(it) } } }
            composeRule.waitForIdle()
            change { shown = null }

            assertEquals("$mode", true, move { state.moveForward() })
            val forward = state.settled
            assertTrue("$mode", state.position > middle)
            assertStop(state.position, MoveCause.User, isForward = true, stop = forward)
            assertEquals("$mode", true, move { state.moveBackward() })
            assertTrue("$mode", state.position < forward!!.position)
            assertStop(state.position, MoveCause.User, stop = state.settled)

            // A move after a request does not take the place of its stop.
            change {
                state.requestScrollTo(middle)
                assertStop(middle, MoveCause.Jump, isForward = true, stop = state.settled)
            }
            assertEquals("$mode", true, move { state.moveForward() })
            val last = state.settled
            assertStop(state.position, MoveCause.User, isForward = true, stop = last)
            change { shown = state }
            assertSame("$mode", last, state.settled)
        }
    }

    @Test
    fun aRequestForAMissingEndWhileTheReaderIsAwayStopsAtTheLastLines() {
        hasEnd = false
        for (mode in ReaderMode.entries) {
            style = ReaderStyle(mode = mode)
            val state = newState(middle)
            shown = state
            if (mode == ReaderMode.entries.first()) composeRule.setContent { shown?.let { key(it) { Reader(it) } } }
            composeRule.waitForIdle()
            change { shown = null }

            change { state.requestScrollToEnd() }
            val stop = state.settled
            assertFalse("$mode", state.isAtEnd)
            assertTrue("$mode", state.position > middle)
            assertStop(state.position, MoveCause.Jump, isForward = true, stop = stop)
            change { shown = state }
            assertSame("$mode", stop, state.settled)
        }
    }

    @Test
    fun aMoveBeforeTheTextIsOnTheScreenChangesThePlaceToRestore() {
        for (mode in ReaderMode.entries) {
            style = ReaderStyle(mode = mode)
            typesetter.waits = true
            val state = newState(middle)
            shown = state
            if (mode == ReaderMode.entries.first()) composeRule.setContent { shown?.let { key(it) { Reader(it) } } }
            composeRule.waitForIdle()
            typesetter.finish {
                scope.launch { state.moveForward() }
                assertNull("$mode", state.settled)
            }
            assertTrue("$mode", state.position > middle)
            assertStop(state.position, MoveCause.Restore, stop = state.settled)
        }
    }

    @Test
    fun aRequestWhileTheReaderIsAwayHasAStopInEachDocument() {
        val place = TextPosition(50, 3)
        for (mode in ReaderMode.entries) {
            style = ReaderStyle(mode = mode)
            document = document()
            val state = newState()
            shown = state
            if (mode == ReaderMode.entries.first()) composeRule.setContent { shown?.let { key(it) { Reader(it) } } }
            composeRule.waitForIdle()
            change { shown = null }
            change {
                state.requestScrollTo(place)
                assertStop(document.end, MoveCause.Jump, isForward = true, stop = state.settled)
            }
            change { document = document("い", paragraphs = 80) }
            change { shown = state }
            assertStop(place, MoveCause.Jump, stop = state.settled)
        }
    }

    @Test
    fun anotherStopOfTheSliderIsAMoveToItsStart() {
        val state = showReady(newState(middle))
        val stop = state.pageOfPosition() + 2
        assertEquals(state.startOf(stop), state.progress?.positionAt(stop))
        change { state.requestScrollToStop(stop) }
        assertStop(state.startOf(stop), MoveCause.Jump, isForward = true)
        assertEquals(state.startOf(stop), state.position)
        composeRule.onNodeWithTag("page $stop").assertIsDisplayed()

        change { state.requestScrollToStop(Int.MAX_VALUE) }
        assertStop(state.startOf(state.lastPage), MoveCause.Jump, isForward = true)
        change { state.requestScrollToStop(-1) }
        assertStop(state.startOf(0), MoveCause.Jump)
    }

    @Test
    fun seekingToTheShownPageKeepsTheCharacter() {
        val state = showReady(newState(middle))
        change { state.requestScrollToStop(state.pageOfPosition()) }
        assertEquals(middle, state.position)
        assertStop(middle, MoveCause.Jump)
        assertEquals(1, stops.size)
    }

    @Test
    fun aJumpToTheEndKeepsThePosition() {
        val state = showReady(newState(middle))
        change { state.requestScrollToEnd() }
        assertEquals(middle, state.position)
        assertStop(middle, MoveCause.Jump, isForward = true, isAtEnd = true)
        assertEquals(100, state.settled?.percent)
        assertEquals(true, state.settled?.isTextEndShown)

        // The page before the end is the last one, whatever was read before.
        assertEquals(true, move(state::moveBackward))
        assertStop(state.startOf(state.lastPage), MoveCause.User)
    }

    @Test
    fun aJumpToAMissingEndShowsTheLastPage() {
        hasEnd = false
        val state = showReady(newState(middle))
        change { state.requestScrollToEnd() }
        assertFalse(state.isAtEnd)
        assertEquals(state.startOf(state.lastPage), state.position)
        assertStop(state.startOf(state.lastPage), MoveCause.Jump, isForward = true)
    }

    @Test
    fun aStateThatStartsAtTheEndShowsIt() {
        val state = show(newState(middle, isAtEnd = true))
        composeRule.onNodeWithTag("end").assertIsDisplayed()
        assertEquals(middle, state.position)
        assertStop(middle, MoveCause.Restore, isAtEnd = true)
    }

    @Test
    fun anotherLayoutStopsAtTheSamePosition() {
        val state = showReady()
        change { state.requestScrollTo(middle) }
        stops.clear()
        change { style = style.copy(fontSize = 14.sp) }
        assertEquals(1, stops.size)
        assertStop(middle, MoveCause.Relayout)
        assertEquals(middle, state.position)
    }

    @Test
    fun aTextThatAnotherSizeBringsOnOnePageIsNotReadByTheChange() {
        document = document(paragraphs = 5)
        val state = showReady()
        assertTrue(state.lastPage > 0)
        change { style = style.copy(fontSize = 8.sp) }
        assertEquals(0, state.lastPage)
        assertEquals(true, state.settled?.isTextEndShown)
        assertStop(TextPosition.Start, MoveCause.Relayout)

        swipeForward()
        assertStop(TextPosition.Start, MoveCause.User, isForward = true, isAtEnd = true)
    }

    @Test
    fun aTurnChangesThePositionAtOnceAndStopsWhenItEnds() {
        val state = showReady()
        val target = state.startOf(1)
        withPausedClock {
            composeRule.runOnUiThread { scope.launch { state.moveForward() } }
            composeRule.mainClock.advanceTimeByFrame()
            assertEquals(target, state.position)
            assertTrue(state.isMoving)
            assertEquals(0, stops.size)

            composeRule.runOnUiThread { state.settleNow() }
            assertFalse(state.isMoving)
            assertEquals(target, state.settled?.position)
        }
        assertEquals(1, stops.size)
        assertStop(target, MoveCause.User, isForward = true)
    }

    @Test
    fun theProgressOfPagesIsThatOfTheShownPage() {
        val state = showReady()
        val count = state.lastPage + 1
        val progress = checkNotNull(state.progress)
        assertEquals(count, progress.stopCount)
        assertEquals(0, progress.stop)
        assertEquals(100 / count, progress.percent)
        assertEquals(List(count) { (it + 1) * 100 / count }, List(count, progress::percentAt))
        assertEquals(100, progress.percentAt(count + 5))
        assertEquals(progress.percentAt(0), progress.percentAt(-1))

        change { state.requestScrollToStop(2) }
        assertEquals(2, state.progress?.stop)
        assertEquals(300 / count, state.settled?.percent)
        assertEquals(false, state.settled?.isTextEndShown)

        change { state.requestScrollToEnd() }
        assertEquals(count - 1, state.progress?.stop)
        assertEquals(100, state.progress?.percent)
    }

    @Test
    fun aPreviewHasEvenlySpacedStops() {
        val progress = ReadingProgress.preview(stop = 4, stopCount = 10)
        assertEquals(4, progress.stop)
        assertEquals(50, progress.percent)
        assertEquals(100, progress.percentAt(9))
        assertEquals(9, ReadingProgress.preview(stop = 20, stopCount = 10).stop)
        assertEquals(1, ReadingProgress.preview(stop = 0, stopCount = 0).stopCount)
    }

    @Test
    fun aCharacterOfAVerticalPageIsFoundAtItsRectangle() {
        assertCharacterIsFound(ReaderMode.VerticalPages) { it.left + (it.lines - 1) * 34f }
    }

    @Test
    fun aCharacterOfAHorizontalPageIsFoundAtItsRectangle() {
        assertCharacterIsFound(ReaderMode.HorizontalPages) { it.left }
    }

    /** Checks places of characters. [leftOfFirst] returns the left side of the first character of a page. */
    private fun assertCharacterIsFound(mode: ReaderMode, leftOfFirst: (PageFrame) -> Float) {
        style = ReaderStyle(mode)
        val state = showReady(newState(middle))
        val rect = state.rects(characterAt(middle)).single()
        assertEquals(characterAt(middle), state.hitTest(rect.center)?.character)
        assertEquals(Size(20f, 20f), rect.size)

        val frame = with(ReaderFramePolicy.Default) { Density(1f).pageFrame(spaceOf(mode)) }
        val first = state.rects(characterAt(state.startOf(state.pageOfPosition()))).single()
        assertEquals(leftOfFirst(frame), first.left, 0.01f)
        assertEquals(frame.top, first.top, 0.01f)

        // Neither characters of other pages nor the content after the text have a place on the reader.
        assertEquals(emptyList<Rect>(), state.rects(characterAt(TextPosition.Start)))
        change { state.requestScrollToEnd() }
        assertNull(state.hitTest(rect.center))
        assertEquals(emptyList<Rect>(), state.rects(characterAt(middle)))
    }

    private fun characterAt(position: TextPosition) =
        PositionRange(position, TextPosition(position.block, position.offset + 1))

    private fun spaceOf(mode: ReaderMode) = ReaderSpace(
        if (mode == ReaderMode.VerticalPages) WritingMode.VerticalRl else WritingMode.HorizontalTb,
        width = 400f,
        height = 800f,
        insetLeft = 0f,
        insetTop = 0f,
        insetRight = 0f,
        insetBottom = 0f,
        fontSize = 20f,
        lineHeight = 34f
    )

    @Test
    fun aReaderThatLeftTheScreenGivesItsLastPlace() {
        for (mode in ReaderMode.entries) {
            style = ReaderStyle(mode = mode)
            val state = newState()
            shown = state
            if (mode == ReaderMode.entries.first()) composeRule.setContent { shown?.let { Reader(it) } }
            composeRule.waitForIdle()
            stops.clear()
            withPausedClock {
                composeRule.runOnUiThread { scope.launch { state.moveForward() } }
                composeRule.mainClock.advanceTimeBy(100)
                assertTrue(state.isMoving)
                shown = null
                composeRule.mainClock.advanceTimeByFrame()
            }
            composeRule.runOnUiThread { state.settleNow() }
            assertEquals("$mode", MoveCause.User, state.settled?.cause)
            assertEquals("$mode", state.position, state.settled?.position)
            assertTrue("$mode", state.position > TextPosition.Start)
        }
    }

    private var shown: DocumentReaderState? by mutableStateOf(null)
}
