package me.yu7400ki.koton.compose

import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.MouseInjectionScope
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.click
import androidx.compose.ui.test.doubleClick
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.withKeyDown
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.pager.SideTap
import me.yu7400ki.koton.pager.TapZones
import me.yu7400ki.koton.test.ScreenReader
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config

/** Tests what the user does with the tables of a text. */
@OptIn(ExperimentalTestApi::class)
@Config(shadows = [NoMagnifier::class])
class TableTest : ReaderTest() {
    private val screenReader = ScreenReader(composeRule)
    private val selection = ReaderSelection()
    private var selected: SelectedText? = null
    private var centerTaps = 0
    private val tableTaps = mutableListOf<TextPosition>()
    private var takesTableTaps by mutableStateOf(true)
    private var tapZones by mutableStateOf(TapZones.Default)
    private val openNotes = mutableListOf<Int>()

    private val body = listOf(listOf("海は静か", "星が見える"), listOf("", "月の光"), listOf("港の船", "山の葉"))

    init {
        hasEnd = false
        document = withTable()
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
            contentInsets = contentInsets,
            tapZones = tapZones,
            labels = ReaderLabels(notes = ReaderNoteLabels(noteMark = "（注%s）")),
            onCenterTap = { centerTaps += 1 },
            onTableTap = if (takesTableTaps) ({ tableTaps += it }) else null,
            selectionMenu = { selected = it },
            note = {
                openNotes += note
                close()
            }
        )
    }

    /** A table between two paragraphs, of which the first row and the first column are headings. */
    private fun withTable(rows: Int = 3): Document = buildDocument {
        val note = note("注の本文。")
        paragraph("表の前の段落。")
        table(headerColumns = 1) {
            headerRow("月", "朝", "夜")
            for (row in 0 until rows) {
                val (morning, night) = body[row % body.size]
                if (row == 0) {
                    row {
                        cell("1月")
                        cell {
                            text(morning)
                            noteMark("※", note)
                        }
                        cell(night)
                    }
                } else {
                    row("${row + 1}月", morning, night)
                }
            }
        }
        paragraph("表の後の段落。")
    }

    private val table get() = document.blocks[1] as Block.Table

    private fun cell(row: Int, column: Int): PositionRange {
        val cell = checkNotNull(table.cell(row, column))
        return PositionRange(TextPosition(1, cell.start), TextPosition(1, cell.end))
    }

    /** Returns the middle of the character at [offset] of a cell on the reader. */
    private fun DocumentReaderState.middleOf(row: Int, column: Int, offset: Int = 0): Offset {
        val start = cell(row, column).start.offset + offset
        return rects(PositionRange(TextPosition(1, start), TextPosition(1, start + 1))).single().center
    }

    private fun forEachMode(block: (ReaderMode) -> Unit) {
        for (mode in ReaderMode.entries) {
            change {
                style = style.copy(mode = mode)
                selection.clear()
            }
            block(mode)
        }
    }

    private fun press(key: Key) {
        reader.performKeyInput { withKeyDown(Key.ShiftLeft) { pressKey(key) } }
        composeRule.waitForIdle()
    }

    private fun mouse(block: MouseInjectionScope.() -> Unit) {
        reader.performMouseInput(block)
        composeRule.waitForIdle()
    }

    private fun tap(point: Offset) {
        reader.performTouchInput { click(point) }
        composeRule.waitForIdle()
    }

    @Test
    fun wordsAndCellsAreSelected() {
        val state = showReady()
        forEachMode { mode ->
            reader.performTouchInput { longClick(state.middleOf(1, 1, offset = 2)) }
            composeRule.waitForIdle()
            assertEquals("$mode", "静か", selected?.text)
            assertEquals("$mode", 1, selection.range?.start?.block)
            change { selection.clear() }
            mouse { repeat(3) { click(state.middleOf(1, 1, offset = 2)) } }
            assertEquals("$mode", cell(1, 1), selection.range)
        }
    }

    @Test
    fun aDragOverCellsIsCopiedForASpreadsheet() {
        val state = showReady()
        forEachMode { mode ->
            mouse {
                moveTo(state.middleOf(1, 1) - Offset(4f, 4f))
                press()
                moveTo(state.middleOf(3, 2, offset = 1) + Offset(4f, 4f))
                release()
            }
            assertEquals("$mode", "海は静か\t星が見える\n2月\t\t月の光\n3月\t港の船\t山の", selected?.text?.take(29))
            assertEquals("$mode", selection.range?.let(document::textForCopy), selected?.text)
        }
    }

    @Test
    fun quotationMarksAreCopiedForASpreadsheet() {
        document = buildDocument { table { row("朝\"の\"海", "山") } }
        showReady()
        reader.performKeyInput { withKeyDown(Key.CtrlLeft) { pressKey(Key.A) } }
        composeRule.waitForIdle()
        val text = "\"朝\"\"の\"\"海\"\t山"
        assertEquals(text, selected?.text)
        assertEquals(text, selection.text)
    }

    @Test
    fun arrowsWithShiftGoToTheNextRowOfTheSameColumn() {
        showReady()
        forEachMode { mode ->
            val (next, back) =
                if (mode == ReaderMode.VerticalPages) {
                    Key.DirectionLeft to Key.DirectionRight
                } else {
                    Key.DirectionDown to Key.DirectionUp
                }
            val start = cell(1, 2).start
            change { selection.select(PositionRange(start, TextPosition(1, start.offset + 2))) }
            press(next)
            assertEquals("$mode", PositionRange(start, TextPosition(1, cell(2, 2).start.offset + 2)), selection.range)
            press(next)
            assertEquals("$mode", PositionRange(start, TextPosition(1, cell(3, 2).start.offset + 2)), selection.range)
            press(next)
            assertEquals("$mode: It leaves the table", 2, selection.range?.end?.block)
            press(back)
            assertEquals("$mode: It comes back to the last row", 3, rowOf(selection.range?.end))
            val column = selection.range?.end?.let { table.cellAt(it.offset - 1)?.column }
            assertEquals("$mode: It comes back to the column", 2, column)
            repeat(3) { press(back) }
            assertEquals("$mode: The empty cell is passed", 0, rowOf(selection.range?.start))
            press(back)
            assertEquals("$mode", 0, selection.range?.start?.block)
        }
    }

    private fun rowOf(position: TextPosition?): Int? =
        position?.takeIf { it.block == 1 }?.let { table.cellAt(it.offset)?.row }

    @Test
    fun aRepeatedHeadingIsNotSelected() {
        document = withTable(rows = 60)
        val state = showReady()
        for (mode in listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages)) {
            change { style = style.copy(mode = mode) }
            val layout = checkNotNull(state.layout)
            val line = layout.lines.first { it.isRepeated }
            change { state.requestScrollToStop(line.page) }
            change { selection.clear() }
            val point = state.origin + line.rect.toRect().center
            reader.performTouchInput { longClick(point) }
            composeRule.waitForIdle()
            assertNull("$mode", selection.range)
            // A long press that selects nothing is a tap, which turns the page at its sides.
            change { state.requestScrollToStop(line.page) }
            if (mode == ReaderMode.HorizontalPages) {
                val middle = layout.lines.filter { it.isRepeated && it.page == line.page }[1]
                mouse { doubleClick(state.origin + middle.rect.toRect().center) }
                assertNull("$mode", selection.range)
                assertEquals("$mode", 1, state.position?.block)
            }
            change { selection.select(PositionRange(TextPosition(1, 0), TextPosition(2, 0))) }
            val colored = state.rects(checkNotNull(selection.range))
            assertTrue("$mode: It has no color", colored.none { point in it })
            val own = layout.linesOf(line.page).map { layout.lines[it] }.filterNot { it.isRepeated }
            val places = own.map { it.rect.toRect().translate(state.origin) }.filterNot { it.isEmpty }
            assertTrue("$mode: The color of another page", colored.all { rect -> places.any { rect.center in it } })
            assertTrue("$mode", places.all { place -> colored.any { it.center in place } })
            val row = layout.linesOf(line.page).first { !layout.lines[it].isRepeated }
            val inRow = layout.lines[row].rect.toRect().translate(state.origin)
            change { selection.clear() }
            mouse {
                moveTo(inRow.topLeft + Offset(2f, 2f))
                press()
                moveTo(inRow.bottomRight - Offset(2f, 2f))
                moveTo(point)
                release()
            }
            val range = layout.lines[row].range
            assertEquals("$mode", PositionRange(range.start, TextPosition(1, range.end.offset - 1)), selection.range)
        }
    }

    @Test
    fun aTapOnATableIsForIt() {
        val state = showReady()
        forEachMode { mode ->
            tableTaps.clear()
            centerTaps = 0
            openNotes.clear()
            change { size = DpSize(size.width, size.height) }
            val inside = state.middleOf(2, 2)
            tap(inside.copy(x = 200f))
            val isPage = mode != ReaderMode.HorizontalScroll
            assertEquals("$mode", 1, tableTaps.size)
            assertEquals("$mode", 1, tableTaps.single().block)
            assertEquals("$mode", 0, centerTaps)
            tap(Offset(200f, if (mode == ReaderMode.VerticalPages) 790f else 700f))
            assertEquals("$mode: The rest of the page is no table", 1, tableTaps.size)
            assertEquals("$mode", 1, centerTaps)
            val atSide = if (mode == ReaderMode.VerticalPages) state.middleOf(0, 1) else state.middleOf(2, 0)
            assertTrue("$mode $atSide", atSide.x !in 134f..266f)
            tap(atSide)
            assertEquals("$mode: A side turns pages", if (isPage) 1 else 2, tableTaps.size)
            assertEquals("$mode", 1, centerTaps)
            tap(Offset(2f, inside.y))
            assertEquals("$mode: The margin is no table", if (isPage) 1 else 2, tableTaps.size)
            assertEquals("$mode", if (isPage) 1 else 2, centerTaps)
            tap(state.middleOf(1, 1, offset = 3).let { it + (it - state.middleOf(1, 1, offset = 2)) * 0.6f })
            assertEquals("$mode: A mark comes first", listOf(0), openNotes)
            assertEquals("$mode", if (isPage) 1 else 2, tableTaps.size)
            change { takesTableTaps = false }
            tap(inside.copy(x = 200f))
            assertEquals("$mode", if (isPage) 2 else 3, centerTaps)
            change { takesTableTaps = true }
        }
    }

    /** Taps [point], and returns whether a line of the table [block] of [note] is there with the space around its cells. */
    private fun DocumentReaderState.tapNearTable(point: Offset, block: Int, note: Int?): Boolean {
        val text = checkNotNull(shownText?.visibleText())
        val space = (document.blocksIn(note)!![block] as Block.Table).scale * text.layout.metrics.fontSize / 2
        val lines = text.lines.map { text.layout.lines[it] }.filter { it.block == block && it.note == note }
        val area = lines.map { it.rect.toRect() }.reduceOrNull(Rect::expandedTo)?.inflate(space)?.translate(text.origin)
        tap(point)
        return area?.contains(point) == true
    }

    @Test
    fun aTapBesideATableBeyondTheEdgeOfTheScreenIsNotForIt() {
        document =
            buildDocument {
                val note =
                    note {
                        table { repeat(3) { row("注$it", "表") } }
                        paragraph("注の後の段落。")
                    }
                paragraph("表の前の段落。".repeat(80))
                table { repeat(3) { row("左$it", "右") } }
                paragraph {
                    text("表の後の段落。")
                    noteMark("※", note)
                }
                paragraph("最後の段落。".repeat(120))
            }
        style = style.copy(mode = ReaderMode.HorizontalScroll)
        contentInsets = WindowInsets(0)
        val state = showReady()
        val layout = checkNotNull(state.layout)
        val height = size.height.value
        for ((block, note) in listOf(1 to null, 0 to 0)) {
            val lines = layout.lines.filter { it.block == block && it.note == note }
            assertTrue("$block $note", lines.isNotEmpty())
            var hidden = 0
            for (atTop in listOf(true, false)) {
                val edge = if (atTop) 1f else height - 1f
                val place = if (atTop) lines.last().rect.bottom else lines.first().rect.top
                for (distance in 0..12 step 2) {
                    // The nearest line of the table is this far beyond the edge.
                    val beyond = if (atTop) -distance.toFloat() else height + distance
                    composeRule.runOnIdle {
                        val move = place + checkNotNull(state.layoutOrigin).y - beyond
                        (state.shownText as ScrolledText).jumpBy(move)
                    }
                    composeRule.waitForIdle()
                    tableTaps.clear()
                    centerTaps = 0
                    val point = Offset(200f, edge)
                    val hit = state.hitTest(point)?.position
                    val isOnTable = state.tapNearTable(point, block, note)
                    val name = "$block $note $atTop $distance"
                    assertEquals(name, if (isOnTable) 1 else 0, tableTaps.size)
                    assertEquals(name, if (isOnTable) 0 else 1, centerTaps)
                    if (!isOnTable && hit?.block == block && hit.note == note) hidden += 1
                    // Nothing on the lines beyond the edge is selected.
                    reader.performTouchInput { longClick(point) }
                    composeRule.waitForIdle()
                    val pressed = state.hitTest(point)?.takeIf { it.isInside }
                    val isOnScreen =
                        pressed != null && pressed.line in checkNotNull(state.shownText?.visibleText()).lines
                    assertEquals(name, isOnScreen, selection.range != null)
                    change { selection.clear() }
                }
            }
            assertTrue("$block $note: The nearest line is beyond the edge", hidden > 0)
        }
    }

    @Test
    fun aTapOnATableIsForItWhereNoTapTurnsPages() {
        document = withTable(rows = 7)
        val state = showReady()
        forEachMode { mode ->
            val isVertical = mode == ReaderMode.VerticalPages
            val left = if (isVertical) state.middleOf(7, 1) else state.middleOf(2, 0)
            val right = if (isVertical) state.middleOf(0, 1) else state.middleOf(1, 2, offset = 4)
            assertTrue("$mode $left $right", left.x < 134f && right.x > 266f)
            for (zones in listOf(TapZones.None, TapZones(left = SideTap.None))) {
                change { tapZones = zones }
                val name = "$mode $zones"
                val turnsOnRight = zones != TapZones.None && mode != ReaderMode.HorizontalScroll
                tableTaps.clear()
                centerTaps = 0
                openNotes.clear()
                tap(left)
                assertEquals(name, listOf(1), tableTaps.map { it.block })
                tap(right)
                assertEquals(name, if (turnsOnRight) 1 else 2, tableTaps.size)
                change { state.requestScrollTo(TextPosition.Start) }
                tap(state.middleOf(1, 1, offset = 3).let { it + (it - state.middleOf(1, 1, offset = 2)) * 0.6f })
                assertEquals(name, listOf(0), openNotes)
                assertEquals(name, if (turnsOnRight) 1 else 2, tableTaps.size)
                assertEquals(name, 0, centerTaps)
            }
        }
    }

    private fun nodes(matches: (SemanticsNode) -> Boolean): List<SemanticsNode> =
        composeRule.onAllNodes(SemanticsMatcher("matches", matches), useUnmergedTree = true).fetchSemanticsNodes()

    private fun <T> SemanticsNode.get(key: androidx.compose.ui.semantics.SemanticsPropertyKey<T>): T? =
        config.getOrNull(key)

    private val SemanticsNode.words get() = get(SemanticsProperties.Text)?.joinToString("")

    @Test
    fun cellsAreReadOneByOne() {
        screenReader.turnOn()
        showReady()
        forEachMode { mode ->
            val cells = listOf("月", "朝", "夜", "1月", "海は静か（注※）", "星が見える", "2月", "月の光", "3月", "港の船", "山の葉")
            val order = screenReader.read().order.filterNot { it.endsWith("ページ") }
            assertEquals("$mode", listOf("表の前の段落。") + cells + "表の後の段落。", order.take(cells.size + 2))

            val parent = nodes { it.get(SemanticsProperties.CollectionInfo) != null }
            val info = parent.map { it.get(SemanticsProperties.CollectionInfo) }
            assertTrue("$mode $info", info.any { it?.rowCount == 4 && it.columnCount == 3 })
            val items = nodes { it.get(SemanticsProperties.CollectionItemInfo) != null && it.words != null }
            val places =
                items.associate { node ->
                    val item = checkNotNull(node.get(SemanticsProperties.CollectionItemInfo))
                    node.words to (item.rowIndex to item.columnIndex)
                }
            assertEquals("$mode", 0 to 1, places["朝"])
            assertEquals("$mode", 2 to 2, places["月の光"])
            val headings = items.filter { it.get(SemanticsProperties.Heading) != null }.map { it.words }.toSet()
            assertEquals("$mode", setOf("月", "朝", "夜", "1月", "2月", "3月"), headings)

            tableTaps.clear()
            change { items.single { it.words == "月の光" }.get(SemanticsActions.OnClick)?.action?.invoke() }
            assertEquals("$mode", listOf(cell(2, 2).start), tableTaps)
            val labels = items.single { it.words == "月の光" }.get(SemanticsActions.CustomActions).orEmpty()
            change { labels.single().action() }
            assertEquals("$mode", cell(2, 2), selection.range)
        }
    }

    @Test
    fun repeatedCellsAreReadOnce() {
        document = withTable(rows = 60)
        screenReader.turnOn()
        val state = showReady()
        for (mode in listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages)) {
            change { style = style.copy(mode = mode) }
            val read = mutableListOf<String>()
            for (page in 0..state.lastPage) {
                change { state.requestScrollToStop(page) }
                read += nodes { it.get(SemanticsProperties.CollectionItemInfo) != null }.mapNotNull { it.words }
            }
            assertEquals("$mode", 1, read.count { it == "朝" })
            assertEquals("$mode", (1..60).map { "${it}月" }, read.filter { it.length > 1 && it.endsWith("月") })
        }
    }

    @Test
    fun aRowIsOneStopOfScrolledText() {
        document =
            buildDocument {
                paragraph("前")
                table {
                    row("霧が晴れた。".repeat(6), "海")
                    row("山", "霧が晴れた。".repeat(6))
                    row("川", "空")
                }
                paragraph("後の段落。\n".repeat(60))
            }
        style = style.copy(mode = ReaderMode.HorizontalScroll)
        val state = showReady()
        val layout = checkNotNull(state.layout)
        assertTrue("The cells have several lines", layout.lines.count { it.block == 1 } > 6)
        val rows = List(3) { cellIn(layout.document, it) }
        assertEquals(listOf(TextPosition(0, 0)) + rows, List(4) { state.progress?.positionAt(it) })
        for (row in rows) {
            change { state.requestScrollTo(row) }
            assertEquals(row, state.position)
        }
    }

    private fun cellIn(document: Document, row: Int) =
        TextPosition(1, checkNotNull((document.blocks[1] as Block.Table).cell(row, 0)).start)

    /** A table of nine columns, of which those that do not fit stand below the others. */
    private fun withFoldedTable(paragraphsAfter: Int = 1): Document = buildDocument {
        paragraph("前")
        table(headerColumns = 1) {
            headerRow(*Array(9) { "見出し$it" })
            repeat(2) { row -> row(*Array(9) { "行${row}の$it" }) }
        }
        repeat(paragraphsAfter) { paragraph("後") }
    }

    @Test
    fun columnsBelowOthersKeepTheirPlaceInTheTable() {
        document = withFoldedTable()
        size = DpSize(400.dp, 400.dp)
        val state = showReady()
        forEachMode { mode ->
            val layout = checkNotNull(state.layout)
            val headings = layout.lines.count { it.isRepeated }
            assertTrue("$mode: The columns fit", headings > 0)
            // From row to row in each column, also where other columns stand in between.
            val next = if (mode == ReaderMode.VerticalPages) Key.DirectionLeft else Key.DirectionDown
            for (column in listOf(1, 8)) {
                val start = cell(0, column).start
                change { selection.select(PositionRange(start, TextPosition(1, start.offset + 2))) }
                for (row in 1..2) {
                    press(next)
                    val end = TextPosition(1, cell(row, column).start.offset + 2)
                    assertEquals("$mode $column", PositionRange(start, end), selection.range)
                }
                press(next)
                assertEquals("$mode $column", 2, selection.range?.end?.block)
            }
        }
    }

    @Test
    fun aRowOfColumnsBelowOthersIsAStopAtItsOwnCells() {
        document = withFoldedTable(paragraphsAfter = 40)
        style = style.copy(mode = ReaderMode.HorizontalScroll)
        val state = showReady()
        val count = checkNotNull(state.progress).stopCount
        val positions = List(count) { checkNotNull(state.progress).positionAt(it) }
        assertEquals("$positions", count, positions.distinct().size)
        for (stop in 0..10) {
            change { state.requestScrollToStop(stop) }
            assertEquals(positions[stop], state.position)
            assertEquals(stop, state.progress?.stop)
        }
    }

    @Test
    fun aTapWhileTheTextMovesIsNotForATable() {
        document = buildDocument { table { repeat(150) { row("海", "山") } } }
        val state = showReady()
        val center = Offset(200f, 400f)
        for (mode in listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages)) {
            change { style = style.copy(mode = mode) }
            change { state.requestScrollTo(TextPosition.Start) }
            withPausedClock {
                val side = if (mode == ReaderMode.VerticalPages) 10f else 390f
                reader.performTouchInput { click(Offset(side, 700f)) }
                composeRule.mainClock.advanceTimeBy(64)
                assertTrue("$mode", state.isMoving)
                reader.performTouchInput { click(center) }
                composeRule.mainClock.advanceTimeByFrame()
            }
            assertEquals("$mode", emptyList<TextPosition>(), tableTaps)
            tap(center)
            assertEquals("$mode", 1, tableTaps.size)
            tableTaps.clear()
        }
    }

    @Test
    fun aPageStartsAndEndsWithItsOwnCells() {
        document = withFoldedTable()
        size = DpSize(400.dp, 400.dp)
        framePolicy =
            object : ReaderFramePolicy by ReaderFramePolicy.Default {
                override fun Density.pageFrame(space: ReaderSpace) = PageFrame(15, 7, left = 30f, top = 30f)
            }
        val state = showReady()
        for (mode in listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages)) {
            change { style = style.copy(mode = mode) }
            val layout = checkNotNull(state.layout)
            assertTrue("$mode", layout.pageCount > 1)
            for (page in 0 until layout.pageCount) {
                val own = layout.linesOf(page).map { layout.lines[it] }.filterNot { it.isRepeated }
                val start = own.minOf { it.range.start }
                val end = own.maxOf { it.range.end }
                val first = checkNotNull(layout.firstPlaceOn(page, forward = true, note = null))
                val last = checkNotNull(layout.firstPlaceOn(page, forward = false, note = null))
                assertEquals("$mode $page", 1, document.text(PositionRange(start, first)).length)
                assertEquals("$mode $page", 1, document.text(PositionRange(last, end)).trim().length)
            }
        }
    }

    @Test
    fun theLastRuleOfATableIsAboveTheEnd() {
        document = buildDocument { table { repeat(3) { row("海", "山") } } }
        style = style.copy(mode = ReaderMode.HorizontalScroll)
        val state = showReady()
        val layout = checkNotNull(state.layout)
        val last = state.origin.y + layout.lines.last().rect.bottom
        val pixels = pixels()
        val rules = (last.toInt() + 1 until 800).filter { pixels[200, it] != pixels[1, 799] }
        assertTrue("$last $rules", rules.isNotEmpty())
    }
}
