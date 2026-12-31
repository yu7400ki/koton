package me.yu7400ki.koton.pager

import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.SaverScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performTouchInput
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.compose.LocalLifecycleOwner
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/** Tests how the values of a [ReaderPagerState] change. */
class ReaderPagerStateTest : ReaderPagerTest() {
    private fun assertStop(
        page: Int,
        cause: MoveCause,
        isForward: Boolean,
        isAtEnd: Boolean = false,
        stop: PagerStop? = stops.last()
    ) {
        assertNotNull(stop)
        assertEquals(page, stop!!.page)
        assertEquals(cause, stop.cause)
        assertEquals(isForward, stop.isForward)
        assertEquals(isAtEnd, stop.isAtEnd)
    }

    private fun assertPlace(state: ReaderPagerState, page: Int, settledPage: Int = page, isAtEnd: Boolean = false) {
        assertEquals(page, state.currentPage)
        assertEquals(settledPage, state.settledPage)
        assertEquals(isAtEnd, state.isAtEnd)
    }

    @Test
    fun theFirstPlaceIsReportedAsRestored() {
        val state = newState(initialPage = 4)
        assertNull(state.settled)
        assertPlace(state, page = 4)

        composeRule.setContent { Pager(state) }
        composeRule.waitForIdle()

        assertShown("page 4")
        assertPlace(state, page = 4)
        assertEquals(1, stops.size)
        assertStop(4, MoveCause.Restore, isForward = false)
    }

    @Test
    fun aStateCanBeginAtTheEnd() {
        val state = newState(isInitiallyAtEnd = true)
        composeRule.setContent { Pager(state) }
        composeRule.waitForIdle()

        assertShown("end")
        assertPlace(state, page = 8, isAtEnd = true)
        assertStop(8, MoveCause.Restore, isForward = false, isAtEnd = true)
    }

    @Test
    fun aPlaceOutsideOfThePagesBecomesTheNearestOne() {
        val state = newState(initialPage = 99)
        composeRule.setContent { Pager(state) }
        composeRule.waitForIdle()
        assertShown("page 8")
        assertPlace(state, page = 8)

        composeRule.runOnIdle { state.requestScrollToPage(-3) }
        composeRule.waitForIdle()
        assertShown("page 0")
        assertPlace(state, page = 0)
    }

    @Test
    fun thePageAndTheEndAreRestoredWithTheActivity() {
        val tester = StateRestorationTester(composeRule)
        lateinit var state: ReaderPagerState
        tester.setContent {
            state = rememberReaderPagerState("pages", initialPage = 1) { pageCount }
            Pager(state)
        }
        composeRule.runOnIdle { state.requestScrollToPage(5) }
        composeRule.waitForIdle()

        val saved = state
        stops.clear()
        tester.emulateSavedInstanceStateRestore()
        assertTrue(saved !== state)
        assertShown("page 5")
        assertPlace(state, page = 5)
        assertEquals(1, stops.size)
        assertStop(5, MoveCause.Restore, isForward = false)

        composeRule.runOnIdle { state.requestScrollToEnd() }
        composeRule.waitForIdle()
        stops.clear()
        tester.emulateSavedInstanceStateRestore()
        assertShown("end")
        assertPlace(state, page = 8, isAtEnd = true)
        assertStop(8, MoveCause.Restore, isForward = false, isAtEnd = true)
    }

    @Test
    fun aStateOfAnotherKeyIsNotRestored() {
        val tester = StateRestorationTester(composeRule)
        var key = "first"
        lateinit var state: ReaderPagerState
        tester.setContent {
            state = rememberReaderPagerState(key, initialPage = 1) { pageCount }
            Pager(state)
        }
        composeRule.runOnIdle { state.requestScrollToPage(5) }
        composeRule.waitForIdle()
        key = "second"
        tester.emulateSavedInstanceStateRestore()

        assertEquals("second", state.key)
        assertPlace(state, page = 1)
    }

