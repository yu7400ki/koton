package me.yu7400ki.koton.compose

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.click
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.swipeLeft
import androidx.compose.ui.test.swipeRight
import androidx.compose.ui.test.swipeUp
import androidx.compose.ui.test.withKeyDown
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TableRules
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.test.ScreenReader
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config

private val ink = Color.Black
private val paper = Color.White

/** Tests the view of a table alone. */
@OptIn(ExperimentalTestApi::class)
@Config(shadows = [NoMagnifier::class])
class DocumentTableTest : ReaderTest() {
    private val screenReader = ScreenReader(composeRule)
    private val selection = ReaderSelection()
    private var position by mutableStateOf(TextPosition(1, 0))
    private var selected: SelectedText? = null
    private val tapped = mutableListOf<Int>()

    init {
        hasEnd = false
        size = DpSize(300.dp, 400.dp)
        document =
            buildDocument {
                val note = note("注")
                paragraph("本文。")
                table(rules = TableRules.Grid) {
                    for (row in 0 until 40) {
                        row {
                            cell("左$row")
                            cell("中".repeat(20))
                            cell {
                                text("右$row")
                                if (row == 0) noteMark("※", note)
                            }
                        }
                    }
                }
                table { row("海", "山") }
                paragraph("霧が晴れた。".repeat(20))
            }
    }

    @Composable
    override fun Text(state: DocumentReaderState) {
        Box(Modifier.requiredSize(size)) {
            DocumentTable(
                document = document,
                position = position,
                font = font,
                modifier = Modifier.testTag("reader"),
                selection = selection,
                style = style,
                colors = ReaderColors(text = ink, background = paper),
                onNoteMarkTap = { tapped += it },
                selectionMenu = { selected = it }
            )
        }
    }

    /** The place of the last pixel with ink. */
    private fun inkBounds() = checkNotNull(pixels().boundsOf { it != paper })

    private val height get() = reader.fetchSemanticsNode().size.height

    @Test
    fun aWideTableScrollsInBothDirections() {
        show()
        assertEquals(400, height)
        assertEquals("No column is cut at the start", paper, pixels()[Offset(1f, 200f)])
        assertEquals("The table goes on at the right", 300f, inkBounds().right, 1f)
        repeat(4) { reader.performTouchInput { swipeLeft() } }
        composeRule.waitForIdle()
        assertTrue("${inkBounds()}: The last rule is shown", inkBounds().right < 299f)
        val before = pixels()
        reader.performTouchInput { swipeUp() }
        composeRule.waitForIdle()
        val after = pixels()
        assertTrue((0 until 400).any { y -> (0 until 300).any { before[it, y] != after[it, y] } })
        repeat(4) { reader.performTouchInput { swipeRight() } }
        composeRule.waitForIdle()
        assertEquals(paper, pixels()[Offset(1f, 200f)])
    }

    @Test
    fun arrowsScrollAcross() {
        show()
        val before = pixels()
        reader.performKeyInput { pressKey(Key.DirectionRight) }
        composeRule.waitForIdle()
        assertTrue((0 until 300).any { before[it, 200] != pixels()[it, 200] })
        reader.performKeyInput { pressKey(Key.DirectionLeft) }
        composeRule.waitForIdle()
        assertTrue((0 until 300).all { before[it, 200] == pixels()[it, 200] })
    }

    @Test
    fun aNarrowTableIsInTheMiddleAndAsHighAsItsText() {
        position = TextPosition(2, 0)
        show()
        assertTrue("$height", height in 20..100)
        val bounds = inkBounds()
        assertEquals("$bounds", 150f, bounds.center.x, 1.5f)
        assertTrue("$bounds: Both rules are shown", bounds.top > 0f && bounds.bottom < height)
    }

    @Test
    fun anotherBlockHasLinesAsLongAsTheWidth() {
        position = TextPosition(3, 30)
        show()
        assertTrue("$height", height in 120..400)
        val before = pixels()
        reader.performTouchInput { swipeLeft() }
        composeRule.waitForIdle()
        assertTrue((0 until 300).all { before[it, 60] == pixels()[it, 60] })
    }

    @Test
    fun allOfTheTableIsSelected() {
        show()
        reader.performTouchInput { longClick(Offset(24f, 24f)) }
        composeRule.waitForIdle()
        assertEquals(1, selection.range?.start?.block)
        change { selected?.selectAll() }
        assertEquals(TextPosition(1, 0), selection.range?.start)
        assertEquals(document.nearest(TextPosition(1, Int.MAX_VALUE)), selection.range?.end)
        assertEquals(true, selected?.isWhole)
        change { position = TextPosition(2, 0) }
        assertNull("Another table ends the selection", selection.range)
    }

    @Test
    fun theMenuIsForThePartOnTheScreen() {
        show()
        reader.performTouchInput { longClick(Offset(24f, 24f)) }
        composeRule.waitForIdle()
        change { selected?.selectAll() }
        val bounds = checkNotNull(selected).bounds
        assertTrue("$bounds", bounds.left >= 0f && bounds.right <= 300f)
        // The handle at the end of the first row is far away.
        val end = checkNotNull((document.blocks[1] as Block.Table).cell(0, 2)).end
        change { selection.select(PositionRange(TextPosition(1, 0), TextPosition(1, end))) }
        val anchor = checkNotNull(selected).control.menuAnchor { true }
        assertTrue("$anchor", anchor.right <= 300f && anchor.bottom <= 450f)
    }

    @Test
    fun keysThatExtendTheSelectionScrollToItsEnd() {
        show()
        reader.performTouchInput { longClick(Offset(24f, 24f)) }
        composeRule.waitForIdle()
        val before = pixels()
        reader.performKeyInput { withKeyDown(Key.ShiftLeft) { repeat(20) { pressKey(Key.DirectionRight) } } }
        composeRule.waitForIdle()
        assertEquals(1, selection.range?.end?.block)
        val after = pixels()
        assertTrue("The rows below move with the selected one", (0 until 300).any { before[it, 380] != after[it, 380] })
    }

    @Test
    fun marksOfNotesTakeTaps() {
        show()
        repeat(4) { reader.performTouchInput { swipeLeft() } }
        composeRule.waitForIdle()
        for (x in 299 downTo 200 step 8) reader.performTouchInput { click(Offset(x.toFloat(), 20f)) }
        composeRule.waitForIdle()
        assertTrue("$tapped", tapped.isNotEmpty() && tapped.all { it == 0 })
    }

    @Test
    fun theCellsAreRead() {
        screenReader.turnOn()
        position = TextPosition(2, 0)
        show()
        assertEquals(listOf("海", "山"), screenReader.read().parts)
    }
}
