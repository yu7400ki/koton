package me.yu7400ki.koton

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import androidx.annotation.ColorInt
import kotlin.math.roundToInt

/**
 * Draws the characters of a [DocumentLayout]. One thread at a time can use it.
 *
 * @param noteMarkInk the color of the marks of notes. With null, it is [ink].
 */
class DocumentPainter(@ColorInt var ink: Int, @ColorInt var noteMarkInk: Int? = null) {
    // The layout has measured the outlines of the font, which hinting would change.
    private val paint =
        Paint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG).apply { hinting = Paint.HINTING_OFF }

    /**
     * Draws [parts] of [lines] with the origin of their page at the origin of [canvas].
     *
     * The opacity of the ink is multiplied by [alpha]. The characters whose ink starts
     * before [fadeBefore] along their line are drawn with [fadeAlpha] times that opacity, and so are their underlines.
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

        val opacity = alpha.toOpacity()
        val fadedOpacity = opacity * fadeAlpha.toOpacity()
        val color = ink.withOpacity(opacity)
        val fadedColor = ink.withOpacity(fadedOpacity)
        val noteMarkInk = noteMarkInk ?: ink
        val noteMarkColor = noteMarkInk.withOpacity(opacity)
        val fadedNoteMarkColor = noteMarkInk.withOpacity(fadedOpacity)
        val isVertical = layout.frame.writingMode == WritingMode.VerticalRl
        for (run in layout.drawing.runs) {
            if (parts.include(run.isAnnotation)) {
                val runColor = if (run.isNoteMark) noteMarkColor else color
                val fadedRunColor = if (run.isNoteMark) fadedNoteMarkColor else fadedColor
                drawRun(canvas, run, first, last, isVertical, fadeBefore, runColor, fadedRunColor)
            }
        }
        for (shape in layout.drawing.shapes) {
            if (shape.line in first..last && parts.include(shape.isAnnotation)) {
                val isFaded = shape.startAlong(isVertical) < fadeBefore
                paint.color = if (isFaded) fadedColor else color
                when {
                    shape.isEllipse -> canvas.drawOval(shape.rect, paint)

                    isFaded && shape.isUnderline ->
                        drawFadedUnderline(canvas, layout, shape, isVertical, fadeBefore, color, fadedColor)

                    else -> canvas.drawRect(shape.rect, paint)
                }
            }
        }
    }

    /** Draws the underline [shape] with [fadedColor] up to the first character after [fadeBefore]. */
    private fun drawFadedUnderline(
        canvas: Canvas,
        layout: DocumentLayout,
        shape: Shape,
        isVertical: Boolean,
        fadeBefore: Float,
        color: Int,
        fadedColor: Int
    ) {
        val rect = shape.rect
        val end = if (isVertical) rect.bottom else rect.right
        val change = minOf(end, layout.drawing.firstCharacterFrom(fadeBefore, shape.line, isVertical))
        paint.color = fadedColor
        if (isVertical) {
            canvas.drawRect(rect.left, rect.top, rect.right, change, paint)
            paint.color = color
            canvas.drawRect(rect.left, change, rect.right, rect.bottom, paint)
        } else {
            canvas.drawRect(rect.left, rect.top, change, rect.bottom, paint)
            paint.color = color
            canvas.drawRect(change, rect.top, rect.right, rect.bottom, paint)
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
            canvas.drawGlyphs(glyphs.ids, start, glyphs.positions, start * 2, end - start, run.face.androidFont, paint)
        } else {
            val isAlongY = isVertical && !run.isSideways
            while (start < end) {
                val isFaded = run.inkStart(start, isAlongY) < fadeBefore
                var next = start + 1
                while (next < end && run.inkStart(next, isAlongY) < fadeBefore == isFaded) {
                    next++
                }
                paint.color = if (isFaded) fadedColor else color
                canvas.drawGlyphs(
                    glyphs.ids,
                    start,
                    glyphs.positions,
                    start * 2,
                    next - start,
                    run.face.androidFont,
                    paint
                )
                start = next
            }
        }
        canvas.restoreToCount(saveCount)
    }
}

/** Returns where the ink of the glyph at [index] starts along its line, which goes down when [isAlongY]. */
private fun GlyphRun.inkStart(index: Int, isAlongY: Boolean): Float {
    val id = glyphs.ids[index]
    val ink = face.ink
    return if (isAlongY) {
        glyphs.positions[index * 2 + 1] + ink.topOf(id) * size
    } else {
        glyphs.positions[index * 2] + ink.leftOf(id) * size
    }
}

/** Returns where the first ink of a character of [line] at [start] or after it starts, or infinity without one. */
private fun Drawing.firstCharacterFrom(start: Float, line: Int, isVertical: Boolean): Float {
    var first = Float.POSITIVE_INFINITY
    for (run in runs) {
        if (run.isAnnotation) {
            continue
        }
        for (index in run.glyphs.lineStarts[line] until run.glyphs.lineStarts[line + 1]) {
            val inkStart = run.inkStart(index, isVertical && !run.isSideways)
            if (inkStart >= start) {
                first = minOf(first, inkStart)
            }
        }
    }
    for (shape in shapes) {
        if (shape.line == line && !shape.isAnnotation && !shape.isUnderline && shape.startAlong(isVertical) >= start) {
            first = minOf(first, shape.startAlong(isVertical))
        }
    }
    return first
}

private fun Shape.startAlong(isVertical: Boolean): Float = if (isVertical) rect.top else rect.left

enum class TextParts {
    All,

    /** The characters, the marks of notes, and the underlines. */
    Body,

    /** The rubies and the emphasis marks. */
    Annotations
}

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
