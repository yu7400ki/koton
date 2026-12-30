package me.yu7400ki.koton.compose

import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.SaverScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.KotonException
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Tests which characters stay selected, and the words of a text. */
class ReaderSelectionTest : ReaderTest() {
    private var selection by mutableStateOf<ReaderSelection?>(ReaderSelection())

    /** Characters that differ from those around them. */
    private val range = PositionRange(TextPosition(10, 90), TextPosition(11, 5))
    private val text = List(100) { digit(10, it) }.joinToString("").drop(90) + "\n" +
        List(5) { digit(11, it) }.joinToString("")

    init {
        document = numbered()
    }

    private fun digit(block: Int, offset: Int) = "一二三四五六七八九十"[(block + offset * 7 + offset / 10) % 10]

    private fun numbered(paragraphs: Int = 30, end: String = "") = buildDocument {
        image("harbor", 100f, 100f)
        repeat(paragraphs) { block -> paragraph(List(100) { digit(block + 1, it) }.joinToString("") + end) }
    }

    @Composable
    override fun Text(state: DocumentReaderState) {
        DocumentReader(
            document = document,
            font = font,
            modifier = Modifier.requiredSize(size),
            state = state,
            selection = selection,
            style = style,
            image = {}
        )
    }

    private fun assertSelected(expected: PositionRange? = range, characters: String? = text) {
        assertEquals(expected, selection?.range)
        assertEquals(characters, selection?.text)
    }

    @Test
    fun theSameCharactersStaySelectedInEveryLayout() {
        val state = showReady()
        change { selection?.select(range) }
        assertSelected()
        val changes: List<() -> Unit> = listOf(
            { style = style.copy(fontSize = 30.sp) },
            { size = DpSize(800.dp, 400.dp) },
            { style = style.copy(mode = ReaderMode.HorizontalScroll) },
            { font = TestFont("high-bar.ttf") },
            { state.requestScrollTo(TextPosition(20, 0)) },
            { document = document.withImageSize("harbor", 200f, 100f) }
        )
        for ((index, step) in changes.withIndex()) {
            val before = state.layout to state.position
            change(step)
            assertEquals("$index", ReaderStatus.Ready, state.status)
            assertNotEquals("$index", before, state.layout to state.position)
            assertSelected()
        }
    }

    @Test
    fun aFailureAndASubstituteKeepTheSelection() {
        val state = showReady()
        change { selection?.select(range) }
        typesetter.failure = KotonException(KotonException.Reason.FontNotFound)
        change { style = style.copy(fontSize = 30.sp) }
        assertEquals(ReaderStatus.Failed, state.status)
        assertSelected()
        typesetter.failure = null
        change { state.retry() }
        assertEquals(ReaderStatus.Ready, state.status)
        assertSelected()
        change { isSubstituted = true }
        assertEquals(ReaderStatus.Substituted, state.status)
        assertSelected()
    }

    @Test
    fun anotherContentEndsTheSelection() {
        showReady()
        change { selection?.select(range) }
        change { document = numbered() }
        assertSelected()
        change { document = numbered(end = "あ") }
        assertSelected(null, null)
        change { selection?.select(range) }
        assertEquals(range, selection?.range)
    }

    @Test
    fun aRangeThatComesWithAnotherDocumentIsInThatDocument() {
        // The documents that come first have no such characters.
        val short = numbered(paragraphs = 3)
        document = short
        val state = showReady()
        for (selectsFirst in listOf(true, false)) {
            val next = numbered(end = "あ")
            change {
                if (selectsFirst) selection?.select(range)
                state.requestScrollTo(range.start)
                document = next
                if (!selectsFirst) selection?.select(range)
            }
            assertEquals(range, selection?.range)
            assertEquals(next.text(range), selection?.text)
            assertEquals(range.start, state.position)
            change { document = short }
            assertSelected(null, null)
        }
    }

    @Test
    fun aRangeFromBeforeAnotherDocumentEndsWithTheOldOne() {
        showReady()
        change { selection?.select(range) }
        assertSelected()
        change { document = numbered(end = "あ") }
        assertSelected(null, null)

        change { selection?.select(range) }
        change {
            selection?.clear()
            document = numbered()
        }
        assertSelected(null, null)
        change {
            selection?.select(range)
            selection?.clear()
            document = numbered(end = "あ")
        }
        assertSelected(null, null)
        change {
            selection?.select(PositionRange(range.start, range.start))
            document = numbered()
        }
        assertSelected(null, null)
    }