    @Test
    fun theSaverKeepsTheKeyAndThePlace() {
        val saver = ReaderPagerState.Saver { 9 }
        val saved = with(saver) { SaverScope { true }.save(newState(initialPage = 3)) }
        val restored = saver.restore(saved!!)!!

        assertEquals("pages", restored.key)
        assertPlace(restored, page = 3)
        assertNull(restored.settled)
    }

    @Test
    fun aDragChangesNothingUntilItIsReleased() {
        val state = show(newState(initialPage = 1))
        drag(from = 0.3f, to = 0.9f, end = {})
        composeRule.waitForIdle()

        assertPlace(state, page = 1)
        assertFalse(state.isTurning)
        assertTrue(stops.isEmpty())
    }

    @Test
    fun aReleasedDragMovesToItsPageAndReportsItWhenItArrives() {
        val state = show()
        withPausedClock {
            drag(from = 0.3f, to = 0.9f)
            composeRule.mainClock.advanceTimeBy(32)
            assertPlace(state, page = 1, settledPage = 0)
            assertTrue(state.isTurning)
            assertTrue(stops.isEmpty())
        }
        assertPlace(state, page = 1)
        assertFalse(state.isTurning)
        assertEquals(1, stops.size)
        assertStop(1, MoveCause.User, isForward = true)
    }

    @Test
    fun aDragThatGoesBackToItsPageReportsNothing() {
        val state = show(newState(initialPage = 1))
        val settled = state.settled
        drag(from = 0.5f, to = 0.7f) {
            advanceEventTime(500)
            up()
        }
        composeRule.waitForIdle()

        assertShown("page 1")
        assertPlace(state, page = 1)
        assertTrue(settled === state.settled)
    }

    @Test
    fun theFunctionsTurnAndReturnWhenTheTurnHasEnded() {
        val state = newState()
        val results = mutableListOf<Boolean>()
        lateinit var scope: CoroutineScope
        composeRule.setContent {
            scope = rememberCoroutineScope()
            Pager(state)
        }
        composeRule.waitForIdle()
        stops.clear()

        withPausedClock {
            composeRule.runOnUiThread { scope.launch { results += state.turnForward() } }
            composeRule.mainClock.advanceTimeBy(32)
            assertPlace(state, page = 1, settledPage = 0)
            assertTrue(results.isEmpty())
        }
        assertEquals(listOf(true), results)
        assertStop(1, MoveCause.User, isForward = true)

        composeRule.runOnUiThread { scope.launch { results += state.turnBackward() } }
        composeRule.waitForIdle()
        assertStop(0, MoveCause.User, isForward = false)

        composeRule.runOnUiThread { scope.launch { results += state.turnBackward() } }
        composeRule.waitForIdle()
        assertEquals(listOf(true, true, false), results)
        assertEquals(2, stops.size)

        composeRule.runOnUiThread { state.requestScrollToEnd() }
        composeRule.runOnUiThread { scope.launch { results += state.turnForward() } }
        composeRule.waitForIdle()
        assertFalse(results.last())
    }

    @Test
    fun aCancelledCallerLeavesTheTurnMoving() {
        val state = newState()
        lateinit var scope: CoroutineScope
        composeRule.setContent {
            scope = rememberCoroutineScope()
            Pager(state)
        }
        composeRule.waitForIdle()
        withPausedClock {
            val job = composeRule.runOnUiThread { scope.launch { state.turnForward() } }
            composeRule.mainClock.advanceTimeBy(32)
            composeRule.runOnUiThread { job.cancel() }
        }
        assertShown("page 1")
        assertPlace(state, page = 1)
    }

