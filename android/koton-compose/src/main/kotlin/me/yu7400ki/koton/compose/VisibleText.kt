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
import me.yu7400ki.koton.TextPosition

/** The text that `drawBehindText` draws behind. The origin of the drawing is that of [rects]. */
public class VisibleText internal constructor(
    /** The layout that has the text. */
    public val layout: DocumentLayout,
    /** The lines of the page, or those of which a part is on the screen. */
    public val lines: IntRange,
    /** The text of [lines] in the body, or an empty range when all of them are in notes. */
    public val range: PositionRange,
    /** Where the origin of [layout] is in the drawing. The sum of it and a place of [layout] is a place in the drawing. */
    public val origin: Offset
) {
    /**
     * Returns the rectangles of the characters of [range] on [lines], in the order of the text. For a range in the body
     * outside of [VisibleText.range], it returns an empty list at once.
     */
    public fun rects(range: PositionRange): List<Rect> {
        // Apps ask for every mark in a text, of which most are on other lines.
        val isInBody = range.start.note == null
        if (isInBody && (range.end <= this.range.start || range.start >= this.range.end)) return emptyList()
        return textOfLines.flatMap { shown ->
            val start = maxOf(range.start, shown.start)
            val end = minOf(range.end, shown.end)
            if (start < end) layout.rects(PositionRange(start, end)) else emptyList()
        }.map { it.rect.toRect().translate(origin) }
    }

    /** The text of [lines], in a range for each group of lines whose texts follow each other. */
    private val textOfLines: List<PositionRange> by lazy(LazyThreadSafetyMode.NONE) {
        // The rectangles of a repeated line are those of the first one, which can be on another page.
        val texts = lines.map { layout.lines[it] }.filterNot { it.isRepeated }.map { it.range }.sortedBy { it.start }
        buildList {
            for (text in texts) {
                val before = lastOrNull()
                if (before?.end == text.start) this[lastIndex] = PositionRange(before.start, text.end) else add(text)
            }
        }
    }

    /** Returns the area of [lines] of scrolled text on the reader. It is as wide as the longest line can be. */
    internal fun bounds(): IntRect {
        val top = lines.minOf { layout.lines[it].rect.top }
        val bottom = lines.maxOf { layout.lines[it].rect.bottom }
        return Rect(0f, top, layout.pageWidth, bottom).translate(origin).roundToIntRect()
    }

    /** Returns the images on [lines] with their places on the reader. */
    internal fun images(): List<ImagePlace> =
        layout.images.filter { it.line in lines }.map { it.placedFrom(origin, layout) }

    internal companion object {
        /** Returns the text of [lines] with the origin of their page at [origin], or null without a line. */
        fun of(layout: DocumentLayout, lines: IntRange, origin: Offset): VisibleText? =
            layout.rangeOf(lines)?.let { VisibleText(layout, lines, it, origin) }
    }
}

internal fun RectF.toRect() = Rect(left, top, right, bottom)

/** Returns this image of [layout] with the origin of that at [origin]. */
internal fun PlacedImage.placedFrom(origin: Offset, layout: DocumentLayout): ImagePlace = ImagePlace(
    image,
    position,
    line,
    rect.toRect().translate(origin).roundToIntRect(),
    isInText = layout.document.blockAt(position) !is Block.Image
)

/**
 * An image at [position] on [line], which covers [bounds] of the reader. One that [isInText] is in the place of
 * characters, which screen readers read.
 */
internal class ImagePlace(
    val image: Block.Image,
    val position: TextPosition,
    val line: Int,
    val bounds: IntRect,
    val isInText: Boolean
)
