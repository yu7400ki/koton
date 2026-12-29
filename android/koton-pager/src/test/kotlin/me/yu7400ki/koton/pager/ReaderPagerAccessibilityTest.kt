package me.yu7400ki.koton.pager

import android.accessibilityservice.AccessibilityServiceInfo
import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityRecord
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.assertHasNoClickAction
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.unit.dp
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** Tests what a [ReaderPager] offers to screen readers. */
class ReaderPagerAccessibilityTest : ReaderPagerTest() {
    private fun button(name: String) = composeRule.onNodeWithContentDescription(name)

    private fun press(name: String) {
        button(name).performSemanticsAction(SemanticsActions.OnClick)
        composeRule.waitForIdle()
    }

    /** Returns the text of the part that a screen reader selects for a touch at [point]. */
    private fun touchExplored(point: Offset): String? {
        val view = (composeRule.onRoot().fetchSemanticsNode().root as ViewRootForTest).view
        val selected = mutableListOf<Int>()
        val manager = composeRule.runOnIdle { view.context.getSystemService(AccessibilityManager::class.java) }
        composeRule.runOnIdle {
            shadowOf(manager).setEnabledAccessibilityServiceList(listOf(AccessibilityServiceInfo()))
            shadowOf(manager).setEnabled(true)
            shadowOf(manager).setTouchExplorationEnabled(true)
        }
        composeRule.waitForIdle()
        val parent = view.parent as ViewGroup
        parent.accessibilityDelegate =
            object : View.AccessibilityDelegate() {
                override fun onRequestSendAccessibilityEvent(
                    host: ViewGroup,
                    child: View,
                    event: AccessibilityEvent
                ): Boolean {
                    if (event.eventType == AccessibilityEvent.TYPE_VIEW_HOVER_ENTER) {
                        val source = AccessibilityRecord::class.java.getMethod("getSourceNodeId").invoke(event) as Long
                        selected += (source shr 32).toInt()
                    }
                    return true
                }
            }
        composeRule.runOnIdle {
            val now = SystemClock.uptimeMillis()
            for (action in listOf(MotionEvent.ACTION_HOVER_ENTER, MotionEvent.ACTION_HOVER_MOVE)) {
                val event = MotionEvent.obtain(now, now, action, point.x, point.y, 0)
                event.source = InputDevice.SOURCE_TOUCHSCREEN
                view.dispatchGenericMotionEvent(event)
                event.recycle()
            }
        }
        val id = selected.lastOrNull() ?: return null
        val hasId = SemanticsMatcher("has the id $id") { it.id == id }
        return nameOf(composeRule.onNode(hasId, useUnmergedTree = true).fetchSemanticsNode())
    }

    /** Returns the description or the text of [node], or that of a part inside, or null without one. */
    private fun nameOf(node: SemanticsNode): String? =
        node.config.getOrNull(SemanticsProperties.ContentDescription)?.single()
            ?: node.config.getOrNull(SemanticsProperties.Text)?.joinToString("")
            ?: node.children.firstNotNullOfOrNull(::nameOf)

    private fun centerOf(text: String): Offset = composeRule
        .onNodeWithText(text)
        .fetchSemanticsNode()
        .boundsInRoot
        .center

    /** Returns when a screen reader reads [matcher] in relation to its surroundings. Later parts are higher. */
    private fun traversalIndexOf(matcher: SemanticsMatcher): Float =
        generateSequence(composeRule.onNode(matcher).fetchSemanticsNode()) { it.parent }
            .firstNotNullOfOrNull { it.config.getOrNull(SemanticsProperties.TraversalIndex) } ?: 0f

    @Composable
    private fun PageWithControl(name: String) {
        Box(Modifier.fillMaxSize()) {
            Box(Modifier.align(Alignment.Center).size(80.dp).clickable {}) { BasicText("control of $name") }
        }
    }

    @Composable
    private fun PagerWithControls(state: ReaderPagerState) {
        ReaderPager(
            state = state,
            onCenterTap = { centerTaps += 1 },
            pageHasControls = { it == 1 },
            end = { PageWithControl("end") }
        ) { if (it == 1) PageWithControl("page 1") else TestPage("page $it") }
    }

    @Test
    fun theButtonsTurnPagesAndTapTheMiddle() {
        show()
        press("Next page")
        assertShown("page 1")
        press("Show or hide the controls")
        assertEquals(1, centerTaps)
        press("Previous page")
        assertShown("page 0")
        assertEquals(listOf("1", "0"), places())
    }

    @Test
    fun aButtonWithoutAPageToTurnToIsDisabled() {
        pageCount = 2
        val state = show()
        button("Previous page").assertIsNotEnabled().assertHasNoClickAction()
        button("Next page").assertIsEnabled().assertHasClickAction()

        composeRule.runOnIdle { state.requestScrollToEnd() }
        composeRule.waitForIdle()
        button("Previous page").assertIsEnabled()
        button("Next page").assertIsNotEnabled()
    }

