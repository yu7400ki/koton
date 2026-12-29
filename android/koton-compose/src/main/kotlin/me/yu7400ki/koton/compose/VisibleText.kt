package me.yu7400ki.koton.compose

import android.graphics.RectF
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.roundToIntRect
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.PositionRange

/** The text that `drawBehindText` draws behind. The origin of the drawing is that of [rects]. */
public class VisibleText internal constructor(
    /** The layout that has the text. */
    public val layout: DocumentLayout,
    /** The lines of the page, or those of which a part is on the screen. */
    public val lines: IntRange,
    /** The text of [lines]. */
    public val range: PositionRange,
    /** The place of the origin of the page. */
    internal val origin: Offset
) {
    /** Returns the rectangles of the characters of [range] on [lines], in the order of the text. */
    public fun rects(range: PositionRange): List<Rect> {
        val start = maxOf(range.start, this.range.start)
        val end = minOf(range.end, this.range.end)
        if (start >= end) return emptyList()
        return layout.rects(PositionRange(start, end)).map { it.rect.toRect().translate(origin) }
    }

    /** Returns the images on [lines] with their places on the reader. */
    internal fun images(): List<ImagePlace> = layout.images.filter { it.line in lines }.map {
        ImagePlace(it.image, it.line, it.rect.toRect().translate(origin).roundToIntRect())
    }

    private fun RectF.toRect() = Rect(left, top, right, bottom)

    internal companion object {
        /** Returns the text of [lines] with the origin of their page at [origin], or null without a line. */
        fun of(layout: DocumentLayout, lines: IntRange, origin: Offset): VisibleText? =
            layout.rangeOf(lines)?.let { VisibleText(layout, lines, it, origin) }
    }
}

/** An image on [line], which covers [bounds] of the reader. */
internal class ImagePlace(val image: Block.Image, val line: Int, val bounds: IntRect)