    @Test
    fun aCallerThatGoesOnAtOnceSeesWhereItsTurnEnded() {
        val state = newState()
        lateinit var scope: CoroutineScope
        composeRule.setContent {
            scope = rememberCoroutineScope()
            Pager(state)
        }
        composeRule.waitForIdle()
        val ends = mutableListOf<Pair<Int, PagerStop?>>()

        fun turnAndThen(end: () -> Unit) {
            ends.clear()
            withPausedClock {
                composeRule.runOnUiThread {
                    scope.launch(Dispatchers.Main.immediate) {
                        state.turnForward()
                        ends += state.currentPage to state.settled
                    }
                }
                composeRule.mainClock.advanceTimeBy(32)
                assertTrue(ends.isEmpty())
                composeRule.runOnUiThread(end)
            }
        }
        turnAndThen {}
        assertEquals(listOf(1 to state.settled), ends)
        assertStop(1, MoveCause.User, isForward = true, stop = state.settled)

        turnAndThen { state.settleNow() }
        assertEquals(listOf(2 to state.settled), ends)
        assertStop(2, MoveCause.User, isForward = true, stop = state.settled)

        turnAndThen { state.requestScrollToPage(0) }
        assertEquals(listOf(0 to state.settled), ends)
        assertStop(0, MoveCause.Jump, isForward = false, stop = state.settled)
    }

    @Test
    fun aCallerThatTurnsAgainAtOnceGoesOnAfterATurnOfTheUser() {
        val state = newState()
        lateinit var scope: CoroutineScope
        composeRule.setContent {
            scope = rememberCoroutineScope()
            Pager(state)
        }
        composeRule.waitForIdle()
        var turns = 0
        withPausedClock {
            composeRule.runOnUiThread {
                scope.launch(Dispatchers.Main.immediate) { while (turns < 3 && state.turnForward()) turns += 1 }
            }
            composeRule.mainClock.advanceTimeBy(32)
            composeRule.runOnUiThread { state.turn(forward = true) }
        }
        assertEquals(3, turns)
        assertFalse(state.isTurning)
        assertPlace(state, page = 4)
        assertShown("page 4")
    }

    @Test
    fun aSwipeDuringATurnEndsOnAPageWhenTheCallerMovesAgainAtOnce() {
        val state = newState()
        lateinit var scope: CoroutineScope
        composeRule.setContent {
            scope = rememberCoroutineScope()
            Pager(state)
        }
        composeRule.waitForIdle()
        val moves =
            mapOf<String, suspend () -> Unit>(
                "turn" to { state.turnForward() },
                "turn back" to { state.turnBackward() },
                "jump" to { state.requestScrollToPage(5) }
            )
        for ((name, next) in moves) {
            for (frames in 1..9 step 2) {
                for (to in listOf(0.35f, 0.6f, 0.9f, 0.1f)) {
                    val message = "$name, $frames, $to"
                    composeRule.runOnIdle { state.requestScrollToPage(2) }
                    composeRule.waitForIdle()
                    var hasEnded = false
                    withPausedClock {
                        composeRule.runOnUiThread {
                            scope.launch(Dispatchers.Main.immediate) {
                                state.turnForward()
                                next()
                                hasEnded = true
                            }
                        }
                        repeat(frames) { composeRule.mainClock.advanceTimeByFrame() }
                        drag(from = 0.3f, to = to)
                    }
                    assertTrue(message, hasEnded)
                    assertFalse(message, state.isTurning)
                    assertEquals(message, state.currentPage, state.settledPage)
                    assertEquals(message, 0f, leftOf("page ${state.currentPage}"), 0.5f)
                }
            }
        }
    }

    @Test
    fun aTurnDuringATurnReportsThePageOfTheFirstOne() {
        val state = show()
        withPausedClock {
            tapLeft()
            composeRule.mainClock.advanceTimeBy(48)
            tapLeft()
            composeRule.mainClock.advanceTimeBy(16)
            assertPlace(state, page = 2, settledPage = 1)
            assertStop(1, MoveCause.User, isForward = true)
        }
        assertEquals(listOf("1", "2"), places())
    }

