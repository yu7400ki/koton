package me.yu7400ki.koton

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import androidx.test.ext.junit.runners.AndroidJUnit4
import java.util.concurrent.Callable
import java.util.concurrent.Executors
import kotlin.math.abs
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
    fun multipliesTheOpacityOfTheInk() {
        val layout = layOut(WritingMode.VerticalRl)
        val rect = layout.lines[1].rect
        val bitmap = newBitmap(layout)

        DocumentPainter(0x80_FF_00_00.toInt()).draw(Canvas(bitmap), layout, 1..1, alpha = 0.5f)

        val pixel = bitmap.getPixel(rect.centerX().toInt(), rect.top.toInt() + 20)
        assertEquals(0x40.toFloat(), Color.alpha(pixel).toFloat(), 1f)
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
                newBitmap(layout).also { painter.draw(Canvas(it), layout, 0..0, parts, alpha = 0.5f) }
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
    fun opacitiesOutsideTheRangeCountAsItsEnds() {
        val layout = layOut(WritingMode.VerticalRl)
        val values = listOf(Float.NaN, Float.NEGATIVE_INFINITY, -1f, 0f, 0.5f, 1f, 2f, Float.POSITIVE_INFINITY)
        val clamped = listOf(0f, 0f, 0f, 0f, 0.5f, 1f, 1f, 1f)

        for ((alpha, clampedAlpha) in values.zip(clamped)) {
            for ((fadeAlpha, clampedFadeAlpha) in values.zip(clamped)) {
                val expected = draw(layout, 0..0, alpha = clampedAlpha, fadeBefore = 60f, fadeAlpha = clampedFadeAlpha)
                val actual = draw(layout, 0..0, alpha = alpha, fadeBefore = 60f, fadeAlpha = fadeAlpha)

                assertTrue("$alpha $fadeAlpha", expected.sameAs(actual))
            }
        }
    }

    @Test
    fun fadesTheCharactersWhoseInkStartsBefore() {
        val document =
            buildDocument {
                paragraph {
                    text("「")
                    ruby("川", "あ")
                    text("12")
                    emphasis("山")
                    text("Aa")
                }
                paragraph("山山山山山山山山、")
            }
        for (mode in WritingMode.entries) {
            for (name in listOf("complete.ttf", "no-emphasis-marks.ttf")) {
                val layout = loadTestFont(name).layOut(document, options, frame(mode))
                for ((line, parts, count) in listOf(
                    Triple(0, TextParts.Body, if (mode == WritingMode.VerticalRl) 6 else 7),
                    Triple(0, TextParts.Annotations, 2),
                    Triple(1, TextParts.Body, 9),
                )) {
                    val message = "$mode $name $line $parts"
                    val inks = inksAlong(draw(layout, line..line, parts), mode)
                    assertEquals(message, count, inks.size)
                    for ((index, ink) in inks.withIndex()) {
                        for ((threshold, faded) in listOf(ink.first - 0.5f to index, ink.first + 1.5f to index + 1)) {
                            val bitmap = draw(layout, line..line, parts, fadeBefore = threshold, fadeAlpha = 0.5f)

                            val strengths = inksAlong(bitmap, mode).map { it.strength }
                            val expected = inks.indices.map { if (it < faded) 0x80 else 0xFF }
                            assertTrue(
                                "$message $threshold: $strengths",
                                strengths.size == count && strengths.zip(expected).all { (a, b) -> abs(a - b) <= 1 },
                            )
                        }
                    }
                }
            }
        }
    }

    @Test
    fun anUnderlineFadesUpToTheFirstCharacterThatDoesNot() {
        val document =
            buildDocument {
                paragraph { decorated(underline = Underline.Solid) { ruby("山山山", "あ") } }
                paragraph("山山山")
            }
        for (mode in WritingMode.entries) {
            val layout = font.layOut(document, options, frame(mode))
            val line = layout.drawing.shapes.single { it.isUnderline }.rect
            val start = if (mode == WritingMode.VerticalRl) line.top else line.left
            val characters = inksAlong(draw(layout, 1..1), mode)

            assertNull(ink(draw(layout, 1..1, TextParts.Annotations)))
            fun strengths(fadeBefore: Float): List<Int> {
                val bitmap = draw(layout, 0..0, TextParts.Body, fadeBefore = fadeBefore, fadeAlpha = 0.5f)
                return List(characters.size * 40) {
                    val along = (start + it).toInt()
                    when (mode) {
                        WritingMode.VerticalRl -> bitmap.getPixel(line.centerX().toInt(), along)
                        WritingMode.HorizontalTb -> bitmap.getPixel(along, line.centerY().toInt())
                    }.let(Color::alpha)
                }
            }

            // The line can cover a part of its pixels across it.
            val full = strengths(Float.NEGATIVE_INFINITY).distinct().single()
            for ((index, character) in characters.withIndex()) {
                // The middle of the character before belongs to that one, which fades as a whole.
                val before = characters.getOrNull(index - 1)
                val values = listOfNotNull(character.first - 0.5f, before?.let { (it.first + it.last) / 2f })
                for (fadeBefore in values) {
                    val strengths = strengths(fadeBefore)
                    val change = strengths.indexOfFirst { it == full }
                    val expected = character.first - start.toInt()

                    assertTrue("$mode $index $fadeBefore $change $expected", abs(change - expected) <= 1)
                    assertTrue(strengths.drop(change).all { it == full })
                    assertTrue(strengths.take(maxOf(change - 1, 0)).all { abs(it - full / 2) <= 1 })
                }
            }
            assertNull(ink(draw(layout, 0..0, fadeBefore = Float.POSITIVE_INFINITY)))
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
            assertEquals("$mode", 4, inksAlong(expected, mode).size)
            for ((index, ink) in inksAlong(expected, mode).withIndex()) {
                val bitmap = draw(layout, 0..0, fadeBefore = ink.first + 1.5f, fadeAlpha = 0.5f)
                val isFaded = inksAlong(bitmap, mode).map { it.strength < 0xF0 }
                assertEquals("$mode $index", List(4) { it <= index }, isFaded)
            }
        }
    }

    @Test
    fun aCharacterWithItsOriginBeforeTheLineIsWholeAtTheStartOfTheLine() {
        val document = buildDocument { paragraph("「山」") }
        for (mode in WritingMode.entries) {
            val layout = font.layOut(document, options, frame(mode))

            assertTrue(draw(layout, 0..0).sameAs(draw(layout, 0..0, fadeBefore = 0f)))
        }
    }

    @Test
    fun fadesWhileOtherThreadsLayOutAndDrawWithTheFont() {
        val expected = draw(layOut(WritingMode.VerticalRl), 0..0, fadeBefore = 60f, fadeAlpha = 0.5f)
        val threads = Executors.newFixedThreadPool(4)
        try {
            repeat(10) {
                val font = loadTestFont()
                val layouts = List(8) { Callable { font.layOut(document, options, frame(WritingMode.VerticalRl)) } }
                val drawings =
                    layouts.map { threads.submit(it) }.map {
                        threads.submit(Callable { draw(it.get(), 0..0, fadeBefore = 60f, fadeAlpha = 0.5f) })
                    }
                assertTrue(drawings.all { it.get().sameAs(expected) })
            }
        } finally {
            threads.shutdown()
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

    private fun draw(
        layout: DocumentLayout,
        lines: IntRange,
        parts: TextParts = TextParts.All,
        alpha: Float = 1f,
        fadeBefore: Float = Float.NEGATIVE_INFINITY,
        fadeAlpha: Float = 0f,
    ): Bitmap =
        newBitmap(layout).also {
            val painter = DocumentPainter(Color.BLACK)
            painter.draw(Canvas(it), layout, lines, parts, alpha, fadeBefore, fadeAlpha)
        }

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

    /** The ink of characters between two distances along their line, and its greatest opacity. */
    private data class InkAlong(val first: Int, val last: Int, val strength: Int)

    /** Returns the parts along the lines that have ink, which space separates. */
    private fun inksAlong(bitmap: Bitmap, mode: WritingMode): List<InkAlong> {
        val pixels = IntArray(bitmap.width * bitmap.height)
        bitmap.getPixels(pixels, 0, bitmap.width, 0, 0, bitmap.width, bitmap.height)
        val isVertical = mode == WritingMode.VerticalRl
        val strengths = IntArray(if (isVertical) bitmap.height else bitmap.width)
        for ((index, pixel) in pixels.withIndex()) {
            val along = if (isVertical) index / bitmap.width else index % bitmap.width
            strengths[along] = maxOf(strengths[along], Color.alpha(pixel))
        }
        val inks = mutableListOf<InkAlong>()
        for ((along, strength) in strengths.withIndex()) {
            val previous = inks.lastOrNull()
            when {
                strength == 0 -> {}

                previous?.last == along - 1 ->
                    inks[inks.lastIndex] = previous.copy(last = along, strength = maxOf(previous.strength, strength))

                else -> inks += InkAlong(along, along, strength)
            }
        }
        return inks
    }
}
