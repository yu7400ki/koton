package me.yu7400ki.koton.compose

import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.click
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.withKeyDown
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.sp
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.WritingMode
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.test.ScreenReader
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config

/** Two columns of [characters] characters with a gap of 3 characters. */
private class TwoColumns(private val characters: Int, private val lines: Int) :
    ReaderFramePolicy by ReaderFramePolicy.Default {
    override fun Density.pageFrame(space: ReaderSpace): PageFrame =
        PageFrame(characters, lines, left = 40f, top = 60f, columns = 2, columnGap = 3f)
}

/** Tests pages of several columns. */
@OptIn(ExperimentalTestApi::class)
@Config(shadows = [NoMagnifier::class])
class ColumnsTest : ReaderTest() {
    private val screenReader = ScreenReader(composeRule)
    private val selection = ReaderSelection()
    private val openNotes = mutableListOf<Int>()

    private val modes = listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages)

    init {
        hasEnd = false
        style = style.copy(fontSize = 20.sp)
        framePolicy = TwoColumns(characters = 7, lines = 8)
        document =
            buildDocument {
                val note = note("注")
                for (index in 0 until 20) {
                    paragraph {
                        text("段落${index}霧が晴れた港の朝")
                        noteMark("※", note)
                    }
                }
            }
    }

    @Composable
    override fun Text(state: DocumentReaderState) {
        DocumentReader(
            document = document,
            font = font,
            modifier = Modifier.requiredSize(size).testTag("reader"),
            state = state,
            selection = selection,
            style = style,
            framePolicy = framePolicy,
            contentInsets = contentInsets,
            selectionMenu = {},
            note = { note, close ->
                openNotes += note
                close()
            }
        )
    }

    private fun forEachMode(block: (ReaderMode) -> Unit) {
        for (mode in modes) {
            change {
                style = style.copy(mode = mode)
                selection.clear()
            }
            block(mode)
        }
    }

    /** The first line of the second column of the first page. */
    private fun DocumentReaderState.secondColumn(): Int {
        val layout = checkNotNull(layout)
        val isVertical = layout.frame.writingMode == WritingMode.VerticalRl
        // The second column starts after the 7 characters of the first one and the gap.
        return layout.linesOf(0).first { layout.lines[it].rect.run { if (isVertical) top else left } > 8 * 20f }
    }

    @Test
    fun theFrameHasTheColumnsAndTheirGap() {
        for (mode in modes) {
            val request =
                ReaderInput(
                    Document.fromPlainText("あ".repeat(400)),
                    TestFont(),
                    ReaderStyle(mode = mode, fontSize = 20.sp),
                    framePolicy,
                    ReaderArea(400, 800),
                    Density(1f)
                ).request
            val along = (2 * 7 + 3) * 20f
            val size = request.size
            assertEquals("$mode", along, if (mode == ReaderMode.VerticalPages) size.height else size.width, 0.01f)
        }
        val state = showReady()
        forEachMode {
            val rects = checkNotNull(state.layout).run { linesOf(0).map { lines[it].rect } }
            val starts = rects.map { if (it.height() > it.width() || style.mode == modes[0]) it.top else it.left }
            assertEquals("$it", listOf(0f, 200f), starts.distinct().map { start -> start - starts.min() })
        }
    }

    @Test
    fun aDragGoesFromAColumnToTheNext() {
        val state = showReady()
        forEachMode { mode ->
            val layout = checkNotNull(state.layout)
            val second = layout.lines[state.secondColumn()]
            val from = state.rects(PositionRange(TextPosition(0, 0), TextPosition(0, 1))).single()
            val to = state.origin + Offset(second.rect.left + 10f, second.rect.top + 10f)
            reader.performMouseInput {
                moveTo(from.center - Offset(4f, 4f))
                press()
                moveTo(to)
                moveTo(to + if (mode == ReaderMode.VerticalPages) Offset(0f, 6f) else Offset(6f, 0f))
                release()
            }
            composeRule.waitForIdle()
            val end = second.range.start.run { TextPosition(block, offset + 1) }
            assertEquals("$mode", PositionRange(TextPosition.Start, end), selection.range)
        }
    }

    @Test
    fun arrowsWithShiftGoOnInTheNextColumn() {
        val state = showReady()
        forEachMode { mode ->
            val layout = checkNotNull(state.layout)
            val second = state.secondColumn()
            val last = layout.lines[second - 1].range.start
            change { selection.select(PositionRange(last, last.run { TextPosition(block, offset + 2) })) }
            val key = if (mode == ReaderMode.VerticalPages) Key.DirectionLeft else Key.DirectionDown
            reader.performKeyInput { withKeyDown(Key.ShiftLeft) { pressKey(key) } }
            composeRule.waitForIdle()
            val end = checkNotNull(selection.range).end
            assertEquals("$mode $end", second, layout.lineOf(TextPosition(end.block, end.offset)))
        }
    }

    @Test
    fun marksInEachColumnTakeTaps() {
        val state = showReady()
        forEachMode { mode ->
            val layout = checkNotNull(state.layout)
            val lines = layout.linesOf(0)
            val second = state.secondColumn()
            val marks = layout.noteMarks.filter { it.line in lines }
            for (mark in listOf(marks.first(), marks.last { it.line >= second })) {
                openNotes.clear()
                reader.performTouchInput { click(state.origin + mark.rect.toRect().center) }
                composeRule.waitForIdle()
                assertEquals("$mode", listOf(0), openNotes)
            }
        }
    }

    @Test
    fun aColumnIsReadAfterTheOneBefore() {
        screenReader.turnOn()
        val state = showReady()
        forEachMode { mode ->
            val layout = checkNotNull(state.layout)
            val order = screenReader.read().order.filter { it.contains("港") || it.contains("霧") }
            val paragraphs = layout.linesOf(0).map { layout.lines[it].block }.distinct()
            assertTrue("$mode $order", paragraphs.size > 3)
            val read = order.mapNotNull { Regex("段落(\\d+)").find(it) }.map { it.groupValues[1].toInt() }
            assertEquals("$mode", paragraphs.dropLast(1), read.take(paragraphs.size - 1))
        }
    }
}
