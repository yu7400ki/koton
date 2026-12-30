package me.yu7400ki.koton.compose

import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.down
import androidx.compose.ui.test.moveTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.up
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.ParagraphFormat
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.test.ScreenReader
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config

/** Tests a reader of headings that stand beside the lines after them. */
@Config(shadows = [NoMagnifier::class])
class HeadingBesideLinesTest : ReaderTest() {
    private val screenReader = ScreenReader(composeRule)
    private var selection by mutableStateOf<ReaderSelection?>(null)
    private val cutIn = ParagraphFormat(isCutIn = true)
    private val body = "霧が晴れた。".repeat(20)

    /** Sections with a heading of one or two lines beside the first two or three lines of the text. */
    private fun sections(count: Int = 12): Document = buildDocument {
        for (i in 0 until count) {
            heading(1, if (i % 2 == 0) "第${'甲' + i}章" else "第${'甲' + i}章の長い見出し", cutIn)
            paragraph("${'乙' + i}" + body)
        }
    }

    init {
        document = sections()
        hasEnd = false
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
            contentInsets = contentInsets
        )
    }

    private fun DocumentLayout.linesIn(block: Int) = lines.indices.filter { lines[it].block == block }

    /** The top of [line] on the reader. */
    private fun DocumentReaderState.topOf(line: Int) = checkNotNull(layout).lines[line].rect.top + origin.y

    private fun DocumentReaderState.bottomOf(line: Int) = checkNotNull(layout).lines[line].rect.bottom + origin.y

    @Test
    fun eachStopOfTheSliderIsBelowTheOneBefore() {
        style = style.copy(mode = ReaderMode.HorizontalScroll)
        val state = showReady()
        val layout = checkNotNull(state.layout)
        // The heading has a stop with the first line beside it.
        val besides = document.blocks.indices.filter { it % 2 == 0 }.flatMap { layout.linesIn(it) }.toSet()
        val starts = layout.lines.indices.filter { it !in besides }.map { layout.lines[it].range.start }
        val count = checkNotNull(state.progress).stopCount
        var before = Float.POSITIVE_INFINITY
        for (stop in 0 until count) {
            val position = checkNotNull(state.progress).positionAt(stop)
            val expected = starts[stop].let { if (it.offset == 0) TextPosition(it.block - 1, 0) else it }
            assertEquals(expected, position)
            change { state.requestScrollTo(position) }
            assertEquals(position, state.position)
            assertEquals(stop, state.progress?.stop)
            assertTrue("$stop", state.origin.y < before)
            before = state.origin.y
        }
        assertEquals(100, state.progress?.percent)
    }

    @Test
    fun aHeadingAndTheFirstLineBesideItAreShownWhole() {
        style = style.copy(mode = ReaderMode.HorizontalScroll)
        val state = showReady()
        for (section in listOf(0, 3, 4)) {
            for (position in listOf(TextPosition(2 * section, 1), TextPosition(2 * section + 1, 2))) {
                change { state.requestScrollTo(position) }
                assertEquals(position, state.position)
                val layout = checkNotNull(state.layout)
                val lines = layout.linesIn(2 * section) + layout.linesIn(2 * section + 1).first()
                val top = lines.minOf { state.topOf(it) }
                assertTrue("$section $top", top in 0f..60f)
                for (fontSize in listOf(26, 20)) {
                    change { style = style.copy(fontSize = fontSize.sp) }
                    assertEquals(position, state.position)
                }
            }
        }
    }

    @Test
    fun aHeadingIsReadOnlyWithTheWholeOfTheLineBesideIt() {
        style = style.copy(mode = ReaderMode.HorizontalScroll)
        contentInsets = WindowInsets(0, 0, 0, 0)
        screenReader.turnOn()
        val state = showReady()
        change { state.requestScrollTo(TextPosition(4, 0)) }
        val layout = checkNotNull(state.layout)
        val (heading, beside) = layout.linesIn(4).first() to layout.linesIn(5).first()
        val name = "第${'甲' + 2}章"
        assertEquals(name, screenReader.read().order.first())
        val scrolled = SemanticsMatcher.keyIsDefined(SemanticsProperties.VerticalScrollAxisRange)
        composeRule.onNode(scrolled).performSemanticsAction(SemanticsActions.ScrollBy) {
            it(0f, state.topOf(beside) + 2)
        }
        composeRule.waitForIdle()
        assertTrue(state.topOf(beside) < 0 && state.topOf(heading) >= 0)
        assertTrue(screenReader.read().order.none { it == name })
    }

    @Test
    fun theLastHeadingIsWholeAtTheEndOfTheText() {
        document = buildDocument {
            for (i in 0..20) paragraph(body)
            heading(1, "第一章の長い見出し", cutIn)
            paragraph("霧が晴れた。")
            paragraph("")
        }
        style = style.copy(mode = ReaderMode.HorizontalScroll)
        screenReader.turnOn()
        val state = showReady()
        val layout = checkNotNull(state.layout)
        val heading = layout.linesIn(21).last()
        assertTrue(layout.lines[heading].rect.bottom > layout.lines[layout.linesIn(22).last()].rect.bottom)
        change { state.requestScrollTo(TextPosition(22, 0)) }
        val bounds = VisibleText.of(
            layout,
            layout.linesIn(21).first()..layout.linesIn(22).last(),
            Offset.Zero
        )?.bounds()
        assertEquals(layout.lines[heading].rect.bottom, checkNotNull(bounds).bottom.toFloat(), 1f)
        assertEquals(true, state.settled?.isTextEndShown)
        assertTrue("${state.bottomOf(heading)}", state.bottomOf(heading) <= 800f)
        assertEquals(listOf("第一章の長い見出し", "霧が晴れた。"), screenReader.read().order.takeLast(2))
    }

    @Test
    fun theTextStartsAtTheTopmostOfTheHeadingAndTheLineBesideIt() {
        style = style.copy(mode = ReaderMode.HorizontalScroll)
        val state = showReady()
        val withHeading = checkNotNull(state.layout).lines.indices.take(3).minOf { state.topOf(it) }
        change { document = Document.fromPlainText(body) }
        assertEquals(state.topOf(0), withHeading, 0.5f)
    }

    @Test
    fun screensOfWholeLinesReadEverythingInOrder() {
        style = style.copy(mode = ReaderMode.HorizontalScroll)
        size = DpSize(400.dp, 300.dp)
        screenReader.turnOn()
        val state = showReady()
        val read = StringBuilder()
        val scrolled = SemanticsMatcher.keyIsDefined(SemanticsProperties.VerticalScrollAxisRange)
        do {
            val text = screenReader.read().order.joinToString("")
            val overlap = (0..minOf(text.length, read.length)).last { read.endsWith(text.take(it)) }
            read.append(text.drop(if (state.settled?.isTextEndShown == true) overlap else 0))
            val before = state.origin
            composeRule.onNode(scrolled).performSemanticsAction(SemanticsActions.ScrollBy) { it(0f, 300f) }
            composeRule.waitForIdle()
        } while (state.origin != before)
        assertEquals(document.text(PositionRange(TextPosition.Start, document.end)).replace("\n", ""), "$read")
    }

    @Test
    fun screenReadersFindTheHeadingBesideItsText() {
        screenReader.turnOn()
        val state = showReady()
        for (mode in ReaderMode.entries) {
            change { style = style.copy(mode = mode) }
            val names = listOf("第甲章", "乙$body")
            assertEquals("$mode", names, screenReader.read().order.take(2))
            val root = composeRule.onNode(SemanticsMatcher.expectValue(SemanticsProperties.TestTag, "reader"))
                .fetchSemanticsNode().boundsInRoot.topLeft
            for ((block, offset) in listOf(1 to 100, 0 to 1, 1 to 1, 0 to 2)) {
                val place = state.rects(character(block, offset)).single().center
                assertEquals("$mode $block", names[block], screenReader.touchExplored(place + root))
            }
        }
    }

    @Test
    fun aSelectionGoesFromAHeadingToTheTextBesideIt() {
        selection = ReaderSelection()
        val state = showReady()
        for (mode in ReaderMode.entries) {
            change {
                style = style.copy(mode = mode)
                selection?.clear()
            }
            val centerOf = { block: Int, offset: Int -> state.rects(character(block, offset)).single().center }
            val step = centerOf(1, 4) - centerOf(1, 3)
            reader.performTouchInput {
                down(centerOf(0, 1))
                advanceEventTime(viewConfiguration.longPressTimeoutMillis + 100)
                move()
                moveTo(centerOf(1, 5) + step * 0.4f)
                up()
            }
            composeRule.waitForIdle()
            assertEquals("$mode", TextPosition(1, 6), selection?.range?.end)
            assertEquals("$mode", 0, selection?.range?.start?.block)
            val handles = checkNotNull(state.layout).endsOf(checkNotNull(selection?.range))
            assertEquals("$mode", 0, checkNotNull(handles).first.line)
        }
    }
}
