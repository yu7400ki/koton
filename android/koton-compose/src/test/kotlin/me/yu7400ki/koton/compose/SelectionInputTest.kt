package me.yu7400ki.koton.compose

import android.widget.Magnifier
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.text.selection.LocalTextSelectionColors
import androidx.compose.foundation.text.selection.TextSelectionColors
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.TouchInjectionScope
import androidx.compose.ui.test.click
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.pager.MoveCause
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config
import org.robolectric.annotation.Implementation
import org.robolectric.annotation.Implements

private val ink = Color.Black
private val paper = Color.White
private val highlight = Color.Yellow
private val handle = Color.Red

private const val SENTENCE = "私は図書館で本を読む。"

/** A magnifier that shows nothing. The tests have no surface to magnify. */
@Implements(Magnifier::class)
class NoMagnifier {
    @Implementation
    fun show(sourceX: Float, sourceY: Float) = Unit

    @Implementation
    fun show(sourceX: Float, sourceY: Float, x: Float, y: Float) {
        places += Offset(sourceX, sourceY) to Offset(x, y)
    }

    @Implementation
    fun update() = Unit

    @Implementation
    fun dismiss() {
        dismissals += 1
    }

    companion object {
        /** What was magnified in the root, and where the middle of the magnifier was. */
        val places = mutableListOf<Pair<Offset, Offset>>()
        var dismissals = 0
    }
}

/** Tests the gestures that select text, and what a reader shows of a selection. */
@Config(shadows = [NoMagnifier::class])
class SelectionInputTest : ReaderTest() {
    private var selection by mutableStateOf<ReaderSelection?>(ReaderSelection())
    private var edges by mutableStateOf(ObscuredEdges.None)
    private var image: @Composable (Block.Image) -> Unit by mutableStateOf({})
    private val feedback = mutableListOf<HapticFeedbackType>()
    private var longPresses = 0
    private var centerTaps = 0

    private val haptics =
        object : HapticFeedback {
            override fun performHapticFeedback(hapticFeedbackType: HapticFeedbackType) {
                feedback += hapticFeedbackType
            }
        }

    init {
        hasEnd = false
        document = sentences()
    }

    private fun sentences(name: String = SENTENCE) = Document.fromPlainText(
        List(60) {
            name.repeat(6)
        }.joinToString("\n")
    )

    @Composable
    override fun Text(state: DocumentReaderState) {
        CompositionLocalProvider(
            LocalHapticFeedback provides haptics,
            LocalTextSelectionColors provides TextSelectionColors(handle, highlight)
        ) {
            DocumentReader(
                document = document,
                font = font,
                modifier = Modifier.requiredSize(size).testTag("reader"),
                state = state,
                selection = selection,
                style = style,
                colors = ReaderColors(ink, paper),
                contentInsets = contentInsets,
                obscuredEdges = { edges },
                onCenterTap = { centerTaps += 1 },
                onTextLongPress = { longPresses += 1 },
                image = image,
                end = if (hasEnd) ({ Box(Modifier.fillMaxSize()) }) else null
            )
        }
    }