    @Test
    fun jumpsAreReportedOnceEach() {
        val state = show()
        composeRule.runOnIdle { state.requestScrollToPage(6) }
        composeRule.waitForIdle()
        assertShown("page 6")
        assertPlace(state, page = 6)
        assertStop(6, MoveCause.Jump, isForward = true)

        composeRule.runOnIdle { state.requestScrollToPage(6) }
        composeRule.waitForIdle()
        assertEquals(2, stops.size)
        assertStop(6, MoveCause.Jump, isForward = false)

        composeRule.runOnIdle { state.requestScrollToEnd() }
        composeRule.waitForIdle()
        assertShown("end")
        assertPlace(state, page = 8, isAtEnd = true)
        assertStop(8, MoveCause.Jump, isForward = true, isAtEnd = true)

        composeRule.runOnIdle { state.requestScrollToPage(8) }
        composeRule.waitForIdle()
        assertShown("page 8")
        assertStop(8, MoveCause.Jump, isForward = false)
        assertEquals(4, stops.size)
    }

    @Test
    fun aJumpDuringATurnReportsOnlyTheJump() {
        val state = show()
        withPausedClock {
            tapLeft()
            composeRule.mainClock.advanceTimeBy(48)
            composeRule.runOnUiThread { state.requestScrollToPage(6) }
            assertFalse(state.isTurning)
        }
        assertShown("page 6")
        assertPlace(state, page = 6)
        assertEquals(listOf("6"), places())
        assertStop(6, MoveCause.Jump, isForward = true)
    }

    @Test
    fun aTurnRightAfterAJumpGoesOnFromThePageOfTheJump() {
        val state = show()
        composeRule.runOnUiThread {
            state.requestScrollToPage(6)
            state.turn(forward = true)
        }
        composeRule.waitForIdle()
        assertShown("page 7")
        assertPlace(state, page = 7)
    }

    @Test
    fun aJumpDuringADragKeepsItsPage() {
        val state = show()
        withPausedClock {
            drag(from = 0.3f, to = 0.9f, end = {})
            composeRule.runOnUiThread { state.requestScrollToPage(6) }
            composeRule.mainClock.advanceTimeByFrame()
            composeRule.onRoot().performTouchInput {
                moveBy(Offset(-width * 0.2f, 0f))
                up()
            }
        }
        assertShown("page 6")
        assertPlace(state, page = 6)
        assertEquals(1, stops.size)
        assertStop(6, MoveCause.Jump, isForward = true)
    }

    @Test
    fun aTurnDuringADragWins() {
        val state = show()
        withPausedClock {
            drag(from = 0.5f, to = 0.55f, end = {})
            composeRule.runOnUiThread { state.turn(forward = true) }
            composeRule.mainClock.advanceTimeByFrame()
            composeRule.onRoot().performTouchInput { up() }
        }
        assertShown("page 1")
        assertPlace(state, page = 1)
        assertEquals(listOf("1"), places())
    }

    private fun assertTheLastPageIsShownWhenTheShownPageIsGone() {
        val state = show(newState(initialPage = 7))
        composeRule.runOnIdle { pageCount = 4 }
        composeRule.waitForIdle()
        assertShown("page 3")
        assertPlace(state, page = 3)
        assertEquals(1, stops.size)
        assertStop(3, MoveCause.Relayout, isForward = false)
    }

    @Test
    fun theLastPageIsShownWhenTheShownPageIsGone() = assertTheLastPageIsShownWhenTheShownPageIsGone()

    @Test
    fun theLastPageIsShownWhenTheShownPageIsGoneWithoutAnEnd() {
        hasEnd = false
        assertTheLastPageIsShownWhenTheShownPageIsGone()
    }

    @Test
    fun aTurnToAPageThatIsGoneReportsOnlyTheLastPage() {
        val state = show(newState(initialPage = 3))
        withPausedClock {
            tapLeft()
            composeRule.mainClock.advanceTimeBy(48)
            composeRule.runOnUiThread { pageCount = 4 }
        }
        assertShown("page 3")
        assertPlace(state, page = 3)
        assertEquals(listOf("3"), places())
        assertStop(3, MoveCause.Relayout, isForward = false)
    }

