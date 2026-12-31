package me.yu7400ki.koton.compose

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.TextUnit
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.FontSpec
import me.yu7400ki.koton.LayoutFrame
import me.yu7400ki.koton.LayoutOptions
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextAlignment
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.WritingMode

/** What a layout depends on. Equal conditions have the same layout. */
internal data class Conditions(
    val document: Document,
    val font: FontSpec,
    val mode: ReaderMode,
    val options: LayoutOptions,
    /** The [ReaderStyle.lineHeightRatio] that the line height of [options] comes from. */
    val lineHeightRatio: Float,
    val frame: LayoutFrame,
    /** What is laid out alone, or null for the whole document. */
    val alone: Alone? = null,
    /** Whether [ReaderStyle.fontSize] is in `sp`. The font size of [options] is 0 for another unit. */
    val isFontSizeInSp: Boolean = true
) {
    /** Whether there is a text to show a place of. A document without blocks stands for one that is not there yet. */
    val hasText: Boolean get() = alone != null || document.blocks.isNotEmpty()
}

/** A part of a document that is laid out alone. */
internal sealed interface Alone {
    /** The first position of the part. */
    val start: TextPosition

    /** Returns whether all of [range] is in the part. */
    operator fun contains(range: PositionRange): Boolean

    data class Note(val index: Int) : Alone {
        override val start: TextPosition get() = TextPosition(0, 0, index)

        override fun contains(range: PositionRange): Boolean = range.start.note == index
    }

    /** The block that starts at [start]. */
    data class Block(override val start: TextPosition) : Alone {
        override fun contains(range: PositionRange): Boolean =
            listOf(range.start, range.end).all { it.note == start.note && it.block == start.block }
    }
}

/** The size of a reader and its content insets in pixels. */
internal data class ReaderArea(
    val width: Int,
    val height: Int,
    val insetLeft: Int = 0,
    val insetTop: Int = 0,
    val insetRight: Int = 0,
    val insetBottom: Int = 0
)

/** What the app and the screen ask a reader to show. */
internal class ReaderInput(
    val document: Document,
    private val font: FontSpec,
    private val style: ReaderStyle,
    private val policy: ReaderFramePolicy,
    val area: ReaderArea,
    val density: Density,
    /** Whether the text is shown without a layout. */
    val isSubstituted: Boolean = false,
    private val alone: Alone? = null
) {
    val request: LayoutRequest = requestWith(style.fontSize)

    /** Returns whether [other] shows the same text in the same places as this one, whatever its policy is. */
    fun showsTheSameAs(other: ReaderInput): Boolean = request == other.request &&
        area == other.area &&
        density == other.density &&
        isSubstituted == other.isSubstituted

    /** Returns the request for the same input with another font size. */
    fun requestWith(fontSize: TextUnit): LayoutRequest {
        val size = if (fontSize.isSp) with(density) { fontSize.toPx() } else 0f
        val options =
            LayoutOptions(
                fontSize = size,
                lineHeight = size * style.lineHeightRatio,
                alignment = style.alignment,
                lineAdjustment = style.lineAdjustment,
                hangingPunctuation = style.hangingPunctuation,
                notePlacement = style.notePlacement,
                noteScale = style.noteScale,
                noteIndent = style.noteIndent ?: LayoutOptions(size, notePlacement = style.notePlacement).noteIndent
            )
        val space =
            ReaderSpace(
                writingMode = style.mode.writingMode,
                width = area.width.toFloat(),
                height = area.height.toFloat(),
                insetLeft = area.insetLeft.toFloat(),
                insetTop = area.insetTop.toFloat(),
                insetRight = area.insetRight.toFloat(),
                insetBottom = area.insetBottom.toFloat(),
                fontSize = options.fontSize,
                lineHeight = options.lineHeight
            )

        fun request(frame: LayoutFrame, left: Float, top: Float, size: Size, columnDistance: Float = 0f) =
            LayoutRequest(
                Conditions(document, font, style.mode, options, style.lineHeightRatio, frame, alone, fontSize.isSp),
                fontSize,
                left,
                top,
                size,
                columnDistance
            )

        return with(policy) {
            if (style.mode == ReaderMode.HorizontalScroll) {
                val frame = density.scrollFrame(space)
                if (alone is Alone.Block && document.blockAt(alone.start) is Block.Table && !isSubstituted) {
                    // The columns are as wide as their text, and the table is in the middle of the characters of a line.
                    val characters = minOf(WIDE_LINE, (WIDEST_LINE / options.fontSize).toInt()).coerceAtLeast(1)
                    val textLength = characters * options.fontSize
                    val length = textLength + options.roomForHanging
                    val left = (space.width - textLength) / 2
                    return request(LayoutFrame.continuous(length), left, frame.top, Size(length, space.height))
                }
                val line = scrolledLine(frame.characters, options, space.width)
                val textSize = Size(line.length, (space.height - frame.top).coerceAtLeast(0f))
                request(LayoutFrame.continuous(line.length), line.left, frame.top, textSize)
            } else {
                val frame = density.pageFrame(space)
                val grid =
                    LayoutFrame.grid(style.mode.writingMode, frame.characters, frame.lines)
                        .withColumns(frame.columns, frame.columnGap)
                val gaps = (frame.columns - 1) * frame.columnGap
                val along = (frame.columns * frame.characters + gaps) * options.fontSize
                val across = (frame.lines - 1) * options.lineHeight + options.fontSize
                val textSize = if (style.mode == ReaderMode.VerticalPages) Size(across, along) else Size(along, across)
                val columnDistance =
                    if (frame.columns > 1) (frame.characters + frame.columnGap) * options.fontSize else 0f
                request(grid, frame.left, frame.top, textSize, columnDistance)
            }
        }
    }
}

