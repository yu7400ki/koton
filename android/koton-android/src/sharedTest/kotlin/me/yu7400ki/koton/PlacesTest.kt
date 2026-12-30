package me.yu7400ki.koton

import android.graphics.RectF
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.json.JSONArray
import org.json.JSONObject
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

    /** The layouts of the document that the tests of Rust have recorded, with the recorded places. */
    private val recorded: List<Pair<DocumentLayout, JSONObject>> by lazy { layoutsOf(table) }

    /** The same of a document with headings, captions, formats, and all decorations. */
    private val formatted by lazy { layoutsOf(table.getJSONObject("formats")) }

    /** The same of a document with notes, which are in each place and alone. */
    private val noted by lazy { layoutsOf(table.getJSONObject("withNotes")) }

    /** The same of a document with notes in two small lines within a line. */
    private val withWarichu by lazy { layoutsOf(table.getJSONObject("withWarichu")) }

    /** The same of a document with notes at the ends of its pages. */
    private val withPageNotes by lazy { layoutsOf(table.getJSONObject("withPageNotes")) }

    /** The same of a document with headings beside the lines after them. */
    private val withCutIns by lazy { layoutsOf(table.getJSONObject("withCutIns")) }

    /** The layouts for which the answers to all questions are recorded. */
    private val placed get() = recorded + noted + withWarichu + withPageNotes + withCutIns

    private val table get() = JSONObject(testTable("places.json"))

    /** The same of a document with several fonts, for which a set has a font in each place. */
    private val inFonts by lazy {
        val fonts = table.getJSONObject("fonts")
        layoutsOf(fonts.getJSONObject("document"), LoadedFont.load(fontsOf(fonts.getJSONObject("set"))))
    }

    private fun fontsOf(set: JSONObject): FontSet = FontSet(
        body = sourceOf(set.getString("body")),
        latin = if (set.isNull("latin")) null else sourceOf(set.getString("latin")),
        latinScale = if (set.isNull("latinScale")) null else set.getDouble("latinScale").toFloat(),
        fallbacks = set.getJSONArray("fallbacks").let { names -> List(names.length()) { sourceOf(names.getString(it)) } },
        named = set.getJSONArray("named").arrays().associate { it.getString(0) to fontsOf(it.getJSONObject(1)) },
    )

    private fun sourceOf(name: String) = FontSource.of(testFont(name))

    private fun layoutsOf(table: JSONObject, font: LoadedFont = this.font): List<Pair<DocumentLayout, JSONObject>> {
        val document = documentOf(table)
        return table.getJSONArray("layouts").objects().map {
            val frame = frameOf(it.getJSONArray("frame"))
            val placement = it.optString("placement").ifEmpty { "End" }
            val options =
                LayoutOptions(20f, 34f, notePlacement = NotePlacement.valueOf(placement), noteScale = 0.75f, noteIndent = 1.5f)
            val note = it.optInt("note", -1)
            val layout =
                if (note < 0) font.layOut(document, options, frame) else font.layOutNote(document, note, options, frame)
            layout to it
        }
    }

    @Test
    fun surrogatePairsInTwoRunsMakeTheRecordedDocument() {
        val paragraph = recorded.first().first.document.blocks.first() as Block.Paragraph
        val runs = paragraph.runs
        val ends = runs.map { if (paragraph.text[it.end - 1].isLowSurrogate()) it.end - 1 else it.end }
        val divided =
            buildDocument {
                paragraph {
                    for ((index, run) in runs.withIndex()) {
                        val base = paragraph.text.substring(if (index == 0) 0 else ends[index - 1], ends[index])
                        decorated(emphasis = run.emphasis) { ruby(base, run.ruby?.text.orEmpty()) }
                    }
                }
            }

        assertTrue(ends != runs.map { it.end })
        assertEquals(paragraph, divided.blocks.single())
    }

    @Test
    fun linesAreThoseOfRust() {
        for ((layout, places) in placed) {
            val lines = layout.lines.map { listOf<Number>(it.page) + it.range.numbers() + it.rect.numbers() }
            assertSameNumbers(places.rows("lines"), lines)
            for (line in layout.lines) {
                assertEquals(line.range.start.block to line.range.start.note, line.block to line.note)
            }
        }
    }

    @Test
    fun theTextFromEachPositionIsThatOfRust() {
        for (table in listOf(table) + listOf("withNotes", "withWarichu", "withPageNotes", "withCutIns").map(table::getJSONObject)) {
            val document = documentOf(table)
            for (row in table.getJSONArray("texts").arrays()) {
                val position = position(List(3) { row.getInt(it) })
                val end = TextPosition(Int.MAX_VALUE, 0, position.note)
                assertEquals("$position", row.getString(3), document.text(PositionRange(position, end)))
            }
        }
    }

    @Test
    fun pagesAreThoseOfRust() {
        for ((layout, places) in placed) {
            val pages =
                (0 until layout.pageCount).map {
                    val range = checkNotNull(layout.rangeOf(layout.linesOf(it)))
                    checkNotNull(layout.startOf(it)).numbers() + range.numbers()
                }
            assertSameNumbers(places.rows("pages"), pages)
        }
    }

    @Test
    fun imagesAndMarksAreThoseOfRust() {
        for ((layout, places) in placed) {
            val images =
                layout.images.map { listOf(it.image.key.toInt()) + it.position.numbers() + it.line + it.rect.numbers() }
            assertSameNumbers(places.rows("images"), images)
        }
        for ((layout, places) in noted + withWarichu + withPageNotes + withCutIns) {
            val marks =
                layout.noteMarks.map {
                    val paragraph = layout.document.blockAt(it.position) as Block.Paragraph
                    val index = paragraph.noteMarks.indexOfFirst { mark -> mark === it.mark }
                    listOf(index) + it.position.numbers() + it.line + it.rect.numbers()
                }
            assertSameNumbers(places.rows("noteMarks"), marks)
        }
    }

    @Test
    fun pagesStartAtTheirFirstLine() {
        for ((layout, _) in recorded + formatted + inFonts) {
            val starts = (0 until layout.pageCount).map { page -> layout.lines.first { it.page == page }.range.start }

            assertEquals(starts, (0 until layout.pageCount).map { layout.startOf(it) })
            assertEquals(starts.indices.toList(), starts.map { layout.pageOf(it) })
            assertNull(layout.startOf(-1))
            assertNull(layout.startOf(layout.pageCount))
        }
    }

    @Test
    fun caretsAreThoseOfRust() {
        for ((layout, places) in placed) {
            val rows = places.rows("carets")
            val actual =
                rows.map { row ->
                    val position = position(row)
                    val caret = checkNotNull(layout.caret(position))
                    position.numbers() + layout.pageOf(position)!! + layout.lineOf(position)!! + caret.numbers()
                }
            assertSameNumbers(rows, actual)
        }
    }

    @Test
    fun hitsAreThoseOfRust() {
        for ((layout, places) in placed) {
            val rows = places.rows("hits")
            val actual =
                rows.map { (page, x, y) ->
                    val hit = checkNotNull(layout.hitTest(page.toInt(), x, y))
                    val isInside = if (hit.isInside) 1 else 0
                    listOf<Number>(page, x, y) + hit.position.numbers() + hit.character.numbers() + hit.line +
                        isInside + (hit.noteOfMark ?: -1)
                }
            assertSameNumbers(rows, actual)
        }
    }

    @Test
    fun rectanglesAreThoseOfRust() {
        for ((layout, places) in placed) {
            val rows = places.rows("rects")
            val ranges = rows.map { position(it) to position(it.drop(3)) }
            for (areTurned in listOf(false, true)) {
                val actual =
                    ranges.map { (start, end) ->
                        val range = if (areTurned) PositionRange(end, start) else PositionRange(start, end)
                        start.numbers() + end.numbers() + layout.rects(range).flatMap { it.numbers() }
                    }
                assertSameNumbers(rows, actual)
            }
        }
    }

    @Test
    fun theRowsOfANoteWithinTheLineAreInOneLine() {
        for ((layout, _) in withWarichu) {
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
        for ((layout, _) in withCutIns) {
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
        val layout = withCutIns.map { it.first }.single { it.frame.isContinuous }
        val (heading, last) = layout.lines.takeLast(2)

        assertTrue(last.rect.bottom < heading.rect.bottom)
        assertTrue(heading.rect.bottom <= layout.pageHeight)
        assertEquals(listOf(layout.lines.lastIndex - 1), layout.linesBetween(last.rect.bottom, layout.pageHeight).toList())
    }

    @Test
    fun eachSettingChangesTheLayoutLikeInRust() {
        val settings = JSONObject(testTable("places.json")).getJSONObject("settings")
        val text = settings.getString("text")
        val cases = settings.getJSONArray("cases").objects()

        assertEquals(6, cases.size)
        for (case in cases) {
            val values = case.getJSONArray("settings")
            val options =
                LayoutOptions(
                    fontSize = 20f,
                    lineHeight = 34f,
                    alignment = TextAlignment.valueOf(values.getString(0)),
                    lineAdjustment = LineAdjustment.valueOf(values.getString(1)),
                    hangingPunctuation = values.getBoolean(2),
                )
            val orientation = if (values.isNull(3)) null else TextOrientation.valueOf(values.getString(3))
            val document = buildDocument { paragraph { decorated(orientation = orientation) { text(text) } } }

            val layout = font.layOut(document, options, LayoutFrame.grid(WritingMode.VerticalRl, 7, 20))

            assertEquals("$values", case.getJSONArray("lines").numbers(), layout.lines.map { it.range.start.offset.toFloat() })
            assertSameNumbers(case.rows("glyphs"), layout.origins())
        }
    }

    @Test
    fun formattedParagraphsAndSeveralFontsAreThoseOfRust() {
        for ((layout, places) in formatted + inFonts) {
            val lines = layout.lines.map { listOf<Number>(it.page) + it.range.start.numbers() + it.rect.numbers() }

            assertSameNumbers(places.rows("lines"), lines)
        }
        for ((layout, places) in formatted + inFonts + withWarichu + withPageNotes + withCutIns) {
            val shapes = layout.drawing.shapes.map { listOf<Number>(it.line) + it.rect.numbers() }

            assertSameNumbers(places.rows("shapes"), shapes)
        }
        for ((layout, places) in formatted + inFonts + noted + withWarichu + withPageNotes + withCutIns) {
            assertSameNumbers(places.rows("glyphs"), layout.origins())
        }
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
        for ((layout, _) in recorded) {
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
        for ((layout, _) in recorded) {
            val lines = layout.lines
            assertEquals(PositionRange(TextPosition.Start, layout.document.end), layout.rangeOf(-3..99))
            assertEquals(lines[1].range, layout.rangeOf(1..1))
            assertEquals(PositionRange(lines[1].range.start, lines[3].range.start), layout.rangeOf(1..2))
            for (range in listOf(IntRange.EMPTY, -3..-1, lines.size..99)) {
                assertNull(layout.rangeOf(range))
            }
        }
    }

    @Test
    fun aRangeOfLinesHasThoseOfTheBody() {
        for ((layout, places) in noted + withPageNotes + withCutIns) {
            val lines = layout.lines
            // A layout of a note alone has the lines of the note in place of those of the body.
            val part = places.optInt("note", -1).takeIf { it >= 0 }
            val partEnd = layout.document.resolve(TextPosition(Int.MAX_VALUE, 0, part))
            for (first in lines.indices) {
                for (last in first..lines.lastIndex) {
                    val body = lines.subList(first, last + 1).filter { it.note == part }
                    val next = lines.drop(last + 1).firstOrNull { it.note == part }?.range?.start ?: partEnd
                    val start = body.minOfOrNull { it.range.start } ?: next
                    val expected = PositionRange(start, body.maxOfOrNull { it.range.end } ?: start)
                    assertEquals("$first..$last", expected, layout.rangeOf(first..last))
                }
            }
        }
    }

    @Test
    fun theNotesOfAPageAreAfterItsBody() {
        for ((layout, _) in withPageNotes.filter { !it.first.frame.isContinuous }) {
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
        val table = table.getJSONObject("withPageNotes")
        val document = documentOf(table)
        val frame = LayoutFrame.continuous(130f)
        val (atPageEnd, atEnd) =
            listOf(NotePlacement.PageEnd, NotePlacement.End).map {
                font.layOut(document, LayoutOptions(20f, 34f, notePlacement = it, noteIndent = 1f), frame)
            }

        assertEquals(atEnd.lines.map { it.range to it.rect }, atPageEnd.lines.map { it.range to it.rect })
        assertEquals(atEnd.origins(), atPageEnd.origins())
        assertEquals(atEnd.drawing.shapes.map { it.rect }, atPageEnd.drawing.shapes.map { it.rect })
        assertEquals(atEnd.pageHeight, atPageEnd.pageHeight)
    }

    @Test
    fun anImageIsPlacedAtItsBlock() {
        for ((layout, _) in recorded) {
            val placed = layout.images.single()
            val line = layout.lines[placed.line]

            assertEquals(TextPosition(1, 0), placed.position)
            assertSame(layout.document.blocks[1], placed.image)
            assertEquals(placed.position, line.range.start)
            assertEquals(line.rect, placed.rect)
        }
    }

    @Test
    fun onlyTheLinesOfAContinuousFrameAreBetweenTwoHeights() {
        for ((layout, _) in recorded) {
            val expected = if (layout.pageCount == 1) layout.lines.indices else IntRange.EMPTY
            assertEquals(expected, layout.linesBetween(Float.NEGATIVE_INFINITY, Float.POSITIVE_INFINITY))
        }
    }

    @Test
    fun linesBetweenHaveAPartThere() {
        for (layout in (recorded + formatted + inFonts + noted + withWarichu + withPageNotes + withCutIns).map { it.first }.filter { it.frame.isContinuous }) {
            // The recorded image takes the place of a line without annotations.
            val tops =
                layout.lines.map {
                    val isImage = layout.document.blockAt(it.range.start) is Block.Image
                    val scale = it.rect.height() / layout.metrics.characterBand
                    it.rect.top - if (isImage) 0f else layout.metrics.annotationBand * scale
                }
            val underlines = layout.drawing.shapes.filter { !it.isAnnotation }.associate { it.line to it.rect.bottom }
            // The underline of the first row of a note within the line is among its characters.
            val bottoms = layout.lines.mapIndexed { line, it -> maxOf(underlines[line] ?: 0f, it.rect.bottom) }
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
            // Only lines beside a heading make a range hold others.
            assertEquals(layout.document.blocks.any { it is Block.Paragraph && it.format.isCutIn }, others > 0)
            assertTrue(layout.linesBetween(Float.NaN, 100f).isEmpty())
            assertTrue(layout.linesBetween(0f, Float.NaN).isEmpty())
            assertTrue(layout.linesBetween(layout.pageHeight, Float.POSITIVE_INFINITY).isEmpty())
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

    private fun documentOf(table: JSONObject) =
        buildDocument {
            blocksOf(table.getJSONArray("blocks"))
            for (note in table.getJSONArray("notes").arrays()) {
                note { blocksOf(note) }
            }
        }

    private fun BlocksBuilder.blocksOf(blocks: JSONArray) {
        for (block in blocks.objects()) {
            when {
                block.has("runs") -> paragraphOf(block)
                block.has("image") -> imageOf(block.getJSONArray("image")).run { image(key, width, height) }
                else -> pageBreak()
            }
        }
    }

    private fun imageOf(values: JSONArray) =
        Block.Image(values.getString(0), checkNotNull(values.float(1)), checkNotNull(values.float(2)))

    /** Appends the paragraph that Rust has written, whose heading and caption are null when it has none. */
    private fun BlocksBuilder.paragraphOf(block: JSONObject) {
        val values = block.getJSONArray("format")
        val format =
            ParagraphFormat(
                font = values.name(10),
                scale = values.float(0) ?: 1f,
                lineHeightRatio = values.float(1),
                lineSpan = values.float(2)?.toInt(),
                indent = values.float(3) ?: 0f,
                endIndent = values.float(4) ?: 0f,
                firstIndent = values.float(5) ?: 0f,
                restIndent = values.float(6) ?: 0f,
                alignment = values.name(7)?.let(TextAlignment::valueOf),
                isCutIn = values.getBoolean(11),
                linesBefore = values.getInt(8),
                linesAfter = values.getInt(9),
            )
        val heading = block.optJSONArray("heading")
        val runs = block.getJSONArray("runs").arrays()
        val isWholeHeading = heading != null && heading.getInt(1) == runs.sumOf { it.getString(0).length }
        val marks = ArrayDeque(block.getJSONArray("noteMarks").arrays())
        val build: ParagraphBuilder.() -> Unit = {
            var units = 0
            for (run in runs) {
                val text = run.getString(0)
                val end = units + text.length
                var start = units
                // Rust joins the texts around a mark when they have no decoration.
                while (marks.isNotEmpty() && marks.first().getInt(0).let { it <= start || run.isPlain() && it < end }) {
                    val mark = marks.removeFirst()
                    text(text.substring(start - units, mark.getInt(0) - units))
                    noteMark(mark.getString(1), mark.getInt(2))
                    start = mark.getInt(0)
                }
                append(run, text.substring(start - units))
                units = end
                if (!isWholeHeading && units == heading?.getInt(1)) {
                    runInHeading(heading.getInt(0))
                }
            }
            marks.forEach { noteMark(it.getString(1), it.getInt(2)) }
        }
        when {
            isWholeHeading -> heading(heading.getInt(0), format, build)
            block.isNull("caption") -> paragraph(format, build)
            else -> caption(Caption.valueOf(block.getString("caption")), format, build)
        }
    }

    private fun JSONArray.isPlain() =
        float(2) == 1f && getJSONArray(8).length() == 0 && !getBoolean(9) && listOf(1, 3, 4, 5, 6, 7).all(::isNull)

    /** Appends [base] with the decorations of [run]. */
    private fun ParagraphBuilder.append(run: JSONArray, base: String) = decorated(
        font = run.name(6),
        scale = run.float(2),
        emphasis = run.name(3)?.let(Emphasis::valueOf),
        underline = run.name(4)?.let(Underline::valueOf),
        orientation = run.name(5)?.let(TextOrientation::valueOf),
        images = run.getJSONArray(8).arrays().associate { it.getString(0) to imageOf(it.getJSONArray(1)) },
    ) {
        val parts = run.optJSONArray(1)
        val appendBase: ParagraphBuilder.() -> Unit = {
            if (parts == null) {
                ruby(base, run.name(1).orEmpty())
            } else {
                ruby(*parts.arrays().map { it.getString(0) to it.getString(1) }.toTypedArray())
            }
        }
        val build: ParagraphBuilder.() -> Unit = { if (run.getBoolean(9)) warichu(appendBase) else appendBase() }
        when (run.name(7)?.let(ScriptPosition::valueOf)) {
            ScriptPosition.Superscript -> superscript(build)
            ScriptPosition.Subscript -> subscript(build)
            null -> build()
        }
    }

    private fun JSONArray.float(index: Int): Float? = if (isNull(index)) null else getDouble(index).toFloat()

    private fun JSONArray.name(index: Int): String? = if (isNull(index)) null else getString(index)

    private fun frameOf(frame: JSONArray): LayoutFrame {
        val characters = frame.getInt(1)
        return when (frame.getString(0)) {
            "vertical" -> LayoutFrame.grid(WritingMode.VerticalRl, characters, frame.getInt(2))
            "horizontal" -> LayoutFrame.grid(WritingMode.HorizontalTb, characters, frame.getInt(2))
            else -> LayoutFrame.continuous((characters + 0.5f) * options.fontSize)
        }
    }

    private fun assertSameNumbers(
        expected: List<List<Float>>,
        actual: List<List<Number>>,
    ) {
        assertTrue(expected.isNotEmpty())
        assertEquals(expected.size, actual.size)
        for ((row, numbers) in expected.zip(actual)) {
            assertEquals(row, numbers.map { it.toFloat() })
        }
    }

    /** Returns the position with the first three of [numbers], of which the note is -1 in the body. */
    private fun position(numbers: List<Number>): TextPosition {
        val (note, block, offset) = numbers.take(3).map { it.toInt() }
        return TextPosition(block, offset, note.takeIf { it >= 0 })
    }

    private fun TextPosition.numbers(): List<Number> = listOf(note ?: -1, block, offset)

    private fun PositionRange.numbers(): List<Number> = start.numbers() + end.numbers()

    private fun RectF.numbers(): List<Number> = listOf(left, top, right, bottom)

    private fun LineRect.numbers(): List<Number> = listOf<Number>(page, line) + rect.numbers()

    private fun JSONObject.rows(name: String): List<List<Float>> = getJSONArray(name).arrays().map { it.numbers() }

    private fun JSONArray.arrays(): List<JSONArray> = List(length()) { getJSONArray(it) }

    private fun JSONArray.numbers(): List<Float> = List(length()) { getDouble(it).toFloat() }
}
