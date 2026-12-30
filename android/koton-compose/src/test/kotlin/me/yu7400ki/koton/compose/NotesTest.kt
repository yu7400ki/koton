package me.yu7400ki.koton.compose

import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.unit.sp
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.NotePlacement
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.Underline
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.pager.MoveCause
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Tests a reader of a document with notes, which follow the body. */
class NotesTest : ReaderTest() {
    private var selection by mutableStateOf(ReaderSelection())
    private val shown = mutableListOf<VisibleText>()

    init {
        document = notes()
    }

    /** Two notes of three pages each after a body of paragraphs with a mark. */
    private fun notes(): Document = buildDocument {
        val notes = List(2) { index -> note { repeat(10) { paragraph(("注${index}の$it").padEnd(100, 'う')) } } }
        repeat(12) {
            paragraph {
                text("あ".repeat(100))
                noteMark("※", notes[it % 2])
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
            contentInsets = WindowInsets(0, 0, 0, 0),
            drawBehindText = { shown += it }
        )
    }

    private val modes = listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages, ReaderMode.HorizontalScroll)

    private fun inNote(note: Int, block: Int, offset: Int) = TextPosition(block, offset, note)

    @Test
    fun aPositionInANoteIsKept() {
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            val position = inNote(0, 4, 60)
            change { state.requestScrollTo(TextPosition.Start) }
            stops.clear()
            change { state.requestScrollTo(position) }
            assertEquals(position, state.position)
            assertEquals(position, state.settled?.position)
            val stop = stops.single()
            assertTrue("$mode ${stop.isForward} ${stop.percent}", stop.isForward && stop.percent in 50..99)
            for (fontSize in listOf(26, 20)) {
                change { style = style.copy(fontSize = fontSize.sp) }
                assertEquals("$mode $fontSize", position, state.position)
            }
        }
    }

    @Test
    fun aPageOfNotesStartsInThem() {
        val state = showReady()
        for (mode in listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages)) {
            change { style = style.copy(mode = mode) }
            change { state.requestScrollTo(inNote(0, 0, 0)) }
            val layout = checkNotNull(state.layout)
            val first = state.pageOfPosition()
            stops.clear()
            for (page in first + 1..state.lastPage) {
                swipeForward()
                assertEquals(layout.startOf(page), state.position)
                assertEquals(page, state.pageOfPosition())
                assertTrue(stops.last().run { isForward && cause == MoveCause.User })
            }
            assertEquals(1, state.position.note)
            assertEquals(100, state.progress?.percent)
            swipeBack()
            assertEquals(layout.startOf(state.lastPage - 1), state.position)
            assertTrue(!stops.last().isForward)
            assertEquals(layout.startOf(state.lastPage), state.progress?.positionAt(state.lastPage))
        }
    }

    @Test
    fun aPageWithNotesAtItsEndKeepsItsPlace() {
        style = style.copy(notePlacement = NotePlacement.PageEnd)
        val state = showReady()
        for (mode in listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages)) {
            change { style = style.copy(mode = mode) }
            change { state.requestScrollTo(TextPosition.Start) }
            val layout = checkNotNull(state.layout)
            val pages = (0..state.lastPage).map { page -> layout.linesOf(page).map { layout.lines[it].note } }
            assertTrue("$mode", pages.any { null in it && 0 in it } && pages.any { null !in it })
            for (page in 1..state.lastPage) {
                stops.clear()
                swipeForward()
                assertStop(layout.startOf(page)!!, MoveCause.User, isForward = true)
                assertEquals("$mode", page, state.pageOfPosition())
                assertEquals(page, state.progress?.stop)
            }
            assertEquals(100, state.progress?.percent)

            // The other modes show the note, and the way back leads to the page.
            val position = inNote(0, 4, 60)
            change { state.requestScrollTo(position) }
            val page = state.pageOfPosition()
            change { style = style.copy(mode = ReaderMode.HorizontalScroll) }
            assertEquals(position, state.position)
            assertEquals(1, state.rects(PositionRange(position, inNote(0, 4, 61))).size)
            change { style = style.copy(mode = mode) }
            assertEquals(position, state.position)
            assertEquals(page, state.pageOfPosition())
        }
    }

    @Test
    fun aSelectionOfTheBodyLeavesOutTheNotesBetweenItsPages() {
        style = style.copy(notePlacement = NotePlacement.PageEnd)
        val state = showReady()
        val range = PositionRange(TextPosition(0, 10), TextPosition(11, 10))
        change { selection.select(range) }
        for (mode in listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages)) {
            change { style = style.copy(mode = mode) }
            val layout = checkNotNull(state.layout)
            for (page in 0..state.lastPage) {
                change { state.requestScrollTo(layout.startOf(page)!!) }
                pixels()
                val text = shown.last()
                val inBody = text.lines.filter { layout.lines[it].note == null }
                val rects = text.rects(range)
                assertEquals("$mode $page", inBody.isEmpty(), rects.isEmpty())
                assertTrue(inBody.size >= rects.size)
            }
            val ends = checkNotNull(layout.endsOf(range))
            assertEquals(layout.lineOf(range.start) to layout.lineOf(range.end), ends.first.line to ends.last.line)
        }
    }

    @Test
    fun aPlaceAndASelectionInANoteAreRestored() {
        val tester = StateRestorationTester(composeRule)
        lateinit var state: DocumentReaderState
        tester.setContent {
            state = rememberDocumentReaderState("text")
            selection = rememberReaderSelection()
            Reader(state)
        }
        val range = PositionRange(inNote(1, 2, 0), inNote(1, 2, 4))
        change {
            state.requestScrollTo(inNote(1, 2, 30))
            selection.select(range)
        }
        tester.emulateSavedInstanceStateRestore()
        composeRule.waitForIdle()
        assertEquals(inNote(1, 2, 30), state.position)
        assertEquals(range, selection.range)
        assertEquals("注1の2", selection.text)
        change { selection.select(PositionRange(TextPosition(0, 0), inNote(0, 0, 3))) }
        assertNull(selection.range)
    }

    @Test
    fun theRectanglesOfAMarkInANoteAreOnItsLines() {
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            change { state.requestScrollTo(inNote(1, 4, 0)) }
            pixels()
            val text = shown.last()
            val range = PositionRange(inNote(1, 4, 0), inNote(1, 4, 3))
            assertEquals(state.rects(range), text.rects(range))
            assertEquals(1, text.rects(range).size)
            for (other in listOf(
                PositionRange(inNote(0, 4, 0), inNote(0, 4, 3)),
                PositionRange(TextPosition.Start, document.end)
            )) {
                assertEquals("$mode $other", emptyList<Any>(), text.rects(other))
            }
        }
    }

    @Test
    fun theSpaceOfAnUnderlineInANoteIsAPartOfItsLine() {
        document = buildDocument {
            val underlined = note { paragraph { decorated(underline = Underline.Solid) { text("う".repeat(400)) } } }
            val plain = note("え".repeat(4_000))
            for (note in listOf(underlined, plain)) paragraph { noteMark("※", note) }
        }
        style = style.copy(mode = ReaderMode.HorizontalScroll, lineHeightRatio = 1.2f)
        val state = showReady()
        for ((note, space) in listOf(2f, 0f).withIndex()) {
            change { state.requestScrollTo(inNote(note, 0, 100)) }
            val before = checkNotNull(state.layout).run { lines[checkNotNull(lineOf(state.position)) - 1] }
            assertEquals(-space, state.origin.y + before.rect.bottom, 0.5f)
        }
    }

    @Test
    fun aPositionOutsideOfTheDocumentStandsForTheNearestOne() {
        val end = document.notes[1].blocks.lastIndex
        for ((position, expected) in listOf(
            inNote(1, 3, 7) to inNote(1, 3, 7),
            inNote(1, 3, 700) to inNote(1, 3, 100),
            inNote(1, 70, 0) to inNote(1, end, 100),
            inNote(2, 0, 0) to document.end,
            TextPosition(70, 0) to document.end,
            TextPosition(3, 700) to TextPosition(3, 100)
        )) {
            assertEquals(expected, document.nearest(position))
        }
        assertEquals(1, document.blockInBody(inNote(1, 3, 7)))
        assertEquals(5, document.blockInBody(TextPosition(5, 0)))
        assertEquals(0, Document(emptyList()).blockInBody(inNote(0, 0, 0)))
    }

    @Test
    fun aWordInANoteIsInTheNote() {
        val document = buildDocument {
            val note = note("図書館で読む。")
            paragraph { noteMark("※", note) }
        }
        val word = document.wordOf(PositionRange(inNote(0, 0, 1), inNote(0, 0, 2)))
        assertEquals(PositionRange(inNote(0, 0, 0), inNote(0, 0, 3)), word)
    }
}