    @Test
    fun theButtonsCoverTheZonesBesideTheInsets() {
        composeRule.setContent {
            ReaderPager(
                state = rememberReaderPagerState("pages") { pageCount },
                tapInsets = WindowInsets(left = 92.dp, top = 40.dp, bottom = 20.dp),
                onCenterTap = {}
            ) { TestPage("page $it") }
        }
        val next = button("Next page").getUnclippedBoundsInRoot()
        val center = button("Show or hide the controls").getUnclippedBoundsInRoot()
        val previous = button("Previous page").getUnclippedBoundsInRoot()
        assertEquals(listOf(92.dp, 192.dp), listOf(next.left, next.right))
        assertEquals(listOf(192.dp, 312.dp), listOf(center.left, center.right))
        assertEquals(listOf(312.dp, 412.dp), listOf(previous.left, previous.right))
        assertEquals(40.dp, next.top)
        assertEquals(composeRule.onNode(isRoot()).getUnclippedBoundsInRoot().bottom - 20.dp, next.bottom)
    }

    @Test
    fun theNextPageIsOnTheRightWhenPagesGoFromLeftToRight() {
        direction = PageDirection.LeftToRight
        show()
        assertTrue(
            button("Next page").getUnclippedBoundsInRoot().left >
                button("Previous page").getUnclippedBoundsInRoot().left
        )
    }

    @Test
    fun aScreenReaderSelectsTheZonesOverAPage() {
        show()
        assertEquals("Next page", touchExplored(Offset(40f, 400f)))
        assertEquals("Show or hide the controls", touchExplored(Offset(206f, 400f)))
        assertEquals("Previous page", touchExplored(Offset(380f, 400f)))
    }

    @Test
    fun aScreenReaderSelectsTheControlsOfAPageAndTheZonesAroundThem() {
        val state = newState(initialPage = 1)
        composeRule.setContent { PagerWithControls(state) }
        composeRule.waitForIdle()
        assertEquals("control of page 1", touchExplored(centerOf("control of page 1")))
        assertEquals("Next page", touchExplored(Offset(40f, 400f)))
        assertEquals("Previous page", touchExplored(Offset(380f, 400f)))
    }

    @Test
    fun aScreenReaderSelectsTheControlsOfTheEndAndTheZonesAroundThem() {
        val state = newState(isInitiallyAtEnd = true)
        composeRule.setContent { PagerWithControls(state) }
        composeRule.waitForIdle()
        assertEquals("control of end", touchExplored(centerOf("control of end")))
        assertEquals("Previous page", touchExplored(Offset(400f, 100f)))
    }

    @Test
    fun screenReadersReadThePageBeforeTheTurns() {
        val state = newState()
        composeRule.setContent { PagerWithControls(state) }
        for ((page, text) in listOf(0 to "page 0", 1 to "control of page 1", 9 to "control of end")) {
            composeRule.runOnIdle { if (page < 9) state.requestScrollToPage(page) else state.requestScrollToEnd() }
            composeRule.waitForIdle()
            assertTrue(traversalIndexOf(hasText(text)) < traversalIndexOf(hasContentDescription("Previous page")))
        }
    }

    private fun assertNoButtons() {
        for (name in listOf("Next page", "Previous page", "Show or hide the controls")) {
            composeRule.onAllNodesWithContentDescription(name).assertCountEquals(0)
        }
    }

    @Test
    fun thereAreNoButtonsWithoutZonesOrWhileTheUserCannotTurnPages() {
        composeRule.setContent {
            Pager(
                rememberReaderPagerState("pages") { pageCount },
                tapZones = if (userTurnsEnabled) TapZones.None else TapZones.Default
            )
        }
        assertNoButtons()
        userTurnsEnabled = false
        composeRule.waitForIdle()
        assertNoButtons()
    }

    @Test
    fun aZoneThatIsLeftToThePageHasNoButton() {
        val zones = TapZones(right = SideTap.None)
        composeRule.setContent {
            Pager(rememberReaderPagerState("pages") { pageCount }, tapZones = zones, onCenterTap = null)
        }
        button("Next page").assertExists()
        composeRule.onAllNodesWithContentDescription("Previous page").assertCountEquals(0)
        composeRule.onAllNodesWithContentDescription("Show or hide the controls").assertCountEquals(0)
    }

    @Test
    @Config(qualifiers = "+ja")
    fun theDefaultLabelsAreJapaneseOnAJapaneseDevice() {
        show()
        for (name in listOf("次のページ", "前のページ", "操作の部品の表示を切り替える")) button(name).assertExists()
    }

    @Test
    @Config(qualifiers = "+fr")
    fun theDefaultLabelsAreEnglishInOtherLanguages() {
        show()
        button("Next page").assertExists()
    }

    @Test
    fun theAppCanNameTheZones() {
        composeRule.setContent {
            ReaderPager(
                state = rememberReaderPagerState("pages") { pageCount },
                labels = ReaderPagerLabels(center = "Menu"),
                onCenterTap = {}
            ) { TestPage("page $it") }
        }
        button("Menu").assertExists()
        button("Next page").assertExists()
    }
}