    @Test
    fun theShownPageStaysWhenOtherPagesComeAndGo() {
        val state = show(newState(initialPage = 3))
        for (count in listOf(4, 30, 5)) {
            composeRule.runOnIdle { pageCount = count }
            composeRule.waitForIdle()
            assertShown("page 3")
            assertPlace(state, page = 3)
        }
        assertTrue(stops.isEmpty())
    }

    @Test
    fun theEndStaysWhenTheNumberOfPagesChanges() {
        val state = show(newState(isInitiallyAtEnd = true))
        for (count in listOf(300, 4)) {
            composeRule.runOnIdle { pageCount = count }
            composeRule.waitForIdle()
            assertShown("end")
            assertPlace(state, page = count - 1, isAtEnd = true)
        }
        assertTrue(stops.isEmpty())

        tapRight()
        composeRule.waitForIdle()
        assertShown("page 3")
        assertEquals(listOf("3"), places())
    }

    @Test
    fun aTurnToTheEndEndsThereWhenPagesAreAdded() {
        val state = show(newState(initialPage = 8))
        withPausedClock {
            tapLeft()
            composeRule.mainClock.advanceTimeBy(48)
            composeRule.runOnUiThread { pageCount = 20 }
        }
        assertShown("end")
        assertPlace(state, page = 19, isAtEnd = true)
        assertEquals(1, stops.size)
        assertStop(19, MoveCause.User, isForward = true, isAtEnd = true)
    }

    @Test
    fun theLastPageIsShownWhenTheEndIsRemoved() {
        val state = show(newState(isInitiallyAtEnd = true))
        composeRule.runOnIdle { hasEnd = false }
        composeRule.waitForIdle()
        assertShown("page 8")
        assertPlace(state, page = 8)
        assertStop(8, MoveCause.Relayout, isForward = false)
    }

    @Test
    fun withoutAnEndTheLastPageIsTheLastPlace() {
        hasEnd = false
        val state = show(newState(initialPage = 7))
        composeRule.runOnIdle { state.requestScrollToEnd() }
        composeRule.waitForIdle()
        assertShown("page 8")
        assertPlace(state, page = 8)
        assertStop(8, MoveCause.Jump, isForward = true)

        tapLeft()
        drag(from = 0.3f, to = 0.6f)
        composeRule.waitForIdle()
        assertShown("page 8")
        assertEquals(1, stops.size)
    }

    /** Shows [state] while there are no pages and returns every page that an app saves. */
    private fun showWhileSaving(state: ReaderPagerState): List<Int> {
        val saved = mutableListOf<Int>()
        composeRule.setContent {
            LaunchedEffect(state) { snapshotFlow { state.settledPage }.collect { saved += it } }
            Pager(state)
        }
        composeRule.waitForIdle()
        return saved
    }

    @Test
    fun thePageWaitsForThePagesAndIsNeverSavedAsAnotherOne() {
        pageCount = 0
        val state = newState(initialPage = 5)
        val saved = showWhileSaving(state)
        assertPlace(state, page = 5)
        assertNull(state.settled)
        assertNotShown("end")

        tapLeft()
        tapRight()
        drag(from = 0.3f, to = 0.6f)
        composeRule.waitForIdle()
        assertPlace(state, page = 5)
        assertNull(state.settled)

        composeRule.runOnIdle { pageCount = 9 }
        composeRule.waitForIdle()
        assertShown("page 5")
        assertPlace(state, page = 5)
        assertEquals(listOf(5), saved)
        assertEquals(1, stops.size)
        assertStop(5, MoveCause.Restore, isForward = false)
    }

