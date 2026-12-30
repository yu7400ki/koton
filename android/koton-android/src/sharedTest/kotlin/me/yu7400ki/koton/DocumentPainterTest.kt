package me.yu7400ki.koton

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class DocumentPainterTest {
    private val font = loadTestFont()
    private val document =
        buildDocument {
            paragraph {
                text("山")
                ruby("川", "あ")
                emphasis("山")
                text("Aa")
            }
            paragraph("川山")
            pageBreak()
            paragraph("川")
        }

    @Test
    fun drawsEachCharacterInItsLine() {
        for (mode in WritingMode.entries) {
            val layout = layOut(mode)
            for (line in layout.linesOf(0)) {
                val ink = checkNotNull(ink(draw(layout, line..line, TextParts.Body)))
                val rect = Rect().apply { layout.lines[line].rect.roundOut(this) }

                assertTrue("$mode $ink $rect", rect.contains(ink))
            }
        }
    }

    @Test
    fun drawsTheInkOfAGlyphWhereTheFontHasIt() {
        val layout = layOut(WritingMode.HorizontalTb)
        val line = layout.lines[1].rect
        val baseline = line.top + layout.metrics.characterAscent

        val ink = checkNotNull(ink(draw(layout, 1..1)))

        // Each glyph has ink from 5 to 95 % of its width, and from 7 % below the baseline to 83 % above it.
        assertEquals(line.left + 2f, ink.left.toFloat(), 1f)
        assertEquals(line.left + 78f, ink.right.toFloat(), 1f)
        assertEquals(baseline - 33.2f, ink.top.toFloat(), 1f)
        assertEquals(baseline + 2.8f, ink.bottom.toFloat(), 1f)
    }

    @Test
    fun charactersStandBetweenPixels() {
        val document = buildDocument { paragraph("！！！！！！") }
        val layout = font.layOut(document, LayoutOptions(fontSize = 10.55f), frame(WritingMode.HorizontalTb))
        val run = layout.drawing.runs.single()
        val bitmap = draw(layout, 0..0)

        for (index in run.glyphs.ids.indices) {
            // The ink is in the middle of the width.
            val center = run.glyphs.positions[index * 2] + run.size / 2
            val columns = (center - 3).toInt()..(center + 3).toInt()
            val inks = columns.map { x -> (0 until bitmap.height).sumOf { Color.alpha(bitmap.getPixel(x, it)) } }
            val drawn = columns.zip(inks).sumOf { (x, ink) -> (x + 0.5) * ink } / inks.sum()

            assertEquals("$index", center.toDouble(), drawn, 0.25)
        }
    }

    @Test
    fun theInstructionsOfAFontDoNotChangeItsOutlines() {
        val drawings =
            listOf("complete.ttf", "hinted.ttf").map {
                draw(loadTestFont(it).layOut(document, options, frame(WritingMode.HorizontalTb)), 1..1)
            }

        assertTrue(drawings[0].sameAs(drawings[1]))
    }

    @Test
    fun theTwoPartsAreTheWhole() {
        for (mode in WritingMode.entries) {
            val layout = layOut(mode)
            val lines = layout.linesOf(0)
            val body = draw(layout, lines, TextParts.Body)
            val annotations = draw(layout, lines, TextParts.Annotations)
            val both = body.copy(Bitmap.Config.ARGB_8888, true)
            DocumentPainter(Color.BLACK).draw(Canvas(both), layout, lines, TextParts.Annotations)

            assertTrue(checkNotNull(ink(annotations)).width() > 0)
            assertFalse(body.sameAs(both))
            assertTrue(draw(layout, lines).sameAs(both))
        }
    }

    @Test
    fun shapesAreDrawnLikeTheGlyphsTheyReplace() {
        val lacking = loadTestFont("no-emphasis-marks.ttf").layOut(document, options, frame(WritingMode.VerticalRl))

        assertTrue(lacking.drawing.shapes.isNotEmpty())
        val only = lacking.drawing.shapes[0]
        val ink = checkNotNull(ink(draw(lacking, only.line..only.line, TextParts.Annotations)))
        assertTrue(ink.contains(only.rect.centerX().toInt(), only.rect.centerY().toInt()))
        assertNull(ink(draw(lacking, 1..1, TextParts.Annotations)))
    }

    @Test
    fun drawsWithTheColorAndTheOpacityOfTheInk() {
        val layout = layOut(WritingMode.VerticalRl)
        val rect = layout.lines[1].rect
        val bitmap = newBitmap(layout)

        DocumentPainter(0x80_FF_00_00.toInt()).draw(Canvas(bitmap), layout, 1..1)

        val pixel = bitmap.getPixel(rect.centerX().toInt(), rect.top.toInt() + 20)
        assertEquals(0x80.toFloat(), Color.alpha(pixel).toFloat(), 1f)
        assertTrue(Color.red(pixel) > 250 && Color.blue(pixel) == 0)
    }

    @Test
    fun onlyTheMarksOfNotesHaveTheirOwnInk() {
        val document =
            buildDocument {
                paragraph {
                    text("山――")
                    noteMark("川", 0)
                    ruby("山", "あ")
                }
            }
        // The font lacks the dashes, which a line stands in for.
        val font = loadTestFont("no-dash-characters.ttf")
        for (mode in WritingMode.entries) {
            val layout = font.layOut(document, options, frame(mode))
            val mark = layout.noteMarks.single().rect
            val draw = { painter: DocumentPainter, parts: TextParts ->
                newBitmap(layout).also { painter.draw(Canvas(it), layout, 0..0, parts) }
            }

            assertEquals(1, layout.drawing.shapes.size)
            val bitmap = draw(DocumentPainter(Color.BLACK, noteMarkInk = Color.RED), TextParts.All)
            val inks =
                List(bitmap.width * bitmap.height) { it % bitmap.width to it / bitmap.width }
                    .filter { (x, y) -> Color.alpha(bitmap.getPixel(x, y)) > 100 }
                    .groupBy({ (x, y) -> mark.contains(x.toFloat(), y.toFloat()) }) { (x, y) -> bitmap.getPixel(x, y) }
            assertTrue("$mode", inks.getValue(true).all { Color.red(it) > 250 })
            assertTrue("$mode", inks.getValue(false).all { Color.red(it) == 0 })
            assertNull(ink(draw(DocumentPainter(Color.TRANSPARENT, Color.RED), TextParts.Annotations)))

            val black = draw(DocumentPainter(Color.BLACK), TextParts.All)
            assertTrue(black.sameAs(draw(DocumentPainter(Color.BLACK, Color.BLACK), TextParts.All)))
            assertFalse(black.sameAs(bitmap))
        }
    }

    @Test
    fun thePageHasTheLineBeforeItsNotes() {
        val document =
            buildDocument {
                note("川")
                paragraph {
                    text("山")
                    noteMark("川", 0)
                }
            }
        for (mode in WritingMode.entries) {
            val options = LayoutOptions(fontSize = 40f, notePlacement = NotePlacement.PageEnd)
            val layout = font.layOut(document, options, frame(mode))
            val line = layout.drawing.shapes.single()
            val drawings =
                TextParts.entries.associateWith { parts ->
                    newBitmap(layout).also {
                        DocumentPainter(Color.BLACK, noteMarkInk = Color.RED).draw(Canvas(it), layout, layout.linesOf(0), parts)
                    }
                }
            val pixels =
                drawings.mapValues { (_, bitmap) ->
                    bitmap.getPixel(line.rect.centerX().toInt(), line.rect.centerY().toInt())
                }

            assertEquals(0, layout.lines[line.line].note)
            for (parts in listOf(TextParts.All, TextParts.Body)) {
                assertTrue("$mode $parts", Color.alpha(pixels.getValue(parts)) > 100)
                assertEquals("$mode $parts", 0, Color.red(pixels.getValue(parts)))
            }
            assertNull(ink(drawings.getValue(TextParts.Annotations)))
        }
    }

    @Test
    fun theRulesOfATableAreOnEachOfItsPages() {
        val document =
            buildDocument {
                table(scale = 1f, rules = TableRules.Grid) {
                    headerRow("山", "川")
                    repeat(6) { row("川", "山\n川") }
                }
            }
        for (mode in WritingMode.entries) {
            val layout = font.layOut(document, options, frame(mode))
            assertTrue("$mode", layout.pageCount > 1)
            for (page in 0 until layout.pageCount) {
                val lines = layout.linesOf(page)
                val rules = layout.drawing.shapes.filter { it.line in lines }.map { it.rect }
                val texts = lines.map { layout.lines[it].rect }
                val body = draw(layout, lines, TextParts.Body)

                assertTrue("$mode $page", rules.size > 4)
                for (rule in rules) {
                    val pixel = body.getPixel(rule.centerX().toInt(), rule.centerY().toInt())
                    assertTrue("$mode $page $rule", Color.alpha(pixel) > 0)
                }
                val hasRuleAfter = { text: RectF ->
                    rules.any { if (mode == WritingMode.VerticalRl) it.right <= text.left else it.top >= text.bottom }
                }
                for (text in texts) {
                    val isBetweenColumns =
                        when (mode) {
                            WritingMode.VerticalRl -> rules.any { it.bottom <= text.top } && rules.any { it.top >= text.bottom }
                            WritingMode.HorizontalTb -> rules.any { it.right <= text.left } && rules.any { it.left >= text.right }
                        }
                    val hasRuleBefore =
                        rules.any { if (mode == WritingMode.VerticalRl) it.left >= text.right else it.bottom <= text.top }
                    assertTrue("$mode $page", isBetweenColumns && hasRuleBefore)
                }
                // The table is open where it goes on to the next page.
                assertEquals("$mode $page", page == layout.pageCount - 1, hasRuleAfter(texts.last()))
                assertNull(ink(draw(layout, lines, TextParts.Annotations)))
            }
        }
    }

    /** Each character is drawn alone in the font that has to draw it, at the place that the set gives it. */
    @Test
    fun eachCharacterIsDrawnInItsFont() {
        val fonts =
            FontSet(
                body = FontSource.of(testFont()),
                latin = FontSource.of(testFont("latin.ttf")),
                latinScale = 1f,
                fallbacks = listOf(FontSource.of(testFont("symbols.ttf"))),
                named = mapOf("capitals" to FontSource.of(testFont("capitals.ttf"))),
            )
        val font = LoadedFont.load(fonts)
        val document =
            buildDocument {
                paragraph {
                    text("山H海")
                    decorated(font = "capitals") { text("H") }
                }
            }
        val names = listOf("complete.ttf", "latin.ttf", "symbols.ttf", "capitals.ttf")
        for (mode in WritingMode.entries) {
            val layout = font.layOut(document, options, frame(mode))
            val runs = layout.drawing.runs
            assertEquals(listOf("山", "H", "海", "H").size, runs.sumOf { it.glyphs.ids.size })
            assertEquals(names.indices.toList(), runs.map { font.faces.indexOf(it.face) }.sorted())

            val expected = newBitmap(layout)
            val canvas = Canvas(expected)
            val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG)
            paint.hinting = Paint.HINTING_OFF
            for (run in runs) {
                val name = names[font.faces.indexOf(run.face)]
                paint.textSize = run.size
                canvas.save()
                if (run.isSideways) canvas.rotate(90f)
                canvas.drawGlyphs(run.glyphs.ids, 0, run.glyphs.positions, 0, run.glyphs.ids.size, testFont(name), paint)
                canvas.restore()
            }
            assertTrue("$mode", expected.sameAs(draw(layout, 0..0)))
            assertNotNull(ink(expected))
        }
    }

    @Test
    fun aRunOfTheLinesOfAContinuousSurfaceKeepsItsPlace() {
        val layout = font.layOut(buildDocument { repeat(5) { paragraph("山川") } }, options, LayoutFrame.continuous(400f))
        val whole = draw(layout, layout.lines.indices)

        val parts = newBitmap(layout)
        DocumentPainter(Color.BLACK).run {
            draw(Canvas(parts), layout, 0..1)
            draw(Canvas(parts), layout, 2..4)
        }

        assertTrue(whole.sameAs(parts))
        val ink = checkNotNull(ink(draw(layout, 2..2)))
        assertTrue(ink.top >= layout.lines[2].rect.top && ink.bottom <= layout.lines[2].rect.bottom)
    }

    @Test
    fun linesOutsideTheLayoutDrawNothing() {
        val layout = layOut(WritingMode.VerticalRl)

        assertNull(ink(draw(layout, IntRange.EMPTY)))
        assertNull(ink(draw(layout, 90..99)))
        assertNull(ink(draw(layout, -9..-1)))
        assertTrue(draw(layout, layout.linesOf(1)).sameAs(draw(layout, layout.linesOf(1).first..99)))
    }

    @Test
    fun linesOfSeveralPagesAreRejected() {
        val layout = layOut(WritingMode.VerticalRl)

        assertEquals(2, layout.pageCount)
        assertThrows(IllegalArgumentException::class.java) { draw(layout, layout.lines.indices) }
    }

    @Test
    fun glyphsBeyondTheCanvasAreLeftOut() {
        val glyphs =
            Glyphs(
                ids = intArrayOf(0x1_0001, 1, 0xFFFF, 0x1_0000, -1, 2),
                positions = FloatArray(12) { it.toFloat() },
                lineStarts = intArrayOf(0, 1, 4, 5, 6),
            )

        val drawable = glyphs.withoutThoseBeyondCanvas()

        assertArrayEquals(intArrayOf(1, 0xFFFF, 2), drawable.ids)
        assertArrayEquals(floatArrayOf(2f, 3f, 4f, 5f, 10f, 11f), drawable.positions, 0f)
        assertArrayEquals(intArrayOf(0, 0, 2, 2, 3), drawable.lineStarts)
        assertSame(drawable, drawable.withoutThoseBeyondCanvas())
    }

    @Test
    fun aCharacterWithAnIdBeyondTheCanvasIsNotDrawnAsAnother() {
        val document =
            buildDocument {
                paragraph("川")
                paragraph("山")
            }
        val layout = loadTestFont("wide-ids.ttf").layOut(document, options, frame(WritingMode.HorizontalTb))

        assertNull(ink(draw(layout, 0..0)))
        assertNotNull(ink(draw(layout, 1..1)))
    }

    @Test
    fun drawsWithoutTheNativeLayout() {
        val layout = layOut(WritingMode.VerticalRl)
        val expected = draw(layout, layout.linesOf(0))

        layout.native.destroy()

        assertTrue(expected.sameAs(draw(layout, layout.linesOf(0))))
    }

    private val options get() = LayoutOptions(fontSize = 40f)

    private fun frame(mode: WritingMode) = LayoutFrame.grid(mode, characters = 8, lines = 4)

    private fun layOut(mode: WritingMode) = font.layOut(document, options, frame(mode))

    private fun newBitmap(layout: DocumentLayout): Bitmap =
        Bitmap.createBitmap(layout.pageWidth.toInt() + 1, layout.pageHeight.toInt() + 1, Bitmap.Config.ARGB_8888)

    private fun draw(layout: DocumentLayout, lines: IntRange, parts: TextParts = TextParts.All): Bitmap =
        newBitmap(layout).also { DocumentPainter(Color.BLACK).draw(Canvas(it), layout, lines, parts) }

    /** Returns the smallest rectangle with all pixels that are not transparent, or null without one. */
    private fun ink(bitmap: Bitmap): Rect? {
        var ink: Rect? = null
        for (y in 0 until bitmap.height) {
            for (x in 0 until bitmap.width) {
                if (Color.alpha(bitmap.getPixel(x, y)) != 0) {
                    ink = ink?.apply { union(x, y) } ?: Rect(x, y, x, y)
                }
            }
        }
        return ink?.apply {
            right++
            bottom++
        }
    }
}
