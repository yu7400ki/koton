package me.yu7400ki.koton.compose

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.unit.dp
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.pager.MoveCause
import me.yu7400ki.koton.test.ScreenReader
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

/** Tests what a reader of pages offers to screen readers. */
class ReaderAccessibilityTest : ReaderTest() {
    private val screenReader = ScreenReader(composeRule)
    private val buttons = listOf("Next page", "Show or hide the controls", "Previous page")
    private var hasControls by mutableStateOf(false)
    private var imageClicks = 0

    @Composable
    override fun Text(state: DocumentReaderState) {
        DocumentReader(
            document = document,
            font = font,
            modifier = Modifier.requiredSize(size),
            state = state,
            style = style,
            framePolicy = framePolicy,
            contentInsets = contentInsets,
            onCenterTap = {},
            image = {
                Box(Modifier.fillMaxSize()) {
                    Box(Modifier.align(Alignment.Center).size(20.dp).clickable { imageClicks += 1 }) {
                        BasicText("button of ${it.key}")
                    }
                }
            },
            imageHasControls = { hasControls },
            end = if (hasEnd) ({ BasicText("end") }) else null
        )
    }

    @Before
    fun turnOnTheScreenReader() = screenReader.turnOn()

    private val illustrated = buildDocument {
        paragraph {
            text("少年は")
            ruby("灯台", "とうだい")
            text("を見た。")
        }
        paragraph("")
        paragraph("霧が晴れた。")
        image("map", 100f, 100f, "島の地図")
        paragraph("船が来た。")
        image("sign", 40f, 40f)
    }

    @Test
    fun readsTheParagraphsWithoutRubyThenTheButtons() {
        document = illustrated
        show()
        for (mode in listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages)) {
            change { style = ReaderStyle(mode = mode) }
            val text = listOf("少年は灯台を見た。", "霧が晴れた。", "島の地図", "船が来た。", "button of sign")
            val order = if (mode == ReaderMode.VerticalPages) buttons else buttons.reversed()
            assertEquals(text + order, screenReader.read().order)
        }
    }

    @Test
    fun aParagraphOnTwoPagesIsReadWhereItsPartsAre() {
        document = Document.fromPlainText("あいうえお".repeat(200))
        val state = show()
        val read = mutableListOf<String>()
        for (page in 0..state.lastPage) {
            change { state.requestScrollTo(state.startOf(page)) }
            read += screenReader.read().order.first()
        }
        assertTrue(read.size > 1)
        assertEquals(document.text(PositionRange(state.startOf(0), document.end)), read.joinToString(""))
    }

    @Test
    fun aTouchFindsTheParagraphOrTheButtonBesideIt() {
        document = illustrated
        val state = show()
        val first = state.rects(checkNotNull(state.layout?.rangeOf(0..0))).first()
        val left = checkNotNull(composeRule.onNodeWithContentDescription("Next page").fetchSemanticsNode()).boundsInRoot
        val origin = left.topLeft
        assertEquals("少年は灯台を見た。", screenReader.touchExplored(first.center + origin))
        assertEquals("Previous page", screenReader.touchExplored(Offset(first.center.x, 700f) + origin))
        assertEquals("Next page", screenReader.touchExplored(Offset(10f, 700f) + origin))
    }

    @Test
    fun theControlsOfAnImageAndTheButtonsOfThePagesAreBothFound() {
        hasControls = true
        // An image as large as the page.
        document = buildDocument {
            image("map", 2_000f, 4_000f, "島の地図")
            paragraph("船が来た。")
        }
        val state = show()
        for (mode in listOf(ReaderMode.HorizontalPages, ReaderMode.VerticalPages)) {
            change { style = ReaderStyle(mode = mode) }
            val parts = screenReader.read().parts
            assertTrue("$mode: $parts", parts.containsAll(buttons + "島の地図" + "button of map"))
        }
        composeRule.onNodeWithContentDescription("Next page").performSemanticsAction(SemanticsActions.OnClick)
        composeRule.waitForIdle()
        assertEquals(state.startOf(1), state.position)
        assertEquals("船が来た。", screenReader.read().order.first())
    }

    @Test
    fun aDescriptionStandsForAnImageWithoutControls() {
        document = illustrated
        show()
        val parts = screenReader.read().parts
        assertTrue("$parts", "button of map" !in parts && "島の地図" in parts)
        change { hasControls = true }
        val order = screenReader.read().order
        assertEquals(listOf("霧が晴れた。", "島の地図", "button of map", "船が来た。"), order.drop(1).take(4))
    }

    private val scrolled = SemanticsMatcher.keyIsDefined(SemanticsProperties.HorizontalScrollAxisRange) and
        SemanticsMatcher.keyIsDefined(SemanticsActions.ScrollBy)

    /** Scrolls the text as a screen reader does, and returns whether that is possible. */
    private fun scroll(distance: Float): Boolean {
        val action = composeRule.onNode(scrolled).fetchSemanticsNode().config[SemanticsActions.ScrollBy].action
        val scrolls = composeRule.runOnIdle { checkNotNull(action)(distance, 0f) }
        composeRule.waitForIdle()
        return scrolls
    }

    private fun assertRange(value: Float, last: Float) {
        val range = composeRule.onNode(
            scrolled
        ).fetchSemanticsNode().config[SemanticsProperties.HorizontalScrollAxisRange]
        assertEquals(value, range.value(), 0f)
        assertEquals(last, range.maxValue(), 0f)
        assertFalse(range.reverseScrolling)
    }

    @Test
    fun theTextScrollsByPagesToItsEnds() {
        document = document(paragraphs = 6)
        val state = showReady()
        val last = state.lastPage
        assertRange(0f, last + 1f)
        assertFalse(scroll(-100f))
        assertFalse(scroll(0f))
        for (page in 1..last) {
            assertTrue(scroll(1f))
            assertRange(page.toFloat(), last + 1f)
            assertStop(state.startOf(page), MoveCause.User, isForward = true)
        }
        assertTrue(scroll(-1f))
        assertEquals(state.startOf(last - 1), state.position)
        assertTrue(scroll(1f))
        assertTrue(scroll(1f))
        assertTrue(state.isAtEnd)

        hasEnd = false
        change { state.requestScrollTo(state.startOf(last)) }
        assertRange(last.toFloat(), last.toFloat())
        assertFalse(scroll(1f))
    }
}