    private val modes = listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages, ReaderMode.HorizontalScroll)

    private val range get() = selection?.range
    private val text get() = selection?.text

    private fun range(start: Int, end: Int, block: Int = 0) =
        PositionRange(TextPosition(block, start), TextPosition(block, end))

    private fun DocumentReaderState.centerOf(offset: Int, block: Int = 0) =
        rects(character(block, offset)).single().center

    private fun touch(block: TouchInjectionScope.() -> Unit) {
        reader.performTouchInput(block)
        composeRule.waitForIdle()
    }

    private fun TouchInjectionScope.press(point: Offset) {
        down(point)
        advanceEventTime(viewConfiguration.longPressTimeoutMillis + 100)
        move()
    }

    /** The place of the handle at the start or the end of [range], which is on the reader. */
    private fun DocumentReaderState.handleOf(isStart: Boolean): Offset {
        val rects = rects(checkNotNull(range))
        val isVertical = style.mode == ReaderMode.VerticalPages
        val rect = if (isStart) rects.first() else rects.last()
        return when {
            isVertical && isStart -> rect.topRight + Offset(12f, if (rect.top >= 36) -12f else 12f)
            isVertical || isStart -> rect.bottomLeft + Offset(-12f, 12f)
            else -> rect.bottomRight + Offset(12f, 12f)
        }
    }

    @Test
    fun aLongPressSelectsAWordAndTheDragKeepsIt() {
        val state = showReady()
        for (mode in modes) {
            change {
                style = style.copy(mode = mode)
                selection?.clear()
            }
            feedback.clear()
            val page = state.position
            touch { press(state.centerOf(3)) }
            assertEquals("$mode", "図書館", text)
            assertEquals(listOf(HapticFeedbackType.LongPress), feedback)
            touch { moveTo(state.centerOf(7) + (state.centerOf(8) - state.centerOf(7)) * 0.8f) }
            assertEquals("$mode", "図書館で本を", text)
            touch { moveTo(state.centerOf(0) + (state.centerOf(0) - state.centerOf(1)) * 0.3f) }
            assertEquals("$mode", "私は図書館", text)
            touch { up() }
            assertEquals(page, state.position)
            assertEquals(0, longPresses)
            assertEquals(0, centerTaps)
            assertEquals(listOf(HapticFeedbackType.LongPress), feedback)
        }
    }

    @Test
    fun theHandlesMoveTheEndsByCharactersAndTradePlaces() {
        val state = showReady()
        for (mode in modes) {
            change {
                style = style.copy(mode = mode)
                selection?.select(range(5, 8))
            }
            feedback.clear()
            val step = state.centerOf(6) - state.centerOf(5)
            touch {
                down(state.handleOf(isStart = false))
                moveBy(step)
            }
            assertEquals("$mode", range(5, 9), range)
            assertEquals(listOf(HapticFeedbackType.TextHandleMove), feedback)
            touch { moveBy(-step * 3f) }
            assertEquals("$mode", range(5, 6), range)
            touch { moveBy(-step) }
            assertEquals("The range stays at $mode", range(5, 6), range)
            touch { moveBy(-step * 2f) }
            assertEquals("$mode", range(3, 5), range)
            touch { up() }

            touch {
                down(state.handleOf(isStart = true))
                moveBy(step * 2f)
            }
            assertEquals("$mode", range(4, 5), range)
            touch {
                moveBy(step * 2f)
                up()
            }
            assertEquals("$mode", range(5, 7), range)
            assertEquals(TextPosition.Start, state.position)
            assertEquals(0, centerTaps)
        }
    }

    @Test
    fun aTouchBetweenTwoHandlesMovesTheNearerOne() {
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            for (isStart in listOf(true, false)) {
                change { selection?.select(range(5, 6)) }
                val step = state.centerOf(6) - state.centerOf(5)
                val (near, far) = listOf(isStart, !isStart).map { state.handleOf(it) }
                touch {
                    // The areas of the two have only a few pixels in common.
                    down(near + (far - near) * 0.47f)
                    moveBy(if (isStart) -step * 2f else step * 2f)
                    up()
                }
                assertEquals("$mode $isStart", if (isStart) range(3, 6) else range(5, 8), range)
            }
        }
    }

    @Test
    fun theHandlesOfAPageStayClearOfTheBars() {
        val state = showReady()
        for (mode in listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages)) {
            change { style = style.copy(mode = mode) }
            val layout = checkNotNull(state.layout)
            val last = if (mode == ReaderMode.VerticalPages) 0 else layout.linesOf(0).last
            change { selection?.select(PositionRange(TextPosition.Start, layout.lines[last].range.end)) }
            change { edges = ObscuredEdges(EdgeBar(100.dp), EdgeBar(120.dp)) }
            val handles = checkNotNull(pixels().boundsOf { it == handle })
            assertEquals("$mode", 100f, handles.top, 1f)
            assertEquals("$mode", 680f, handles.bottom, 1f)
            val step = state.centerOf(1) - state.centerOf(0)
            val start = checkNotNull(state.layoutOrigin) + layout.rects(character(0, 0)).single().rect.run {
                if (mode == ReaderMode.VerticalPages) Offset(right + 12, 0f) else Offset(left - 12, 0f)
            }
            touch {
                down(Offset(start.x, 115f))
                moveBy(step * 8f)
                up()
            }
            assertEquals("$mode", TextPosition(0, 8), range?.start)
            change {
                edges = ObscuredEdges.None
                selection?.clear()
            }
        }
    }

    @Test
    fun aSelectionOfTheAppEndsTheDrag() {
        val state = showReady()
        touch { press(state.centerOf(3)) }
        change { selection?.select(range(20, 25)) }
        touch {
            moveTo(state.centerOf(9))
            up()
        }
        assertEquals(range(20, 25), range)
    }

    @Test
    fun theMagnifierFollowsAnotherStateAndAnotherDensity() {
        size = DpSize(260.dp, 460.dp)
        var state by mutableStateOf(newState())
        composeRule.setContent { Reader(state) }
        composeRule.waitForIdle()
        fun assertMagnifies(message: String) {
            change { selection?.clear() }
            NoMagnifier.places.clear()
            touch { press(state.centerOf(3)) }
            assertEquals(message, state.centerOf(3), NoMagnifier.places.last().first)
            touch { moveTo(state.centerOf(6)) }
            assertEquals(message, state.centerOf(6), NoMagnifier.places.last().first)
            touch { up() }
        }
        assertMagnifies("first")
        change {
            state = newState()
            document = sentences("港は船で来る人を待つ。")
        }
        assertMagnifies("another state")
        change { density = Density(1.5f) }
        assertMagnifies("another density")
    }

    @Test
    fun aNoteInTwoSmallLinesIsSelectedWithoutGaps() {
        document = buildDocument {
            paragraph {
                text("港の町。")
                warichu("（昔は小さな村だった）")
                text("の朝。")
            }
        }
        val state = showReady()
        for (mode in modes) {
            change {
                style = style.copy(mode = mode)
                selection?.clear()
            }
            // The first of the two lines has five characters.
            touch { press(state.centerOf(5)) }
            touch {
                moveTo(state.centerOf(12))
                up()
            }
            val selected = checkNotNull(range)
            assertEquals("$mode", TextPosition(0, 5), selected.start)
            assertTrue("$mode", selected.end > TextPosition(0, 11))
            val image = pixels()
            val isVertical = mode == ReaderMode.VerticalPages
            for (offset in 5 until selected.end.offset - 1) {
                val before = state.rects(character(0, offset)).single()
                val after = state.rects(character(0, offset + 1)).single()
                val isOnSameLine = if (isVertical) before.left == after.left else before.top == after.top
                val seam = if (isVertical) before.bottomLeft + Offset(1f, 0f) else before.topRight + Offset(0f, 1f)
                assertTrue("$mode $offset", !isOnSameLine || image[seam] != paper)
            }
            val ends = checkNotNull(checkNotNull(state.layout).endsOf(selected))
            // The handle at the end is at the second of the two lines and moves the end along it.
            val last = ends.last.rect
            val handle = Offset(if (isVertical) last.left - 12 else last.right + 12, last.bottom + 12)
            val step = state.centerOf(11) - state.centerOf(12)
            touch {
                down(handle + checkNotNull(state.layoutOrigin))
                moveBy(step)
                up()
            }
            assertEquals("$mode", TextPosition(0, selected.end.offset - 1), range?.end)
        }
    }

    @Test
    fun aTapEndsTheSelectionAndDoesNothingElse() {
        val state = showReady(newState(TextPosition(30, 0)))
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            val position = state.position
            centerTaps = 0
            // The handles take touches near the first characters.
            val y = if (state.centerOf(0, block = 30).y < 400) 600f else 200f
            for (x in listOf(10f, 200f, 390f)) {
                change { selection?.select(PositionRange(position, TextPosition(position.block, position.offset + 3))) }
                touch { click(state.rects(checkNotNull(range)).first().center) }
                assertNotNull("$mode $x", range)
                touch { click(Offset(x, y)) }
                assertNull("$mode $x", range)
                assertEquals("$mode $x", position, state.position)
                assertEquals(0, centerTaps)
            }
            touch { click(Offset(200f, 600f)) }
            assertEquals("$mode", 1, centerTaps)
        }
        // The user does not see a selection of a substitute.
        change { selection?.select(range(0, 2)) }
        isSubstituted = true
        touch { click(Offset(200f, 600f)) }
        assertEquals(2, centerTaps)
        assertNotNull(range)
    }

    @Test
    fun aPartInTheTextTakesItsTapsAndASwipeKeepsTheSelection() {
        var presses = 0
        image = { Box(Modifier.fillMaxSize().clickable { presses += 1 }) }
        document = buildDocument {
            image("harbor", 100f, 100f)
            repeat(40) { paragraph(SENTENCE.repeat(6)) }
        }
        val state = showReady()
        change { selection?.select(range(0, 3, block = 1)) }
        val place = checkNotNull(state.layout).images.single().rect
        touch { click(state.origin + Offset(place.centerX(), place.centerY())) }
        assertEquals(1, presses)
        assertEquals(range(0, 3, block = 1), range)
        swipeForward()
        assertTrue(state.position > TextPosition.Start)
        assertEquals(range(0, 3, block = 1), range)
    }

    @Test
    fun aFingerThatRestsAtASideTurnsThePages() {
        val state = showReady(newState(TextPosition(20, 0)))
        for (mode in listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages)) {
            change { style = style.copy(mode = mode) }
            val isVertical = mode == ReaderMode.VerticalPages
            for (forward in listOf(true, false)) {
                change { state.requestScrollTo(TextPosition(20, 0)) }
                stops.clear()
                val first = state.pageOfPosition()
                val word = TextPosition(state.startOf(first).block + 1, 3)
                withPausedClock {
                    val start = state.rects(character(word.block, word.offset)).single().center
                    touch { press(start) }
                    composeRule.mainClock.advanceTimeBy(50)
                    assertEquals("図書館", text)
                    val kept = checkNotNull(range)
                    val side = Offset(if (forward == isVertical) 5f else 395f, 400f)
                    touch { moveTo(side) }
                    composeRule.mainClock.advanceTimeBy(400)
                    assertEquals(first, state.pageOfPosition())
                    composeRule.mainClock.advanceTimeBy(150)
                    val next = first + (if (forward) 1 else -1)
                    assertEquals("$mode $forward", next, state.pageOfPosition())
                    val lines = checkNotNull(state.layout).run { checkNotNull(rangeOf(linesOf(next))) }
                    val expected =
                        if (forward) {
                            PositionRange(kept.start, TextPosition(lines.start.block, lines.start.offset + 1))
                        } else {
                            val last = checkNotNull(state.layout).characterBefore(lines.end)
                            PositionRange(checkNotNull(last).start, kept.end)
                        }
                    assertEquals("$mode $forward", expected, range)
                    // A finger is never still.
                    touch { moveBy(Offset(1f, 2f)) }
                    composeRule.mainClock.advanceTimeBy(100)
                    assertEquals(expected, range)
                    composeRule.mainClock.advanceTimeBy(950)
                    assertEquals(first + (if (forward) 2 else -2), state.pageOfPosition())
                    val target = Offset(200f, 400f)
                    touch { moveTo(target) }
                    composeRule.mainClock.advanceTimeBy(1_200)
                    assertEquals(first + (if (forward) 2 else -2), state.pageOfPosition())
                    val position = checkNotNull(state.hitTest(target)).position
                    assertEquals(position, if (forward) range?.end else range?.start)
                    touch { up() }
                }
                assertTrue(stops.isNotEmpty() && stops.all { it.cause == MoveCause.User })
            }
        }
    }

    @Test
    fun theSidesDoNotLeadToTheEnd() {
        val state = showReady(newState(TextPosition(59, 50)))
        val last = state.lastPage
        assertEquals(last, state.pageOfPosition())
        withPausedClock {
            val word = state.centerOf(3 + 5 * SENTENCE.length, block = 59)
            touch { press(word) }
            composeRule.mainClock.advanceTimeBy(50)
            touch { moveTo(Offset(5f, 400f)) }
            composeRule.mainClock.advanceTimeBy(3_000)
            assertEquals(false, state.isAtEnd)
            touch { up() }
        }
        assertEquals(last, state.pageOfPosition())
    }

    @Test
    fun aFingerAtAnEdgeScrollsTheText() {
        style = style.copy(mode = ReaderMode.HorizontalScroll)
        edges = ObscuredEdges(top = EdgeBar(60.dp), bottom = EdgeBar(100.dp))
        val state = showReady(newState(TextPosition(20, 0)))
        withPausedClock {
            val start = state.centerOf(3, block = 21)
            touch { press(start) }
            composeRule.mainClock.advanceTimeBy(50)
            assertEquals("図書館", text)
            var origin = state.origin.y
            touch { moveTo(Offset(200f, 640f)) }
            composeRule.mainClock.advanceTimeBy(500)
            assertEquals(origin, state.origin.y, 0f)
            touch { moveTo(Offset(200f, 690f)) }
            composeRule.mainClock.advanceTimeBy(1_000)
            val moved = origin - state.origin.y
            assertTrue("$moved", moved in 280f..400f)
            assertEquals(checkNotNull(state.hitTest(Offset(200f, 690f))).position, range?.end)
            // What a bar covers is not selected.
            touch { moveTo(Offset(200f, 780f)) }
            composeRule.mainClock.advanceTimeBy(100)
            assertEquals(checkNotNull(state.hitTest(Offset(200f, 700f))).position, range?.end)

            origin = state.origin.y
            touch { moveTo(Offset(200f, 65f)) }
            composeRule.mainClock.advanceTimeBy(1_000)
            assertTrue(state.origin.y > origin + 280)
            assertTrue(state.isMoving)
            touch { up() }
        }
        assertEquals(MoveCause.User, stops.last().cause)
        assertEquals(TextPosition(21, 5), range?.end)
    }

    @Test
    fun scrollingAtTheEdgeEndsWithTheLastLine() {
        style = style.copy(mode = ReaderMode.HorizontalScroll)
        edges = ObscuredEdges(bottom = EdgeBar(100.dp))
        hasEnd = true
        val state = showReady(newState(TextPosition(50, 0)))
        withPausedClock {
            val start = state.centerOf(3, block = 50)
            touch { press(start) }
            composeRule.mainClock.advanceTimeBy(50)
            touch { moveTo(Offset(395f, 695f)) }
            composeRule.mainClock.advanceTimeBy(5_000)
            touch { up() }
        }
        assertEquals(document.end, range?.end)
        assertEquals(false, state.isAtEnd)
        assertEquals(700f, state.rects(character(59, document.end.offset - 1)).single().bottom, 1f)
    }

    @Test
    fun scrollingAtTheEdgeEndsWithTheFirstLineBelowABar() {
        style = style.copy(mode = ReaderMode.HorizontalScroll)
        edges = ObscuredEdges(top = EdgeBar(60.dp))
        val state = showReady()
        val top = state.rects(character(0, 0)).single().top
        assertTrue("$top", top >= 60f)
        change { state.requestScrollTo(TextPosition(4, 0)) }
        withPausedClock {
            val start = state.centerOf(3, block = 5)
            touch { press(start) }
            composeRule.mainClock.advanceTimeBy(50)
            touch { moveTo(Offset(5f, 65f)) }
            composeRule.mainClock.advanceTimeBy(5_000)
            touch { up() }
        }
        assertEquals(top, state.rects(character(0, 0)).single().top, 0.5f)
        assertEquals(TextPosition.Start, range?.start)
    }

    @Test
    fun aRangeStaysInTheBodyOrInItsNote() {
        document = buildDocument {
            val note = note(SENTENCE.repeat(2))
            paragraph {
                text(SENTENCE.repeat(3))
                noteMark("※", note)
            }
        }
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            val inNote = PositionRange(TextPosition(0, 5, 0), TextPosition(0, 6, 0))
            val note = state.rects(inNote).single().center
            val step = state.centerOf(6) - state.centerOf(5)
            change { selection?.select(range(5, 8)) }
            touch {
                down(state.handleOf(isStart = false))
                moveBy(step)
                moveTo(note)
            }
            assertEquals("$mode", range(5, 9), range)
            touch { up() }
            change { selection?.clear() }
            touch { press(state.rects(PositionRange(TextPosition(0, 3, 0), TextPosition(0, 4, 0))).single().center) }
            val word = PositionRange(TextPosition(0, 2, 0), TextPosition(0, 5, 0))
            assertEquals("$mode", word, range)
            touch { moveTo(state.centerOf(5)) }
            assertEquals("$mode", word, range)
            touch {
                moveTo(note + step)
                up()
            }
            assertEquals("$mode", word.start, range?.start)
            assertTrue("$mode ${range?.end}", checkNotNull(range).end > word.end)
        }
    }

    @Test
    fun aPressOnTheFirstLineDoesNotScroll() {
        style = style.copy(mode = ReaderMode.HorizontalScroll)
        val state = showReady(newState(TextPosition(20, 0)))
        val origin = state.origin
        withPausedClock {
            val start = state.centerOf(3, block = 20)
            touch { press(start) }
            composeRule.mainClock.advanceTimeBy(1_000)
            touch { moveBy(Offset(60f, 3f)) }
            composeRule.mainClock.advanceTimeBy(1_000)
            assertEquals(origin, state.origin)
            touch { up() }
        }
    }

    @Test
    fun anotherLayoutEndsTheDragAndKeepsTheRange() {
        val state = showReady()
        touch {
            press(state.centerOf(3))
            moveTo(state.centerOf(7))
        }
        val selected = checkNotNull(range)
        change { style = style.copy(fontSize = 30.sp) }
        touch {
            moveTo(state.centerOf(30))
            up()
        }
        assertEquals(selected, range)
        assertEquals(TextPosition.Start, state.position)
        assertEquals(0, centerTaps)
    }

    @Test
    fun whatTheUserSelectsEndsWithTheDocument() {
        val state = showReady()
        change {
            selection?.selectByUser(range(0, 3))
            document = sentences("別の文章である。")
        }
        assertNull(range)
        touch { press(state.centerOf(0)) }
        assertNotNull(range)
    }

    @Test
    fun theSelectionIsBehindTheCharactersAndTheHandlesTouchItsEnds() {
        document = Document.fromPlainText("\u3000".repeat(300))
        contentInsets = WindowInsets(top = 40)
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            val selected = range(5, 9)
            change { selection?.select(selected) }
            val rect = state.rects(selected).single()
            val image = pixels()
            val inner = rect.deflate(1f)
            for (point in listOf(inner.topLeft, inner.topRight, inner.bottomLeft, inner.bottomRight, inner.center)) {
                assertEquals("$mode $point", highlight, image[point])
            }
            val drawn = checkNotNull(image.boundsOf { it == handle })
            val expected =
                if (mode == ReaderMode.VerticalPages) {
                    Rect(rect.left - 24, rect.top - 24, rect.right + 24, rect.bottom + 24)
                } else {
                    Rect(rect.left - 24, rect.bottom, rect.right + 24, rect.bottom + 24)
                }
            assertRectEquals(expected, drawn)
            // The corners are square, and the other sides are round.
            assertEquals(handle, image[expected.bottomLeft + Offset(22f, -22f)])
            assertEquals(paper, image[expected.bottomLeft + Offset(2f, -2f)])
        }
        // The system takes touches above the first characters of a page.
        change {
            style = style.copy(mode = ReaderMode.VerticalPages)
            selection?.select(range(0, 2))
        }
        val rect = state.rects(range(0, 2)).single()
        assertEquals(rect.top, checkNotNull(pixels().boundsOf { it == handle }).top, 1f)
    }

    private fun assertRectEquals(expected: Rect, actual: Rect) {
        assertEquals("$expected $actual", expected.left, actual.left, 1f)
        assertEquals("$expected $actual", expected.top, actual.top, 1f)
        assertEquals("$expected $actual", expected.right, actual.right, 1f)
        assertEquals("$expected $actual", expected.bottom, actual.bottom, 1f)
    }

    @Test
    fun aSelectionOnAnotherPageShowsNothing() {
        val state = showReady()
        change { selection?.select(range(0, 3)) }
        assertNotNull(pixels().boundsOf { it == handle })
        change { state.requestScrollTo(TextPosition(40, 0)) }
        assertNull(pixels().boundsOf { it == handle || it == highlight })
        val page = state.position
        touch {
            press(state.centerOf(3, block = 41))
            up()
        }
        assertEquals("図書館", text)
        assertEquals(page, state.position)
    }

    @Test
    fun aMagnifierIsBesideTheFinger() {
        val density = Density(1f)
        val line = Rect(100f, 200f, 120f, 600f)
        val magnified = Magnified(finger = Offset(110f, 700f), target = Offset(110f, 700f), line, isVertical = true)
        assertEquals(Offset(110f, 600f), magnified.source)
        assertEquals(Offset(160f, 600f), density.magnifierCenterFor(magnified, 400f))
        assertEquals(Offset(60f, 600f), density.magnifierCenterFor(magnified, 180f))
        val row = Rect(20f, 200f, 380f, 220f)
        val horizontal = Magnified(finger = Offset(50f, 240f), target = Offset(50f, 210f), row, isVertical = false)
        assertEquals(Offset(50f, 210f), horizontal.source)
        assertEquals(Offset(50f, 160f), density.magnifierCenterFor(horizontal, 400f))
    }
}
