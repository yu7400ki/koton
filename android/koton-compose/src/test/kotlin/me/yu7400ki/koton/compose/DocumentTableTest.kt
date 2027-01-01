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
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.click
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.swipeLeft
import androidx.compose.ui.test.swipeRight
import androidx.compose.ui.test.swipeUp
import androidx.compose.ui.test.withKeyDown
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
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

    private fun parts(): List<String> = screenReader.read().parts

    @Test
    fun theRowOfThePositionIsShownFirst() {
        screenReader.turnOn()
        val table = document.blocks[1] as Block.Table
        position = TextPosition(1, checkNotNull(table.cell(20, 2)).start + 1)
        val restorer = StateRestorationTester(composeRule)
        restorer.setContent { Reader(newState()) }
        composeRule.waitForIdle()
        assertEquals("左20", parts().first())
        restorer.emulateSavedInstanceStateRestore()
        assertEquals("左20", parts().first())
        reader.performTouchInput { swipeUp() }
        composeRule.waitForIdle()
        val scrolled = parts().first()
        assertTrue(scrolled != "左20")
        restorer.emulateSavedInstanceStateRestore()
        assertTrue("The place of the user is restored", scrolled in parts() && "左20" !in parts())
        change { position = TextPosition(1, checkNotNull(table.cell(5, 1)).start) }
        assertEquals("左5", parts().first())
        change { position = TextPosition(1, 0) }
        assertEquals("左0", parts().first())
        change { position = TextPosition(2, 0) }
        assertEquals(listOf("海", "山"), parts())
        change { position = TextPosition(1, checkNotNull(table.cell(39, 0)).start) }
        assertTrue("${parts()}", "左39" in parts() && "左0" !in parts())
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
        val text = checkNotNull(selected)
        val anchor = checkNotNull(text.control.menuAnchor(text) { true })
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

    /** A table of 6 columns, of which about two fit the screen. */
    private fun wideTable(rows: Int = 30): Document = buildDocument {
        table { repeat(rows) { row -> row(*Array(6) { "列${it}行$row".padEnd(9, '　') + "。" }) } }
    }

    @Test
    fun anotherRowIsShownFromItsFirstColumn() {
        document = wideTable()
        val table = document.blocks.single() as Block.Table
        position = TextPosition(0, checkNotNull(table.cell(7, 0)).start)
        show()

        fun image() = pixels().run { List(300 * 100) { this[it % 300, it / 300] } }
        val firstColumns = image()
        change { position = TextPosition(0, 0) }
        reader.performTouchInput { swipeLeft() }
        composeRule.waitForIdle()
        assertTrue(image() != firstColumns)
        change { position = TextPosition(0, checkNotNull(table.cell(7, 4)).start) }
        assertEquals(firstColumns, image())
    }

    /** Asserts that the row on the screen that is read has all of its cells, and also those beside it. */
    private fun assertRowsAreRead(message: String, row: Int) {
        val columns = screenReader.read().order.groupBy({
            it.substringAfter("行").trimEnd('。', '　')
        }, { it.substringBefore("行") })
        for (read in maxOf(row - 1, 0)..row + 1) assertEquals("$message $read", List(6) { "列$it" }, columns["$read"])
    }

    @Test
    fun theCellsBeyondTheSidesAreRead() {
        screenReader.turnOn()
        document = wideTable()
        position = TextPosition(0, 0)
        show()
        assertRowsAreRead("start", row = 0)
        screenReader.focus(parts().first { "行5" in it })
        composeRule.waitForIdle()
        repeat(12) {
            reader.performTouchInput { swipeLeft(startX = 200f, endX = 60f) }
            composeRule.waitForIdle()
            assertRowsAreRead("$it", row = 5)
        }
    }

    /** How far the table is scrolled across. */
    private fun range() = reader.fetchSemanticsNode().config[SemanticsProperties.HorizontalScrollAxisRange]

    @Test
    fun aDocumentWithAnotherContentIsShownFromTheRowOfThePosition() {
        screenReader.turnOn()
        document = wideTable()
        val table = document.blocks.single() as Block.Table
        position = TextPosition(0, checkNotNull(table.cell(7, 0)).start)
        show()

        fun scroll(): Float {
            reader.performTouchInput { swipeLeft() }
            reader.performTouchInput { swipeUp() }
            composeRule.waitForIdle()
            assertTrue("${parts()}", parts().none { "列0行7" in it })
            return range().value().also { assertTrue("$it", it > 0f) }
        }
        val place = scroll()
        change { document = wideTable() }
        assertEquals("The content is the same", place, range().value())
        assertTrue("${parts()}", parts().none { "列0行7" in it })

        change { document = wideTable(rows = 31) }
        assertEquals(0f, range().value())
        assertTrue("${parts()}", "列0行7" in parts().first())

        scroll()
        typesetter.waits = true
        change { document = wideTable(rows = 32) }
        typesetter.finish()
        assertEquals("The layout comes later", 0f, range().value())
        assertTrue("${parts()}", "列0行7" in parts().first())
    }

    private fun assertColumnsAreReadWhereverTheTableIs(columns: Int, width: Int, fontSize: Int) {
        // The columns have different widths, so that their sides are at different distances from those of the screen.
        document =
            buildDocument {
                table {
                    repeat(3) { row -> row(*Array(columns) { "列${it}行$row".padEnd(5 + it * 7 % 5, '　') + "。" }) }
                }
            }
        position = TextPosition(0, 0)
        size = DpSize(width.dp, 400.dp)
        style = style.copy(fontSize = fontSize.sp)
        composeRule.waitForIdle()
        val expected = List(3) { row -> List(columns) { "列${it}行$row" } }.flatten()

        fun scrollTo(place: Int) {
            val distance = place - range().value()
            reader.performSemanticsAction(SemanticsActions.ScrollBy) { it(distance, 0f) }
            composeRule.waitForIdle()
        }
        // The rows beside the one that is read have all of their cells too.
        screenReader.focus(parts().first { "列0行1" in it })
        composeRule.waitForIdle()
        val end = range().maxValue().toInt()
        val steps = 11 * fontSize
        val places = (0..steps) + (end / 2..end / 2 + steps) + (end - steps..end)
        for (place in places.filter { it in 0..end }.distinct()) {
            scrollTo(place)
            val message = "$columns columns, $width, $fontSize, $place"
            val read = parts().map { it.trimEnd('。', '　') }.filter { "行" in it }
            assertEquals(message, emptyList<String>(), expected - read.toSet())
            if (place % 20 == 0) {
                assertEquals(message, expected, screenReader.read().order.map { it.trimEnd('。', '　') })
            }
        }
    }

    @Test
    @Config(qualifiers = "w1000dp-h900dp")
    fun noColumnIsLostWhereverTheTableIs() {
        screenReader.turnOn()
        show()
        assertColumnsAreReadWhereverTheTableIs(columns = 6, width = 300, fontSize = 18)
        assertColumnsAreReadWhereverTheTableIs(columns = 14, width = 411, fontSize = 20)
        assertColumnsAreReadWhereverTheTableIs(columns = 14, width = 160, fontSize = 12)
        assertColumnsAreReadWhereverTheTableIs(columns = 40, width = 360, fontSize = 16)
        assertColumnsAreReadWhereverTheTableIs(columns = 40, width = 800, fontSize = 10)
    }

    @Test
    fun theTableScrollsToTheCellOfAScreenReader() {
        screenReader.turnOn()
        document = wideTable()
        position = TextPosition(0, 0)
        show()
        val names = (0..1).flatMap { row -> List(6) { "列${it}行$row".padEnd(9, '　') + "。" } }
        for (name in names + names.reversed()) {
            screenReader.focus(name)
            composeRule.waitForIdle()
            val bounds = screenReader.boundsOfFocus()
            assertTrue("$name $bounds", bounds.width() > 20 && bounds.left >= 0 && bounds.right <= 300)
        }
    }

    @Test
    fun aScreenReaderStaysOnItsCellWhenOtherRowsComeOnTheScreen() {
        screenReader.turnOn()
        document = wideTable()
        position = TextPosition(0, 0)
        show()
        val name = parts().last { "列1行" in it }
        screenReader.focus(name)
        composeRule.waitForIdle()
        val before = screenReader.boundsOfFocus()
        reader.performTouchInput { swipeUp(startY = 300f, endY = 200f, durationMillis = 2_000) }
        composeRule.waitForIdle()
        assertTrue("The first rows are gone", "列0行0" !in parts().joinToString())
        val after = screenReader.boundsOfFocus()
        assertTrue("$before $after", after.top < before.top - 50 && after.height() == before.height())
    }
}