/** The number of characters of the lines for a table alone, and the greatest length of them in pixels. */
private const val WIDE_LINE = 2_000
private const val WIDEST_LINE = 100_000f

/** The place of the lines of scrolled text. [length] includes the room for punctuation beyond the end of a line. */
internal data class ScrolledLine(val left: Float, val length: Float)

/**
 * Places lines of [characters] full-width characters in the middle of [width]. When the margin has no room for the
 * punctuation beyond the end of a line, the lines are one character shorter. A line of one character stays, and nothing
 * hangs from it.
 */
internal fun scrolledLine(characters: Int, options: LayoutOptions, width: Float): ScrolledLine {
    val room = options.roomForHanging

    fun marginOf(count: Int) = (width - count * options.fontSize) / 2
    val lacksRoom = marginOf(characters) < room - ROUNDING * options.fontSize
    val count = if (lacksRoom && characters > 1) characters - 1 else characters
    val left = marginOf(count)
    return ScrolledLine(left, length = count * options.fontSize + if (count > 1) room else left.coerceIn(0f, room))
}

/** The space for the punctuation beyond the end of a line. */
private val LayoutOptions.roomForHanging: Float
    get() = if (alignment == TextAlignment.Justify && hangingPunctuation) fontSize / 2 else 0f

/** The error of a calculated length in relation to the font size. */
private const val ROUNDING = 0.01f

/**
 * The conditions of a layout, and where the layout stands on the reader.
 *
 * [left] and [top] are the distances from the reader to the characters of the leftmost and the uppermost place, and
 * [size] is that of a page, or of the space that scrolled text has at its beginning. [columnDistance] is that between the
 * starts of two columns of a page, or 0 without columns.
 */
internal data class LayoutRequest(
    val conditions: Conditions,
    val fontSize: TextUnit,
    val left: Float,
    val top: Float,
    val size: Size,
    val columnDistance: Float = 0f
)

private val ReaderMode.writingMode: WritingMode
    get() = if (this == ReaderMode.VerticalPages) WritingMode.VerticalRl else WritingMode.HorizontalTb

/** Lays documents out. */
internal fun interface Typesetter {
    /** Returns the layout for [conditions], or throws a [me.yu7400ki.koton.KotonException]. */
    suspend fun layOut(conditions: Conditions): DocumentLayout
}
