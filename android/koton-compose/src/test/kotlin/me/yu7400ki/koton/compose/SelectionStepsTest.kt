package me.yu7400ki.koton.compose

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusTarget
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.MouseButton
import androidx.compose.ui.test.MouseInjectionScope
import androidx.compose.ui.test.click
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.withKeyDown
import androidx.compose.ui.unit.dp
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.ParagraphFormat
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.pager.MoveCause
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Tests the selection with a keyboard and a mouse. */
@OptIn(ExperimentalTestApi::class)
class SelectionStepsTest : ReaderTest() {
    private val selection = ReaderSelection()
    private var menu: SelectedText? = null
    private var centerTaps = 0
    private val passedKeys = mutableListOf<Key>()
    private val passedReleases = mutableListOf<Key>()
    private val endFocus = FocusRequester()

    private val modes = listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages, ReaderMode.HorizontalScroll)

    init {
        hasEnd = false
    }

    @Composable
    override fun Text(state: DocumentReaderState) {
        val passed =
            Modifier.onKeyEvent {
                (if (it.type == KeyEventType.KeyDown) passedKeys else passedReleases) += it.key
                false
            }
        Box(passed) {
            DocumentReader(
                document = document,
                font = font,
                modifier = Modifier.requiredSize(size).testTag("reader"),
                state = state,
                selection = selection,
                style = style,
                contentInsets = contentInsets,
                onCenterTap = { centerTaps += 1 },
                selectionMenu = { menu = it },
                end = if (hasEnd) ({ Box(Modifier.size(100.dp).focusRequester(endFocus).focusTarget()) }) else null
            )
        }
    }

    private fun range(start: Int, end: Int, block: Int = 0, endBlock: Int = block) =
        PositionRange(TextPosition(block, start), TextPosition(endBlock, end))

    private fun press(key: Key, times: Int = 1, with: Key = Key.ShiftLeft) {
        repeat(times) {
            reader.performKeyInput { withKeyDown(with) { pressKey(key) } }
            composeRule.waitForIdle()
        }
    }

    /** The keys that go forward and back along a line, and to the next line and the one before. */
    private val keys: List<Key>
        get() =
            if (style.mode == ReaderMode.VerticalPages) {
                listOf(Key.DirectionDown, Key.DirectionUp, Key.DirectionLeft, Key.DirectionRight)
            } else {
                listOf(Key.DirectionRight, Key.DirectionLeft, Key.DirectionDown, Key.DirectionUp)
            }

    private fun DocumentReaderState.lineLength() = checkNotNull(layout).lines[0].range.end.offset

    @Test
    fun arrowsWithShiftMoveAnEndByCharactersAndLines() {
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            change { selection.clear() }
            val (next, previous, nextLine, previousLine) = keys
            val line = state.lineLength()

            press(next)
            assertEquals("$mode: It starts before the first character", range(0, 1), selection.range)
            press(next, times = 2)
            assertEquals(range(0, 3), selection.range)
            press(nextLine)
            assertEquals("$mode", range(0, line + 3), selection.range)
            press(previousLine)
            assertEquals("$mode", range(0, 3), selection.range)
            press(previous, times = 2)
            assertEquals(range(0, 1), selection.range)

            change { selection.select(range(5, 6)) }
            press(previous)
            assertEquals("$mode: The end passes the start", range(4, 5), selection.range)
            press(previous)
            assertEquals("$mode: The same end goes on", range(3, 5), selection.range)
            press(next, times = 2)
            assertEquals("$mode: It passes back", range(5, 6), selection.range)
        }
    }

    @Test
    fun homeAndEndMoveAnEndOnItsLine() {
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            val line = state.lineLength()
            change { selection.select(range(line + 2, line + 4)) }
            press(Key.MoveEnd, times = 2)
            assertEquals("$mode", range(line + 2, 2 * line), selection.range)
            press(Key.MoveHome, times = 2)
            assertEquals("$mode", range(line, line + 2), selection.range)
            press(keys[3])
            assertEquals("$mode", range(0, line + 2), selection.range)
        }
    }

    @Test
    fun aLineIsPassedWhereThePlaceIsAtItsStart() {
        // The second paragraph starts with a space of one character, below which the end of one character is.
        document = buildDocument {
            paragraph("一二三四五")
            repeat(3) {
                paragraph(ParagraphFormat(indent = 3f)) { text("六七八九十") }
            }
        }
        showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            change { selection.select(range(0, 1)) }
            val nextLine = keys[2]
            press(nextLine)
            press(nextLine)
            press(nextLine)
            assertEquals("$mode", 3, checkNotNull(selection.range).end.block)
            press(nextLine)
            assertEquals("$mode: After the last line is the end", range(0, 5, 0, 3), selection.range)
            press(nextLine)
            assertEquals(range(0, 5, 0, 3), selection.range)
        }
    }

    @Test
    fun theTextFollowsTheEndAsTheUserMovesIt() {
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            change { state.requestScrollTo(TextPosition.Start) }
            change { selection.select(range(0, 2)) }
            stops.clear()
            press(keys[2], times = 30)
            val end = checkNotNull(selection.range).end
            assertTrue("$mode $end", end.block > 2)
            val last = PositionRange(TextPosition(end.block, end.offset - 1), end)
            assertTrue("$mode", state.rects(last).isNotEmpty())
            assertTrue("$mode $stops", stops.isNotEmpty() && stops.all { it.cause == MoveCause.User && it.isForward })
            assertTrue("$mode", state.rects(last).all { it.top >= 0 && it.bottom <= 800 })

            // From far away, the text goes to the end at once.
            change { state.requestScrollTo(TextPosition(29, 0)) }
            stops.clear()
            press(keys[0])
            assertTrue("$mode", state.rects(last).isNotEmpty())
            assertTrue("$mode $stops", stops.single().run { cause == MoveCause.User && !isForward })
        }
    }

    @Test
    fun ctrlAndEscapeActOnTheSelection() {
        showReady()
        press(Key.C, with = Key.CtrlLeft)
        reader.performKeyInput { pressKey(Key.Escape) }
        assertEquals("Without a selection, the app gets them", listOf(Key.CtrlLeft, Key.C, Key.Escape), passedKeys)
        passedKeys.clear()
        passedReleases.clear()
        press(Key.A, with = Key.CtrlLeft)
        assertEquals(range(0, 100, 0, 29), selection.range)
        reader.performKeyInput { pressKey(Key.Escape) }
        assertNull(selection.range)
        press(Key.A, with = Key.CtrlLeft)
        press(Key.C, with = Key.CtrlLeft)
        assertNull(selection.range)
        assertEquals(List(3) { Key.CtrlLeft }, passedKeys)
        assertEquals("The releases go with their presses", passedKeys, passedReleases)
    }

    @Test
    fun keysOfAPartInTheEndDoNotSelect() {
        hasEnd = true
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            change { state.requestScrollToEnd() }
            change { endFocus.requestFocus() }
            press(Key.A, with = Key.CtrlLeft)
            assertNull("$mode", selection.range)
            change { state.requestFocus() }
            press(Key.A, with = Key.CtrlLeft)
            assertEquals("$mode", range(0, 100, 0, 29), selection.range)
            change { selection.clear() }
        }
    }

    @Test
    fun ctrlAStaysInANote() {
        document = buildDocument {
            val note = note("注の本文。")
            paragraph {
                text("本文")
                noteMark("※", note)
            }
        }
        showReady()
        change { selection.select(PositionRange(TextPosition(0, 1, 0), TextPosition(0, 2, 0))) }
        press(Key.A, with = Key.CtrlLeft)
        assertEquals(PositionRange(TextPosition(0, 0, 0), TextPosition(0, 5, 0)), selection.range)
        press(Key.DirectionUp, times = 9)
        assertEquals(PositionRange(TextPosition(0, 0, 0), TextPosition(0, 1, 0)), selection.range)
        change { selection.select(PositionRange(TextPosition(0, 2, 0), TextPosition(0, 3, 0))) }
        press(keys[3])
        assertEquals(PositionRange(TextPosition(0, 0, 0), TextPosition(0, 2, 0)), selection.range)
    }

    @Test
    fun arrowsAloneMoveThePagesAndKeepTheSelection() {
        val state = showReady()
        change { selection.select(range(0, 3)) }
        reader.performKeyInput { pressKey(Key.DirectionLeft) }
        composeRule.waitForIdle()
        assertEquals(1, state.pageOfPosition())
        press(Key.Spacebar)
        assertEquals(0, state.pageOfPosition())
        assertEquals(range(0, 3), selection.range)
    }

    private fun mouse(block: MouseInjectionScope.() -> Unit) {
        reader.performMouseInput(block)
        composeRule.waitForIdle()
    }

    private fun DocumentReaderState.centerOf(offset: Int, block: Int = 0) =
        rects(range(offset, offset + 1, block)).single().center

    @Test
    fun aMouseDragSelectsCharactersAndTurnsNoPage() {
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            change { state.requestScrollTo(TextPosition.Start) }
            stops.clear()
            menu = null
            val from = state.rects(range(2, 3)).single()
            val start = if (mode == ReaderMode.VerticalPages) from.topCenter else from.centerLeft
            val inset = if (mode == ReaderMode.VerticalPages) Offset(0f, 2f) else Offset(2f, 0f)
            mouse {
                moveTo(start + inset)
                press()
                moveTo(state.centerOf(4) + inset)
                moveTo(state.centerOf(8, block = 1) - inset * 3f)
            }
            assertEquals("$mode", range(2, 8, 0, 1), selection.range)
            assertNull(menu)
            mouse { release() }
            assertEquals("$mode", selection.range, menu?.range)
            assertEquals("$mode", emptyList<ReaderStop>(), stops)
            change { selection.clear() }
        }
        assertEquals(0, centerTaps)
    }

    @Test
    fun aMouseDragOverNoCharacterSelectsNothing() {
        document = Document.fromPlainText("港の灯台を見た。\n次の段落。")
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            change { selection.select(range(0, 3)) }
            val line = state.centerOf(2)
            val (from, to) =
                if (mode == ReaderMode.VerticalPages) {
                    line.copy(y = 500f) to line.copy(y = 700f)
                } else {
                    line.copy(x = 250f) to line.copy(x = 350f)
                }
            mouse {
                moveTo(from)
                press()
                moveTo(to)
                release()
            }
            assertNull("$mode", selection.range)
            mouse {
                moveTo(from)
                press()
                moveTo(to)
                moveTo(line)
                release()
            }
            assertEquals("$mode", 8, selection.range?.end?.offset)
        }
        assertEquals(0, centerTaps)
    }

    @Test
    fun aMouseOnTheEndOfTheTextSelectsNothing() {
        hasEnd = true
        style = style.copy(mode = ReaderMode.HorizontalScroll)
        document = document(paragraphs = 1)
        val state = showReady()
        val text = state.centerOf(50)
        mouse {
            moveTo(Offset(200f, 780f))
            press()
            moveTo(text)
        }
        assertNull(selection.range)
        mouse { release() }
    }

    @Test
    fun aClickThatTheSystemCancelsIsNone() {
        showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            for (point in listOf(Offset(200f, 400f), Offset(200f, 790f))) {
                mouse {
                    moveTo(point)
                    press()
                    cancel()
                }
                composeRule.mainClock.advanceTimeBy(1_000)
                composeRule.waitForIdle()
                assertEquals("$mode $point", 0, centerTaps)
            }
        }
        assertEquals(0, centerTaps)
    }

    @Test
    fun clicksSelectAWordAndAParagraph() {
        document = Document.fromPlainText("港の灯台を見た。\n次の段落。")
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            val place = state.centerOf(2)
            withPausedClock {
                reader.performMouseInput { click(place) }
                reader.performMouseInput {
                    advanceEventTime(100)
                    click(place)
                }
                composeRule.mainClock.advanceTimeByFrame()
                assertEquals("$mode", range(2, 4), selection.range)
                reader.performMouseInput {
                    advanceEventTime(100)
                    click(place)
                }
                composeRule.mainClock.advanceTimeByFrame()
                assertEquals("$mode", range(0, 8), selection.range)
            }
            assertEquals(range(0, 8), selection.range)
            change { selection.clear() }
        }
        assertEquals(0, centerTaps)
    }

    @Test
    fun oneClickIsATap() {
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            centerTaps = 0
            stops.clear()
            mouse { click(Offset(200f, 400f)) }
            composeRule.mainClock.advanceTimeBy(1_000)
            composeRule.waitForIdle()
            assertEquals("$mode", 1, centerTaps)
            if (mode == ReaderMode.HorizontalScroll) continue
            mouse { click(Offset(if (mode == ReaderMode.VerticalPages) 60f else 340f, 400f)) }
            composeRule.mainClock.advanceTimeBy(1_000)
            composeRule.waitForIdle()
            assertEquals("$mode", 1, state.pageOfPosition())
            // The first click ends the selection at once, and does nothing else.
            change { selection.select(PositionRange(state.position, TextPosition(state.position.block, 99))) }
            mouse { click(Offset(1f, 1f)) }
            assertNull("$mode", selection.range)
            assertEquals("$mode", 1, state.pageOfPosition())
            change { state.requestScrollTo(TextPosition.Start) }
        }
    }

    @Test
    fun aClickWithShiftMovesTheEnd() {
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            change { selection.select(range(10, 12)) }
            val inset = if (mode == ReaderMode.VerticalPages) Offset(0f, 3f) else Offset(3f, 0f)
            reader.performMouseInput { moveTo(state.centerOf(5, block = 1) + inset) }
            reader.performKeyInput { keyDown(Key.ShiftLeft) }
            mouse { click(state.centerOf(5, block = 1) + inset) }
            assertEquals("$mode", range(10, 6, 0, 1), selection.range)
            mouse { click(state.centerOf(4) - inset) }
            assertEquals("$mode", range(4, 10), selection.range)
            reader.performKeyInput { keyUp(Key.ShiftLeft) }
            press(keys[1])
            assertEquals("$mode: The keyboard moves the same end", range(3, 10), selection.range)
        }
        assertEquals(0, centerTaps)
    }

    @Test
    fun theSecondButtonOpensTheMenu() {
        document = Document.fromPlainText("港の灯台を見た。\n次の段落。")
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            mouse { click(state.centerOf(2), MouseButton.Secondary) }
            assertEquals("$mode", range(2, 4), selection.range)
            assertEquals("$mode", range(2, 4), menu?.range)
            change { selection.select(range(0, 8)) }
            mouse { click(state.centerOf(2), MouseButton.Secondary) }
            assertEquals("$mode: The selection stays", range(0, 8), selection.range)
            change { selection.clear() }
        }
    }
}