    @Test
    fun aRequestThatWaitsForThePagesHasAJumpAsItsStop() {
        pageCount = 0
        val state = newState()
        state.requestScrollToPage(5)
        show(state)
        composeRule.runOnIdle { state.requestScrollToPage(4) }
        composeRule.waitForIdle()
        assertNull(state.settled)
        composeRule.runOnIdle { pageCount = 9 }
        composeRule.waitForIdle()
        assertShown("page 4")
        assertStop(4, MoveCause.Jump, isForward = false)

        composeRule.runOnIdle { pageCount = 0 }
        composeRule.waitForIdle()
        composeRule.runOnIdle { state.requestScrollToEnd() }
        composeRule.runOnIdle { pageCount = 9 }
        composeRule.waitForIdle()
        assertStop(8, MoveCause.Jump, isForward = true, isAtEnd = true)

        // Without a request, the same pages are another layout.
        composeRule.runOnIdle { pageCount = 0 }
        composeRule.waitForIdle()
        composeRule.runOnIdle { pageCount = 9 }
        composeRule.waitForIdle()
        assertStop(8, MoveCause.Relayout, isForward = false, isAtEnd = true)
        assertEquals(3, stops.size)
    }

    @Test
    fun aRequestBeforeThePagesAreOnTheScreenHasAJumpAsItsStop() {
        val state = newState(initialPage = 2)
        state.requestScrollToPage(5)
        assertNull(state.settled)
        composeRule.setContent { Pager(state) }
        composeRule.waitForIdle()
        assertShown("page 5")
        assertEquals(1, stops.size)
        assertStop(5, MoveCause.Jump, isForward = false)

        // The request has had its stop.
        composeRule.runOnIdle { pageCount = 3 }
        composeRule.waitForIdle()
        assertStop(2, MoveCause.Relayout, isForward = false)
    }

    @Test
    fun aRequestTogetherWithAnotherNumberOfPagesHasAJumpAsItsFirstStop() {
        val state = show()
        composeRule.runOnIdle {
            pageCount = 3
            state.requestScrollToPage(6)
        }
        composeRule.waitForIdle()
        assertShown("page 2")
        assertEquals(1, stops.size)
        assertStop(2, MoveCause.Jump, isForward = true)

        composeRule.runOnIdle {
            pageCount = 9
            state.requestScrollToPage(6)
        }
        composeRule.waitForIdle()
        assertShown("page 6")
        assertEquals(2, stops.size)
        assertStop(6, MoveCause.Jump, isForward = true)

        composeRule.runOnIdle {
            state.requestScrollToPage(7)
            assertStop(7, MoveCause.Jump, isForward = true, stop = state.settled)
            pageCount = 5
        }
        composeRule.waitForIdle()
        assertShown("page 4")
        assertStop(4, MoveCause.Relayout, isForward = false, stop = state.settled)
    }

    @Test
    fun aRequestWhileThePagesAreAwayHasOneStop() {
        val state = newState()
        var isShown by mutableStateOf(true)
        composeRule.setContent { if (isShown) Pager(state) }
        composeRule.waitForIdle()
        composeRule.runOnIdle { isShown = false }
        composeRule.runOnIdle { state.requestScrollToPage(6) }
        val stop = state.settled
        assertStop(6, MoveCause.Jump, isForward = true, stop = stop)
        composeRule.runOnIdle { isShown = true }
        composeRule.waitForIdle()
        assertShown("page 6")
        assertTrue(stop === state.settled)

        composeRule.runOnIdle { isShown = false }
        composeRule.runOnIdle {
            pageCount = 0
            state.requestScrollToPage(3)
        }
        composeRule.runOnIdle { isShown = true }
        composeRule.waitForIdle()
        assertTrue(stop === state.settled)
        composeRule.runOnIdle { pageCount = 9 }
        composeRule.waitForIdle()
        assertShown("page 3")
        assertStop(3, MoveCause.Jump, isForward = false, stop = state.settled)
    }

    @Test
    fun aWaitingPageOutsideOfThePagesIsCorrectedWithoutAMoveOfTheUser() {
        pageCount = 0
        val state = newState(initialPage = 5)
        val saved = showWhileSaving(state)
        composeRule.runOnIdle { pageCount = 3 }
        composeRule.waitForIdle()
        assertShown("page 2")
        assertPlace(state, page = 2)
        assertEquals(listOf(5, 2), saved)
        assertEquals(1, stops.size)
        assertStop(2, MoveCause.Restore, isForward = false)
    }

