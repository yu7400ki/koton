package me.yu7400ki.koton

import android.graphics.Canvas
import android.graphics.Paint
import androidx.annotation.ColorInt

/**
 * Draws the characters of a [DocumentLayout]. One thread at a time can use it.
 *
 * @param noteMarkInk the color of the marks of notes. With null, it is [ink].
 */
class DocumentPainter(@ColorInt var ink: Int, @ColorInt var noteMarkInk: Int? = null) {
    // The layout has measured the outlines of the font, which hinting would change.
    private val paint =
        Paint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG).apply { hinting = Paint.HINTING_OFF }

    /** Draws [parts] of [lines] with the origin of their page at the origin of [canvas]. */
    fun draw(canvas: Canvas, layout: DocumentLayout, lines: IntRange, parts: TextParts = TextParts.All) {
        val first = lines.first.coerceAtLeast(0)
        val last = lines.last.coerceAtMost(layout.lines.lastIndex)
        if (first > last) {
            return
        }
        require(layout.lines[first].page == layout.lines[last].page) { "The lines $lines are on several pages." }

        val noteMarkInk = noteMarkInk ?: ink
        for (run in layout.drawing.runs) {
            if (parts.include(run.isAnnotation)) {
                paint.color = if (run.isNoteMark) noteMarkInk else ink
                drawRun(canvas, run, first, last)
            }
        }
        paint.color = ink
        for (shape in layout.drawing.shapes) {
            if (shape.line in first..last && parts.include(shape.isAnnotation)) {
                if (shape.isEllipse) canvas.drawOval(shape.rect, paint) else canvas.drawRect(shape.rect, paint)
            }
        }
    }

    private fun drawRun(canvas: Canvas, run: GlyphRun, firstLine: Int, lastLine: Int) {
        val glyphs = run.glyphs
        val start = glyphs.lineStarts[firstLine]
        val count = glyphs.lineStarts[lastLine + 1] - start
        if (count == 0) {
            return
        }

        paint.textSize = run.size
        val saveCount = canvas.save()
        if (run.isSideways) {
            canvas.rotate(90f)
        }
        canvas.drawGlyphs(glyphs.ids, start, glyphs.positions, start * 2, count, run.face.androidFont, paint)
        canvas.restoreToCount(saveCount)
    }
}

/** The parts of lines to draw. Two painters that draw [Body] and [Annotations] can give the rubies another color. */
enum class TextParts {
    All,

    /** The characters, the marks of notes, the underlines, the rules of tables, and the lines before notes. */
    Body,

    /** The rubies and the emphasis marks. */
    Annotations
}

private fun TextParts.include(isAnnotation: Boolean): Boolean = when (this) {
    TextParts.All -> true
    TextParts.Body -> !isAnnotation
    TextParts.Annotations -> isAnnotation
}
