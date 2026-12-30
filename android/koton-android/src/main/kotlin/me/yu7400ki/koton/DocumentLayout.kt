package me.yu7400ki.koton

import android.graphics.RectF
import androidx.annotation.VisibleForTesting
import me.yu7400ki.koton.ffi.FfiLayout

/** The measures of the lines in pixels. */
class LayoutMetrics internal constructor(
    val fontSize: Float,
    val lineHeight: Float,
    /** The space for ruby and emphasis marks beside a line: above a horizontal one, at the right of a vertical one. */
    val annotationBand: Float,
    /** The size of the characters of a line across the line. */
    val characterBand: Float,
    /** The distance from the top of a horizontal line without its annotation band to its baseline. */
    val characterAscent: Float
)

/** A document that is laid out. It does not change, and any thread can use it. Lengths are in pixels. */
class DocumentLayout internal constructor(
    val document: Document,
    val font: LoadedFont,
    val options: LayoutOptions,
    val frame: LayoutFrame,
    @get:VisibleForTesting internal val native: FfiLayout
) {
    val metrics: LayoutMetrics

    /**
     * The width of a page, or of the whole surface of a continuous frame. The commas and full stops beyond the ends of
     * the lines are inside.
     */
    val pageWidth: Float

    /**
     * The height of a page, or of the whole surface of a continuous frame. The commas and full stops beyond the ends of
     * the lines are inside.
     */
    val pageHeight: Float

    /** The lines of all pages in their order. An image is one line. */
    val lines: List<LayoutLine>

    /** The images in the order of the lines. */
    val images: List<PlacedImage>

    /**
     * The visible characters without a glyph in any of their fonts, in the order of the lines. Control characters, format
     * characters, line and paragraph separators, and the characters with the Unicode property
     * `Default_Ignorable_Code_Point` count as invisible.
     */
    val missingCharacters: List<MissingCharacter>

    /** Whether there is no character, shape, or image to draw. */
    val isBlank: Boolean

    /** What a painter draws. */
    internal val drawing: Drawing

    /** The first line of each page, and the number of lines at the end. */
    private val pageStarts: IntArray

    /** The least top of what each line and those after it draw. */
    private val topsFrom: FloatArray

    /** The greatest bottom of what each line and those before it draw. */
    private val bottomsUntil: FloatArray

    init {
        // [LoadedFont.layOut] keeps the fonts during the calls of this constructor.
        val lists = native.lists()
        metrics = lists.metrics.toPublic()
        pageWidth = lists.pageWidth
        pageHeight = lists.pageHeight
        pageStarts = IntArray(lists.pageStarts.size) { lists.pageStarts[it].toInt() }
        val starts = lists.lines.map { it.start.toPublic() } + document.end
        lines =
            (0 until pageStarts.lastIndex).flatMap { page ->
                (pageStarts[page] until pageStarts[page + 1]).map {
                    val range = PositionRange(starts[it], starts[it + 1])
                    LayoutLine(page, starts[it].block, range, lists.lines[it].rect.toPublic())
                }
            }
        images =
            lists.images.map {
                val image = document.blocks[it.id.toInt()] as Block.Image
                PlacedImage(image, it.position.toPublic(), it.line.toInt(), it.rect.toPublic())
            }
        missingCharacters = lists.missing.map { MissingCharacter(it.codePoint.toInt(), it.position.toPublic()) }
        isBlank = lists.isBlank
        drawing = Drawing.of(native, lists, font.faces)
        drawing.runs.forEach { it.face.ink.reserve(it.glyphs.ids) }

        val tops = FloatArray(lines.size) { lines[it].rect.top - annotationBandOf(lines[it]) }
        val bottoms = FloatArray(lines.size) { lines[it].rect.bottom }
        for (shape in drawing.shapes) {
            tops[shape.line] = minOf(tops[shape.line], shape.rect.top)
            bottoms[shape.line] = maxOf(bottoms[shape.line], shape.rect.bottom)
        }
        for (line in 1 until lines.size) {
            bottoms[line] = maxOf(bottoms[line], bottoms[line - 1])
            tops[lines.size - 1 - line] = minOf(tops[lines.size - 1 - line], tops[lines.size - line])
        }
        topsFrom = tops
        bottomsUntil = bottoms
    }

    /** The number of pages, which is 1 for a continuous frame with a line and 0 without lines. */
    val pageCount: Int get() = pageStarts.size - 1

    fun linesOf(page: Int): IntRange =
        if (page in 0 until pageCount) pageStarts[page] until pageStarts[page + 1] else IntRange.EMPTY

    /** Returns the start of the first line of [page], or null without such a page. [pageOf] returns [page] for it. */
    fun startOf(page: Int): TextPosition? = rangeOf(linesOf(page))?.start

    /** Returns the text of [lines], or null when [lines] has no line of the layout. */
    fun rangeOf(lines: IntRange): PositionRange? {
        val first = lines.first.coerceAtLeast(0)
        val last = lines.last.coerceAtMost(this.lines.lastIndex)
        return if (first <= last) PositionRange(this.lines[first].range.start, this.lines[last].range.end) else null
    }

    /**
     * Returns the lines of a continuous frame of which a part is between [top] and [bottom], or an empty range for
     * pages. The annotation band and the underlines are parts of their line. A line that only touches [top] or
     * [bottom] is outside.
     */
    fun linesBetween(top: Float, bottom: Float): IntRange {
        if (!frame.isContinuous || !(top < bottom)) {
            return IntRange.EMPTY
        }
        val first = countOfFirstLines { bottomsUntil[it] <= top }
        val end = countOfFirstLines { topsFrom[it] < bottom }
        return if (first < end) first until end else IntRange.EMPTY
    }

    /** Returns the size of the annotation band of [line], which is that of its largest character. */
    private fun annotationBandOf(line: LayoutLine): Float = when {
        document.blocks[line.block] is Block.Image -> 0f
        else -> line.rect.height() * (metrics.annotationBand / metrics.characterBand)
    }

    /**
     * Returns the last page that starts at [position] or before it, or the first page for a position before all
     * pages. Returns null without pages.
     */
    fun pageOf(position: TextPosition): Int? = lineOf(position)?.let { lines[it].page }

    /**
     * Returns the last line that starts at [position] or before it, or the first line for a position before all
     * lines. Returns null without lines.
     */
    fun lineOf(position: TextPosition): Int? {
        if (lines.isEmpty()) {
            return null
        }
        val resolved = document.resolve(position)
        return (countOfFirstLines { lines[it].range.start <= resolved } - 1).coerceAtLeast(0)
    }

    /** Returns the number of lines that match [predicate], which no line after another that does not match can do. */
    private inline fun countOfFirstLines(predicate: (Int) -> Boolean): Int {
        var count = 0
        var end = lines.size
        while (count < end) {
            val middle = (count + end) ushr 1
            if (predicate(middle)) count = middle + 1 else end = middle
        }
        return count
    }

    /** Returns the position nearest to ([x], [y]) on [page], or null without such a page. */
    fun hitTest(page: Int, x: Float, y: Float): TextHit? {
        if (page !in 0 until pageCount) {
            return null
        }
        val hit = callNative(this) { native.hitTest(page.toUInt(), x, y) } ?: return null
        val character = PositionRange(hit.characterStart.toPublic(), hit.characterEnd.toPublic())
        return TextHit(hit.position.toPublic(), character, hit.line.toInt(), hit.isInside)
    }

    /** Returns a rectangle without an extent along the line at [position], or null without lines. */
    fun caret(position: TextPosition): LineRect? =
        callNative(this) { native.caret(document.resolve(position).toFfi()) }?.toPublic()

    /**
     * Returns the rectangles of the characters of [range], in the order of the text. Characters that follow each
     * other on a line share one.
     *
     * An invisible character can have no space of its own. [Document.text] returns every character of a range.
     */
    fun rects(range: PositionRange): List<LineRect> {
        val start = document.resolve(range.start).toFfi()
        val end = document.resolve(range.end).toFfi()
        return callNative(this) { native.rects(start, end) }.map { it.toPublic() }
    }
}