    @Test
    fun aRequestWithoutPagesIsShownWithThePages() {
        pageCount = 0
        val state = newState(initialPage = 5)
        val saved = showWhileSaving(state)
        composeRule.runOnIdle { state.requestScrollToPage(2) }
        composeRule.waitForIdle()
        assertPlace(state, page = 2)
        assertNull(state.settled)
        composeRule.runOnIdle { pageCount = 9 }
        composeRule.waitForIdle()
        assertShown("page 2")
        assertEquals(listOf(5, 2), saved)

        composeRule.runOnIdle { pageCount = 0 }
        composeRule.runOnIdle { state.requestScrollToEnd() }
        composeRule.waitForIdle()
        assertPlace(state, page = 2, isAtEnd = true)
        assertNotShown("end")
        composeRule.runOnIdle { pageCount = 9 }
        composeRule.waitForIdle()
        assertShown("end")
        assertPlace(state, page = 8, isAtEnd = true)
        assertStop(8, MoveCause.Jump, isForward = true, isAtEnd = true)
    }

    @Test
    fun aRequestForTheEndWithoutPagesAndWithoutAnEndWaitsForTheLastPage() {
        hasEnd = false
        pageCount = 0
        val state = show(newState(initialPage = 5))
        composeRule.runOnIdle { state.requestScrollToEnd() }
        composeRule.waitForIdle()
        assertPlace(state, page = 5)
        composeRule.runOnIdle { pageCount = 9 }
        composeRule.waitForIdle()
        assertShown("page 8")
        assertPlace(state, page = 8)
    }

    @Test
    fun thePageIsKeptWhileThePagesAreGone() {
        val state = newState(initialPage = 5)
        val saved = showWhileSaving(state)
        stops.clear()
        withPausedClock {
            tapLeft()
            composeRule.mainClock.advanceTimeBy(48)
            composeRule.runOnUiThread { pageCount = 0 }
        }
        assertNotShown("page 6")
        assertNotShown("end")
        assertPlace(state, page = 6)
        assertTrue(stops.isEmpty())

        composeRule.runOnIdle { pageCount = 9 }
        composeRule.waitForIdle()
        assertShown("page 6")
        assertEquals(listOf(5, 6), saved)
        assertEquals(1, stops.size)
        assertStop(6, MoveCause.Relayout, isForward = true)
    }

    @Test
    fun aPageThatWaitsForThePagesIsRestoredWithTheActivity() {
        pageCount = 0
        val tester = StateRestorationTester(composeRule)
        lateinit var state: ReaderPagerState
        tester.setContent {
            state = rememberReaderPagerState("pages", initialPage = 5) { pageCount }
            Pager(state)
        }
        composeRule.runOnIdle { state.requestScrollToPage(7) }
        tester.emulateSavedInstanceStateRestore()
        assertPlace(state, page = 7)
        composeRule.runOnIdle { pageCount = 9 }
        composeRule.waitForIdle()
        assertShown("page 7")
    }

    @Test
    fun settlingEndsATurnAtItsTargetAndLeavesADragAlone() {
        val state = show()
        val settled = state.settled
        withPausedClock {
            drag(from = 0.3f, to = 0.9f, end = {})
            composeRule.runOnUiThread { state.settleNow() }
            assertTrue(settled === state.settled)

            composeRule.onRoot().performTouchInput { up() }
            composeRule.mainClock.advanceTimeByFrame()
            composeRule.runOnUiThread { state.settleNow() }
            assertPlace(state, page = 1)
            assertFalse(state.isTurning)
            assertStop(1, MoveCause.User, isForward = true, stop = state.settled)
            composeRule.mainClock.advanceTimeByFrame()
            assertShown("page 1")
        }
        assertEquals(listOf("1"), places())
        assertShown("page 1")
    }

