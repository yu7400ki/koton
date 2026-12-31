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
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.NotePlacement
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
                for (index in 0 until 20) {
                    val note = note("注の${index}番")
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
        for (placement in listOf(NotePlacement.End, NotePlacement.PageEnd)) {
            for (mode in modes) {
                change {
                    style = style.copy(mode = mode, notePlacement = placement)
                    selection.clear()
                }
                block(mode)
            }
        }
    }

    /** The lines of the body on the first page. */
    private fun DocumentLayout.bodyLines(): List<Int> = linesOf(0).filter { lines[it].note == null }

    /** The first line of the second column of the first page. */
    private fun DocumentReaderState.secondColumn(): Int {
        val layout = checkNotNull(layout)
        val isVertical = layout.frame.writingMode == WritingMode.VerticalRl
        // The second column starts after the 7 characters of the first one and the gap.
        return layout.bodyLines().first { layout.lines[it].rect.run { if (isVertical) top else left } > 8 * 20f }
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
            val rects = checkNotNull(state.layout).run { bodyLines().map { lines[it].rect } }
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
            val last = layout.lines[layout.bodyLines().last { it < second }].range.start
            change { selection.select(PositionRange(last, last.run { TextPosition(block, offset + 2) })) }
            val key = if (mode == ReaderMode.VerticalPages) Key.DirectionLeft else Key.DirectionDown
            reader.performKeyInput { withKeyDown(Key.ShiftLeft) { pressKey(key) } }
            composeRule.waitForIdle()
            val end = checkNotNull(selection.range).end
            assertEquals("$mode $end", second, layout.lineOf(TextPosition(end.block, end.offset)))
        }
    }

    @Test
    fun aDragToAnotherPageGoesToItsFirstOrLastCharacter() {
        val state = showReady()
        forEachMode { mode ->
            val layout = checkNotNull(state.layout)
            for (page in 0..1) {
                val body = layout.linesOf(page).map { layout.lines[it] }.filter { it.note == null }
                val notes = layout.linesOf(page).count() - body.size
                assertEquals("$mode", style.notePlacement == NotePlacement.PageEnd, notes > 0)
                val first = checkNotNull(layout.firstPlaceOn(page, forward = true, note = null))
                val last = checkNotNull(layout.firstPlaceOn(page, forward = false, note = null))
                val start = body.first().range.start
                val end = body.last().range.end
                assertEquals("$mode $page", start.run { TextPosition(block, offset + 1) }, first)
                assertEquals("$mode $page", 1, document.text(PositionRange(last, end)).trim().length)
            }
        }
    }

    @Test
    fun marksInEachColumnTakeTaps() {
        val state = showReady()
        forEachMode { mode ->
            val layout = checkNotNull(state.layout)
            val lines = layout.bodyLines()
            val second = state.secondColumn()
            val marks = layout.noteMarks.filter { it.line in lines }
            for (mark in listOf(marks.first(), marks.last { it.line >= second })) {
                openNotes.clear()
                reader.performTouchInput { click(state.origin + mark.rect.toRect().center) }
                composeRule.waitForIdle()
                assertEquals("$mode", listOf(mark.mark.note), openNotes)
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
            val paragraphs = layout.bodyLines().map { layout.lines[it].block }.distinct()
            assertTrue("$mode $order", paragraphs.size > 3)
            val read = order.mapNotNull { Regex("段落(\\d+)").find(it) }.map { it.groupValues[1].toInt() }
            assertEquals("$mode", paragraphs.dropLast(1), read.take(paragraphs.size - 1))
        }
    }

    @Test
    fun everyStepToAnotherLineMovesTheEnd() {
        document =
            buildDocument {
                val note = note("注の本文は霧が晴れた港の朝の話で、段を越えて続く。".repeat(3))
                paragraph {
                    text("霧が晴れた港の朝。")
                    noteMark("※", note)
                }
                paragraph("海")
                paragraph("")
                paragraph("船が出る港の朝の話。".repeat(6))
            }
        framePolicy = TwoColumns(characters = 6, lines = 10)
        val state = showReady()
        forEachMode { mode ->
            val layout = checkNotNull(state.layout)
            val failed = mutableListOf<String>()
            for (note in listOf(null, 0)) {
                val all = layout.wholeOf(note)
                val first = checkNotNull(layout.characterAfter(all.start)).start
                val last = checkNotNull(layout.characterBefore(all.end)).end
                var position = all.start
                while (position < all.end) {
                    val character = layout.characterAfter(position) ?: break
                    val ends = checkNotNull(layout.endsOf(character))
                    for (isStart in listOf(true, false)) {
                        val from = if (isStart) character.start else character.end
                        val spot = layout.spotOf(ends, isStart)
                        for (step in listOf(SelectionStep.NextLine, SelectionStep.PreviousLine)) {
                            val to = layout.step(step, from, spot, all.start, state.columnDistance)?.position
                            val isLater = step == SelectionStep.NextLine
                            // The last line has none after it, and the first one none before it.
                            if (from == if (isLater) last else first) continue
                            if (to == null || (if (isLater) to <= from else to >= from)) {
                                failed += "$from $spot $step $to ${layout.lines[spot.line].range}"
                            }
                        }
                    }
                    position = character.end
                }
            }
            assertEquals("$mode ${style.notePlacement}\n${failed.joinToString("\n")}", 0, failed.size)
        }
    }
}
