package me.yu7400ki.koton.compose

import android.app.Activity
import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.performTouchInput
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.NotePlacement
import me.yu7400ki.koton.PlacedNoteMark
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.test.ScreenReader
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config

/** Tests what a reader does with the marks of notes. */
@Config(shadows = [NoMagnifier::class])
class NoteMarksTest : ReaderTest() {
    private val screenReader = ScreenReader(composeRule)
    private var colors by mutableStateOf(ReaderColors(text = Color.Black, background = Color.White))
    private var selection by mutableStateOf<ReaderSelection?>(null)
    private lateinit var activity: Activity
    private var centerTaps = 0

    /** The note that is shown, or null without one. */
    private var shown: Int? = null
    private var close: () -> Unit = {}

    private val modes = listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages, ReaderMode.HorizontalScroll)

    init {
        hasEnd = false
        document = documentWithMarks()
    }

    /** Paragraphs with a mark near their start, of which the last one refers to a note that the document lacks. */
    private fun documentWithMarks(length: Int = 12): Document = buildDocument {
        val notes = List(3) { note("注${it}の本文") }
        for (index in 0..3) {
            paragraph {
                text("段落$index")
                noteMark("※$index", notes.getOrNull(index) ?: 9)
                text("の続き。" + "霧が晴れた。".repeat(length))
            }
        }
    }

    @Composable
    override fun Text(state: DocumentReaderState) {
        activity = LocalContext.current as Activity
        DocumentReader(
            document = document,
            font = font,
            modifier = Modifier.requiredSize(size).testTag("reader"),
            state = state,
            selection = selection,
            style = style,
            colors = colors,
            contentInsets = WindowInsets(0, 0, 0, 0),
            onCenterTap = { centerTaps += 1 },
            image = {},
            note = { note, close ->
                shown = note
                this.close = close
                Box(Modifier.fillMaxSize().testTag("note $note"))
            }
        )
    }

    private fun isShown(note: Int) = composeRule.onAllNodes(hasTestTag("note $note")).fetchSemanticsNodes().isNotEmpty()

    private fun DocumentReaderState.markOf(note: Int): PlacedNoteMark =
        checkNotNull(layout).noteMarks.first { it.mark.note == note }

    private fun DocumentReaderState.centerOfMark(note: Int): Offset =
        with(markOf(note).rect) { Offset(centerX(), centerY()) } + checkNotNull(layoutOrigin)

    private fun tap(point: Offset) {
        reader.performTouchInput { click(point) }
        composeRule.waitForIdle()
    }

    private fun goBack() {
        composeRule.runOnUiThread { (activity as ComponentActivity).onBackPressedDispatcher.onBackPressed() }
        composeRule.waitForIdle()
    }

    @Test
    fun aTapOnAMarkShowsItsNoteAndNothingElse() {
        val state = showReady()
        for (mode in modes) {
            for (placement in NotePlacement.entries) {
                change { style = style.copy(mode = mode, notePlacement = placement) }
                change { state.requestScrollTo(TextPosition.Start) }
                stops.clear()
                for (note in 0..1) {
                    tap(state.centerOfMark(note))
                    assertTrue("$mode $placement", isShown(note))
                    change { close() }
                    assertTrue("$mode $placement", !isShown(note))
                }
                assertEquals("$mode $placement", emptyList<ReaderStop>(), stops)
            }
        }
        assertEquals(0, centerTaps)
        // The text beside the mark is a part of the page.
        tap(state.centerOfMark(0) + Offset(0f, 200f))
        assertEquals(1, centerTaps)
        assertTrue(!isShown(0))
    }

    @Test
    fun aClickOfAMouseOnAMarkShowsItsNote() {
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            stops.clear()
            reader.performMouseInput { click(state.centerOfMark(0)) }
            composeRule.mainClock.advanceTimeBy(1_000)
            composeRule.waitForIdle()
            assertTrue("$mode", isShown(0))
            change { close() }
            assertEquals("$mode", emptyList<ReaderStop>(), stops)
        }
        assertEquals(0, centerTaps)
    }

    @Test
    fun theBackGestureClosesTheNoteBeforeItLeaves() {
        val state = showReady()
        tap(state.centerOfMark(1))
        assertTrue(isShown(1))
        goBack()
        assertTrue(!isShown(1))
        assertTrue(!activity.isFinishing)
        goBack()
        assertTrue(activity.isFinishing)
    }

    @Test
    fun aMarkWithoutANoteIsTextLikeOther() {
        val state = showReady()
        change { style = style.copy(mode = ReaderMode.HorizontalScroll) }
        tap(state.centerOfMark(9))
        assertTrue(!isShown(9))
        assertEquals(1, centerTaps)
    }

    @Test
    fun aTapOnAMarkFirstEndsTheSelection() {
        selection = ReaderSelection()
        val state = showReady()
        change { selection?.select(PositionRange(TextPosition(1, 20), TextPosition(1, 22))) }
        tap(state.centerOfMark(0))
        assertNull(selection?.range)
        assertTrue(!isShown(0))
        tap(state.centerOfMark(0))
        assertTrue(isShown(0))
    }

    @Test
    fun anotherDocumentClosesTheNote() {
        val state = showReady()
        tap(state.centerOfMark(0))
        change { document = document("い") }
        assertTrue(!isShown(0))
    }

    @Test
    fun marksHaveTheirColor() {
        showReady()
        for (mode in modes) {
            change {
                style = style.copy(mode = mode)
                colors = ReaderColors(text = Color.Black, background = Color.White, noteMark = Color.Red)
            }
            assertTrue("$mode", pixels().boundsOf { it == Color.Red } != null)
            change { colors = ReaderColors(text = Color.Black, background = Color.White) }
            assertNull("$mode", pixels().boundsOf { it == Color.Red })
        }
    }

    private fun partWith(text: String): SemanticsNode = composeRule.onNode(
        SemanticsMatcher("has $text") { node ->
            node.config.getOrNull(SemanticsProperties.Text)?.joinToString("")?.contains(text) == true
        },
        useUnmergedTree = true
    ).fetchSemanticsNode()

    private val SemanticsNode.actions get() = config.getOrNull(SemanticsActions.CustomActions).orEmpty()

    private val SemanticsNode.isFocused get() = config.getOrNull(SemanticsProperties.Focused) == true

    @Test
    @Config(qualifiers = "ja")
    fun screenReadersReadTheMarksAndOpenTheirNotes() {
        screenReader.turnOn()
        showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            val part = partWith("段落1")
            assertTrue(part.config[SemanticsProperties.Text].joinToString("").startsWith("段落1注※1の続き。霧が"))
            val action = part.actions.single()
            assertEquals("注※1を開く", action.label)
            change { action.action() }
            assertTrue("$mode", isShown(1))
            change { close() }
            withPausedClock {
                composeRule.mainClock.advanceTimeBy(APPEARANCE_MILLIS + 100)
                assertTrue("$mode", partWith("段落1").isFocused)
                assertTrue(!partWith("段落0").isFocused)
            }
            assertTrue(!partWith("段落1").isFocused)
            // A mark without a note has only a name.
            assertEquals(emptyList<Any>(), partWith("段落3注※3").actions)
        }
    }

    @Test
    @Config(qualifiers = "ja")
    fun screenReadersGoFromANoteToItsMark() {
        screenReader.turnOn()
        document = documentWithMarks(length = 200)
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            change { state.requestScrollTo(TextPosition(0, 0, 2)) }
            val action = partWith("注2の本文").actions.single()
            assertEquals("注※2の本文に戻る", action.label)
            withPausedClock {
                composeRule.runOnUiThread { action.action() }
                composeRule.mainClock.advanceTimeBy(APPEARANCE_MILLIS + 200)
                assertTrue("$mode", partWith("段落2").isFocused)
            }
            assertNull(state.position.note)
        }
    }

    @Test
    @Config(qualifiers = "ja")
    fun thePlaceStaysWhenTheMarkOfANoteIsOnTheScreen() {
        screenReader.turnOn()
        document = documentWithMarks(length = 1)
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            change { state.requestScrollTo(TextPosition(0, 0, 2)) }
            stops.clear()
            val action = partWith("注2の本文").actions.single()
            withPausedClock {
                composeRule.runOnUiThread { action.action() }
                composeRule.mainClock.advanceTimeBy(APPEARANCE_MILLIS + 200)
                assertTrue("$mode", partWith("段落2").isFocused)
            }
            assertEquals("$mode", emptyList<ReaderStop>(), stops)
        }
    }
}
