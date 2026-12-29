package me.yu7400ki.koton.pager

import android.accessibilityservice.AccessibilityServiceInfo
import android.content.Context
import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeProvider
import android.view.accessibility.AccessibilityRecord
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.assertHasNoClickAction
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** The extra of a node in which Compose tells tests the id of the node that is read after it. */
private const val TRAVERSAL_BEFORE = "android.view.accessibility.extra.EXTRA_DATA_TEST_TRAVERSALBEFORE_VAL"

/** Tests what a [ReaderPager] offers to screen readers. */
class ReaderPagerAccessibilityTest : ReaderPagerTest() {
    private fun button(name: String) = composeRule.onNodeWithContentDescription(name)

    private fun press(name: String) {
        button(name).performSemanticsAction(SemanticsActions.OnClick)
        composeRule.waitForIdle()
    }

    @Before
    fun turnOnTheScreenReader() {
        val manager = RuntimeEnvironment.getApplication().getSystemService(Context.ACCESSIBILITY_SERVICE)
        with(shadowOf(manager as AccessibilityManager)) {
            setEnabledAccessibilityServiceList(listOf(AccessibilityServiceInfo()))
            setEnabled(true)
            setTouchExplorationEnabled(true)
        }
    }

    private val view: View
        get() = (composeRule.onRoot().fetchSemanticsNode().root as ViewRootForTest).view

    /**
     * What a screen reader finds: the [parts] with a name, in which a part is after the one that it is inside of, and
     * the [order] in which it reads those that are not only a surrounding.
     */
    private class Reading(val parts: List<String>, val order: List<String>)

    /** Reads the nodes that the system gives to a screen reader, which leaves out the covered ones. */
    private fun read(): Reading {
        val view = view
        val parts = mutableListOf<String>()
        val next = mutableMapOf<Int, Int>()
        val getChildId = AccessibilityNodeInfo::class.java.getMethod("getChildId", Int::class.java)

        fun visit(id: Int) {
            val info = view.accessibilityNodeProvider.createAccessibilityNodeInfo(id) ?: return
            (info.contentDescription ?: info.text)?.let { parts += "$it" }
            info.extras.getInt(TRAVERSAL_BEFORE, -1).let { if (it != -1) next[id] = it }
            for (index in 0 until info.childCount) visit((getChildId.invoke(info, index) as Long shr 32).toInt())
        }
        composeRule.runOnUiThread { visit(AccessibilityNodeProvider.HOST_VIEW_ID) }
        val order = generateSequence(next.keys.firstOrNull { it !in next.values }) { next[it] }.mapNotNull(::nameOf)
        return Reading(parts, order.toList())
    }

    /** Returns the text of the part that a screen reader selects for a touch at [point]. */
    private fun touchExplored(point: Offset): String? {
        val selected = mutableListOf<Int>()
        val view = view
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
        return selected.lastOrNull()?.let(::nameOf)
    }

