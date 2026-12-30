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
        val document = documentOf(table.getJSONArray("blocks").objects())
        return table.getJSONArray("layouts").objects().map {
            font.layOut(document, options, frameOf(it.getJSONArray("frame"))) to it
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
        for ((layout, places) in recorded) {
            val lines = layout.lines.map { listOf<Number>(it.page, it.block) + it.range.numbers() + it.rect.numbers() }
            assertSameNumbers(places.rows("lines"), lines)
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
        for ((layout, places) in recorded) {
            val rows = places.rows("carets")
            val actual =
                rows.map { row ->
                    val position = TextPosition(row[0].toInt(), row[1].toInt())
                    val caret = checkNotNull(layout.caret(position))
                    position.numbers() + layout.pageOf(position)!! + layout.lineOf(position)!! + caret.numbers()
                }
            assertSameNumbers(rows, actual)
        }
    }

    @Test
    fun hitsAreThoseOfRust() {
        for ((layout, places) in recorded) {
            val rows = places.rows("hits")
            val actual =
                rows.map { (page, x, y) ->
                    val hit = checkNotNull(layout.hitTest(page.toInt(), x, y))
                    val isInside = if (hit.isInside) 1 else 0
                    listOf<Number>(page, x, y) + hit.position.numbers() + hit.character.numbers() + hit.line + isInside
                }
            assertSameNumbers(rows, actual)
        }
    }

    @Test
    fun rectanglesAreThoseOfRust() {
        for ((layout, places) in recorded) {
            val rows = places.rows("rects")
            val ranges =
                rows.map { (startBlock, startOffset, endBlock, endOffset) ->
                    val start = TextPosition(startBlock.toInt(), startOffset.toInt())
                    start to TextPosition(endBlock.toInt(), endOffset.toInt())
                }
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
            val shapes = layout.drawing.shapes.map { listOf<Number>(it.line) + it.rect.numbers() }

            assertSameNumbers(places.rows("lines"), lines)
            assertSameNumbers(places.rows("shapes"), shapes)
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
        for (layout in (recorded + formatted + inFonts).map { it.first }.filter { it.pageCount == 1 }) {
            // The recorded image takes the place of a line without annotations.
            val tops =
                layout.lines.map {
                    val isImage = layout.document.blocks[it.block] is Block.Image
                    val scale = it.rect.height() / layout.metrics.characterBand
                    it.rect.top - if (isImage) 0f else layout.metrics.annotationBand * scale
                }
            val underlines = layout.drawing.shapes.filter { it.isUnderline }.associate { it.line to it.rect.bottom }
            val bottoms = layout.lines.mapIndexed { line, it -> underlines[line] ?: it.rect.bottom }
            val places = (tops + bottoms).flatMap { listOf(it - 0.25f, it, it + 0.25f) }.sorted()

            for (top in places) {
                for (bottom in places) {
                    val expected = layout.lines.indices.filter { top < bottom && tops[it] < bottom && bottoms[it] > top }
                    assertEquals("$top to $bottom", expected, layout.linesBetween(top, bottom).toList())
                }
            }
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

    private fun documentOf(blocks: List<JSONObject>) =
        buildDocument {
            for (block in blocks) {
                when {
                    block.has("runs") -> paragraphOf(block)
                    block.has("image") -> block.getJSONArray("image").numbers().let { (x, y) -> image("a", x, y) }
                    else -> pageBreak()
                }
            }
        }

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
                linesBefore = values.getInt(8),
                linesAfter = values.getInt(9),
            )
        val heading = block.optJSONArray("heading")
        val runs = block.getJSONArray("runs").arrays()
        val isWholeHeading = heading != null && heading.getInt(1) == runs.sumOf { it.getString(0).length }
        val build: ParagraphBuilder.() -> Unit = {
            var units = 0
            for (run in runs) {
                append(run)
                units += run.getString(0).length
                if (!isWholeHeading && units == heading?.getInt(1)) {
                    runInHeading(heading.getInt(0))
                }
            }
        }
        when {
            isWholeHeading -> heading(heading.getInt(0), format, build)
            block.isNull("caption") -> paragraph(format, build)
            else -> caption(Caption.valueOf(block.getString("caption")), format, build)
        }
    }

    private fun ParagraphBuilder.append(run: JSONArray) = decorated(
        font = run.name(6),
        scale = run.float(2),
        emphasis = run.name(3)?.let(Emphasis::valueOf),
        underline = run.name(4)?.let(Underline::valueOf),
        orientation = run.name(5)?.let(TextOrientation::valueOf),
    ) {
        val parts = run.optJSONArray(1)
        if (parts == null) {
            ruby(run.getString(0), run.name(1).orEmpty())
        } else {
            ruby(*parts.arrays().map { it.getString(0) to it.getString(1) }.toTypedArray())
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

    private fun TextPosition.numbers(): List<Number> = listOf(block, offset)

    private fun PositionRange.numbers(): List<Number> = start.numbers() + end.numbers()

    private fun RectF.numbers(): List<Number> = listOf(left, top, right, bottom)

    private fun LineRect.numbers(): List<Number> = listOf<Number>(page, line) + rect.numbers()

    private fun JSONObject.rows(name: String): List<List<Float>> = getJSONArray(name).arrays().map { it.numbers() }

    private fun JSONArray.arrays(): List<JSONArray> = List(length()) { getJSONArray(it) }

    private fun JSONArray.numbers(): List<Float> = List(length()) { getDouble(it).toFloat() }
}