    @Test
    fun leavingTheScreenDuringATurnRecordsItsPageOnce() {
        val state = newState()
        lateinit var lifecycle: LifecycleRegistry
        val owner =
            object : LifecycleOwner {
                override val lifecycle get() = lifecycle
            }
        lifecycle = LifecycleRegistry.createUnsafe(owner)
        lifecycle.currentState = Lifecycle.State.RESUMED
        composeRule.setContent {
            CompositionLocalProvider(LocalLifecycleOwner provides owner) { Pager(state) }
        }
        composeRule.waitForIdle()
        val first = state.settled
        stops.clear()

        composeRule.runOnUiThread { lifecycle.currentState = Lifecycle.State.STARTED }
        assertTrue(first === state.settled)
        composeRule.runOnUiThread { lifecycle.currentState = Lifecycle.State.RESUMED }

        withPausedClock {
            tapLeft()
            composeRule.mainClock.advanceTimeBy(64)
            assertTrue(first === state.settled)
            composeRule.runOnUiThread { lifecycle.currentState = Lifecycle.State.STARTED }
            assertStop(1, MoveCause.User, isForward = true, stop = state.settled)
        }
        assertEquals(listOf("1"), places())
    }

    @Test
    fun removingThePagerDuringATurnSettlesItAndTheStateStillWorks() {
        val state = newState()
        var isShown by mutableStateOf(true)
        composeRule.setContent { if (isShown) Pager(state) }
        composeRule.waitForIdle()
        withPausedClock {
            tapLeft()
            composeRule.mainClock.advanceTimeBy(48)
            composeRule.runOnUiThread { isShown = false }
        }
        assertStop(1, MoveCause.User, isForward = true, stop = state.settled)

        composeRule.runOnIdle { state.turn(forward = true) }
        assertPlace(state, page = 2)
        assertStop(2, MoveCause.User, isForward = true, stop = state.settled)

        val settled = state.settled
        composeRule.runOnIdle { isShown = true }
        composeRule.waitForIdle()
        assertShown("page 2")
        assertTrue(settled === state.settled)
    }

    @Test
    fun anotherKeyStartsAtItsInitialPage() {
        var key by mutableStateOf("first")
        lateinit var state: ReaderPagerState
        composeRule.setContent {
            val count = if (key == "first") 9 else 3
            state = rememberReaderPagerState(key, initialPage = if (key == "first") 7 else 2) { count }
            Pager(state)
        }
        composeRule.waitForIdle()
        val first = state
        assertShown("page 7")
        stops.clear()
        withPausedClock {
            tapLeft()
            composeRule.mainClock.advanceTimeBy(48)
            composeRule.runOnUiThread { key = "second" }
        }

        assertShown("page 2")
        assertPlace(state, page = 2)
        assertEquals(listOf("2"), places())
        assertStop(2, MoveCause.Restore, isForward = false)
        // The earlier state keeps the page of its turn.
        assertStop(8, MoveCause.User, isForward = true, stop = first.settled)
        tapLeft()
        composeRule.waitForIdle()
        assertShown("end")
    }

    @Test
    fun aRememberedStateCanStartAtTheEnd() {
        var key by mutableStateOf("first")
        lateinit var state: ReaderPagerState
        composeRule.setContent {
            state = rememberReaderPagerState(key, initialPage = 2, isInitiallyAtEnd = key == "second") { pageCount }
            Pager(state)
        }
        composeRule.waitForIdle()
        assertShown("page 2")
        composeRule.runOnIdle { key = "second" }
        composeRule.waitForIdle()
        assertShown("end")
        assertTrue(state.isAtEnd)
    }

    @Test
    fun anotherInitialPageAloneMovesNothing() {
        var initialPage by mutableStateOf(2)
        composeRule.setContent { Pager(rememberReaderPagerState("pages", initialPage) { pageCount }) }
        composeRule.runOnIdle { initialPage = 5 }
        composeRule.waitForIdle()
        assertShown("page 2")
    }

    @Test
    fun oneStateCannotBeInTwoPagers() {
        val state = newState()
        assertThrows(IllegalStateException::class.java) {
            composeRule.setContent {
                Column {
                    Pager(state)
                    Pager(state)
                }
            }
            composeRule.waitForIdle()
        }
    }
}