    @Test
    fun aSelectionFromBeforeTheLayoutIsMovedIntoTheDocument() {
        typesetter.waits = true
        selection?.select(PositionRange(TextPosition(30, 95), TextPosition(90, 3)))
        val state = show()
        assertEquals(ReaderStatus.Loading, state.status)
        typesetter.finish()
        assertEquals(ReaderStatus.Ready, state.status)
        val end = PositionRange(TextPosition(30, 95), document.end)
        assertSelected(end, document.text(end))
        assertEquals(5, selection?.text?.length)
    }

    @Test
    fun theEndsOfASelectionAreBetweenCharacters() {
        document = Document.fromPlainText("𠮷𠮷\nあ")
        showReady()
        val inPairs = PositionRange(TextPosition(0, 1), TextPosition(0, 3))
        change { selection?.select(inPairs) }
        assertSelected(PositionRange(TextPosition(0, 0), TextPosition(0, 2)), "𠮷")
        change { selection?.select(PositionRange(TextPosition(0, 2), TextPosition(0, 3))) }
        assertSelected(null, null)
        change { selection?.select(PositionRange(TextPosition(1, 0), TextPosition(1, 9))) }
        assertSelected(PositionRange(TextPosition(1, 0), TextPosition(1, 1)), "あ")
        change { selection?.clear() }
        assertSelected(null, null)
    }

    @Test
    fun imagesAndRubyAreLeftOutOfTheText() {
        document = buildDocument {
            paragraph("前")
            image("harbor", 100f, 100f)
            paragraph {
                ruby("漢字", "かんじ")
                text("の後")
            }
        }
        showReady()
        change { selection?.select(PositionRange(TextPosition.Start, TextPosition(2, 3))) }
        assertEquals("前\n漢字の", selection?.text)
    }

    @Test
    fun aRestoredSelectionIsForTheSameContent() {
        val tester = StateRestorationTester(composeRule)
        tester.setContent {
            selection = rememberReaderSelection()
            Reader(rememberDocumentReaderState("text"))
        }
        change { selection?.select(range) }
        val saved = selection
        size = DpSize(800.dp, 400.dp)
        document = numbered()
        tester.emulateSavedInstanceStateRestore()
        composeRule.waitForIdle()
        assertNotSame(saved, selection)
        assertSelected()

        // The restored range is in the old content, and that of the app in the new one.
        change {
            document = numbered(end = "あ")
            selection?.select(range)
        }
        assertEquals(range, selection?.range)
        tester.emulateSavedInstanceStateRestore()
        composeRule.waitForIdle()
        assertEquals(range, selection?.range)

        document = numbered()
        tester.emulateSavedInstanceStateRestore()
        composeRule.waitForIdle()
        assertSelected(null, null)
        tester.emulateSavedInstanceStateRestore()
        assertSelected(null, null)
    }

    @Test
    fun aRestoredRangeAndARequestAfterItBelongToDifferentContents() {
        val saved = ReaderSelection()
        saved.moveTo(numbered())
        saved.select(range)
        val restore = { with(ReaderSelection.Saver) { SaverScope { true }.save(saved)?.let(::restore) } }
        assertEquals(range, restore()?.range)
        assertEquals(range, restore()?.apply { moveTo(numbered()) }?.range)
        val other = numbered(end = "あ")
        assertNull(restore()?.apply { moveTo(other) }?.range)
        val requested = PositionRange(TextPosition(1, 0), TextPosition(1, 101))
        val selection = restore()?.apply {
            select(requested)
            moveTo(other)
        }
        assertEquals(requested, selection?.range)
    }

    @Test
    fun aWordIsThatOfTheDictionaryAndASignIsAlone() {
        val words =
            listOf("私", "は", "図書館", "で", "コーヒー", "を", "123", "円", "、", "「", "Android", "」", "…", "…", "　", "　", "。")
        val document = Document.fromPlainText("前の段落\n" + words.joinToString(""))
        var start = 0
        for (word in words) {
            for (offset in start until start + word.length) {
                val character = PositionRange(TextPosition(1, offset), TextPosition(1, offset + 1))
                assertEquals("$word at $offset", word, document.text(document.wordOf(character)))
            }
            start += word.length
        }
    }

    @Test
    fun aWordHasTheWholeOfItsCharacter() {
        val document = Document.fromPlainText("𠮷野家")
        val word = document.wordOf(PositionRange(TextPosition(0, 0), TextPosition(0, 2)))
        assertTrue(document.text(word).startsWith("𠮷"))
        // A group that is one character of a line can go on after the word at its start.
        val group = PositionRange(TextPosition(0, 0), TextPosition(0, 4))
        assertEquals(group, document.wordOf(group))
        assertNull(ReaderSelection().text)
    }
}
