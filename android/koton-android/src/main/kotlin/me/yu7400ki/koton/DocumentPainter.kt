package me.yu7400ki.koton

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import androidx.annotation.ColorInt
import kotlin.math.roundToInt

/** Draws the characters of a [DocumentLayout]. One thread at a time can use it. */
class DocumentPainter(@ColorInt var ink: Int) {
    // The layout has measured the outlines of the font, which hinting would change.
    private val paint =
        Paint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG).apply { hinting = Paint.HINTING_OFF }

    /**
     * Draws [parts] of [lines] with the origin of their page at the origin of [canvas].
     *
     * The opacity of the ink is multiplied by [alpha]. The characters whose ink starts
     * before [fadeBefore] along their line are drawn with [fadeAlpha] times that opacity.
     * [alpha] and [fadeAlpha] are from 0 to 1. A lower one or NaN counts as 0, and a higher one as 1.
     */
    fun draw(
        canvas: Canvas,
        layout: DocumentLayout,
        lines: IntRange,
        parts: TextParts = TextParts.All,
        alpha: Float = 1f,
        fadeBefore: Float = Float.NEGATIVE_INFINITY,
        fadeAlpha: Float = 0f
    ) {
        val first = lines.first.coerceAtLeast(0)
        val last = lines.last.coerceAtMost(layout.lines.lastIndex)
        if (first > last) {
            return
        }
        require(layout.lines[first].page == layout.lines[last].page) { "The lines $lines are on several pages." }

        val color = ink.withOpacity(alpha.toOpacity())
        val fadedColor = ink.withOpacity(alpha.toOpacity() * fadeAlpha.toOpacity())
        val isVertical = layout.frame.writingMode == WritingMode.VerticalRl
        for (run in layout.drawing.runs) {
            if (parts.include(run.isAnnotation)) {
                drawRun(canvas, run, first, last, layout.font.ink, isVertical, fadeBefore, color, fadedColor)
            }
        }
        for (shape in layout.drawing.shapes) {
            if (shape.line in first..last && parts.include(shape.isAnnotation)) {
                val start = if (isVertical) shape.rect.top else shape.rect.left
                paint.color = if (start < fadeBefore) fadedColor else color
                if (shape.isEllipse) canvas.drawOval(shape.rect, paint) else canvas.drawRect(shape.rect, paint)
            }
        }
    }

    private fun drawRun(
        canvas: Canvas,
        run: GlyphRun,
        firstLine: Int,
        lastLine: Int,
        ink: GlyphInk,
        isVertical: Boolean,
        fadeBefore: Float,
        color: Int,
        fadedColor: Int
    ) {
        val glyphs = run.glyphs
        val end = glyphs.lineStarts[lastLine + 1]
        var start = glyphs.lineStarts[firstLine]
        if (start == end) {
            return
        }

        paint.textSize = run.size
        val saveCount = canvas.save()
        if (run.isSideways) {
            canvas.rotate(90f)
        }
        if (fadeBefore == Float.NEGATIVE_INFINITY) {
            paint.color = color
            canvas.drawGlyphs(glyphs.ids, start, glyphs.positions, start * 2, end - start, run.font, paint)
        } else {
            val isAlongY = isVertical && !run.isSideways
            while (start < end) {
                val isFaded = run.inkStart(start, ink, isAlongY) < fadeBefore
                var next = start + 1
                while (next < end && run.inkStart(next, ink, isAlongY) < fadeBefore == isFaded) {
                    next++
                }
                paint.color = if (isFaded) fadedColor else color
                canvas.drawGlyphs(glyphs.ids, start, glyphs.positions, start * 2, next - start, run.font, paint)
                start = next
            }
        }
        canvas.restoreToCount(saveCount)
    }
}

/** Returns where the ink of the glyph at [index] starts along its line, which goes down when [isAlongY]. */
private fun GlyphRun.inkStart(index: Int, ink: GlyphInk, isAlongY: Boolean): Float {
    val id = glyphs.ids[index]
    return if (isAlongY) {
        glyphs.positions[index * 2 + 1] + ink.topOf(id) * size
    } else {
        glyphs.positions[index * 2] + ink.leftOf(id) * size
    }
}

enum class TextParts { All, Body, Annotations }

private fun TextParts.include(isAnnotation: Boolean): Boolean = when (this) {
    TextParts.All -> true
    TextParts.Body -> !isAnnotation
    TextParts.Annotations -> isAnnotation
}

private fun Float.toOpacity(): Float = if (isNaN()) 0f else coerceIn(0f, 1f)

private fun Int.withOpacity(opacity: Float): Int {
    val alpha = (Color.alpha(this) * opacity).roundToInt()
    return (alpha shl 24) or (this and 0xFFFFFF)
}
