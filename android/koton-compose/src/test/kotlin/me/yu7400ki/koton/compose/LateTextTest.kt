package me.yu7400ki.koton.compose

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.click
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.performTouchInput
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.pager.MoveCause
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Shows a document without blocks until the text is there. */
class LateTextTest : ReaderTest() {
    private val none = Document.fromPlainText("")
    private val text = buildDocument {
        val note = note("注の本文。")
        repeat(30) {
            paragraph {
                text("あ".repeat(100))
                noteMark("※", note)
            }
        }
    }
    private val place = TextPosition(20, 0)
    private lateinit var state: DocumentReaderState
    private lateinit var selection: ReaderSelection

    @Composable
    override fun Text(state: DocumentReaderState) {
        this.state = state
        selection = rememberReaderSelection()
        DocumentReader(
            document,
            font,
            Modifier.requiredSize(size).testTag("reader"),
            state,
            selection,
            style,
            contentInsets = contentInsets,
            selectionMenu = {},
            note = { Part("note $note") },
            end = { Part("end") }
        )
    }

    @Composable
    private fun Part(name: String) {
        Box(Modifier.fillMaxSize().testTag(name))
    }

    private fun isShown(name: String) = composeRule.onAllNodesWithTag(name).fetchSemanticsNodes().isNotEmpty()

    private fun assertWaits(message: String) {
        assertEquals(message, place, state.position)
        assertEquals(message, false, state.isAtEnd)
        assertNull(message, state.settled)
    }

    private fun assertPlaceIsShown(message: String, cause: MoveCause = MoveCause.Restore) {
        assertEquals(message, ReaderStatus.Ready, state.status)
        assertEquals(message, place, state.position)
        assertEquals(message, listOf(cause), stops.map { it.cause })
        assertEquals(message, place, stops.single().position)
    }

    @Test
    fun thePlaceWaitsForTheText() {
        document = none
        var shown by mutableStateOf(newState(place))
        composeRule.setContent { key(shown) { Reader(shown) } }
        for (mode in ReaderMode.entries) {
            change {
                document = none
                style = ReaderStyle(mode)
                stops.clear()
                shown = newState(place)
            }
            assertEquals("$mode", ReaderStatus.Blank, state.status)
            assertWaits("$mode")
            swipeForward()
            assertWaits("$mode after a swipe")
            change { document = text }
            assertPlaceIsShown("$mode")
        }
    }

    @Test
    fun theAppCanMoveThePlaceBeforeTheText() {
        document = none
        show(newState(TextPosition(3, 0)))
        change { state.requestScrollTo(place) }
        assertWaits("request")
        change { state.requestScrollToStop(0) }
        assertWaits("stop")
        change { document = text }
        assertPlaceIsShown("text", MoveCause.Jump)
        change { document = none }
        assertEquals("The text can go away", place, state.position)
        change { state.requestScrollToEnd() }
        assertEquals(true, state.isAtEnd)
        stops.clear()
        change { document = text }
        assertTrue(state.isAtEnd && isShown("end"))
        assertEquals(place, state.position)
        assertStop(place, MoveCause.Jump, isForward = true, isAtEnd = true)
    }

    @Test
    fun plainTextInPlaceOfTheLayoutWaitsToo() {
        isSubstituted = true
        document = none
        show(newState(place))
        assertWaits("substitute")
        change { document = text }
        assertEquals(place, state.position)
    }

    @Test
    fun whatWasSavedWaitsForTheText() {
        document = text
        val restorer = StateRestorationTester(composeRule)
        restorer.setContent { Reader(rememberDocumentReaderState("text")) }
        composeRule.waitForIdle()
        change { state.requestScrollTo(place) }
        val range = PositionRange(place, TextPosition(20, 5))
        val mark = checkNotNull(state.layout).noteMarks.first { it.position.block == 20 }.rect
        reader.performTouchInput { click(Offset(mark.centerX(), mark.centerY()) + checkNotNull(state.layoutOrigin)) }
        composeRule.waitForIdle()
        assertTrue(isShown("note 0"))
        change { selection.select(range) }
        document = none
        stops.clear()
        restorer.emulateSavedInstanceStateRestore()
        assertWaits("restored")
        assertTrue("The note is one of the text", !isShown("note 0"))
        change { document = text }
        assertPlaceIsShown("restored")
        assertEquals(range, selection.range)
        assertTrue(isShown("note 0"))
        change { document = document("い") }
        assertTrue(!isShown("note 0"))
        assertNull(selection.range)
        change { document = text }
        assertTrue("The note of another text stays closed", !isShown("note 0"))
    }
}
