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
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.performTouchInput
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.NotePlacement
import me.yu7400ki.koton.PlacedNoteMark
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.pager.TapZones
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
    private var opensNotes by mutableStateOf(true)
    private var tapZones by mutableStateOf(TapZones.Default)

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
            tapZones = tapZones,
            onCenterTap = { centerTaps += 1 },
            image = {},
            note =
                if (!opensNotes) {
                    null
                } else {
                    {
                        shown = note
                        this@NoteMarksTest.close = ::close
                        Box(Modifier.fillMaxSize().testTag("note $note"))
                    }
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
    fun aTapNearAMarkIsNotForThatOfAnotherPage() {
        document = buildDocument {
            for (index in 0..2) {
                val note = note("注$index")
                if (index > 0) pageBreak()
                paragraph {
                    text("港の朝")
                    noteMark("※", note)
                }
            }
        }
        style = style.copy(notePlacement = NotePlacement.Hidden)
        val state = showReady()
        for (mode in listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages)) {
            change { style = style.copy(mode = mode) }
            for (page in 0..2) {
                change { state.requestScrollToStop(page) }
                val rect = state.markOf(page).rect
                assertEquals("$mode: The marks are at the same place", state.markOf(0).rect, rect)
                val beside =
                    if (mode == ReaderMode.VerticalPages) {
                        Offset(-rect.width() / 2 - 8f, 0f)
                    } else {
                        Offset(0f, rect.height() / 2 + 8f)
                    }
                tap(state.centerOfMark(page) + beside)
                assertTrue("$mode $page", isShown(page))
                change { close() }
            }
        }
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

    /** A document with a small mark after 4 characters, two marks beside each other, and marks at the sides of lines. */
    private fun documentWithSmallMarks(): Document = buildDocument {
        val notes = List(4) { note("注$it。") }.let { it + note { paragraph { noteMark("*", it[0]) } } }
        paragraph {
            text("一二三四")
            noteMark("*", notes[1])
            text("五六七八。")
        }
        repeat(3) { paragraph("あ") }
        paragraph {
            text("一二三四")
            noteMark("*", notes[2])
            noteMark("*", notes[3])
            text("五六七八。")
        }
        repeat(3) { paragraph("あ") }
        paragraph {
            noteMark("*", notes[4])
            text("一二")
        }
    }

    /** Taps [point], closes the note that this opens, and returns its index or null when none opened. */
    private fun noteAt(point: Offset): Int? {
        shown = null
        tap(point)
        return shown?.also { change { close() } }
    }

    private val sides = listOf(Offset(1f, 0f), Offset(-1f, 0f), Offset(0f, 1f), Offset(0f, -1f))

    @Test
    fun aTapNearASmallMarkIsForIt() {
        document = documentWithSmallMarks()
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            change { state.requestScrollTo(TextPosition.Start) }
            // The second one is at the start of its line.
            for (note in listOf(1, 4)) {
                val center = state.centerOfMark(note)
                for (side in sides) {
                    val point = center + side * 23f
                    if (point.x !in 0f..399f || point.y !in 0f..799f) continue
                    assertEquals("$mode $note $side", note, noteAt(point))
                    // The space for the rubies of a mark is a part of it.
                    val isToRuby = if (mode == ReaderMode.VerticalPages) side.x > 0 else side.y < 0
                    val beyond = center + side * 26f
                    val touched = state.hitTest(beyond)?.noteOfMark
                    if (!isToRuby) assertNull("$mode $note $side", touched)
                    assertEquals("$mode $note $side", touched, noteAt(beyond))
                    change { state.requestScrollTo(TextPosition.Start) }
                }
            }
        }
    }

    @Test
    fun aTapBetweenTwoMarksIsForTheNearerOne() {
        document = documentWithSmallMarks()
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            val (first, second) = state.centerOfMark(2) to state.centerOfMark(3)
            val step = second - first
            assertTrue("$mode $step", step.getDistance() < 24)
            // Both are in reach.
            val beside = if (mode == ReaderMode.VerticalPages) Offset(-21f, 0f) else Offset(0f, 21f)
            assertEquals("$mode", 2, noteAt(first + beside))
            assertEquals("$mode", 3, noteAt(second + beside))
            assertEquals("$mode", 2, noteAt(first - step))
            assertEquals("$mode", 3, noteAt(second + step))
            assertEquals("$mode: On a mark, it is for that mark", 2, noteAt(first + step * 0.4f))
            assertEquals("$mode", 3, noteAt(second - step * 0.4f))
        }
    }

    @Test
    fun aTapOnAMarkWithoutANoteIsForNoOtherMark() {
        document = buildDocument {
            val note = note("注の本文。")
            paragraph {
                text("本文")
                noteMark("*", note)
                noteMark("*", 9)
            }
        }
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            assertNull("$mode", noteAt(state.centerOfMark(9)))
            assertEquals("$mode", 0, noteAt(state.centerOfMark(0)))
        }
    }

    @Test
    fun aMarkAtTheStartOfANoteTakesTapsNearIt() {
        document = documentWithSmallMarks()
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode, notePlacement = NotePlacement.PageEnd) }
            change { state.requestScrollTo(TextPosition.Start) }
            val mark = checkNotNull(state.layout).noteMarks.single { it.position.note == 4 }
            change { state.requestScrollTo(mark.position) }
            val center = with(mark.rect) { Offset(centerX(), centerY()) } + checkNotNull(state.layoutOrigin)
            val point = center + if (mode == ReaderMode.VerticalPages) Offset(0f, 20f) else Offset(20f, 0f)
            assertEquals("$mode", mark.mark.note, noteAt(point))
        }
    }

    @Test
    fun aLongMarkTakesTapsOnAllOfIt() {
        document = buildDocument {
            val notes = List(2) { note("注の本文。") }
            paragraph {
                text("本文")
                noteMark("（注の長い合印）", notes[0])
                noteMark("*", notes[1])
            }
        }
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            val rect = state.markOf(0).rect
            val origin = checkNotNull(state.layoutOrigin)
            assertTrue(maxOf(rect.width(), rect.height()) > 60)
            assertEquals("$mode", 0, noteAt(Offset(rect.left + 2, rect.top + 2) + origin))
            assertEquals("$mode", 0, noteAt(Offset(rect.right - 2, rect.bottom - 2) + origin))
            val beside =
                if (mode == ReaderMode.VerticalPages) {
                    Offset(rect.centerX() - 21, rect.top + 2)
                } else {
                    Offset(rect.left + 2, rect.centerY() + 21)
                }
            assertEquals("$mode", 0, noteAt(beside + origin))
        }
    }

    @Test
    fun aLongPressBesideAMarkSelectsTheText() {
        document = documentWithSmallMarks()
        selection = ReaderSelection()
        val state = showReady()
        reader.performTouchInput { longClick(state.centerOfMark(1) + Offset(0f, 18f)) }
        composeRule.waitForIdle()
        assertTrue(!isShown(1))
        assertEquals(TextPosition(0, 4), selection?.range?.start)
    }

    @Test
    @Config(qualifiers = "ja")
    fun marksAreTextInAReaderWithoutNotes() {
        screenReader.turnOn()
        opensNotes = false
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            centerTaps = 0
            tap(state.centerOfMark(1).copy(x = 200f))
            if (mode == ReaderMode.HorizontalScroll) {
                tap(state.centerOfMark(1))
                assertEquals(2, centerTaps)
            } else {
                assertEquals(1, centerTaps)
            }
            assertTrue(partWith("段落1注※1").actions.none { "開く" in it.label })
        }
        goBack()
        assertTrue(activity.isFinishing)
    }

    @Test
    fun aTapOnAMarkOpensItsNoteWithoutZones() {
        tapZones = TapZones.None
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            for (note in 0..1) {
                shown = null
                tap(state.centerOfMark(note))
                assertEquals("$mode", note, shown)
                goBack()
            }
        }
        assertEquals(0, centerTaps)
    }

    @Test
    fun aTapWhileTheTextMovesOpensNothing() {
        // Each page has marks at the same places.
        document = buildDocument {
            val note = note("注の本文。")
            repeat(60) { paragraph { noteMark("※", note) } }
        }
        val state = showReady()
        for (mode in listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages)) {
            change { style = style.copy(mode = mode) }
            change { state.requestScrollTo(TextPosition.Start) }
            val mark = state.centerOfMark(0)
            shown = null
            withPausedClock {
                val side = if (mode == ReaderMode.VerticalPages) 10f else 390f
                reader.performTouchInput { click(Offset(side, 700f)) }
                composeRule.mainClock.advanceTimeBy(64)
                assertTrue("$mode", state.isMoving)
                reader.performTouchInput { click(mark) }
                composeRule.mainClock.advanceTimeByFrame()
            }
            assertNull("$mode", shown)
        }
    }

    @Test
    @Config(qualifiers = "ja")
    fun anOpenNoteAndItsParagraphAreRestored() {
        screenReader.turnOn()
        val tester = StateRestorationTester(composeRule)
        lateinit var state: DocumentReaderState
        tester.setContent {
            state = rememberDocumentReaderState("text")
            Reader(state)
        }
        composeRule.waitForIdle()
        change { partWith("段落1").actions.single().action() }
        assertTrue(isShown(1))
        shown = null
        tester.emulateSavedInstanceStateRestore()
        composeRule.waitForIdle()
        assertTrue(isShown(1))
        withPausedClock {
            composeRule.runOnUiThread { close() }
            composeRule.mainClock.advanceTimeBy(APPEARANCE_MILLIS + 200)
            assertTrue(partWith("段落1").isFocused)
        }
    }

    @Test
    @Config(qualifiers = "ja")
    fun aMarkAtTheEndOfAHeadingIsReadWithIt() {
        screenReader.turnOn()
        document = buildDocument {
            val note = note("注の本文。")
            paragraph {
                text("港の節")
                noteMark("※", note)
                runInHeading(2)
                text("霧が晴れた。")
            }
        }
        showReady()
        val isHeading = SemanticsMatcher.keyIsDefined(SemanticsProperties.Heading)
        composeRule.onNodeWithText("港の節注※").assert(isHeading)
        composeRule.onNodeWithText("霧が晴れた。").assert(!isHeading)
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
