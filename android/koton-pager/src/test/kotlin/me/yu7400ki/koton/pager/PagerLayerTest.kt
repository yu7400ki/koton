package me.yu7400ki.koton.pager

import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.InputModeManager
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.requestFocus
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test

/** Tests the content over the pages of a [LayeredReaderPager]. */
@OptIn(InternalPagerApi::class, ExperimentalTestApi::class)
class PagerLayerTest : ReaderPagerTest() {
    private val shown = mutableListOf<List<Int>>()
    private var starts = 0
    private val taps = mutableListOf<Offset>()
    private var takesTaps = false

    @Composable
    private fun Layered(state: ReaderPagerState, direction: PageDirection) {
        LayeredReaderPager(
            state = state,
            modifier = Modifier,
            direction = direction,
            tapZones = TapZones.Default,
            tapInsets = ReaderPagerDefaults.tapInsets,
            labels = ReaderPagerLabels.Default,
            onCenterTap = null,
            takesTap = {
                taps += it
                takesTaps
            },
            layer = {
                remember { ++starts }
                if (shown.lastOrNull() != visiblePages) shown += visiblePages
                for (page in visiblePages) {
                    Box(Modifier.fillMaxSize().movesWithPage(page).testTag("layer $page")) {
                        Box(Modifier.size(20.dp).focusable().testTag("control $page"))
                    }
                }
            },
            end = { TestPage("end") }
        ) { TestPage("page $it") }
    }

    private fun left(tag: String) = composeRule.onNodeWithTag(tag).fetchSemanticsNode().positionInRoot.x

    private fun assertMovesWithThePages(layoutDirection: LayoutDirection, direction: PageDirection) {
        val state = newState(initialPage = 1)
        composeRule.setContent {
            CompositionLocalProvider(LocalLayoutDirection provides layoutDirection) { Layered(state, direction) }
        }
        composeRule.waitForIdle()
        assertEquals(listOf(1), shown.last())
        for ((to, neighbor) in listOf(0.7f to 2, 0.1f to 0)) {
            drag(from = 0.4f, to = to, end = {})
            composeRule.waitForIdle()
            val expected = if (direction == PageDirection.RightToLeft) neighbor else 2 - neighbor
            assertEquals(listOf(1, expected).sorted(), shown.last())
            for (page in shown.last()) {
                assertNotEquals(0f, left("layer $page"))
                assertEquals(left("page $page"), left("layer $page"), 0f)
            }
            composeRule.onRoot().performTouchInput { cancel() }
            composeRule.runOnIdle { state.requestScrollToPage(1) }
            composeRule.waitForIdle()
        }
    }

    @Test
    fun theLayerMovesWithPagesFromRightToLeft() =
        assertMovesWithThePages(LayoutDirection.Ltr, PageDirection.RightToLeft)

    @Test
    fun theLayerMovesWithPagesFromLeftToRight() =
        assertMovesWithThePages(LayoutDirection.Ltr, PageDirection.LeftToRight)

    @Test
    fun theLayerMovesWithPagesInAUserInterfaceFromRightToLeft() =
        assertMovesWithThePages(LayoutDirection.Rtl, PageDirection.RightToLeft)

    @Test
    fun theLayerStaysWhenPagesTurnToTheEndAndBack() {
        pageCount = 2
        val state = newState()
        composeRule.setContent { Layered(state, PageDirection.RightToLeft) }
        for (turn in 1..2) {
            tapLeft()
            composeRule.waitForIdle()
        }
        assertEquals(emptyList<Int>(), shown.last())
        composeRule.onAllNodesWithTag("layer 1").fetchSemanticsNodes().let { assertEquals(0, it.size) }
        tapRight()
        composeRule.waitForIdle()
        assertEquals(listOf(1), shown.last())
        assertEquals(1, starts)
    }

    @Test
    fun aTapThatIsTakenTurnsNoPage() {
        val state = newState()
        composeRule.setContent { Layered(state, PageDirection.RightToLeft) }
        takesTaps = true
        tapLeft()
        composeRule.waitForIdle()
        assertEquals(0, state.currentPage)
        assertEquals(1, taps.size)
        takesTaps = false
        tapLeft()
        composeRule.waitForIdle()
        assertEquals(1, state.currentPage)
        assertEquals(taps[0], taps[1])
    }

    @Test
    fun keysDoNotMoveTheFocusToTheLayerOfANeighbor() {
        lateinit var inputModes: InputModeManager
        composeRule.setContent {
            inputModes = LocalInputModeManager.current
            Layered(newStateOnce, PageDirection.RightToLeft)
        }
        composeRule.runOnIdle { inputModes.requestInputMode(InputMode.Keyboard) }
        drag(from = 0.4f, to = 0.7f, end = {})
        composeRule.waitForIdle()
        composeRule.onNodeWithTag("control 1").requestFocus().performKeyInput { pressKey(Key.Tab) }
        composeRule.waitForIdle()
        composeRule.onNodeWithTag("control 2").assertIsNotFocused()
    }

    private val newStateOnce by lazy { newState(initialPage = 1) }
}
