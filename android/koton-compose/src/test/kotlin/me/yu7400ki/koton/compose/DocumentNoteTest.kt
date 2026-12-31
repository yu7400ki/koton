package me.yu7400ki.koton.compose

import androidx.activity.ComponentDialog
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.swipeUp
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.NotePlacement
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.test.ScreenReader
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowDialog

private val paper = Color.White

/** Tests the view of a note alone, and the window that a reader shows it in. */
@OptIn(ExperimentalTestApi::class)
@Config(shadows = [NoMagnifier::class])
class DocumentNoteTest : ReaderTest() {
    private val screenReader = ScreenReader(composeRule)
    private var selection by mutableStateOf<ReaderSelection?>(null)
    private var note by mutableIntStateOf(0)
    private var inReader by mutableStateOf(false)
    private var onNoteMarkTap by mutableStateOf<((Int) -> Unit)?>(null)
    private val tapped = mutableListOf<Int>()

    init {
        hasEnd = false
        size = DpSize(300.dp, 400.dp)
        document = withNotes()
    }

    /** A short note, a note of 40 paragraphs, and one with a mark of the first one. */
    private var labels by mutableStateOf(ReaderLabels.Default)

    private fun withNotes(): Document = buildDocument {
        val short = note("短い注。")
        val long = note { repeat(40) { paragraph("第${it}項。" + "霧が晴れた。".repeat(6)) } }
        val other =
            note {
                paragraph {
                    text("別の注")
                    noteMark("※", short)
                    text("を見よ。")
                }
            }
        paragraph {
            text("港の朝は早い。")
            noteMark("一", short)
            noteMark("二", long)
            noteMark("三", other)
            text("霧が晴れた。".repeat(8))
        }
    }

    @Composable
    override fun Text(state: DocumentReaderState) {
        if (inReader) {
            DocumentReader(
                document,
                font,
                Modifier.requiredSize(size).testTag("page"),
                state,
                selection = selection,
                style = style,
                labels = labels
            )
        } else {
            Box(Modifier.requiredSize(size)) {
                DocumentNote(
                    document = document,
                    note = note,
                    font = font,
                    modifier = Modifier.testTag("reader"),
                    selection = selection,
                    style = style,
                    colors = ReaderColors(text = Color.Black, background = paper),
                    labels = labels,
                    onNoteMarkTap = onNoteMarkTap,
                    selectionMenu = {}
                )
            }
        }
    }

    private val height get() = reader.fetchSemanticsNode().size.height

    private fun read(): List<String> = screenReader.read().parts

    @Test
    fun anImageWithoutADescriptionHasItsLabelInANote() {
        screenReader.turnOn()
        labels = ReaderLabels(content = ReaderContentLabels(image = "挿絵"))
        document =
            buildDocument {
                val note = note { image("map", 10f, 10f) }
                paragraph { noteMark("一", note) }
            }
        show()
        assertEquals(listOf("挿絵"), read())
    }

    @Test
    fun aNoteIsAsHighAsItsText() {
        screenReader.turnOn()
        show()
        val short = height
        assertTrue("$short", short in 20..100)
        assertEquals(listOf("短い注。"), read())
        change { style = style.copy(fontSize = 40.sp) }
        assertTrue("$height", height > short)
        change {
            note = 1
            style = style.copy(fontSize = 20.sp)
        }
        assertEquals("A long note takes its limit", 400, height)
        val order = screenReader.read().order
        assertTrue("$order", order.size > 1)
        order.forEachIndexed { index, text -> assertTrue("$order", text.startsWith("第${index}項。")) }
    }

    @Test
    fun aLongNoteScrollsAndAnotherOneStartsAtItsBeginning() {
        screenReader.turnOn()
        note = 1
        show()
        reader.performTouchInput { swipeUp() }
        composeRule.waitForIdle()
        assertTrue(!read().first().startsWith("第0項。"))
        change { note = 0 }
        assertEquals(listOf("短い注。"), read())
        change { note = 1 }
        assertTrue(read().first().startsWith("第0項。"))
    }

    @Test
    fun linesAreAsLongAsTheNote() {
        note = 1
        show()
        val ink = checkNotNull(pixels().boundsOf { it != paper })
        assertTrue("$ink", ink.left <= 14 && ink.right >= 286)
    }

    @Test
    @Config(qualifiers = "ja")
    fun aMarkInANoteIsForTheApp() {
        screenReader.turnOn()
        note = 2
        show()
        assertEquals(listOf("別の注注※を見よ。"), read())
        val part = SemanticsMatcher.keyIsDefined(SemanticsActions.CustomActions)
        assertTrue(composeRule.onAllNodes(part).fetchSemanticsNodes().isEmpty())
        // Three characters of 20 pixels are before the mark in a line that starts 10 pixels from the side.
        val mark = Offset(75f, height / 3f)
        reader.performTouchInput { click(mark) }
        change { onNoteMarkTap = { tapped += it } }
        assertTrue(tapped.isEmpty())
        reader.performTouchInput { click(mark) }
        composeRule.waitForIdle()
        assertEquals(listOf(0), tapped)
        val action = composeRule.onNode(part).fetchSemanticsNode().config[SemanticsActions.CustomActions].single()
        assertEquals("注※を開く", action.label)
        change { action.action() }
        assertEquals(listOf(0, 0), tapped)
    }