/** A line of characters or an image. */
class LayoutLine internal constructor(
    val page: Int,
    /** The index of the block that the line is a part of. */
    val block: Int,
    /** The text from the start of the line to that of the next one, or to the end of the document. */
    val range: PositionRange,
    /**
     * The rectangle of the characters or the image, without annotations. Across the line, it holds the largest character
     * and one of the font size of the paragraph.
     */
    val rect: RectF
)

class PlacedImage internal constructor(
    val image: Block.Image,
    /** The start of the block that is the image. */
    val position: TextPosition,
    val line: Int,
    val rect: RectF
)

/** A character of the body or of a ruby. One of a ruby is at the start of its base. */
class MissingCharacter internal constructor(val codePoint: Int, val position: TextPosition)

/** The position and the character that are nearest to a point. */
class TextHit internal constructor(
    /** The boundary between two characters that is nearest to the point along the line. */
    val position: TextPosition,
    /**
     * The character that is nearest to the point along the line, or an empty range on a line without characters.
     * Characters that stand side by side in one em of a vertical line are one.
     */
    val character: PositionRange,
    val line: Int,
    /** Whether the point is on a character of the line or on its annotations. */
    val isInside: Boolean
)

/** A rectangle of a caret or of characters on one line. */
class LineRect internal constructor(
    val page: Int,
    val line: Int,
    /** The rectangle on the page. Across the line, it has the sides of [LayoutLine.rect]. */
    val rect: RectF
)