    private fun nameOf(id: Int): String? {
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

    @Composable
    private fun PageWithControl(name: String, modifier: Modifier = Modifier, buttons: @Composable () -> Unit = {}) {
        Box(Modifier.fillMaxSize().then(modifier)) {
            buttons()
            Box(Modifier.align(Alignment.Center).size(80.dp).clickable {}) { BasicText("control of $name") }
        }
    }

    /** Content that is higher than the screen. Its control is at the middle of the screen before it scrolls. */
    @Composable
    private fun ScrollingPage(name: String, scroll: ScrollState, buttons: @Composable () -> Unit) {
        Box(Modifier.fillMaxSize().verticalScroll(scroll)) {
            buttons()
            Box(Modifier.fillMaxWidth().height(1_400.dp)) {
                Box(Modifier.align(Alignment.TopCenter).padding(top = 400.dp).size(80.dp).clickable {}) {
                    BasicText("control of $name")
                }
            }
        }
    }

    @Composable
    private fun PagerWithControls(state: ReaderPagerState) {
        ReaderPager(
            state = state,
            onCenterTap = { centerTaps += 1 },
            end = { PageWithControl("end") }
        ) { if (it == 1) PageWithControl("page 1") { ScreenReaderButtons() } else TestPage("page $it") }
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

    private val buttons = listOf("Next page", "Show or hide the controls", "Previous page")

    /** Asserts that a screen reader reads [content] and then each button once. */
    private fun assertRead(vararg content: String) {
        val reading = read()
        assertEquals(content.toList() + buttons, reading.order)
        assertEquals((content.toList() + buttons).sorted(), reading.parts.sorted())
    }

    @Test
    fun screenReadersReadThePartsOfAPageAndTheEndBeforeTheButtons() {
        val state = newState()
        composeRule.setContent { PagerWithControls(state) }
        composeRule.runOnIdle { state.requestScrollToPage(1) }
        composeRule.waitForIdle()
        assertRead("control of page 1")
        composeRule.runOnIdle { state.requestScrollToEnd() }
        composeRule.waitForIdle()
        assertRead("control of end")
    }

    @Test
    fun screenReadersReadTheOverlayBeforeTheButtonsOverAPageWithoutADescription() {
        composeRule.setContent {
            ReaderPager(
                state = rememberReaderPagerState("pages") { pageCount },
                onCenterTap = {},
                overlay = { BasicText("${it + 1} / $pageCount", Modifier.align(Alignment.BottomCenter)) }
            ) { Box(Modifier.fillMaxSize()) }
        }
        composeRule.waitForIdle()
        assertRead("1 / 9")
    }

    @Test
    fun aScreenReaderFindsTheControlsAndTheButtonsOfAScrollingEnd() {
        val scroll = ScrollState(0)
        val state = newState(isInitiallyAtEnd = true)
        composeRule.setContent {
            ReaderPager(
                state = state,
                onCenterTap = {},
                end = { ScrollingPage("end", scroll) { ScreenReaderButtons() } }
            ) { TestPage("page $it") }
        }
        composeRule.waitForIdle()
        assertRead("control of end")
        assertEquals("control of end", touchExplored(centerOf("control of end")))
        val bounds = buttons.map { button(it).getUnclippedBoundsInRoot() }
        assertEquals(composeRule.onNode(isRoot()).getUnclippedBoundsInRoot().height, bounds[0].height)

        composeRule.runOnIdle { runBlocking { scroll.scrollTo(250) } }
        composeRule.waitForIdle()
        assertRead("control of end")
        assertEquals("the buttons stay on the screen", bounds, buttons.map { button(it).getUnclippedBoundsInRoot() })
        for ((x, name) in listOf(40f to "Next page", 206f to "Show or hide the controls", 380f to "Previous page")) {
            assertEquals(name, touchExplored(Offset(x, 700f)))
        }
        press("Previous page")
        assertShown("page 8")
    }

    // Robolectric does not subtract a Region on Android 7, so there the covered parts are not left out.
    @Test
    @Config(sdk = [31, 33, 34, 35, 36])
    fun aScreenReaderFindsTheButtonsBetweenThePartsOfAScrollingEndAndALongListOutsideOfThePager() {
        val scroll = ScrollState(0)
        val state = newState(isInitiallyAtEnd = true)
        var showsList by mutableStateOf(false)
        composeRule.setContent {
            Box(Modifier.fillMaxSize()) {
                ReaderPager(
                    state = state,
                    onCenterTap = {},
                    end = {
                        Column(
                            modifier = Modifier.fillMaxSize().verticalScroll(scroll),
                            verticalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            ScreenReaderButtons()
                            repeat(20) { part ->
                                Box(Modifier.fillMaxWidth().height(80.dp).clickable { showsList = true }) {
                                    BasicText("part $part")
                                }
                            }
                        }
                    }
                ) { TestPage("page $it") }
                if (showsList) {
                    LazyColumn(Modifier.fillMaxSize()) {
                        items(100) { Box(Modifier.fillMaxWidth().height(80.dp).clickable {}) { BasicText("row $it") } }
                    }
                }
            }
        }
        for (position in listOf(0, 30, 500)) {
            composeRule.runOnIdle { runBlocking { scroll.scrollTo(position) } }
            composeRule.waitForIdle()
            val order = read().order
            assertEquals(buttons, order.takeLast(3))
            assertTrue(order.size > 10 && order.dropLast(3).all { it.startsWith("part") })
        }

        composeRule.onNodeWithText("part 9").performSemanticsAction(SemanticsActions.OnClick)
        composeRule.waitForIdle()
        val rows = read().order
        assertTrue(rows.size > 10 && rows.all { it.startsWith("row") })
        composeRule.runOnIdle { showsList = false }
        composeRule.waitForIdle()
        assertEquals(buttons, read().order.takeLast(3))
    }

    @Test
    fun aScreenReaderFindsTheDescriptionTheControlsAndTheButtonsOfAPage() {
        val state = newState()
        composeRule.setContent {
            ReaderPager(state, onCenterTap = {}) {
                PageWithControl("page $it", Modifier.semantics { contentDescription = "page $it" }) {
                    ScreenReaderButtons()
                }
            }
        }
        composeRule.waitForIdle()
        val reading = read()
        assertEquals("page 0", reading.parts.first())
        assertEquals((listOf("page 0", "control of page 0") + buttons).sorted(), reading.parts.sorted())
        assertEquals(listOf("control of page 0") + buttons, reading.order)
    }

    @Test
    fun thereIsOneSetOfButtonsBesideNeighborsAndDuringTurns() {
        val state = newState()
        composeRule.setContent {
            ReaderPager(state, onCenterTap = {}, beyondViewportPageCount = 1) {
                if (it in 1..2) PageWithControl("page $it") { ScreenReaderButtons() } else TestPage("page $it")
            }
        }
        composeRule.waitForIdle()

        fun assertOneSet() {
            for (name in buttons) composeRule.onAllNodesWithContentDescription(name).assertCountEquals(1)
        }
        assertOneSet()
        for (name in listOf("Next page", "Next page", "Next page", "Previous page", "Previous page", "Previous page")) {
            composeRule.mainClock.autoAdvance = false
            button(name).performSemanticsAction(SemanticsActions.OnClick)
            repeat(40) {
                composeRule.mainClock.advanceTimeByFrame()
                assertOneSet()
            }
            composeRule.mainClock.autoAdvance = true
            composeRule.waitForIdle()
        }
        assertEquals(0, state.settledPage)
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
            ) { ScreenReaderButtons() }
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
