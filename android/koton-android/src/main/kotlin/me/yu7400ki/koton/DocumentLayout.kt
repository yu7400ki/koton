package me.yu7400ki.koton

import android.graphics.RectF
import androidx.annotation.VisibleForTesting
import me.yu7400ki.koton.ffi.FfiLayout
import me.yu7400ki.koton.ffi.FfiRect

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
    /** The text of the note or the block that is laid out alone, or null when the document is. */
    private val alone: PositionRange?,
    @get:VisibleForTesting internal val native: FfiLayout,
    imagesOfDocument: List<Block.Image>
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
     * The marks of notes in the order of the lines, and each part of a mark that is on several lines. A mark without
     * characters has a rectangle without an extent along the line.
     */
    val noteMarks: List<PlacedNoteMark>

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

    /** The lines that are not repeated in the order of their positions. */
    private val readingOrder: IntArray

    /** The top of what each line draws. */
    private val tops: FloatArray

    /** The bottom of what each line draws. */
    private val bottoms: FloatArray

    /** The least of [tops] from each line on. Lines beside each other are not in the order of their tops. */
    private val topsFrom: FloatArray

    /** The greatest of [bottoms] up to each line. */
    private val bottomsUntil: FloatArray

    init {
        // [LoadedFont.layOut] keeps the fonts during the calls of this constructor.
        val lists = native.lists()
        metrics = lists.metrics.toPublic()
        pageWidth = lists.pageWidth
        pageHeight = lists.pageHeight
        pageStarts = IntArray(lists.pageStarts.size) { lists.pageStarts[it].toInt() }
        val starts = lists.lines.map { it.start.toPublic() }
        val ends =
            Array(starts.size) { line ->
                val start = starts[line]
                lists.lines[line].repeatedTo?.let { TextPosition(start.block, it.toInt(), start.note) }
            }
        readingOrder = starts.indices.filter { ends[it] == null }.sortedBy { starts[it] }.toIntArray()
        for ((rank, line) in readingOrder.withIndex()) {
            val next = readingOrder.getOrNull(rank + 1)?.let { starts[it] }
            ends[line] = next?.takeIf { it.note == starts[line].note } ?: endOf(starts[line].note)
        }
        lines =
            (0 until pageStarts.lastIndex).flatMap { page ->
                (pageStarts[page] until pageStarts[page + 1]).map {
                    val range = PositionRange(starts[it], checkNotNull(ends[it]))
                    val line = lists.lines[it]
                    LayoutLine(page, line.repeatedTo != null, range, line.rect)
                }
            }
        images =
            lists.images.map {
                val image = imagesOfDocument[it.id.toInt()]
                PlacedImage(image, it.position.toPublic(), it.line.toInt(), it.rect)
            }
        noteMarks =
            lists.noteMarks.map {
                val position = it.position.toPublic()
                val paragraph = checkNotNull(document.paragraphAt(position))
                PlacedNoteMark(paragraph.noteMarks[it.index.toInt()], position, it.line.toInt(), it.rect)
            }
        missingCharacters = lists.missing.map { MissingCharacter(it.codePoint.toInt(), it.position.toPublic()) }
        isBlank = lists.isBlank
        drawing = Drawing.of(native, lists, font.faces)

        tops = FloatArray(lines.size) { lists.lines[it].rect.top - annotationBandOf(lines[it], lists.lines[it].rect) }
        bottoms = FloatArray(lines.size) { lists.lines[it].rect.bottom }
        for (shape in drawing.shapes) {
            tops[shape.line] = minOf(tops[shape.line], shape.rect.top)
            bottoms[shape.line] = maxOf(bottoms[shape.line], shape.rect.bottom)
        }
        topsFrom = tops.copyOf()
        bottomsUntil = bottoms.copyOf()
        for (line in 1 until lines.size) {
            bottomsUntil[line] = maxOf(bottoms[line], bottomsUntil[line - 1])
            topsFrom[lines.size - 1 - line] = minOf(tops[lines.size - 1 - line], topsFrom[lines.size - line])
        }
    }

    /** The number of pages, which is 1 for a continuous frame with a line and 0 without lines. */
    val pageCount: Int get() = pageStarts.size - 1

    fun linesOf(page: Int): IntRange =
        if (page in 0 until pageCount) pageStarts[page] until pageStarts[page + 1] else IntRange.EMPTY

    /**
     * Returns the start of the first line of [page] that is not repeated, which can be in a note, or null without such a
     * page. For a page that has only repeated lines, the line is the next one after the page, or the last one before it
     * when nothing else follows.
     *
     * [pageOf] returns [page] for the start, except for such a page and for one that starts with a line of nothing but a
     * mark of a note.
     */
    fun startOf(page: Int): TextPosition? {
        if (page !in 0 until pageCount) {
            return null
        }
        val isNew = { line: Int -> !lines[line].isRepeated }
        val first = pageStarts[page]
        val line = (first..lines.lastIndex).firstOrNull(isNew) ?: (first - 1 downTo 0).firstOrNull(isNew)
        return line?.let { lines[it].range.start }
    }

    /**
     * Returns the smallest range with those of [lines] that are in the body and not repeated. The range is empty when all
     * of them are in notes. In a layout of a note or a block alone, the lines are those of the note or the block.
     * Returns null when [lines] has no line of the layout.
     */
    fun rangeOf(lines: IntRange): PositionRange? {
        val first = lines.first.coerceAtLeast(0)
        val last = lines.last.coerceAtMost(this.lines.lastIndex)
        if (first > last) {
            return null
        }
        val note = alone?.start?.note
        val isWanted = { line: Int -> !this.lines[line].isRepeated && this.lines[line].note == note }
        val ranges = (first..last).filter(isWanted).map { this.lines[it].range }
        if (ranges.isNotEmpty()) {
            return PositionRange(ranges.minOf { it.start }, ranges.maxOf { it.end })
        }
        val next = (last + 1..this.lines.lastIndex).firstOrNull(isWanted)
        // The first line of a page can have a greater position than others of a table there.
        val linesFromNext = next?.let { it..linesOf(this.lines[it].page).last }?.filter(isWanted).orEmpty()
        val start = linesFromNext.minOfOrNull { this.lines[it].range.start } ?: endOf(note)
        return PositionRange(start, start)
    }

    /** Returns the end of the text of the body or of [note] that is laid out. */
    private fun endOf(note: Int?): TextPosition = alone?.end ?: document.endOf(note)

    /**
     * Returns the smallest range with all lines of a continuous frame of which a part is between [top] and [bottom], or
     * an empty range for pages. Lines beside each other can make it hold others. The annotation band, the underlines,
     * and the rules of a table are parts of their line. A line that only touches [top] or [bottom] is outside.
     */
    fun linesBetween(top: Float, bottom: Float): IntRange {
        if (!frame.isContinuous || !(top < bottom)) {
            return IntRange.EMPTY
        }
        val candidates =
            countOfFirst(lines.size) { bottomsUntil[it] <= top } until
                countOfFirst(lines.size) { topsFrom[it] < bottom }
        val isBetween = { line: Int -> tops[line] < bottom && bottoms[line] > top }
        val first = candidates.firstOrNull(isBetween) ?: return IntRange.EMPTY
        return first..candidates.last(isBetween)
    }

    /** Returns the size of the annotation band of [line], which is that of its largest character. */
    private fun annotationBandOf(line: LayoutLine, rect: FfiRect): Float = when {
        document.blocksOf(line.note)[line.block] is Block.Image -> 0f
        else -> (rect.bottom - rect.top) * (metrics.annotationBand / metrics.characterBand)
    }

    /** Returns the page of the line that [lineOf] returns. */
    fun pageOf(position: TextPosition): Int? = lineOf(position)?.let { lines[it].page }

    /**
     * Returns the last line of the body or of the note of [position] that starts at [position] or before it, or the first
     * one for a position before all of them. A position in a note that is not in the layout gives the line with the first
     * mark of the note, or the last line without such a mark. In a layout of a note or a block alone, a position outside
     * it gives the first line. Returns null without lines.
     */
    fun lineOf(position: TextPosition): Int? {
        if (lines.isEmpty()) {
            return null
        }
        val resolved = document.resolve(position)
        if (alone != null && resolved !in alone.start..alone.end) {
            return readingOrder.first()
        }
        val rank = countOfFirst(readingOrder.size) { lines[readingOrder[it]].range.start <= resolved }
        // A position before all lines of its part has none of them at the rank before.
        for (nearest in listOf(rank - 1, rank)) {
            val line = readingOrder.getOrNull(nearest) ?: continue
            if (lines[line].note == resolved.note) {
                return line
            }
        }
        val firstMark = noteMarks.firstOrNull { it.mark.note == resolved.note }
        // Without a mark, the body is before all lines, and a note is after them.
        return firstMark?.line ?: if (resolved.note == null) readingOrder.first() else readingOrder.last()
    }

    /**
     * Returns the number of indexes below [size] that match [predicate], which no index after another that does not match
     * can do.
     */
    private inline fun countOfFirst(size: Int, predicate: (Int) -> Boolean): Int {
        var count = 0
        var end = size
        while (count < end) {
            val middle = (count + end) ushr 1
            if (predicate(middle)) count = middle + 1 else end = middle
        }
        return count
    }

    /**
     * Returns the position nearest to ([x], [y]) on [page], or null without such a page.
     *
     * The position is in the column at the point, and in a table in the cell at the point. When that cell has no text, it
     * is in the nearest one of its row that has text. Beside a heading with other lines beside it, the position is in
     * these lines.
     */
    fun hitTest(page: Int, x: Float, y: Float): TextHit? {
        if (page !in 0 until pageCount) {
            return null
        }
        val hit = callNative(this) { native.hitTest(page.toUInt(), x, y) } ?: return null
        val character = PositionRange(hit.characterStart.toPublic(), hit.characterEnd.toPublic())
        return TextHit(hit.position.toPublic(), character, hit.line.toInt(), hit.isInside, hit.noteOfMark?.toInt())
    }

    /**
     * Returns a rectangle without an extent along the line at [position], or null without lines. In a layout of a note
     * or a block alone, it is at the start of the first line for a position outside it.
     *
     * Between two lines of a paragraph, the end of the one is the same position as the start of the other, and the
     * caret is at the start. The end of the characters of a line is a side of [LayoutLine.rect], and [rects] has the
     * ends of a range on each line.
     */
    fun caret(position: TextPosition): LineRect? =
        callNative(this) { native.caret(document.resolve(position).toFfi()) }?.toPublic()

    /**
     * Returns the rectangles of the characters of [range], in the order of the text. Characters that follow each
     * other on a line share one, with the marks of notes between them.
     *
     * An invisible character can have no space of its own. [Document.text] returns every character of a range.
     */
    fun rects(range: PositionRange): List<LineRect> {
        val start = document.resolve(range.start).toFfi()
        val end = document.resolve(range.end).toFfi()
        return callNative(this) { native.rects(start, end) }.map { it.toPublic() }
    }
}

