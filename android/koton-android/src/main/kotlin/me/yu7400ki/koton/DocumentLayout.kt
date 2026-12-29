package me.yu7400ki.koton

import android.graphics.RectF
import me.yu7400ki.koton.ffi.FfiLayout

/** The measures of the lines in pixels. */
class LayoutMetrics internal constructor(
    val fontSize: Float,
    val lineHeight: Float,
    /** The space for ruby and emphasis marks beside a line: above a horizontal one, at the right of a vertical one. */
    val annotationBand: Float,
    /** The size of the characters of a line across the line. */
    val columnWidth: Float,
    /** The distance from the top of a horizontal line without its annotation band to its baseline. */
    val columnAscent: Float
)

/** A document that is laid out. It does not change, and any thread can use it. Lengths are in pixels. */
class DocumentLayout internal constructor(
    val document: Document,
    val font: LoadedFont,
    val options: LayoutOptions,
    val frame: LayoutFrame,
    internal val native: FfiLayout
) {
    val metrics: LayoutMetrics

    /** The width of a page, or of the whole surface of a continuous frame. */
    val pageWidth: Float

    /** The height of a page, or of the whole surface of a continuous frame. */
    val pageHeight: Float

    val lines: List<LayoutLine>
    val images: List<PlacedImage>

    /**
     * The visible characters without a glyph in the font, in the order of the text. Control characters, format
     * characters, and line and paragraph separators count as invisible.
     */
    val missingCharacters: List<MissingCharacter>

    /** Whether there is no character, shape, or image to draw. */
    val isBlank: Boolean

    /** What a painter draws. */
    internal val drawing: Drawing

    /** The first line of each page, and the number of lines at the end. */
    private val pageStarts: IntArray

    init {
        val tables = native.tables()
        metrics = tables.metrics.toPublic()
        pageWidth = tables.pageWidth
        pageHeight = tables.pageHeight
        pageStarts = IntArray(tables.pageStarts.size) { tables.pageStarts[it].toInt() }
        lines =
            (0 until pageStarts.lastIndex).flatMap { page ->
                (pageStarts[page] until pageStarts[page + 1]).map {
                    val line = tables.lines[it]
                    LayoutLine(page, line.block.toInt(), line.rect.toPublic())
                }
            }
        images =
            tables.images.map {
                val image = document.blocks[it.block.toInt()] as Block.Image
                PlacedImage(image, it.block.toInt(), it.line.toInt(), it.rect.toPublic())
            }
        missingCharacters = tables.missing.map { MissingCharacter(it.codePoint.toInt(), it.position.toPublic()) }
        isBlank = tables.isBlank
        drawing = Drawing.of(native, tables, font.androidFont)
    }

    /** The number of pages, which is 1 for a continuous frame with a line and 0 without lines. */
    val pageCount: Int get() = pageStarts.size - 1

    fun linesOf(page: Int): IntRange =
        if (page in 0 until pageCount) pageStarts[page] until pageStarts[page + 1] else IntRange.EMPTY

    /** Returns the position nearest to ([x], [y]) on [page], or null without such a page. */
    fun hitTest(page: Int, x: Float, y: Float): TextHit? {
        if (page !in 0 until pageCount) {
            return null
        }
        val hit = callNative { native.hitTest(page.toUInt(), x, y) } ?: return null
        return TextHit(hit.position.toPublic(), hit.line.toInt(), hit.inside)
    }
}

class LayoutLine internal constructor(
    val page: Int,
    val block: Int,
    /** The rectangle of the characters or the image, without annotations. */
    val rect: RectF
)

class PlacedImage internal constructor(val image: Block.Image, val block: Int, val line: Int, val rect: RectF)

/** A character of the body or of a ruby. One of a ruby is at the start of its base. */
class MissingCharacter internal constructor(val codePoint: Int, val position: TextPosition)

class TextHit internal constructor(
    val position: TextPosition,
    val line: Int,
    /** Whether the point is on a character of the line or on its annotations. */
    val isInside: Boolean
)
