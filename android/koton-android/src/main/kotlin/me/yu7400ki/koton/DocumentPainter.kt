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
     * The opacity of the ink is multiplied by [alpha]. The characters that start before [fadeBefore]
     * along their line are drawn with [fadeAlpha] times that opacity.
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

        val color = ink.withOpacity(alpha)
        val fadedColor = ink.withOpacity(alpha * fadeAlpha)
        val isVertical = layout.frame.writingMode == WritingMode.VerticalRl
        for (run in layout.drawing.runs) {
            if (parts.include(run.isAnnotation)) {
                drawRun(canvas, run, first, last, isVertical, fadeBefore, color, fadedColor)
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
        isVertical: Boolean,
        fadeBefore: Float,
        color: Int,
        fadedColor: Int
    ) {
        val end = run.lineStarts[lastLine + 1]
        var start = run.lineStarts[firstLine]
        if (start == end) {
            return
        }
        // The canvas is turned for sideways glyphs, so that x is along the line for all but upright vertical ones.
        val along = if (isVertical && !run.isSideways) 1 else 0
        // The distance is added to one side only, because subtracting it from each origin would round.
        val fadeBeforeOrigin = fadeBefore + run.startDistance

        paint.textSize = run.size
        val saveCount = canvas.save()
        if (run.isSideways) {
            canvas.rotate(90f)
        }
        while (start < end) {
            val isFaded = run.positions[start * 2 + along] < fadeBeforeOrigin
            var next = start + 1
            while (next < end && run.positions[next * 2 + along] < fadeBeforeOrigin == isFaded) {
                next++
            }
            paint.color = if (isFaded) fadedColor else color
            canvas.drawGlyphs(run.ids, start, run.positions, start * 2, next - start, run.font, paint)
            start = next
        }
        canvas.restoreToCount(saveCount)
    }
}

enum class TextParts { All, Body, Annotations }

private fun TextParts.include(isAnnotation: Boolean): Boolean = when (this) {
    TextParts.All -> true
    TextParts.Body -> !isAnnotation
    TextParts.Annotations -> isAnnotation
}

private fun Int.withOpacity(opacity: Float): Int {
    val alpha = (Color.alpha(this) * opacity.coerceIn(0f, 1f)).roundToInt()
    return (alpha shl 24) or (this and 0xFFFFFF)
}