/** A line of characters or an image. Each line of a cell of a table is one. */
class LayoutLine internal constructor(
    val page: Int,
    /**
     * Whether the line shows again a cell that names a row or a column of a table. [DocumentLayout.lineOf] returns the
     * line that shows it first.
     */
    val isRepeated: Boolean,
    /**
     * The text from the start of the line to that of the next one of the body or of the note, or to the end of it. In a
     * layout of a block alone, the last line ends with the block.
     */
    val range: PositionRange,
    private val bounds: FfiRect
) {
    /**
     * The rectangle of the characters or the image, without annotations. Across the line, it holds the largest character
     * and one of the font size of the paragraph. Each read returns a new [RectF].
     */
    val rect: RectF get() = bounds.toPublic()

    /** The index of the note that the line is a part of, or null for the body. */
    val note: Int? get() = range.start.note

    /** The index of the block that the line is a part of, in the body or in the note. */
    val block: Int get() = range.start.block
}

class PlacedImage internal constructor(
    val image: Block.Image,
    /** The start of the characters in the place of which the image is, or of the block that is the image. */
    val position: TextPosition,
    val line: Int,
    private val bounds: FfiRect
) {
    /** The rectangle on the page. Each read returns a new [RectF]. */
    val rect: RectF get() = bounds.toPublic()
}

class PlacedNoteMark internal constructor(
    val mark: NoteMark,
    /** The place of the mark in the text. */
    val position: TextPosition,
    val line: Int,
    private val bounds: FfiRect
) {
    /**
     * The rectangle of the mark on the page. Across the line, it has the sides of [LayoutLine.rect], or those of one of
     * the two lines of a note within the line. Each read returns a new [RectF].
     */
    val rect: RectF get() = bounds.toPublic()
}

/** A character of a paragraph, of a ruby, or of the mark of a note. One of a ruby is at the start of its base. */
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
    val isInside: Boolean,
    /**
     * The index of the note that the mark at the point refers to, or null away from a mark. It is the one of the mark
     * even when the document has no such note.
     */
    val noteOfMark: Int?
)

/** A rectangle of a caret or of characters on one line. */
class LineRect internal constructor(val page: Int, val line: Int, private val bounds: FfiRect) {
    /**
     * The rectangle on the page. Across the line, it has the sides of [LayoutLine.rect], or those of one of the two lines
     * of a note within the line. Each read returns a new [RectF].
     */
    val rect: RectF get() = bounds.toPublic()
}
