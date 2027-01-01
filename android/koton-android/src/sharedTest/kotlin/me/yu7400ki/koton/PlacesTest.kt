package me.yu7400ki.koton

import android.graphics.RectF
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class PlacesTest {
    private val font = loadTestFont()
    private val options = LayoutOptions(fontSize = 20f, lineHeight = 34f)

    /** A layout of a document, or of the note at [note] or the block at [block] alone. */
    private class Placed(val layout: DocumentLayout, val note: Int? = null, val block: TextPosition? = null)

    /** Returns a frame of each kind with lines of [characters]. */
    private fun frames(characters: Int, lines: Int): List<LayoutFrame> = listOf(
        LayoutFrame.grid(WritingMode.VerticalRl, characters, lines),
        LayoutFrame.grid(WritingMode.HorizontalTb, characters, lines),
        LayoutFrame.continuous((characters + 0.5f) * options.fontSize),
    )

    private fun optionsWith(placement: NotePlacement) =
        LayoutOptions(20f, 34f, notePlacement = placement, noteScale = 0.75f, noteIndent = 1.5f)

    private fun layoutsOf(
        document: Document,
        frames: List<LayoutFrame> = frames(6, 3),
        placement: NotePlacement = NotePlacement.PageEnd,
    ): List<DocumentLayout> = frames.map { font.layOut(document, optionsWith(placement), it) }

    private fun image(width: Float, height: Float) = Block.Image("image", width, height)

    private val plain by lazy {
        layoutsOf(
            buildDocument {
                paragraph {
                    text("山𠮷川")
                    ruby("川𠮷", "かわ")
                    text("か\u3099き、A𠮷")
                    emphasis("葛\uDB40\uDD00城")
                    text("\r\n👨\u200D👩\u200D👧山\n\n山")
                }
                image("image", 30f, 50f)
                paragraph("")
                pageBreak()
                paragraph("𠮷𠮷か\u3099𠮷山川山")
            },
        )
    }

    /** The layouts of a document with characters, lines, and spaces of several sizes. */
    private val formatted by lazy {
        layoutsOf(
            buildDocument {
                heading(1, "山𠮷山", ParagraphFormat(scale = 1.5f, lineSpan = 3))
                heading(2, "川", ParagraphFormat(lineHeightRatio = 1.25f, alignment = TextAlignment.End))
                paragraph {
                    text("山𠮷川")
                    decorated(scale = 1.5f, underline = Underline.Solid) { ruby("川𠮷", "かわ") }
                    emphasis("山川")
                }
                paragraph("山川山川、山", ParagraphFormat(indent = 1f, linesBefore = 1, linesAfter = 2))
                caption(Caption.OfNext, "山", ParagraphFormat(scale = 0.75f))
                image("image", 30f, 20f)
                paragraph("川山川山川山川山")
            },
        )
    }

    /** The layouts of a document with notes in each place, and those of one of the notes. */
    private val noted: List<Placed> by lazy {
        val images = mapOf("川" to image(30f, 20f), "川𠮷" to image(30f, 20f))
        val document =
            buildDocument {
                paragraph {
                    text("山")
                    noteMark("1", 1)
                    runInHeading(2)
                    text("川")
                    noteMark("", 0)
                    noteMark("12", 0)
                    superscript("か")
                    text("山か")
                    noteMark("海", 9)
                }
                paragraph {
                    noteMark("3", 3)
                    decorated(images = images) { ruby("山川川𠮷\r\n川", "かわ") }
                    text("\n")
                    subscript("2")
                }
                image("image", 30f, 50f)
                note {
                    paragraph {
                        text("か𠮷")
                        noteMark("4", 3)
                        decorated(images = images) { ruby("川𠮷山", "かわ") }
                        text("山川山")
                    }
                    image("image", 60f, 30f)
                }
                note("川\r\n山")
                note {}
                note {
                    pageBreak()
                    paragraph("")
                    paragraph {
                        text("𠮷")
                        noteMark("5", 0)
                    }
                }
                note("か")
            }
        val frames = frames(6, 3)
        NotePlacement.entries.flatMap { layoutsOf(document, frames, it) }.map { Placed(it) } +
            frames.map { Placed(font.layOutNote(document, 0, optionsWith(NotePlacement.End), it), note = 0) }
    }

    /** The layouts of a document with notes in two small lines within a line. */
    private val withWarichu by lazy {
        layoutsOf(
            buildDocument {
                paragraph {
                    text("山川")
                    warichu("（か川𠮷山、川か\u3099山川𠮷川）")
                    text("𠮷川。")
                }
                paragraph {
                    text("山")
                    decorated(underline = Underline.Solid) { warichu("山川") }
                    noteMark("1", 0)
                    warichu("山")
                    warichu { ruby("川𠮷", "かわ") }
                    text("川")
                }
                note {
                    paragraph {
                        text("川")
                        warichu("山𠮷か")
                    }
                }
            },
        )
    }

    /** A document whose first note goes on for several pages. */
    private val documentWithPageNotes =
        buildDocument {
            paragraph {
                text("山")
                noteMark("1", 0)
                decorated(underline = Underline.Solid) { text("川𠮷") }
                text("山川山")
            }
            paragraph {
                text("か山川山川山川")
                noteMark("2", 1)
            }
            pageBreak()
            paragraph {
                text("川")
                noteMark("3", 3)
            }
            note {
                paragraph("山川𠮷か\u3099".repeat(8))
                paragraph("川山")
                image("image", 30f, 15f)
            }
            note {
                paragraph {
                    text("川")
                    noteMark("4", 2)
                    text("か")
                }
            }
            note("山𠮷")
            note("か川")
        }

    private val withPageNotes by lazy { layoutsOf(documentWithPageNotes) }

    /**
     * The layouts of a document with headings beside the lines after them: one of two lines, one of three lines beside a
     * short paragraph, and one that ends below the last line of a note.
     */
    private val withCutIns by lazy {
        val cutIn = ParagraphFormat(isCutIn = true)
        val document =
            buildDocument {
                heading(2, cutIn) {
                    text("山川山𠮷川山川")
                    noteMark("1", 0)
                }
                paragraph {
                    text("か川")
                    decorated(underline = Underline.Solid) { text("山𠮷") }
                    ruby("川山", "かわ")
                    text("山川か\u3099山川山川山")
                    image("川", image(30f, 20f))
                    text("山川山川山川山川山川")
                }
                heading(2, "山川\nか\n川𠮷", cutIn)
                paragraph("か川")
                note {
                    heading(2, "山川", cutIn)
                    paragraph("か𠮷")
                }
            }
        layoutsOf(document, frames(14, 5))
    }

    /** The layouts of a document with tables whose lines are on several pages, and those of single tables of it. */
    private val withTables: List<Placed> by lazy {
        val document =
            buildDocument {
                caption(Caption.OfNext, "山")
                table(headerColumns = 1, scale = 1f, rules = TableRules.Grid) {
                    headerRow("か", "山", "川", "山川")
                    row {
                        cell {
                            text("山川𠮷山か\u3099川")
                            noteMark("1", 0)
                            text("山")
                            decorated(underline = Underline.Solid) { text("川山") }
                            image("川", image(30f, 20f))
                        }
                        cell {
                            text("山")
                            ruby("川𠮷", "かわ")
                            noteMark("2", 1)
                            emphasis("山川")
                        }
                        cell("山\r\n川\n")
                        cell("川山川", ParagraphFormat(alignment = TextAlignment.End))
                    }
                    row("", "山")
                }
                paragraph("川𠮷。")
                table {
                    headerRow("𠮷", "か")
                    for (count in 1..4) row("山".repeat(count), "川")
                }
                table(scale = 1.25f, rules = TableRules.Header) {
                    row("山川".repeat(12), "か𠮷か𠮷か𠮷")
                    row("川", "山")
                }
                table {}
                paragraph("山")
                note("山川".repeat(12))
                note {
                    paragraph("山")
                    table(rules = TableRules.None) {
                        row {
                            cell {
                                text("山")
                                noteMark("3", 0)
                                decorated(underline = Underline.Solid) { text("𠮷") }
                            }
                            cell("川")
                        }
                    }
                }
            }
        val frames = frames(8, 5)
        val blocks = listOf(TextPosition(1, 3), TextPosition(1, 0, 1))
        layoutsOf(document, frames).map { Placed(it) } +
            frames.flatMap { frame ->
                blocks.map { Placed(font.layOutBlock(document, it, optionsWith(NotePlacement.PageEnd), frame), block = it) }
            }
    }

    /** Pages of [count] columns with [gap] ems between them. */
    private class ColumnFrame(mode: WritingMode, val characters: Int, lines: Int, val count: Int, val gap: Float) {
        val frame = LayoutFrame.grid(mode, characters, lines).withColumns(count, gap)
    }

    /** The marks of a line have no room to hang in the space between two columns of the last one. */
    private val columnFrames =
        listOf(
            ColumnFrame(WritingMode.VerticalRl, characters = 6, lines = 7, count = 2, gap = 1f),
            ColumnFrame(WritingMode.HorizontalTb, characters = 6, lines = 7, count = 2, gap = 1f),
            ColumnFrame(WritingMode.HorizontalTb, characters = 5, lines = 5, count = 3, gap = 0.25f),
        )

    /** A document with a paragraph, an image, and a table that stand across all columns of a page. */
    private val documentForColumns =
        buildDocument {
            paragraph {
                text("山川")
                noteMark("1", 0)
                text("𠮷川山川、山川")
                decorated(underline = Underline.Solid) { text("山川") }
                text("か\u3099川山川山")
            }
            heading(1, ParagraphFormat(spansColumns = true)) {
                text("川山川山川山𠮷")
                noteMark("2", 1)
            }
            heading(2, "川山", ParagraphFormat(isCutIn = true))
            paragraph("山川𠮷山川。川山川山川山川山川か川")
            image("image", 200f, 30f, spansColumns = true)
            table(headerColumns = 1, scale = 1f) {
                headerRow("か", "山川", "川")
                row("山", "川", "山")
                row("川", "山\n川\n山", "𠮷")
                row("𠮷", "山", "川")
            }
            table(scale = 1f, rules = TableRules.Grid, spansColumns = true) { row("山川山川", "か𠮷", "川山川") }
            pageBreak()
            paragraph("山川𠮷山川山川山川山川山")
            note {
                paragraph {
                    text("川山川山か𠮷山川山川")
                    noteMark("3", 1)
                }
                image("image", 60f, 15f, spansColumns = true)
            }
            note("山𠮷川")
        }

    private val inColumns by lazy {
        columnFrames.map { it to font.layOut(documentForColumns, optionsWith(NotePlacement.PageEnd), it.frame) }
    }

    /** The layouts of a document in columns, of a note of it, and of a table of it. */
    private val withColumns: List<Placed> by lazy {
        val options = optionsWith(NotePlacement.End)
        val table = TextPosition(5, 0)
        inColumns.map { (_, layout) -> Placed(layout) } +
            Placed(font.layOutNote(documentForColumns, 0, options, columnFrames[1].frame), note = 0) +
            Placed(font.layOutBlock(documentForColumns, table, options, columnFrames[2].frame), block = table)
    }

    private val all by lazy {
        (noted + withTables + withColumns).map { it.layout } + plain + formatted + withWarichu + withPageNotes + withCutIns
    }

    @Test
    fun theLineOfAPositionIsThatOfItsCaret() {
        for (layout in all) {
            for (position in positionsOf(layout.document)) {
                val caret = checkNotNull(layout.caret(position))
                assertEquals("$position", caret.line to caret.page, layout.lineOf(position) to layout.pageOf(position))
            }
        }
    }

    @Test
    fun theRangeOfALineHasOnlyItsCharacters() {
        for (layout in all) {
            for ((index, line) in layout.lines.withIndex().filter { !it.value.isRepeated }) {
                assertEquals(emptyList<Int>(), layout.rects(line.range).map { it.line }.filter { it != index })
            }
        }
    }

    @Test
    fun pagesStartAtTheirFirstLine() {
        for (layout in plain + formatted) {
            val starts = (0 until layout.pageCount).map { page -> layout.lines.first { it.page == page }.range.start }

            assertEquals(starts, (0 until layout.pageCount).map { layout.startOf(it) })
            assertEquals(starts.indices.toList(), starts.map { layout.pageOf(it) })
            assertNull(layout.startOf(-1))
            assertNull(layout.startOf(layout.pageCount))
        }
    }

    @Test
    fun theRowsOfANoteWithinTheLineAreInOneLine() {
        for (layout in withWarichu) {
            val document = layout.document
            // The note of the first paragraph goes on in the second line.
            val first = layout.rects(layout.lines[0].range)
            val (whole, upper, lower) = listOf(first.first(), first[first.size - 2], first.last()).map { layout.sidesOf(it.rect) }

            assertEquals(layout.sidesOf(layout.lines[0].rect), whole)
            assertEquals(listOf(0), first.map { it.line }.distinct())
            assertTrue("$whole $upper $lower", whole.first <= upper.first && upper.second <= lower.first)
            assertTrue("$whole $upper $lower", lower.second <= whole.second)
            assertTheCentersOfTheTextAreOnTheirLines(layout)
        }
    }

    /** Asserts that a point within each rectangle of the characters of the body finds one of them. */
    private fun assertTheCentersOfTheTextAreOnTheirLines(layout: DocumentLayout) {
        for (rect in layout.rects(PositionRange(TextPosition.Start, layout.document.end))) {
            val line = layout.lines[rect.line]
            val hit = checkNotNull(layout.hitTest(rect.page, rect.rect.centerX(), rect.rect.centerY()))
            val caret = checkNotNull(layout.caret(hit.character.start))

            assertEquals(line.page, rect.page)
            assertEquals(rect.line to true, hit.line to hit.isInside)
            assertEquals(rect.line, layout.lineOf(hit.character.start))
            assertEquals(rect.line to layout.sidesOf(rect.rect), caret.line to layout.sidesOf(caret.rect))
            assertTrue(hit.character.start >= line.range.start && hit.character.end <= line.range.end)
        }
    }

    /** Returns the sides of [rect] across the lines, which are in the order of the numbers. */
    private fun DocumentLayout.sidesOf(rect: RectF): Pair<Float, Float> =
        if (frame.writingMode == WritingMode.VerticalRl) -rect.right to -rect.left else rect.top to rect.bottom

    @Test
    fun aHeadingIsBesideTheLinesAfterIt() {
        for (layout in withCutIns) {
            val lines = layout.lines
            val sides = lines.map { layout.sidesOf(it.rect) }
            val headings =
                lines.indices.groupBy { lines[it].note to lines[it].block }.values.filter {
                    val block = layout.document.blockAt(lines[it.first()].range.start) as Block.Paragraph
                    block.format.isCutIn
                }

            assertEquals(listOf(1, 2, 3), headings.map { it.size }.sorted())
            for (heading in headings) {
                val next = heading.last() + 1
                assertEquals(lines[heading.first()].page, lines[next].page)
                assertTrue("$sides", sides[next].first < sides[heading.first()].first)
            }
            assertTheCentersOfTheTextAreOnTheirLines(layout)
        }
    }

    @Test
    fun theTextCanEndWithAHeadingThatIsBelowTheLastLine() {
        val layout = withCutIns.single { it.frame.isContinuous }
        val (heading, last) = layout.lines.takeLast(2)

        assertTrue(last.rect.bottom < heading.rect.bottom)
        assertTrue(heading.rect.bottom <= layout.pageHeight)
        assertEquals(listOf(layout.lines.lastIndex - 1), layout.linesBetween(last.rect.bottom, layout.pageHeight).toList())
    }

    @Test
    fun eachSettingChangesTheLayout() {
        val frame = LayoutFrame.grid(WritingMode.VerticalRl, 7, 20)
        fun layOut(options: LayoutOptions = this.options, orientation: TextOrientation? = null): List<List<Number>> {
            val document =
                buildDocument { paragraph { decorated(orientation = orientation) { text("山」」か」A2、川川。1かb2、") } } }
            return font.layOut(document, options, frame).origins()
        }
        val results =
            listOf(
                layOut(),
                layOut(LayoutOptions(20f, 34f, alignment = TextAlignment.Start)),
                layOut(LayoutOptions(20f, 34f, lineAdjustment = LineAdjustment.ShrinkFirst)),
                layOut(LayoutOptions(20f, 34f, hangingPunctuation = false)),
            ) + TextOrientation.entries.map { layOut(orientation = it) }

        assertEquals(results, results.distinct())
    }

    /** Returns the id, whether it is sideways, the size, the place on the page, and the index of the font of each glyph. */
    private fun DocumentLayout.origins(): List<List<Number>> = drawing.runs.flatMap { run ->
        val glyphs = run.glyphs
        val face = font.faces.indexOf(run.face)
        glyphs.ids.indices.map {
            val x = glyphs.positions[it * 2]
            val y = glyphs.positions[it * 2 + 1]
            val place = if (run.isSideways) listOf(1, run.size, 0f - y, x) else listOf(0, run.size, x, y)
            listOf(glyphs.ids[it]) + place + face
        }
    }

    @Test
    fun positionsBeforeAndAfterTheDocumentHaveCarets() {
        for (layout in plain) {
            val negative = checkNotNull(layout.caret(TextPosition(4, -3)))
            assertEquals(checkNotNull(layout.caret(TextPosition(4, 0))).numbers(), negative.numbers())
            assertEquals(layout.lineOf(TextPosition(4, 0)), layout.lineOf(TextPosition(4, -3)))

            val end = checkNotNull(layout.caret(layout.document.end)).numbers()
            for (position in listOf(TextPosition(-1, 0), TextPosition(4, Int.MAX_VALUE), TextPosition(99, 0))) {
                assertEquals(end, checkNotNull(layout.caret(position)).numbers())
                assertEquals(layout.lines.lastIndex, layout.lineOf(position))
            }
        }
    }

    @Test
    fun aRangeOfLinesIsTheirText() {
        for (layout in plain) {
            val lines = layout.lines
            assertEquals(PositionRange(TextPosition.Start, layout.document.end), layout.rangeOf(-3..99))
            assertEquals(lines[1].range, layout.rangeOf(1..1))
            assertEquals(PositionRange(lines[1].range.start, lines[3].range.start), layout.rangeOf(1..2))
            for (range in listOf(IntRange.EMPTY, -3..-1, lines.size..99)) {
                assertNull(layout.rangeOf(range))
            }
        }
    }

    private fun tableInParts() =
        buildDocument {
            table(scale = 1f) {
                headerRow("山山山", "川川川", "山山山", "川川川")
                repeat(8) { row("山", "川", "山", "川") }
            }
        }

    @Test
    fun theColumnsOfAPageAreBesideEachOther() {
        for ((columnFrame, layout) in inColumns) {
            val lines = layout.lines
            val isVertical = layout.frame.writingMode == WritingMode.VerticalRl
            val startOf = { rect: RectF -> if (isVertical) rect.top else rect.left }
            val endOf = { rect: RectF -> if (isVertical) rect.bottom else rect.right }
            val length = columnFrame.characters * options.fontSize
            val gap = columnFrame.gap * options.fontSize

            val isAlone = { line: LayoutLine ->
                val block = layout.document.blockAt(line.range.start)
                block !is Block.Table && (block as? Block.Paragraph)?.format?.isCutIn != true
            }
            val neighbours = lines.zipWithNext().filter { (line, next) -> line.page == next.page && isAlone(line) && isAlone(next) }
            // The first line of a column is before the last one of the column before it, across the lines.
            assertTrue(neighbours.any { (line, next) -> layout.sidesOf(next.rect).first < layout.sidesOf(line.rect).first })
            for (line in lines) {
                val block = layout.document.blockAt(line.range.start)
                val spans =
                    when (block) {
                        is Block.Paragraph -> block.format.spansColumns
                        is Block.Image -> block.spansColumns
                        is Block.Table -> block.spansColumns
                        else -> false
                    } && line.note == null
                val columns = (0 until columnFrame.count).map { it * (length + gap) }
                // The mark of punctuation can hang.
                val end = length + options.fontSize / 2 + 0.01f
                val isInOne = columns.any { startOf(line.rect) >= it - 0.01f && endOf(line.rect) <= it + end }
                assertTrue("${line.range}", spans || isInOne)
            }
            assertTheCentersOfTheTextAreOnTheirLines(layout)
            assertTrue(layout.linesBetween(Float.NEGATIVE_INFINITY, Float.POSITIVE_INFINITY).isEmpty())
        }
        // The notes at the end of a column are before the body in the next one.
        val order = inColumns.first().second.lines.filter { it.page == 0 }.map { it.note }
        assertTrue("$order", order.zipWithNext().any { (note, next) -> note != null && next == null })
    }

    @Test
    fun aPageOfRepeatedLinesStartsAtALineBesideIt() {
        fun document(isFollowed: Boolean) =
            buildDocument {
                fun cells(vararg counts: Int) = counts.map { count -> List(count) { "山" }.joinToString("\n") }.toTypedArray()
                // The last column is beside the first one again. The row that names it takes more than a half of the
                // page, so that a line of the first column is alone on the next one.
                table(headerColumns = 1, scale = 1f) {
                    headerRow(*cells(3, 1, 4))
                    row(*cells(3, 3, 2))
                }
                if (isFollowed) {
                    pageBreak()
                    paragraph("川")
                }
            }
        for (mode in WritingMode.entries) {
            for (isFollowed in listOf(false, true)) {
                val layout = font.layOut(document(isFollowed), options, LayoutFrame.grid(mode, 4, 6))
                val pages = (0 until layout.pageCount).partition { page -> layout.linesOf(page).all { layout.lines[it].isRepeated } }
                val page = pages.first.single()
                val lines = layout.lines.filter { !it.isRepeated }
                val line = if (isFollowed) lines.first { it.page > page } else lines.last()

                assertEquals(!isFollowed, page == layout.pageCount - 1)
                assertEquals(line.range.start, layout.startOf(page))
                assertEquals(line.page, layout.pageOf(line.range.start))
                for (other in pages.second) {
                    assertEquals(other, layout.pageOf(checkNotNull(layout.startOf(other))))
                }
            }
        }
    }

    @Test
    fun aRangeOfLinesHasThoseOfTheBody() {
        val withParts = font.layOut(tableInParts(), options, LayoutFrame.grid(WritingMode.HorizontalTb, 8, 10))
        // The first columns of a table end, and the others start, on a page that starts with a repeated row.
        val pageWithParts =
            withParts.linesOf(1).map { withParts.lines[it] }.also { assertTrue(it.first().isRepeated) }.filter { !it.isRepeated }
        assertTrue(pageWithParts.first().range.start > pageWithParts.minOf { it.range.start })
        val wholes = (withPageNotes + withCutIns + withParts).map { Placed(it) }
        for (placed in noted + withTables + withColumns + wholes) {
            val layout = placed.layout
            val lines = layout.lines
            // A layout of a note or a block alone has its lines in place of those of the body.
            val part = placed.note ?: placed.block?.note
            val lastBlock = placed.block?.block ?: Int.MAX_VALUE
            val partEnd = layout.document.resolve(TextPosition(lastBlock, Int.MAX_VALUE, part))
            for (first in lines.indices) {
                for (last in first..lines.lastIndex) {
                    val body = lines.subList(first, last + 1).filter { it.note == part && !it.isRepeated }
                    val after = lines.drop(last + 1).filter { it.note == part && !it.isRepeated }
                    val next = after.filter { it.page == after.first().page }.minOfOrNull { it.range.start } ?: partEnd
                    val start = body.minOfOrNull { it.range.start } ?: next
                    val expected = PositionRange(start, body.maxOfOrNull { it.range.end } ?: start)
                    assertEquals("$first..$last", expected, layout.rangeOf(first..last))
                }
            }
        }
    }

    @Test
    fun theNotesOfAPageAreAfterItsBody() {
        for (layout in withPageNotes.filter { !it.frame.isContinuous }) {
            val pages = (0 until layout.pageCount).map { layout.linesOf(it) }
            val pagesOfFirst = pages.filter { page -> page.any { layout.lines[it].note == 0 } }

            assertTrue("${pagesOfFirst.size}", pagesOfFirst.size >= 3)
            for (page in pages) {
                val notes = page.filter { layout.lines[it].note != null }
                val separators = layout.drawing.shapes.filter { it.line == notes.firstOrNull() }

                assertEquals(notes, page.toList().takeLast(notes.size))
                assertEquals(if (notes.isEmpty()) 0 else 1, separators.size)
            }
        }
    }

    @Test
    fun theNotesOfAContinuousFrameHaveNoPageToBeAtTheEndOf() {
        val frame = LayoutFrame.continuous(130f)
        val (atPageEnd, atEnd) =
            listOf(NotePlacement.PageEnd, NotePlacement.End).map {
                font.layOut(documentWithPageNotes, LayoutOptions(20f, 34f, notePlacement = it, noteIndent = 1f), frame)
            }

        assertEquals(atEnd.lines.map { it.range to it.rect }, atPageEnd.lines.map { it.range to it.rect })
        assertEquals(atEnd.origins(), atPageEnd.origins())
        assertEquals(atEnd.drawing.shapes.map { it.rect }, atPageEnd.drawing.shapes.map { it.rect })
        assertEquals(atEnd.pageHeight, atPageEnd.pageHeight)
    }

    @Test
    fun anImageIsPlacedAtItsBlock() {
        for (layout in plain) {
            val placed = layout.images.single()
            val line = layout.lines[placed.line]

            assertEquals(TextPosition(1, 0), placed.position)
            assertSame(layout.document.blocks[1], placed.image)
            assertEquals(placed.position, line.range.start)
            assertEquals(line.rect, placed.rect)
        }
    }

    @Test
    fun aChangeOfAReturnedRectangleLeavesTheLayoutAsItIs() {
        for (layout in plain + noted.map { it.layout }) {
            val places = layout.rects(layout.lines[0].range) + checkNotNull(layout.caret(TextPosition.Start))
            val rects = {
                layout.lines.map { it.rect } + layout.images.map { it.rect } + layout.noteMarks.map { it.rect } +
                    places.map { it.rect }
            }
            val before = rects().map { RectF(it) }

            rects().forEach { it.offset(100f, 100f) }

            assertEquals(before, rects())
        }
    }

    @Test
    fun onlyTheLinesOfAContinuousFrameAreBetweenTwoHeights() {
        for (layout in plain) {
            val expected = if (layout.pageCount == 1) layout.lines.indices else IntRange.EMPTY
            assertEquals(expected, layout.linesBetween(Float.NEGATIVE_INFINITY, Float.POSITIVE_INFINITY))
        }
    }

    @Test
    fun linesBetweenHaveAPartThere() {
        for (layout in all.filter { it.frame.isContinuous }) {
            // An image takes the place of a line without annotations.
            val topsOfText =
                layout.lines.map {
                    val isImage = layout.document.blockAt(it.range.start) is Block.Image
                    val scale = it.rect.height() / layout.metrics.characterBand
                    it.rect.top - if (isImage) 0f else layout.metrics.annotationBand * scale
                }
            // The underlines and the rules beside a line.
            val shapes = layout.drawing.shapes.filter { !it.isAnnotation }.groupBy({ it.line }, { it.rect })
            val tops = topsOfText.mapIndexed { line, top -> minOf(top, shapes[line]?.minOf { it.top } ?: top) }
            // The underline of the first row of a note within the line is among its characters.
            val bottoms = layout.lines.mapIndexed { line, it -> maxOf(shapes[line]?.maxOf { it.bottom } ?: 0f, it.rect.bottom) }
            val places = (tops + bottoms).flatMap { listOf(it - 0.25f, it, it + 0.25f) }.sorted()

            var others = 0
            for (top in places) {
                for (bottom in places) {
                    val between = layout.lines.indices.filter { top < bottom && tops[it] < bottom && bottoms[it] > top }
                    val expected = if (between.isEmpty()) IntRange.EMPTY else between.first()..between.last()
                    assertEquals("$top to $bottom", expected, layout.linesBetween(top, bottom))
                    others += expected.count() - between.size
                }
            }
            // Only lines beside others make a range hold those that are not there.
            val hasLinesBesideOthers =
                layout.document.blocks.any { it is Block.Paragraph && it.format.isCutIn || it is Block.Table } && layout.lines.size > 2
            assertEquals(hasLinesBesideOthers, others > 0)
            assertTrue(layout.linesBetween(Float.NaN, 100f).isEmpty())
            assertTrue(layout.linesBetween(0f, Float.NaN).isEmpty())
            assertTrue(layout.linesBetween(layout.pageHeight, Float.POSITIVE_INFINITY).isEmpty())
        }
    }

    @Test
    fun theLinesBetweenTwoHeightsHaveAllRulesThere() {
        // The rule before the row is above the space for the annotations of its small characters.
        val small =
            buildDocument {
                table(scale = 1f) { row { cell("山", ParagraphFormat(scale = 0.25f)) } }
            }
        val layouts = withTables.map { it.layout } + font.layOut(small, options, LayoutFrame.continuous(130f))
        for (layout in layouts.filter { it.frame.isContinuous }) {
            val shapes = layout.drawing.shapes
            val places = shapes.flatMap { listOf(it.rect.top - 0.01f, it.rect.centerY(), it.rect.bottom + 0.01f) }.sorted()
            for (top in places) {
                for (bottom in places.filter { it > top }) {
                    val lines = layout.linesBetween(top, bottom)
                    val between = shapes.filter { it.rect.top < bottom && it.rect.bottom > top }
                    assertEquals("$top to $bottom", emptyList<Int>(), between.map { it.line }.filter { it !in lines })
                }
            }
        }
    }

    @Test
    fun repeatedLinesShowTheirCellsAgain() {
        var countOfPages = 0
        for (layout in (withTables + withColumns).map { it.layout }.filter { it.lines.any(LayoutLine::isRepeated) }) {
            val lines = layout.lines
            var hasNames = false
            for ((index, line) in lines.withIndex().filter { it.value.isRepeated }) {
                val first = checkNotNull(layout.lineOf(line.range.start))
                val table = layout.document.blockAt(line.range.start) as Block.Table
                val cell = checkNotNull(table.cellAt(line.range.start.offset))

                assertTrue(first < index && !lines[first].isRepeated)
                assertTrue(cell.row < table.headerRows || cell.column < table.headerColumns)
                hasNames = hasNames || cell.row >= table.headerRows
                assertTrue(line.range.end.offset <= cell.end + 1)
                assertTrue(layout.rects(line.range).none { lines[it.line].isRepeated })
                val hit = checkNotNull(layout.hitTest(line.page, line.rect.centerX(), line.rect.centerY()))
                assertEquals(index, hit.line)
            }
            if (layout.frame.isContinuous) {
                // The column that names the rows has other lines beside the columns of the second part.
                val ends = lines.groupBy({ it.isRepeated }, { it.range.end })
                assertTrue(ends.getValue(true).any { it !in ends.getValue(false) })
            }
            assertTrue((0 until layout.pageCount).all { page -> layout.startOf(page) in lines.filter { !it.isRepeated }.map { it.range.start } })
            if (hasNames && !layout.frame.isContinuous) countOfPages++
        }
        assertTrue("$countOfPages", countOfPages > 0)
    }

    @Test
    fun aBlockAloneHasOnlyItsPositions() {
        for (placed in withTables + withColumns) {
            val block = placed.block ?: continue
            val layout = placed.layout
            val document = layout.document
            val start = TextPosition(block.block, 0, block.note)
            val end = document.resolve(TextPosition(start.block, Int.MAX_VALUE, start.note))

            assertEquals(listOf(start.note to start.block), layout.lines.map { it.note to it.block }.distinct())
            assertEquals(PositionRange(start, end), layout.rangeOf(layout.lines.indices))
            assertEquals(end, layout.lines.maxOf { it.range.end })
            for (outside in listOf(TextPosition.Start, document.end, TextPosition(0, 0, 0), TextPosition(0, 0, 9))) {
                assertEquals(0 to 0, layout.lineOf(outside) to layout.pageOf(outside))
                assertEquals(0, layout.caret(outside)?.line)
            }
            assertTrue(layout.rects(PositionRange(TextPosition.Start, TextPosition(0, 1))).isEmpty())
        }
    }

    @Test
    fun aDocumentWithoutBlocksHasNoPlaces() {
        val layout = font.layOut(Document(emptyList()), options, LayoutFrame.continuous(100f))

        assertEquals(0, layout.pageCount)
        assertNull(layout.lineOf(TextPosition.Start))
        assertNull(layout.pageOf(TextPosition.Start))
        assertNull(layout.startOf(0))
        assertNull(layout.caret(TextPosition.Start))
        assertNull(layout.hitTest(0, 0f, 0f))
        assertNull(layout.rangeOf(0..0))
        assertTrue(layout.rects(PositionRange(TextPosition.Start, TextPosition(1, 1))).isEmpty())
        assertTrue(layout.linesBetween(0f, 100f).isEmpty())
    }

    /** Returns the position with each offset of each block of the body and of the notes, and one beyond each end. */
    private fun positionsOf(document: Document): List<TextPosition> =
        (listOf(null) + document.notes.indices).flatMap { note ->
            document.blocksOf(note).indices.flatMap { block ->
                val end = document.resolve(TextPosition(block, Int.MAX_VALUE, note)).offset
                (0..end + 1).map { TextPosition(block, it, note) }
            }
        }

    private fun LineRect.numbers(): List<Number> = listOf(page, line, rect.left, rect.top, rect.right, rect.bottom)
}
