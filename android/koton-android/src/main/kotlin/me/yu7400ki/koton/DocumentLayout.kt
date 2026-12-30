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
    /** The note that is laid out alone, or null when the document is. */
    private val noteAlone: Int?,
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

    /** The lines in the order of their positions, or null when they have this order on the pages. */
    private val readingOrder: IntArray?

    /** The top of what each line draws. */
    private val tops: FloatArray

    /** The bottom of what each line draws. */
    private val bottoms: FloatArray

    /** The least of [tops] from each line on. A heading and the lines beside it are not in the order of their tops. */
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
        readingOrder = readingOrderOf(starts)
        val ranges = arrayOfNulls<PositionRange>(starts.size)
        for (rank in starts.indices) {
            val start = starts[lineAt(rank)]
            val next = if (rank < starts.lastIndex) starts[lineAt(rank + 1)] else null
            ranges[lineAt(rank)] =
                PositionRange(start, next?.takeIf { it.note == start.note } ?: document.endOf(start.note))
        }
        lines =
            (0 until pageStarts.lastIndex).flatMap { page ->
                (pageStarts[page] until pageStarts[page + 1]).map {
                    LayoutLine(page, checkNotNull(ranges[it]), lists.lines[it].rect.toPublic())
                }
            }
        images =
            lists.images.map {
                val image = imagesOfDocument[it.id.toInt()]
                PlacedImage(image, it.position.toPublic(), it.line.toInt(), it.rect.toPublic())
            }
        noteMarks =
            lists.noteMarks.map {
                val position = it.position.toPublic()
                val paragraph = document.blockAt(position) as Block.Paragraph
                PlacedNoteMark(paragraph.noteMarks[it.index.toInt()], position, it.line.toInt(), it.rect.toPublic())
            }
        missingCharacters = lists.missing.map { MissingCharacter(it.codePoint.toInt(), it.position.toPublic()) }
        isBlank = lists.isBlank
        drawing = Drawing.of(native, lists, font.faces)

        tops = FloatArray(lines.size) { lines[it].rect.top - annotationBandOf(lines[it]) }
        bottoms = FloatArray(lines.size) { lines[it].rect.bottom }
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
     * Returns the start of the first line of [page], which can be in a note, or null without such a page. [pageOf]
     * returns [page] for it, or a later page when [page] starts with a line of nothing but a mark of a note.
     */
    fun startOf(page: Int): TextPosition? = linesOf(page).firstOrNull()?.let { lines[it].range.start }

    /**
     * Returns the smallest range with those of [lines] that are in the body. The range is empty when all of them are in
     * notes. In a layout of a note alone, the lines are those of the note. Returns null when [lines] has no line of
     * the layout.
     */
    fun rangeOf(lines: IntRange): PositionRange? {
        val first = lines.first.coerceAtLeast(0)
        val last = lines.last.coerceAtMost(this.lines.lastIndex)
        if (first > last) {
            return null
        }
        // The lines of the body are the first ones in the reading order, and have the same order on the pages. A note
        // alone has all lines.
        val count = countOfFirst(this.lines.size) { this.lines[lineAt(it)].note == noteAlone }
        val startOf = { rank: Int ->
            if (rank <
                count
            ) {
                this.lines[lineAt(rank)].range.start
            } else {
                document.endOf(noteAlone)
            }
        }
        val start = countOfFirst(count) { lineAt(it) < first }
        val end = countOfFirst(count) { lineAt(it) <= last }
        return PositionRange(startOf(start), startOf(end))
    }

    /**
     * Returns the smallest range with all lines of a continuous frame of which a part is between [top] and [bottom], or
     * an empty range for pages. Lines beside a heading can make it hold others. The annotation band and the underlines
     * are parts of their line. A line that only touches [top] or [bottom] is outside.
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
    private fun annotationBandOf(line: LayoutLine): Float = when {
        document.blocksOf(line.note)[line.block] is Block.Image -> 0f
        else -> line.rect.height() * (metrics.annotationBand / metrics.characterBand)
    }

    /** Returns the page of the line that [lineOf] returns. */
    fun pageOf(position: TextPosition): Int? = lineOf(position)?.let { lines[it].page }

    /**
     * Returns the last line of the body or of the note of [position] that starts at [position] or before it, or the first
     * one for a position before all of them. A position in a note that is not in the layout gives the line with the first
     * mark of the note, or the last line without such a mark. In a layout of a note alone, a position outside the note
     * gives the first line. Returns null without lines.
     */
    fun lineOf(position: TextPosition): Int? {
        if (lines.isEmpty()) {
            return null
        }
        val resolved = document.resolve(position)
        val rank = countOfFirst(lines.size) { lines[lineAt(it)].range.start <= resolved }
        // A position before all lines of its part has none of them at the rank before.
        for (nearest in listOf(rank - 1, rank)) {
            if (nearest in lines.indices && lines[lineAt(nearest)].note == resolved.note) {
                return lineAt(nearest)
            }
        }
        if (noteAlone != null) {
            return 0
        }
        val firstMark = noteMarks.firstOrNull { it.mark.note == resolved.note }
        // Without a mark, the body is before all lines, and a note is after them.
        return firstMark?.line ?: lineAt(if (resolved.note == null) 0 else lines.lastIndex)
    }

    /** Returns the line at the index [rank] in the reading order. */
    private fun lineAt(rank: Int): Int = readingOrder?.get(rank) ?: rank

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

    /** Returns the position nearest to ([x], [y]) on [page], or null without such a page. */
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
     * alone, it is at the start of the first line for a position outside the note.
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

/** Returns the indexes of the lines that start at [starts] in the order of these, or null when they are in this order. */
private fun readingOrderOf(starts: List<TextPosition>): IntArray? {
    val isInOrder = (1 until starts.size).all { starts[it - 1] <= starts[it] }
    return if (isInOrder) null else starts.indices.sortedBy { starts[it] }.toIntArray()
}

/** A line of characters or an image. */
class LayoutLine internal constructor(
    val page: Int,
    /** The text from the start of the line to that of the next one of the body or of the note, or to the end of it. */
    val range: PositionRange,
    /**
     * The rectangle of the characters or the image, without annotations. Across the line, it holds the largest character
     * and one of the font size of the paragraph.
     */
    val rect: RectF
) {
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
    val rect: RectF
)

class PlacedNoteMark internal constructor(
    val mark: NoteMark,
    /** The place of the mark in the text. */
    val position: TextPosition,
    val line: Int,
    /**
     * The rectangle of the mark on the page. Across the line, it has the sides of [LayoutLine.rect], or those of one of
     * the two lines of a note within the line.
     */
    val rect: RectF
)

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
class LineRect internal constructor(
    val page: Int,
    val line: Int,
    /**
     * The rectangle on the page. Across the line, it has the sides of [LayoutLine.rect], or those of one of the two lines
     * of a note within the line.
     */
    val rect: RectF
)
