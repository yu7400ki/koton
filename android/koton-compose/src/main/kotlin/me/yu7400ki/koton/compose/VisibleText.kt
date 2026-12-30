package me.yu7400ki.koton.compose

import android.graphics.RectF
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.roundToIntRect
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.PlacedImage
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
    public fun rects(range: PositionRange): List<Rect> = textOfLines().flatMap { shown ->
        val start = maxOf(range.start, shown.start)
        val end = minOf(range.end, shown.end)
        if (start < end) layout.rects(PositionRange(start, end)) else emptyList()
    }.map { it.rect.toRect().translate(origin) }

    /** Returns the text of [lines], in a range for each group of lines whose texts follow each other. */
    private fun textOfLines(): List<PositionRange> = buildList {
        for (line in lines) {
            val text = layout.lines[line].range
            val before = lastOrNull()
            if (before?.end == text.start) this[lastIndex] = PositionRange(before.start, text.end) else add(text)
        }
    }

    /** Returns the area of [lines] of scrolled text on the reader. It is as wide as the longest line can be. */
    internal fun bounds(): IntRect {
        val top = layout.lines[lines.first].rect.top
        val bottom = layout.lines[lines.last].rect.bottom
        return Rect(0f, top, layout.pageWidth, bottom).translate(origin).roundToIntRect()
    }

    /** Returns the images on [lines] with their places on the reader. */
    internal fun images(): List<ImagePlace> = layout.images.filter { it.line in lines }.map { it.placedFrom(origin) }

    internal companion object {
        /** Returns the text of [lines] with the origin of their page at [origin], or null without a line. */
        fun of(layout: DocumentLayout, lines: IntRange, origin: Offset): VisibleText? =
            layout.rangeOf(lines)?.let { VisibleText(layout, lines, it, origin) }
    }
}

private fun RectF.toRect() = Rect(left, top, right, bottom)

/** Returns this image with the origin of its layout at [origin]. */
internal fun PlacedImage.placedFrom(origin: Offset): ImagePlace =
    ImagePlace(image, line, rect.toRect().translate(origin).roundToIntRect())

/** An image on [line], which covers [bounds] of the reader. */
internal class ImagePlace(val image: Block.Image, val line: Int, val bounds: IntRect)
