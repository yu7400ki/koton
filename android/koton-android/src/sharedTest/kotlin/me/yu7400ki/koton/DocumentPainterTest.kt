package me.yu7400ki.koton

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Rect
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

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
        val baseline = line.top + layout.metrics.columnAscent

        val ink = checkNotNull(ink(draw(layout, 1..1)))

        // Each glyph has ink from 5 to 95 % of its width, and from 7 % below the baseline to 83 % above it.
        assertEquals(line.left + 2f, ink.left.toFloat(), 1f)
        assertEquals(line.left + 78f, ink.right.toFloat(), 1f)
        assertEquals(baseline - 33.2f, ink.top.toFloat(), 1f)
        assertEquals(baseline + 2.8f, ink.bottom.toFloat(), 1f)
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
    fun fadesTheCharactersThatStartBefore() {
        for (mode in WritingMode.entries) {
            val layout = layOut(mode)
            // `A` is sideways in vertical lines.
            val starts = listOf(0f, 40f, 80f, startOfA(layout))
            for ((index, start) in starts.withIndex()) {
                for ((threshold, faded) in listOf(start to index, start + 0.5f to index + 1)) {
                    val bitmap = draw(layout, 0..0, TextParts.Body, fadeBefore = threshold, fadeAlpha = 0.5f)

                    val strengths = starts.map { strengthAlong(bitmap, mode, it.toInt() + 1, it.toInt() + 20) }
                    val expected = starts.indices.map { if (it < faded) 0x80 else 0xFF }
                    assertTrue(
                        "$mode $threshold: $strengths",
                        strengths.zip(expected).all { (a, b) -> abs(a - b) <= 1 },
                    )
                }
            }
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
        val run =
            GlyphRun(
                font = font.androidFont,
                size = 40f,
                isAnnotation = false,
                isSideways = false,
                startDistance = 0f,
                ids = intArrayOf(0x1_0001, 1, 0xFFFF, 0x1_0000, -1, 2),
                positions = FloatArray(12) { it.toFloat() },
                lineStarts = intArrayOf(0, 1, 4, 5, 6),
            )

        val drawable = run.withoutGlyphsBeyondCanvas()

        assertArrayEquals(intArrayOf(1, 0xFFFF, 2), drawable.ids)
        assertArrayEquals(floatArrayOf(2f, 3f, 4f, 5f, 10f, 11f), drawable.positions, 0f)
        assertArrayEquals(intArrayOf(0, 0, 2, 2, 3), drawable.lineStarts)
        assertSame(drawable, drawable.withoutGlyphsBeyondCanvas())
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
        fadeBefore: Float = Float.NEGATIVE_INFINITY,
        fadeAlpha: Float = 0f,
    ): Bitmap =
        newBitmap(layout).also {
            val painter = DocumentPainter(Color.BLACK)
            painter.draw(Canvas(it), layout, lines, parts, fadeBefore = fadeBefore, fadeAlpha = fadeAlpha)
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

    /** Returns the distance from the start of the first line to its `A`. */
    private fun startOfA(layout: DocumentLayout): Float {
        val positions = layout.drawing.runs.flatMap { run -> run.ids.indices.map { run to it } }
        val glyphOfA = loadTestFont().layOut(buildDocument { paragraph("A") }, options, frame(WritingMode.HorizontalTb))
        val id = glyphOfA.drawing.runs.single().ids.single()
        val (run, index) = positions.single { (run, index) -> run.ids[index] == id }
        return run.positions[index * 2]
    }

    /** Returns the greatest opacity of the pixels between two distances along the lines. */
    private fun strengthAlong(
        bitmap: Bitmap,
        mode: WritingMode,
        from: Int,
        until: Int,
    ): Int {
        val isVertical = mode == WritingMode.VerticalRl
        val across = if (isVertical) bitmap.width else bitmap.height
        return (from until until).maxOf { along ->
            (0 until across).maxOf {
                Color.alpha(if (isVertical) bitmap.getPixel(it, along) else bitmap.getPixel(along, it))
            }
        }
    }
}