    @Test
    fun theTextOfANoteCanBeSelected() {
        selection = ReaderSelection()
        note = 1
        show()
        reader.performTouchInput { longClick(Offset(70f, 25f)) }
        composeRule.waitForIdle()
        val range = checkNotNull(selection?.range)
        assertEquals(1, range.start.note)
        assertEquals(0, range.start.block)
        change { note = 0 }
        assertNull("The other note has no selection", selection?.range)
    }

    @Test
    fun theHandlesAtTheSidesOfANoteAreInIt() {
        selection = ReaderSelection()
        note = 1
        show()
        change { selection?.select(PositionRange(TextPosition(1, 0, 1), TextPosition(1, 3, 1))) }
        val before = checkNotNull(selection?.range)
        // The handle at the start is below the first character, because there is no room beside it.
        val handles = pixels().boundsOf { it != paper && it != Color.Black }
        assertEquals("$handles", 0f, checkNotNull(handles).left, 1f)
        assertEquals(before, selection?.range)
        // That at the end of a line has no room at the right.
        val end = checkNotNull(selection?.range).end
        for (offset in end.offset..end.offset + 20) {
            change { selection?.select(PositionRange(TextPosition(1, 0, 1), TextPosition(1, offset, 1))) }
            val image = pixels()
            // Only the side of the circle is there, and not the middle of one that is cut.
            val cut = (0 until image.height).count { image[image.width - 1, it] !in listOf(paper, Color.Black) }
            assertTrue("$offset $cut", cut < 12)
        }
    }

    @Test
    @Config(qualifiers = "ja")
    fun theWindowOfANoteTakesKeysAndTheNamesOfTheReader() {
        inReader = true
        labels = ReaderLabels(notes = ReaderNoteLabels(noteMark = "＜%s＞"))
        style = style.copy(notePlacement = NotePlacement.Hidden)
        screenReader.turnOn()
        val state = showReady()
        state.tapMark(1)
        fun isRead(text: String) =
            composeRule.onAllNodesWithText(text, substring = true).fetchSemanticsNodes().isNotEmpty()
        assertTrue(isRead("第0項。"))
        composeRule.onNode(isDialog()).performKeyInput { pressKey(Key.PageDown) }
        composeRule.waitForIdle()
        assertTrue(!isRead("第0項。") && isRead("項。"))
        goBackInDialog()
        state.tapMark(2)
        composeRule.onNodeWithText("別の注＜※＞を見よ。").fetchSemanticsNode()
    }

    private fun goBackInDialog() {
        composeRule.runOnUiThread {
            (ShadowDialog.getLatestDialog() as ComponentDialog).onBackPressedDispatcher.onBackPressed()
        }
        composeRule.waitForIdle()
    }

    private val dialogs get() = composeRule.onAllNodes(isDialog()).fetchSemanticsNodes().size

    private fun DocumentReaderState.tapMark(note: Int) {
        val mark = checkNotNull(layout).noteMarks.first { it.mark.note == note }.rect
        val point = Offset(mark.centerX(), mark.centerY()) + checkNotNull(layoutOrigin)
        composeRule.onNode(hasTestTag("page")).performTouchInput { click(point) }
        composeRule.waitForIdle()
    }

    @Test
    fun aMarkInTheWindowOfANoteIsReported() {
        composeRule.setContent {
            CompositionLocalProvider(LocalDensity provides density, LocalTypesetter provides typesetter) {
                ReaderDefaults.Note(document, note = 2, font, close = {}, onNoteMarkTap = onNoteMarkTap)
            }
        }
        composeRule.waitForIdle()
        val text = composeRule.onNodeWithText("別の注", substring = true)

        fun tapEverywhere() {
            for (x in 4..200 step 8) text.performTouchInput { click(Offset(x.toFloat(), centerY)) }
            composeRule.waitForIdle()
        }
        tapEverywhere()
        change { onNoteMarkTap = { tapped += it } }
        tapEverywhere()
        assertTrue("$tapped", tapped.isNotEmpty() && tapped.all { it == 0 })
    }

    @Test
    @Config(qualifiers = "ja")
    fun theWindowOfANoteHasItsTextAndAButton() {
        inReader = true
        selection = ReaderSelection()
        style = style.copy(notePlacement = NotePlacement.Hidden)
        val state = showReady()
        state.tapMark(0)
        assertEquals(1, dialogs)
        composeRule.onNodeWithText("短い注。").fetchSemanticsNode()
        composeRule.onNodeWithText("注を閉じる").performClick()
        composeRule.waitForIdle()
        assertEquals(0, dialogs)

        state.tapMark(0)
        composeRule.onNodeWithText("短い注。").performTouchInput { longClick(Offset(30f, 10f)) }
        composeRule.waitForIdle()
        assertNull("The selection of the reader is another one", selection?.range)
        goBackInDialog()
        assertEquals("The first back gesture ends the selection", 1, dialogs)
        goBackInDialog()
        assertEquals(0, dialogs)
    }
}
